//! The tree-walking evaluator of parsed expressions.

use super::{
    Env, ExprError, builtins,
    parse::{Compare, Expr},
    value::{self, Arith, Value},
};

/// Evaluates `expr`, which `nesting` operations enclose, with Python's
/// semantics, looking each name up with [`Env::resolve`] first and among the global
/// names when it finds none, given the name and the number of operations
/// enclosing it. Each string an arithmetic operation produces is reported
/// to [`Env::produced`].
/// `and` and `or` return one of their operands and evaluate the right one
/// only when it decides the result; `not` returns a bool; a comparison chain
/// evaluates each operand at most once and stops at the first false link;
/// a ternary evaluates only the selected branch; a call evaluates the
/// function, then its arguments from left to right, then calls it. The
/// parser bounds the height of `expr`, and with it this recursion, by
/// [`MAX_EXPR_DEPTH`](super::MAX_EXPR_DEPTH).
///
/// # Errors
///
/// The errors of the [`value`] operations, of global name lookup, of module
/// members and of [`builtins::call`], and those of `env` as
/// [`ExprError::Resolve`]. Attribute access on anything but a module or a
/// namespace is [`ExprError::Unsupported`], and on a namespace, for a name
/// its upstream object defines itself (`items`, `parent`, …),
/// [`ExprError::ShadowedAttribute`]; the operand of `not`, `and`, `or` or a
/// ternary condition that is a namespace, a module or a function, and `==`
/// or `!=` with a namespace operand, are [`ExprError::TypeMismatch`].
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
        Expr::Call { function, args } => call(function, args, inner, env),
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

/// The attributes upstream xacro's namespace objects have of their own: those
/// of a Python `dict` and those of its table class. Python finds them before
/// it falls back to the namespace's properties, so a property of one of these
/// names is unreachable by attribute access there.
const SHADOWED: [&str; 20] = [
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

/// `value.name`: the member `name` of a module, or the property `name` of
/// a namespace, looked up from its table outwards and falling back to the
/// global names; on any other value, attribute access is unsupported.
fn attribute(
    value: &Expr,
    name: &str,
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    match eval(value, nesting, env)? {
        Value::Module(module) => module.member(name),
        Value::Namespace(_) if SHADOWED.contains(&name) => {
            Err(ExprError::ShadowedAttribute { name: name.into() })
        }
        Value::Namespace(namespace) => match env.resolve_in(namespace, name, nesting) {
            Ok(Some(value)) => Ok(value),
            Ok(None) => builtins::lookup(name),
            Err(error) => Err(ExprError::Resolve(Box::new(error))),
        },
        _ => Err(ExprError::Unsupported {
            construct: format!("attribute .{name}"),
        }),
    }
}

/// `function(args…)`.
fn call(
    function: &Expr,
    args: &[Expr],
    nesting: usize,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let callee = eval(function, nesting, env)?;
    let mut values = Vec::with_capacity(args.len());
    for arg in args {
        values.push(eval(arg, nesting, env)?);
    }
    builtins::call(&callee, &values, env)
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

/// `left op right`, reporting a string result to [`Env::produced`].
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

/// `left op right` on values, reporting a string result to
/// [`Env::produced`]; apart from [`arith`] to keep its temporaries off the
/// recursion.
fn combine(
    op: Arith,
    left: &Value,
    right: &Value,
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let value = value::arith(op, left, right)?;
    if let Value::Str(text) = &value {
        env.produced(text.len())
            .map_err(|error| ExprError::Resolve(Box::new(error)))?;
    }
    Ok(value)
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
        if !compare(*op, &left, &right)? {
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

/// `left op right` for one link of a comparison chain.
///
/// `==` and `!=` with a namespace operand are a type error: Python would
/// compare the contents of two namespaces, unevaluated property text
/// included.
fn compare(
    op: Compare,
    left: &Value,
    right: &Value,
) -> Result<bool, ExprError> {
    let namespace = matches!(left, Value::Namespace(_)) || matches!(right, Value::Namespace(_));
    if namespace && matches!(op, Compare::Eq | Compare::Ne) {
        return Err(ExprError::TypeMismatch {
            detail: format!(
                "comparison of {} and {}",
                left.type_name(),
                right.type_name()
            ),
        });
    }
    match op {
        Compare::Eq => Ok(value::equals(left, right)),
        Compare::Ne => Ok(!value::equals(left, right)),
        Compare::Order(order) => value::order(order, left, right),
        Compare::In => value::contains(left, right),
        Compare::NotIn => value::contains(left, right).map(|found| !found),
        // The parser admits only `None` as the right operand, and `None` is
        // a single object, so identity is being `None` too.
        Compare::Is => Ok(*left == Value::None),
        Compare::IsNot => Ok(*left != Value::None),
    }
}

#[cfg(test)]
mod tests;
