//! The tree-walking evaluator of parsed expressions.

use super::{
    Env, ExprError, MAX_SEQUENCE_LEN, account, builtins,
    format::repr,
    parse::{Compare, Container, Expr, Target},
    step,
    value::{self, Arith, Dict, Seq, Value},
};
use crate::{ExpandError, Warning, scope::TableId};
use std::rc::Rc;

/// Evaluates `expr`, which `nesting` operations enclose, with Python's
/// semantics, looking each name up with [`Env::resolve`] first and among the global
/// names when it finds none, given the name and the number of operations
/// enclosing it. Each string, list, tuple or dict an operation builds is
/// accounted for with [`Env::produced`], and so is, as one value slot
/// (see [`step`]), each comprehension iteration and each pair of elements
/// a comparison or `in` compares.
/// `and` and `or` return one of their operands and evaluate the right one
/// only when it decides the result; `not` returns a bool; a comparison chain
/// evaluates each operand at most once and stops at the first false link;
/// a ternary evaluates only the selected branch; a call evaluates the
/// function, then its arguments from left to right, then calls it; a
/// display evaluates its elements from left to right, a dict's key before
/// its value. A list comprehension evaluates its iterable once, then, for
/// each of its values, binds the target names to it in a scope of their
/// own, layered over the names `env` resolves, in which the condition and
/// the element are evaluated; the names are unbound afterwards. The
/// parser bounds the height of `expr`, and with it this recursion, by
/// [`MAX_EXPR_DEPTH`](super::MAX_EXPR_DEPTH).
///
/// # Errors
///
/// The errors of the [`value`] operations, of global name lookup, of module
/// members and of [`builtins::method`] and [`builtins::call`], and those of
/// `env` as [`ExprError::Resolve`]. Attribute access on anything but a
/// module, a namespace, a string, a list, a tuple or a dict is
/// [`ExprError::Unsupported`], and on a namespace, for a name its upstream
/// object defines itself (`items`, `parent`, …),
/// [`ExprError::ShadowedAttribute`]; on a dotted dict, for a key it has
/// whose name is a dict attribute, [`ExprError::ShadowedAttribute`], and
/// for a missing key whose name is not, [`ExprError::MissingKey`]; the
/// operand of `not`, `and`, `or` or a
/// ternary condition that is a namespace, a module, a function or a method
/// is [`ExprError::TypeMismatch`], and so is a comprehension value that a
/// target of several names cannot unpack into them.
/// [`ExprError::SequenceLimit`] for a comprehension of more than
/// [`MAX_SEQUENCE_LEN`] elements.
pub(crate) fn eval(
    expr: &Expr,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    // Each arm with operands is a function of its own: this one is on the
    // stack once per level of the expression, so it keeps no temporaries.
    let inner = nesting + 1;
    match expr {
        Expr::Literal(value) => Ok(value.clone()),
        Expr::Name(name) => name_value(name, nesting, env),
        Expr::Attribute { value, name } => attribute(value, name, inner, env),
        Expr::Call {
            function,
            args,
            keywords,
        } => call(function, args, keywords, inner, env),
        Expr::Container(container) => container_value(container, inner, env),
        Expr::Negate(operand) => unary(value::negate, operand, inner, env),
        Expr::Plus(operand) => unary(value::plus, operand, inner, env),
        Expr::Not(operand) => not(operand, inner, env),
        Expr::Arith { op, left, right } => arith(*op, left, right, inner, env),
        Expr::And(left, right) => and_or(true, left, right, inner, env),
        Expr::Or(left, right) => and_or(false, left, right, inner, env),
        Expr::Compare { first, rest } => comparison(first, rest, inner, env),
        Expr::Ternary {
            condition,
            then,
            otherwise,
        } => ternary(condition, then, otherwise, inner, env),
    }
}

/// The value of the name `name`, which `nesting` operations enclose.
fn name_value(
    name: &str,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    match env.resolve(name, nesting) {
        Ok(Some(value)) => Ok(value),
        Ok(None) => builtins::lookup(name),
        Err(error) => Err(ExprError::Resolve(Box::new(error))),
    }
}

/// The attributes of a Python `dict`. Python finds them before it falls back
/// to the keys of upstream xacro's dotted dicts, so a key of one of these
/// names is unreachable by attribute access there.
const DICT_ATTRIBUTES: [&str; 11] = [
    "clear",
    "copy",
    "fromkeys",
    "get",
    "items",
    "keys",
    "pop",
    "popitem",
    "setdefault",
    "update",
    "values",
];

/// The attributes upstream xacro's namespace objects have of their own
/// besides [`DICT_ATTRIBUTES`]: those of its table class. Python finds
/// them before it falls back to the namespace's properties, so a property
/// of one of these names, or of a dict attribute's, is unreachable by
/// attribute access there.
const TABLE_ATTRIBUTES: [&str; 9] = [
    "depth",
    "parent",
    "recursive",
    "root",
    "top",
    "unevaluated",
    "_eval_literal",
    "_resolve_",
    "_setitem",
];

/// `value.name`: the member `name` of a module, the property `name` of
/// a namespace, looked up from its table outwards and falling back to the
/// global names, the key `name` of a dotted dict (see [`key`]), or the
/// method `name` of a string, list, tuple or dict; on any other value,
/// attribute access is unsupported.
fn attribute(
    value: &Expr,
    name: &str,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    match eval(value, nesting, env)? {
        Value::Module(module) => module.member(name),
        Value::Namespace(_)
            if DICT_ATTRIBUTES.contains(&name) || TABLE_ATTRIBUTES.contains(&name) =>
        {
            Err(ExprError::ShadowedAttribute { name: name.into() })
        }
        Value::Namespace(namespace) => match env.resolve_in(namespace, name, nesting) {
            Ok(Some(value)) => Ok(value),
            Ok(None) => builtins::lookup(name),
            Err(error) => Err(ExprError::Resolve(Box::new(error))),
        },
        Value::Dict(dict, true) => key(dict, name, env),
        value @ (Value::Str(_) | Value::List(..) | Value::Tuple(_) | Value::Dict(..)) => {
            builtins::method(&value, name)
        }
        _ => Err(ExprError::Unsupported {
            construct: format!("attribute .{name}"),
        }),
    }
}

/// `dict.name` on a dotted dict: the value of the key `'name'`, dotted
/// (see [`Value::dotted`]); without such a key, the method `name` of the
/// dict for a name in [`DICT_ATTRIBUTES`].
///
/// # Errors
///
/// [`ExprError::ShadowedAttribute`] when the dict has the key `'name'` and
/// `name` is in [`DICT_ATTRIBUTES`], where upstream xacro returns the
/// method; [`ExprError::MissingKey`] when it lacks the key and `name` is
/// not in it; and the errors of [`builtins::method`].
fn key(
    dict: Rc<Dict>,
    name: &str,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let key = Value::Str(name.into());
    let found = dict.get(&key, &mut || step(env))?.cloned();
    let shadowed = DICT_ATTRIBUTES.contains(&name);
    match found {
        Some(_) if shadowed => Err(ExprError::ShadowedAttribute { name: name.into() }),
        Some(value) => Ok(value.dotted()),
        None if shadowed => builtins::method(&Value::Dict(dict, true), name),
        None => Err(ExprError::MissingKey { key: repr(&key)? }),
    }
}

/// `function(args…, name=value…)`.
fn call(
    function: &Expr,
    args: &[Expr],
    keywords: &[(String, Expr)],
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let callee = eval(function, nesting, env)?;
    match arguments(args, keywords, nesting, env) {
        Ok((values, named)) => builtins::call(&callee, &values, &named, env),
        Err(error) => Err(error),
    }
}

/// The values of a call's positional arguments, in order, and of its
/// keyword arguments, each with its name.
type ArgumentValues<'k> = (Vec<Value>, Vec<(&'k str, Value)>);

/// The values of the positional arguments `args` and of the keyword
/// arguments `keywords` of a call, each with its name; apart from [`call`]
/// to keep its temporaries off the recursion.
fn arguments<'k>(
    args: &[Expr],
    keywords: &'k [(String, Expr)],
    nesting: usize,
    env: &mut dyn Env,
) -> Result<ArgumentValues<'k>, ExprError> {
    let mut values = Vec::with_capacity(args.len());
    for arg in args {
        values.push(eval(arg, nesting, env)?);
    }
    let mut named = Vec::with_capacity(keywords.len());
    for (name, arg) in keywords {
        named.push((name.as_str(), eval(arg, nesting, env)?));
    }
    Ok((values, named))
}

/// A subscript, slice, display or comprehension; apart from [`eval`] to
/// keep the frame [`eval`] puts on the stack at every level small.
fn container_value(
    container: &Container,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    match container {
        Container::Subscript { value, index } => subscript(value, index, nesting, env),
        Container::Slice {
            value,
            lower,
            upper,
            step,
        } => slice(value, [lower, upper, step], nesting, env),
        Container::List(items) => sequence(false, items, nesting, env),
        Container::Tuple(items) => sequence(true, items, nesting, env),
        Container::Dict(entries) => dict(entries, nesting, env),
        Container::Comprehension {
            element,
            target,
            iterable,
            condition,
        } => comprehension(
            element,
            target,
            iterable,
            condition.as_deref(),
            nesting,
            env,
        ),
    }
}

/// `value[index]`.
fn subscript(
    value: &Expr,
    index: &Expr,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let container = eval(value, nesting, env)?;
    let index = eval(index, nesting, env)?;
    value::subscript(&container, &index, &mut || step(env))
}

/// `value[lower:upper:step]`, a missing bound being `None`.
fn slice(
    value: &Expr,
    bounds: [&Option<Box<Expr>>; 3],
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let container = eval(value, nesting, env)?;
    let mut values = [Value::None, Value::None, Value::None];
    for (slot, bound) in values.iter_mut().zip(bounds) {
        if let Some(bound) = bound {
            *slot = eval(bound, nesting, env)?;
        }
    }
    let [lower, upper, step] = &values;
    account(env, value::slice(&container, lower, upper, step)?)
}

/// The list display of `items`, or the tuple display if `tuple`.
fn sequence(
    tuple: bool,
    items: &[Expr],
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let mut values = Vec::with_capacity(items.len());
    for item in items {
        values.push(eval(item, nesting, env)?);
    }
    let seq = Rc::new(Seq::new(values)?);
    account(
        env,
        if tuple {
            Value::Tuple(seq)
        } else {
            Value::List(seq, false)
        },
    )
}

/// The dict display of `entries`.
fn dict(
    entries: &[(Expr, Expr)],
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let mut values = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        let key = eval(key, nesting, env)?;
        values.push((key, eval(value, nesting, env)?));
    }
    let dict = Dict::new(values, &mut || step(env))?;
    account(env, Value::Dict(Rc::new(dict), false))
}

/// `[element for target in iterable if condition]`, accounting for each
/// iteration with [`step`], whether or not it gives an element.
fn comprehension(
    element: &Expr,
    target: &Target,
    iterable: &Expr,
    condition: Option<&Expr>,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let clauses = Clauses {
        element,
        target,
        condition,
        nesting,
    };
    match eval(iterable, nesting, env) {
        Ok(iterable) => match value::iterate(&iterable) {
            Ok(values) => clauses.apply(values, env),
            Err(error) => Err(error),
        },
        Err(error) => Err(error),
    }
}

/// The clauses of a comprehension that each value of its iterable passes
/// through.
struct Clauses<'e> {
    /// The expression giving each element.
    element: &'e Expr,
    /// The names each value is bound to.
    target: &'e Target,
    /// The condition a value must meet to give an element, if any.
    condition: Option<&'e Expr>,
    /// The operations enclosing the comprehension.
    nesting: usize,
}

impl Clauses<'_> {
    /// The list of the elements `values` give.
    fn apply(
        &self,
        values: impl Iterator<Item = Value>,
        env: &mut dyn Env,
    ) -> Result<Value, ExprError> {
        let mut items = Vec::new();
        for value in values {
            let result = match self.scope(value, env) {
                Ok(mut scope) => self.element(&mut scope, &mut items),
                Err(error) => Err(error),
            };
            result?;
        }
        list(items, env)
    }

    /// The scope binding the target to `value` over `env`, after
    /// accounting for the iteration with [`step`].
    fn scope<'s>(
        &self,
        value: Value,
        env: &'s mut dyn Env,
    ) -> Result<Bound<'s>, ExprError>
    where
        Self: 's,
    {
        step(env)?;
        Ok(Bound {
            names: bind(self.target, value)?,
            outer: env,
        })
    }

    /// Pushes the element `scope` gives onto `items` if it meets the
    /// condition there.
    fn element(
        &self,
        scope: &mut Bound<'_>,
        items: &mut Vec<Value>,
    ) -> Result<(), ExprError> {
        if let Some(condition) = self.condition {
            match eval(condition, self.nesting, scope).and_then(|value| value.truth()) {
                Ok(true) => {}
                Ok(false) => return Ok(()),
                Err(error) => return Err(error),
            }
        }
        if items.len() == MAX_SEQUENCE_LEN {
            return Err(ExprError::SequenceLimit);
        }
        match eval(self.element, self.nesting, scope) {
            Ok(item) => {
                items.push(item);
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
}

/// The list of `items`, accounted for with [`Env::produced`].
fn list(
    items: Vec<Value>,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    account(env, Value::List(Rc::new(Seq::new(items)?), false))
}

/// The names `target` binds to `value`, each with its value.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] when `target` has several names and `value`
/// is not a string, list, tuple or dict with as many values to iterate.
fn bind(
    target: &Target,
    item: Value,
) -> Result<Vec<(&str, Value)>, ExprError> {
    let names = match target {
        Target::Name(name) => return Ok(vec![(name.as_str(), item)]),
        Target::Unpack(names) => names,
    };
    let mismatch = || ExprError::TypeMismatch {
        detail: format!("unpacking {} into {} names", item.type_name(), names.len()),
    };
    let values: Vec<Value> = value::iterate(&item)
        .map_err(|_| mismatch())?
        .take(names.len() + 1)
        .collect();
    if values.len() != names.len() {
        return Err(mismatch());
    }
    Ok(names.iter().map(String::as_str).zip(values).collect())
}

/// The names a comprehension binds, layered over the environment `outer`
/// that resolves every other name.
struct Bound<'a> {
    /// Each bound name with its value; a later one hides an earlier one.
    names: Vec<(&'a str, Value)>,
    /// The environment around the comprehension.
    outer: &'a mut dyn Env,
}

impl Env for Bound<'_> {
    /// The value of a bound `name`, else what the outer environment
    /// resolves.
    fn resolve(
        &mut self,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError> {
        match self.names.iter().rev().find(|(bound, _)| *bound == name) {
            Some((_, value)) => Ok(Some(value.clone())),
            None => self.outer.resolve(name, nesting),
        }
    }

    fn resolve_in(
        &mut self,
        namespace: TableId,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError> {
        self.outer.resolve_in(namespace, name, nesting)
    }

    fn abs_filename(
        &mut self,
        spec: &str,
    ) -> Result<String, ExpandError> {
        self.outer.abs_filename(spec)
    }

    fn produced(
        &mut self,
        bytes: usize,
    ) -> Result<(), ExpandError> {
        self.outer.produced(bytes)
    }

    fn report(
        &mut self,
        warning: Warning,
    ) -> Result<(), ExpandError> {
        self.outer.report(warning)
    }

    fn arg(
        &mut self,
        name: &str,
    ) -> Result<String, ExpandError> {
        self.outer.arg(name)
    }

    fn load_yaml(
        &mut self,
        spec: &str,
    ) -> Result<Value, ExpandError> {
        self.outer.load_yaml(spec)
    }
}

/// `op` applied to the value of `operand`.
fn unary(
    op: fn(&Value) -> Result<Value, ExprError>,
    operand: &Expr,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    op(&eval(operand, nesting, env)?)
}

/// `not operand`.
fn not(
    operand: &Expr,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    Ok(Value::Bool(!eval(operand, nesting, env)?.truth()?))
}

/// `left op right`, accounting for its result with [`Env::produced`].
fn arith(
    op: Arith,
    left: &Expr,
    right: &Expr,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let left = eval(left, nesting, env)?;
    let right = eval(right, nesting, env)?;
    combine(op, &left, &right, env)
}

/// `left op right` on values, accounting for the string, list or tuple it
/// builds with [`Env::produced`]; apart from [`arith`] to keep its
/// temporaries off the recursion.
fn combine(
    op: Arith,
    left: &Value,
    right: &Value,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    account(env, value::arith(op, left, right)?)
}

/// `left and right` when `is_and`, else `left or right`: the left operand
/// when it decides the result, else the right one.
fn and_or(
    is_and: bool,
    left: &Expr,
    right: &Expr,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let left = eval(left, nesting, env)?;
    if left.truth()? == is_and {
        eval(right, nesting, env)
    } else {
        Ok(left)
    }
}

/// The comparison chain `first op right …`.
fn comparison(
    first: &Expr,
    rest: &[(Compare, Expr)],
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let mut left = eval(first, nesting, env)?;
    for (op, right) in rest {
        let right = eval(right, nesting, env)?;
        if !compare(*op, &left, &right, env)? {
            return Ok(Value::Bool(false));
        }
        left = right;
    }
    Ok(Value::Bool(true))
}

/// `then if condition else otherwise`.
fn ternary(
    condition: &Expr,
    then: &Expr,
    otherwise: &Expr,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    if eval(condition, nesting, env)?.truth()? {
        eval(then, nesting, env)
    } else {
        eval(otherwise, nesting, env)
    }
}

/// `left op right` for one link of a comparison chain, accounting for each
/// pair of elements it compares with [`step`].
fn compare(
    op: Compare,
    left: &Value,
    right: &Value,
    env: &mut dyn Env,
) -> Result<bool, ExprError> {
    let step = &mut || step(env);
    match op {
        Compare::Eq => value::equals(left, right, step),
        Compare::Ne => value::equals(left, right, step).map(|equal| !equal),
        Compare::Order(order) => value::order(order, left, right, step),
        Compare::In => value::contains(left, right, step),
        Compare::NotIn => value::contains(left, right, step).map(|found| !found),
        // The parser admits only `None` as the right operand, and `None` is
        // a single object, so identity is being `None` too.
        Compare::Is => Ok(*left == Value::None),
        Compare::IsNot => Ok(*left != Value::None),
    }
}

#[cfg(test)]
mod tests;
