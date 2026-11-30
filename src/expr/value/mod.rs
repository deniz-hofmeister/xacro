//! Expression values and Python's arithmetic and comparison on them.

use super::{
    ExprError, MAX_EXPR_DEPTH, MAX_SEQUENCE_LEN, MAX_STRING_BYTES,
    builtins::{Builtin, Method, Module},
    format::repr,
    math,
};
use crate::scope::TableId;
use std::{borrow::Cow, cmp::Ordering, collections::BTreeMap, iter, rc::Rc};

/// A finite `f64`; the only way to build one is the checked [`Finite::new`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Finite(f64);

impl Finite {
    /// `value`, or `None` if it is NaN or infinite.
    #[must_use]
    pub(crate) fn new(value: f64) -> Option<Self> {
        value.is_finite().then_some(Self(value))
    }

    /// The wrapped number.
    #[must_use]
    pub(crate) fn get(self) -> f64 {
        self.0
    }
}

/// A value an expression produces.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    /// Python's `None`.
    None,
    /// A boolean.
    Bool(bool),
    /// An integer; arithmetic leaving `i64` is an error.
    Int(i64),
    /// A float; arithmetic producing a non-finite result is an error.
    Float(Finite),
    /// A string.
    Str(Rc<str>),
    /// A list, dotted if the flag is set (see [`Value::dotted`]).
    List(Rc<Seq>, bool),
    /// A tuple.
    Tuple(Rc<Seq>),
    /// A dict, dotted if the flag is set: its string keys also read as
    /// attributes (see [`Value::dotted`]).
    Dict(Rc<Dict>, bool),
    /// The namespace an include with `ns` defined: the table holding its
    /// properties, macros and inner namespaces.
    Namespace(TableId),
    /// A module, such as `xacro`.
    Module(Module),
    /// A built-in function, such as `xacro.arg`.
    Builtin(Builtin),
    /// A method of the string or dict it was read from, such as
    /// `'a'.lower`.
    Method(Method),
}

impl Value {
    /// The value marked dotted if it is a list or a dict, else the value
    /// itself. A dotted dict answers `d.key` as `d['key']`, and a list or
    /// dict reached through a dotted container, by subscript, slice,
    /// attribute or iteration, is dotted in turn; the mark changes nothing
    /// else: comparison, membership, length, text and `d.get(key)`, which
    /// returns the stored value without marking it, see the plain
    /// container.
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub(crate) fn dotted(self) -> Self {
        match self {
            Self::List(seq, _) => Self::List(seq, true),
            Self::Dict(dict, _) => Self::Dict(dict, true),
            other => other,
        }
    }

    /// `value` as reached through a container that is dotted if `dotted`:
    /// marked dotted then, else unchanged.
    fn reached(
        value: Self,
        dotted: bool,
    ) -> Self {
        if dotted { value.dotted() } else { value }
    }

    /// The Python name of the value's type.
    #[must_use]
    pub(crate) fn type_name(&self) -> &'static str {
        match self {
            Self::None => "NoneType",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::Str(_) => "str",
            Self::List(..) => "list",
            Self::Tuple(_) => "tuple",
            Self::Dict(..) => "dict",
            Self::Namespace(_) => "NameSpace",
            Self::Module(_) => "module",
            Self::Builtin(_) | Self::Method(_) => "builtin_function_or_method",
        }
    }

    /// The value's truth in Python: `None`, `False`, zero and empty strings
    /// and containers are false, every other number, string and container
    /// is true.
    ///
    /// # Errors
    ///
    /// [`ExprError::TypeMismatch`] for a namespace, which Python would hold
    /// true unless it is empty, and for a module, a function or a method,
    /// which Python would hold true merely for being an object.
    pub(crate) fn truth(&self) -> Result<bool, ExprError> {
        match self {
            Self::None => Ok(false),
            Self::Bool(value) => Ok(*value),
            Self::Int(value) => Ok(*value != 0),
            Self::Float(value) => Ok(value.get() != 0.0),
            Self::Str(value) => Ok(!value.is_empty()),
            Self::List(seq, _) | Self::Tuple(seq) => Ok(!seq.items().is_empty()),
            Self::Dict(dict, _) => Ok(!dict.entries().is_empty()),
            Self::Namespace(_) | Self::Module(_) | Self::Builtin(_) | Self::Method(_) => {
                Err(mismatch("truth value", &[self]))
            }
        }
    }

    /// How many containers the value nests: zero for a value that is not a
    /// container, one more than its deepest element for a container, and
    /// that of its dict for a dict method.
    fn depth(&self) -> usize {
        match self {
            Self::List(seq, _) | Self::Tuple(seq) => seq.depth,
            Self::Dict(dict, _) | Self::Method(Method::Get(dict)) => dict.depth,
            Self::None
            | Self::Bool(_)
            | Self::Int(_)
            | Self::Float(_)
            | Self::Str(_)
            | Self::Namespace(_)
            | Self::Module(_)
            | Self::Builtin(_)
            | Self::Method(_) => 0,
        }
    }

    /// The bytes a value just built occupies of its own: a string's length,
    /// or the size of a container's element slots. The values in a
    /// container are shared, and each was counted where it was built.
    #[must_use]
    pub(crate) fn footprint(&self) -> usize {
        let slot = size_of::<Self>();
        match self {
            Self::Str(text) => text.len(),
            Self::List(seq, _) | Self::Tuple(seq) => seq.items().len().saturating_mul(slot),
            Self::Dict(dict, _) => dict.entries().len().saturating_mul(2 * slot),
            Self::None
            | Self::Bool(_)
            | Self::Int(_)
            | Self::Float(_)
            | Self::Namespace(_)
            | Self::Module(_)
            | Self::Builtin(_)
            | Self::Method(_) => 0,
        }
    }

    /// Whether the value can be a dict key: `None`, a bool, a number, a
    /// string, or a tuple of such values.
    fn is_hashable(&self) -> bool {
        match self {
            Self::None | Self::Bool(_) | Self::Int(_) | Self::Float(_) | Self::Str(_) => true,
            Self::Tuple(seq) => seq.hashable,
            Self::List(..)
            | Self::Dict(..)
            | Self::Namespace(_)
            | Self::Module(_)
            | Self::Builtin(_)
            | Self::Method(_) => false,
        }
    }

    /// Whether the value is, or holds at any depth, a namespace or a
    /// method, which [`equals`] refuses to compare.
    fn is_opaque(&self) -> bool {
        match self {
            Self::Namespace(_) | Self::Method(_) => true,
            Self::List(seq, _) | Self::Tuple(seq) => seq.opaque,
            Self::Dict(dict, _) => dict.opaque,
            Self::None
            | Self::Bool(_)
            | Self::Int(_)
            | Self::Float(_)
            | Self::Str(_)
            | Self::Module(_)
            | Self::Builtin(_) => false,
        }
    }
}

/// [`ExprError::SequenceLimit`] if a container of `len` elements is too
/// long.
fn check_len(len: usize) -> Result<(), ExprError> {
    if len > MAX_SEQUENCE_LEN {
        Err(ExprError::SequenceLimit)
    } else {
        Ok(())
    }
}

/// The depth of a container holding `values`.
///
/// # Errors
///
/// [`ExprError::TooDeep`] beyond [`MAX_EXPR_DEPTH`] nested containers, so
/// writing, comparing and dropping a value recurse at most that deep.
fn container_depth<'v>(values: impl Iterator<Item = &'v Value>) -> Result<usize, ExprError> {
    let depth = values.map(Value::depth).max().unwrap_or(0) + 1;
    if depth > MAX_EXPR_DEPTH {
        Err(ExprError::TooDeep)
    } else {
        Ok(depth)
    }
}

/// The elements of a list or a tuple: at most [`MAX_SEQUENCE_LEN`] values,
/// in containers nested at most [`MAX_EXPR_DEPTH`] deep.
#[derive(Debug, PartialEq)]
pub(crate) struct Seq {
    /// The elements, in order.
    items: Vec<Value>,
    /// How many containers the sequence nests, itself included.
    depth: usize,
    /// Whether every element is hashable, so that the sequence is as a
    /// tuple; kept so that a tuple sharing its elements at every level is
    /// not walked once per path through it.
    hashable: bool,
    /// Whether an element is or holds a namespace or a method; kept for the
    /// same reason.
    opaque: bool,
}

impl Seq {
    /// The sequence of `items`.
    ///
    /// # Errors
    ///
    /// [`ExprError::SequenceLimit`] for more than [`MAX_SEQUENCE_LEN`]
    /// items, and [`ExprError::TooDeep`] when the sequence would nest more
    /// than [`MAX_EXPR_DEPTH`] containers.
    pub(crate) fn new(items: Vec<Value>) -> Result<Self, ExprError> {
        check_len(items.len())?;
        let depth = container_depth(items.iter())?;
        let hashable = items.iter().all(Value::is_hashable);
        let opaque = items.iter().any(Value::is_opaque);
        Ok(Self {
            items,
            depth,
            hashable,
            opaque,
        })
    }

    /// The elements, in order.
    #[must_use]
    pub(crate) fn items(&self) -> &[Value] {
        &self.items
    }
}

/// The entries of a dict, in insertion order: at most [`MAX_SEQUENCE_LEN`]
/// of them, with hashable keys no two of which are equal, in containers
/// nested at most [`MAX_EXPR_DEPTH`] deep.
#[derive(Debug, PartialEq)]
pub(crate) struct Dict {
    /// Each key with its value, in insertion order.
    entries: Vec<(Value, Value)>,
    /// How many containers the dict nests, itself included.
    depth: usize,
    /// Whether a value is or holds a namespace or a method.
    opaque: bool,
    /// The position in `entries` of each key.
    keys: Keys,
}

impl Dict {
    /// The dict of `entries`, in their order.
    ///
    /// # Errors
    ///
    /// [`ExprError::TypeMismatch`] for a key that is not hashable,
    /// [`ExprError::DuplicateKey`] carrying the text of a key equal (as
    /// Python compares, so `1`, `1.0` and `True` are equal) to an earlier
    /// one, where Python keeps the last value silently, and the errors of
    /// [`Seq::new`] for its size and nesting, and those of `step`, called
    /// as [`Keys::insert`] calls it.
    pub(crate) fn new(
        entries: Vec<(Value, Value)>,
        step: &mut Step<'_>,
    ) -> Result<Self, ExprError> {
        check_len(entries.len())?;
        let mut keys = Keys::default();
        for (index, (key, _)) in entries.iter().enumerate() {
            if !keys.insert(key, index, step)? {
                return Err(ExprError::DuplicateKey { key: repr(key)? });
            }
        }
        let depth = container_depth(entries.iter().flat_map(|(key, value)| [key, value]))?;
        let opaque = entries.iter().any(|(_, value)| value.is_opaque());
        Ok(Self {
            entries,
            depth,
            opaque,
            keys,
        })
    }

    /// Each key with its value, in insertion order.
    #[must_use]
    pub(crate) fn entries(&self) -> &[(Value, Value)] {
        &self.entries
    }

    /// The value of the key equal to `key`, if any.
    ///
    /// # Errors
    ///
    /// [`ExprError::TypeMismatch`] if `key` is not hashable, and the errors
    /// of `step`, called as [`Keys::find`] calls it.
    pub(crate) fn get(
        &self,
        key: &Value,
        step: &mut Step<'_>,
    ) -> Result<Option<&Value>, ExprError> {
        let found = self.keys.find(key, step)?;
        Ok(found
            .and_then(|at| self.entries.get(at))
            .map(|(_, value)| value))
    }
}

/// The keys of a dict, each with its position, indexed so that a key equal
/// to a given one is found in logarithmic time; a tuple key is compared
/// with the earlier tuple keys one by one.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Keys {
    /// The position of each key that is not a tuple, by its [`Scalar`] form.
    scalars: BTreeMap<Scalar, usize>,
    /// Each tuple key with its position, in insertion order.
    tuples: Vec<(Rc<Seq>, usize)>,
}

impl Keys {
    /// Adds `key` at `position`, unless a key equal to it (as Python
    /// compares) is already there; whether it was added.
    ///
    /// # Errors
    ///
    /// [`ExprError::TypeMismatch`] if `key` is not hashable, and the errors
    /// of `step`, called as [`find`](Self::find) calls it.
    pub(crate) fn insert(
        &mut self,
        key: &Value,
        position: usize,
        step: &mut Step<'_>,
    ) -> Result<bool, ExprError> {
        if self.find(key, step)?.is_some() {
            return Ok(false);
        }
        match Scalar::of(key) {
            Some(scalar) => {
                self.scalars.insert(scalar, position);
            }
            None => {
                if let Value::Tuple(seq) = key {
                    self.tuples.push((Rc::clone(seq), position));
                }
            }
        }
        Ok(true)
    }

    /// The position of the key equal to `key` (as Python compares), if any.
    ///
    /// # Errors
    ///
    /// [`ExprError::TypeMismatch`] if `key` is not hashable, and the errors
    /// of `step`, called before `key`, a tuple, is compared with each
    /// earlier tuple key, at any depth as [`equals`] calls it.
    pub(crate) fn find(
        &self,
        key: &Value,
        step: &mut Step<'_>,
    ) -> Result<Option<usize>, ExprError> {
        check_hashable(key)?;
        if let Some(scalar) = Scalar::of(key) {
            return Ok(self.scalars.get(&scalar).copied());
        }
        for (candidate, position) in &self.tuples {
            step()?;
            if equals(&Value::Tuple(Rc::clone(candidate)), key, step)? {
                return Ok(Some(*position));
            }
        }
        Ok(None)
    }
}

/// A dict key other than a tuple, in a form that two keys share exactly
/// when Python holds them equal: a bool is the int it equals, and a float
/// with an integral value in the range of `i64` that int.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Scalar {
    /// `None`.
    None,
    /// An int, or a bool or float equal to one.
    Int(i64),
    /// The bits of a float that equals no `i64`.
    Float(u64),
    /// A string.
    Str(Rc<str>),
}

impl Scalar {
    /// The form of `key`; `None` for a tuple or an unhashable value.
    fn of(key: &Value) -> Option<Self> {
        match key {
            Value::None => Some(Self::None),
            Value::Bool(b) => Some(Self::Int(i64::from(*b))),
            Value::Int(n) => Some(Self::Int(*n)),
            Value::Float(x) => Some(float_key(x.get())),
            Value::Str(text) => Some(Self::Str(Rc::clone(text))),
            Value::List(..)
            | Value::Tuple(_)
            | Value::Dict(..)
            | Value::Namespace(_)
            | Value::Module(_)
            | Value::Builtin(_)
            | Value::Method(_) => None,
        }
    }
}

/// The [`Scalar`] form of the finite float `x`.
fn float_key(x: f64) -> Scalar {
    match math::to_int(x) {
        Ok(n) if x.fract() == 0.0 => Scalar::Int(n),
        _ => Scalar::Float(x.to_bits()),
    }
}

/// What a walk over containers calls before it compares a pair of their
/// elements, or a dict key with another, so that the walk counts against a
/// budget: an error it returns stops the walk. Without it, comparing two
/// equal containers that share their elements internally, but not with
/// each other, takes time exponential in their nesting.
pub(crate) type Step<'s> = dyn FnMut() -> Result<(), ExprError> + 's;

/// [`ExprError::TypeMismatch`] unless `key` can be a dict key.
fn check_hashable(key: &Value) -> Result<(), ExprError> {
    if key.is_hashable() {
        Ok(())
    } else {
        Err(ExprError::TypeMismatch {
            detail: format!("unhashable type {}", key.type_name()),
        })
    }
}

/// A binary arithmetic operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arith {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`, true division.
    Div,
    /// `//`, floor division.
    FloorDiv,
    /// `%`, modulo with the divisor's sign.
    Mod,
    /// `**`
    Pow,
}

impl Arith {
    /// The operator as written.
    fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::FloorDiv => "//",
            Self::Mod => "%",
            Self::Pow => "**",
        }
    }
}

/// An ordering operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
}

impl Order {
    /// The operator as written.
    fn symbol(self) -> &'static str {
        match self {
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
        }
    }

    /// Whether `ordering` satisfies the operator.
    fn holds(
        self,
        ordering: Ordering,
    ) -> bool {
        match self {
            Self::Lt => ordering.is_lt(),
            Self::Le => ordering.is_le(),
            Self::Gt => ordering.is_gt(),
            Self::Ge => ordering.is_ge(),
        }
    }
}

/// A type error for `operation` applied to `operands`.
fn mismatch(
    operation: &str,
    operands: &[&Value],
) -> ExprError {
    let types: Vec<&str> = operands.iter().map(|value| value.type_name()).collect();
    ExprError::TypeMismatch {
        detail: format!("{operation} on {}", types.join(" and ")),
    }
}

/// `value` as a float result, or [`ExprError::Overflow`] if it is not finite.
fn float(value: f64) -> Result<Value, ExprError> {
    Finite::new(value)
        .map(Value::Float)
        .ok_or(ExprError::Overflow)
}

/// `n` as an `f64`, exactly: [`ExprError::Overflow`] beyond ±2⁵³, where not
/// every integer has a float.
pub(crate) fn exact_f64(n: i64) -> Result<f64, ExprError> {
    const EXACT: u64 = 1 << 53;
    let magnitude = n.unsigned_abs();
    if magnitude > EXACT {
        return Err(ExprError::Overflow);
    }
    // Both halves are below 2³², and their sum is at most 2⁵³, so every step
    // is exact.
    let high = u32::try_from(magnitude >> 32).map_err(|_| ExprError::Overflow)?;
    let low = u32::try_from(magnitude & 0xFFFF_FFFF).map_err(|_| ExprError::Overflow)?;
    let value = f64::from(high) * 4_294_967_296.0 + f64::from(low);
    Ok(if n < 0 { -value } else { value })
}

/// The value of a non-bool number as an `f64`, exactly; `None` for any
/// other value.
fn number(value: &Value) -> Option<Result<f64, ExprError>> {
    match value {
        Value::Int(n) => Some(exact_f64(*n)),
        Value::Float(x) => Some(Ok(x.get())),
        Value::None
        | Value::Bool(_)
        | Value::Str(_)
        | Value::List(..)
        | Value::Tuple(_)
        | Value::Dict(..)
        | Value::Namespace(_)
        | Value::Module(_)
        | Value::Builtin(_)
        | Value::Method(_) => None,
    }
}

/// Unary `-`: integers are negated with overflow checking, floats exactly.
///
/// # Errors
///
/// [`ExprError::Overflow`] for `-i64::MIN`, and [`ExprError::TypeMismatch`]
/// for anything but an int or a float (bools included).
pub(crate) fn negate(value: &Value) -> Result<Value, ExprError> {
    match value {
        Value::Int(n) => n.checked_neg().map(Value::Int).ok_or(ExprError::Overflow),
        Value::Float(x) => float(-x.get()),
        Value::None
        | Value::Bool(_)
        | Value::Str(_)
        | Value::List(..)
        | Value::Tuple(_)
        | Value::Dict(..)
        | Value::Namespace(_)
        | Value::Module(_)
        | Value::Builtin(_)
        | Value::Method(_) => Err(mismatch("unary -", &[value])),
    }
}

/// Unary `+`: an int or a float unchanged.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] for anything but an int or a float.
pub(crate) fn plus(value: &Value) -> Result<Value, ExprError> {
    match value {
        Value::Int(_) | Value::Float(_) => Ok(value.clone()),
        Value::None
        | Value::Bool(_)
        | Value::Str(_)
        | Value::List(..)
        | Value::Tuple(_)
        | Value::Dict(..)
        | Value::Namespace(_)
        | Value::Module(_)
        | Value::Builtin(_)
        | Value::Method(_) => Err(mismatch("unary +", &[value])),
    }
}

/// `left op right` with Python's semantics.
///
/// Two ints give an int (checked), except that `/` and `**` with a negative
/// exponent give a float. An int meeting a float converts exactly. `str + str`
/// concatenates and `str * int` / `int * str` repeat, a negative count giving
/// the empty string; lists and tuples concatenate with their own kind and
/// repeat alike.
///
/// # Errors
///
/// - [`ExprError::DivisionByZero`] for a zero divisor and for zero raised to
///   a negative power;
/// - [`ExprError::Overflow`] for an int result beyond `i64`, a non-finite
///   float result, and an int beyond ±2⁵³ that has to become a float;
/// - [`ExprError::Domain`] for a negative float raised to a non-integral
///   power, whose result is complex;
/// - [`ExprError::SizeLimit`] for a string beyond [`MAX_STRING_BYTES`] and
///   [`ExprError::SequenceLimit`] for a list or tuple beyond
///   [`MAX_SEQUENCE_LEN`], both before it is built;
/// - [`ExprError::TypeMismatch`] for any other pair of operands, bools
///   included.
pub(crate) fn arith(
    op: Arith,
    left: &Value,
    right: &Value,
) -> Result<Value, ExprError> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => int_arith(op, *a, *b),
        (Value::Str(a), Value::Str(b)) if op == Arith::Add => {
            check_size(a.len().saturating_add(b.len()))?;
            Ok(Value::Str(format!("{a}{b}").into()))
        }
        (Value::Str(text), Value::Int(count)) | (Value::Int(count), Value::Str(text))
            if op == Arith::Mul =>
        {
            repeat(text, *count)
        }
        (Value::List(a, _), Value::List(b, _)) if op == Arith::Add => {
            Ok(Value::List(Rc::new(concat(a, b)?), false))
        }
        (Value::Tuple(a), Value::Tuple(b)) if op == Arith::Add => {
            Ok(Value::Tuple(Rc::new(concat(a, b)?)))
        }
        (Value::List(seq, _), Value::Int(count)) | (Value::Int(count), Value::List(seq, _))
            if op == Arith::Mul =>
        {
            Ok(Value::List(Rc::new(repeat_items(seq, *count)?), false))
        }
        (Value::Tuple(seq), Value::Int(count)) | (Value::Int(count), Value::Tuple(seq))
            if op == Arith::Mul =>
        {
            Ok(Value::Tuple(Rc::new(repeat_items(seq, *count)?)))
        }
        _ => match (number(left), number(right)) {
            (Some(a), Some(b)) => float_arith(op, a?, b?),
            _ => Err(mismatch(op.symbol(), &[left, right])),
        },
    }
}

/// [`ExprError::SizeLimit`] if a string of `len` bytes is too large.
pub(crate) fn check_size(len: usize) -> Result<(), ExprError> {
    if len > MAX_STRING_BYTES {
        Err(ExprError::SizeLimit)
    } else {
        Ok(())
    }
}

/// `text` repeated `count` times; empty for a count below one.
fn repeat(
    text: &str,
    count: i64,
) -> Result<Value, ExprError> {
    let count = usize::try_from(count).unwrap_or(0);
    check_size(text.len().saturating_mul(count))?;
    Ok(Value::Str(text.repeat(count).into()))
}

/// The elements of `a` followed by those of `b`.
fn concat(
    a: &Seq,
    b: &Seq,
) -> Result<Seq, ExprError> {
    check_len(a.items().len().saturating_add(b.items().len()))?;
    Seq::new(a.items().iter().chain(b.items()).cloned().collect())
}

/// The elements of `seq` repeated `count` times; empty for a count below
/// one.
fn repeat_items(
    seq: &Seq,
    count: i64,
) -> Result<Seq, ExprError> {
    let count = usize::try_from(count).unwrap_or(0);
    let len = seq.items().len().saturating_mul(count);
    check_len(len)?;
    Seq::new(seq.items().iter().cycle().take(len).cloned().collect())
}

/// `a op b` on two ints.
fn int_arith(
    op: Arith,
    a: i64,
    b: i64,
) -> Result<Value, ExprError> {
    let result = match op {
        Arith::Add => a.checked_add(b),
        Arith::Sub => a.checked_sub(b),
        Arith::Mul => a.checked_mul(b),
        Arith::Div => return float_arith(op, exact_f64(a)?, exact_f64(b)?),
        Arith::FloorDiv | Arith::Mod if b == 0 => return Err(ExprError::DivisionByZero),
        // Only `i64::MIN // -1` leaves `i64`; every remainder by -1 is zero.
        Arith::FloorDiv if b == -1 => a.checked_neg(),
        Arith::Mod if b == -1 => Some(0),
        Arith::FloorDiv => {
            let quotient = a / b;
            let remainder = a % b;
            Some(if remainder != 0 && (remainder < 0) != (b < 0) {
                quotient - 1
            } else {
                quotient
            })
        }
        Arith::Mod => {
            let remainder = a % b;
            Some(if remainder != 0 && (remainder < 0) != (b < 0) {
                remainder + b
            } else {
                remainder
            })
        }
        Arith::Pow if b < 0 => return float_arith(op, exact_f64(a)?, exact_f64(b)?),
        Arith::Pow => match u32::try_from(b) {
            Ok(exponent) => a.checked_pow(exponent),
            // Exponents beyond `u32` keep only these bases within `i64`.
            Err(_) => match a {
                0 | 1 => Some(a),
                -1 => Some(if b % 2 == 0 { 1 } else { -1 }),
                _ => None,
            },
        },
    };
    result.map(Value::Int).ok_or(ExprError::Overflow)
}

/// `a op b` on two finite floats.
fn float_arith(
    op: Arith,
    a: f64,
    b: f64,
) -> Result<Value, ExprError> {
    match op {
        Arith::Add => float(a + b),
        Arith::Sub => float(a - b),
        Arith::Mul => float(a * b),
        Arith::Div | Arith::FloorDiv | Arith::Mod if b == 0.0 => Err(ExprError::DivisionByZero),
        Arith::Div => float(a / b),
        Arith::Mod => float(floor_mod(a, b)),
        Arith::FloorDiv => float(floor_div(a, b)),
        Arith::Pow => {
            if a == 0.0 && b < 0.0 {
                return Err(ExprError::DivisionByZero);
            }
            if a < 0.0 && b.fract() != 0.0 {
                return Err(ExprError::Domain { function: "**" });
            }
            float(libm::pow(a, b))
        }
    }
}

/// `a // b` for a non-zero `b`, as Python's float floor division.
fn floor_div(
    a: f64,
    b: f64,
) -> f64 {
    // Rust's `%` on floats is the exact remainder with the sign of `a`, so
    // `a - remainder` is a multiple of `b` up to rounding.
    let remainder = a % b;
    let mut quotient = (a - remainder) / b;
    if remainder != 0.0 && remainder.is_sign_negative() != b.is_sign_negative() {
        // The remainder moves to the sign of `b`: one `b` less.
        quotient -= 1.0;
    }
    if quotient == 0.0 {
        // A zero quotient carries the sign of the true quotient.
        return if a.is_sign_negative() == b.is_sign_negative() {
            0.0
        } else {
            -0.0
        };
    }
    // The quotient is an integer up to rounding: take the nearest one, an
    // exact half going down.
    let floor = quotient.floor();
    if quotient - floor > 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// `a` modulo `b` (non-zero) with the sign of `b`, as Python's float `%`: a
/// zero result is a zero with the sign of `b`.
fn floor_mod(
    a: f64,
    b: f64,
) -> f64 {
    // Rust's `%` on floats is the exact remainder with the sign of `a`.
    let remainder = a % b;
    if remainder == 0.0 {
        0.0_f64.copysign(b)
    } else if remainder.is_sign_negative() == b.is_sign_negative() {
        remainder
    } else {
        remainder + b
    }
}

/// Python's `left == right`: numbers compare by exact value (bools as 0 and
/// 1), strings by content, lists and tuples element by element with their
/// own kind, dicts by their keys and the values of equal keys, `None` only
/// with `None`, a module or function only with itself; other kinds are
/// unequal. Whether a list or dict is dotted does not matter.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] when a namespace or a method is compared, at
/// any depth: Python would compare the contents of a namespace, unevaluated
/// property text included, and a method by the identity of its object;
/// and the errors of `step`, called before each pair of elements compared
/// and each dict key looked up, at any depth.
pub(crate) fn equals(
    left: &Value,
    right: &Value,
    step: &mut Step<'_>,
) -> Result<bool, ExprError> {
    let opaque = |value: &Value| matches!(value, Value::Namespace(_) | Value::Method(_));
    if opaque(left) || opaque(right) {
        return Err(ExprError::TypeMismatch {
            detail: format!(
                "comparison of {} and {}",
                left.type_name(),
                right.type_name()
            ),
        });
    }
    let (left, right) = (bool_as_int(left), bool_as_int(right));
    Ok(match (&*left, &*right) {
        (Value::None, Value::None) => true,
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Module(a), Value::Module(b)) => a == b,
        (Value::Builtin(a), Value::Builtin(b)) => a == b,
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Float(a), Value::Float(b)) => {
            a.get().partial_cmp(&b.get()) == Some(Ordering::Equal)
        }
        (Value::Int(n), Value::Float(x)) | (Value::Float(x), Value::Int(n)) => {
            int_equals_float(*n, x.get())
        }
        // A container is equal to itself, as Python finds by identity before
        // comparing elements; containers share their elements, so without
        // this a list doubled as `[l, l]` again and again costs two
        // comparisons more per level.
        (Value::List(a, _), Value::List(b, _)) | (Value::Tuple(a), Value::Tuple(b)) => {
            return if Rc::ptr_eq(a, b) && !a.opaque {
                Ok(true)
            } else {
                items_equal(a.items(), b.items(), step)
            };
        }
        (Value::Dict(a, _), Value::Dict(b, _)) => {
            return if Rc::ptr_eq(a, b) && !a.opaque {
                Ok(true)
            } else {
                dicts_equal(a, b, step)
            };
        }
        _ => false,
    })
}

/// Whether `a` and `b` have equal elements in the same order.
fn items_equal(
    a: &[Value],
    b: &[Value],
    step: &mut Step<'_>,
) -> Result<bool, ExprError> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (x, y) in a.iter().zip(b) {
        step()?;
        if !equals(x, y, step)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether `a` and `b` have equal keys with equal values, in any order.
fn dicts_equal(
    a: &Dict,
    b: &Dict,
    step: &mut Step<'_>,
) -> Result<bool, ExprError> {
    if a.entries().len() != b.entries().len() {
        return Ok(false);
    }
    for (key, value) in a.entries() {
        step()?;
        match b.get(key, step)? {
            Some(other) if equals(value, other, step)? => {}
            _ => return Ok(false),
        }
    }
    Ok(true)
}

/// Whether the int `n` and the finite float `x` are the same number.
fn int_equals_float(
    n: i64,
    x: f64,
) -> bool {
    if let Ok(exact) = exact_f64(n) {
        return exact.partial_cmp(&x) == Some(Ordering::Equal);
    }
    // `|n| > 2⁵³`. `x` is `significand × 2^shift` with the implicit bit set
    // in `significand`; with a negative shift `|x| < 2⁵³`, and with a shift
    // beyond 11 `|x| ≥ 2⁶⁴`, both unequal to `n`.
    let bits = x.to_bits();
    let significand = i128::from((bits & ((1 << 52) - 1)) | (1 << 52));
    let Some(shift) = ((bits >> 52) & 0x7FF).checked_sub(1075) else {
        return false;
    };
    if shift > 11 {
        return false;
    }
    let magnitude = significand << shift;
    let value = if x.is_sign_negative() {
        -magnitude
    } else {
        magnitude
    };
    value == i128::from(n)
}

/// `value`, with a bool replaced by the int 0 or 1 it equals.
fn bool_as_int(value: &Value) -> Cow<'_, Value> {
    match value {
        Value::Bool(b) => Cow::Owned(Value::Int(i64::from(*b))),
        _ => Cow::Borrowed(value),
    }
}

/// The order of two numbers that are each an int or a float.
fn compare_numbers(
    left: &Value,
    right: &Value,
) -> Result<Ordering, ExprError> {
    if let (Value::Int(a), Value::Int(b)) = (left, right) {
        return Ok(a.cmp(b));
    }
    match (number(left), number(right)) {
        // Both are finite, so `partial_cmp` always answers.
        (Some(a), Some(b)) => Ok(a?.partial_cmp(&b?).unwrap_or(Ordering::Equal)),
        _ => Err(mismatch("comparison", &[left, right])),
    }
}

/// Python's `left op right` for an ordering operator: ints and floats by
/// value, strings by code point, and two lists or two tuples
/// lexicographically: by the first elements that differ, else by length.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] for any other pair, bools included, also as
/// the first differing elements of two sequences,
/// [`ExprError::Overflow`] when an int beyond ±2⁵³ meets a float, and the
/// errors of `step`, called before each pair of elements compared.
pub(crate) fn order(
    op: Order,
    left: &Value,
    right: &Value,
    step: &mut Step<'_>,
) -> Result<bool, ExprError> {
    let ordering = match (left, right) {
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => {
            compare_numbers(left, right)?
        }
        (Value::List(a, _), Value::List(b, _)) | (Value::Tuple(a), Value::Tuple(b)) => {
            for (x, y) in a.items().iter().zip(b.items()) {
                step()?;
                if !equals(x, y, step)? {
                    return order(op, x, y, step);
                }
            }
            a.items().len().cmp(&b.items().len())
        }
        _ => return Err(mismatch(op.symbol(), &[left, right])),
    };
    Ok(op.holds(ordering))
}

/// Python's `needle in haystack`: a substring of a string, an element of a
/// list or tuple equal to `needle`, or a key of a dict equal to it.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] for a string haystack and a needle that is
/// not a string, an unhashable needle in a dict, any other haystack, and
/// the errors of [`equals`], and those of `step`, called before each
/// element compared with `needle`.
pub(crate) fn contains(
    needle: &Value,
    haystack: &Value,
    step: &mut Step<'_>,
) -> Result<bool, ExprError> {
    match (needle, haystack) {
        (Value::Str(needle), Value::Str(haystack)) => Ok(haystack.contains(&**needle)),
        (_, Value::List(seq, _) | Value::Tuple(seq)) => {
            for item in seq.items() {
                step()?;
                if equals(needle, item, step)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        (_, Value::Dict(dict, _)) => Ok(dict.get(needle, step)?.is_some()),
        _ => Err(mismatch("in", &[needle, haystack])),
    }
}

/// The values a `for` takes from `value`: the characters of a string, each
/// a string, the elements of a list or tuple, dotted if the list is (see
/// [`Value::dotted`]), or the keys of a dict.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] for any other value.
pub(crate) fn iterate(value: &Value) -> Result<Box<dyn Iterator<Item = Value> + '_>, ExprError> {
    match value {
        Value::Str(text) => Ok(Box::new(
            text.chars().map(|c| Value::Str(c.to_string().into())),
        )),
        Value::List(seq, dotted) => Ok(Box::new(
            seq.items()
                .iter()
                .map(|item| Value::reached(item.clone(), *dotted)),
        )),
        Value::Tuple(seq) => Ok(Box::new(seq.items().iter().cloned())),
        Value::Dict(dict, _) => Ok(Box::new(dict.entries().iter().map(|(key, _)| key.clone()))),
        _ => Err(mismatch("iteration", &[value])),
    }
}

/// The position `index` names in a sequence of `len` elements, counting
/// from the end when negative.
///
/// # Errors
///
/// [`ExprError::IndexOutOfRange`] outside the sequence.
fn position(
    index: i64,
    len: usize,
) -> Result<usize, ExprError> {
    let from_end = index < 0;
    let offset = usize::try_from(index.unsigned_abs()).map_err(|_| ExprError::IndexOutOfRange)?;
    let position = if from_end {
        len.checked_sub(offset)
    } else {
        Some(offset).filter(|&offset| offset < len)
    };
    position.ok_or(ExprError::IndexOutOfRange)
}

/// Python's `container[index]`: the element of a list or tuple, or the
/// character of a string, at an int `index`, counted from the end when
/// negative; or the value of the key of a dict equal to `index`. What a
/// dotted list or dict gives is dotted (see [`Value::dotted`]).
///
/// # Errors
///
/// [`ExprError::IndexOutOfRange`] for an index outside the sequence,
/// [`ExprError::MissingKey`] carrying the text of a key the dict lacks,
/// and [`ExprError::TypeMismatch`] for an index that is not an int (bools
/// included), an unhashable key, or a container of another type; and the
/// errors of `step`, called as [`Dict::get`] calls it.
pub(crate) fn subscript(
    container: &Value,
    index: &Value,
    step: &mut Step<'_>,
) -> Result<Value, ExprError> {
    match (container, index) {
        (Value::List(seq, dotted), Value::Int(index)) => {
            item(seq, *index).map(|item| Value::reached(item, *dotted))
        }
        (Value::Tuple(seq), Value::Int(index)) => item(seq, *index),
        (Value::Str(text), Value::Int(index)) => {
            // Walk from the end the index counts from, so that `s[0]` and
            // `s[-1]` read one character, not the whole string.
            let offset =
                usize::try_from(index.unsigned_abs()).map_err(|_| ExprError::IndexOutOfRange)?;
            let found = if *index < 0 {
                offset
                    .checked_sub(1)
                    .and_then(|at| text.chars().rev().nth(at))
            } else {
                text.chars().nth(offset)
            };
            found
                .map(|c| Value::Str(c.to_string().into()))
                .ok_or(ExprError::IndexOutOfRange)
        }
        (Value::Dict(dict, dotted), key) => match dict.get(key, step)? {
            Some(value) => Ok(Value::reached(value.clone(), *dotted)),
            None => Err(ExprError::MissingKey { key: repr(key)? }),
        },
        _ => Err(mismatch("subscript", &[container, index])),
    }
}

/// The element of `seq` at `index`, counted from the end when negative.
///
/// # Errors
///
/// [`ExprError::IndexOutOfRange`] for an index outside the sequence.
fn item(
    seq: &Seq,
    index: i64,
) -> Result<Value, ExprError> {
    let at = position(index, seq.items().len())?;
    seq.items()
        .get(at)
        .cloned()
        .ok_or(ExprError::IndexOutOfRange)
}

/// Python's `container[lower:upper:step]` on a list, tuple or string: the
/// elements (characters) from `lower` towards `upper`, excluded, every
/// `step`-th; a missing bound is the start or end in the direction of the
/// step (default 1), a negative bound counts from the end, and bounds
/// beyond the sequence are clamped to it. The result has the container's
/// type, and a slice of a dotted list is dotted (see [`Value::dotted`]).
///
/// # Errors
///
/// [`ExprError::Domain`] for a zero step, and [`ExprError::TypeMismatch`]
/// for a bound that is neither an int nor `None` (bools included) or a
/// container of another type.
pub(crate) fn slice(
    container: &Value,
    lower: &Value,
    upper: &Value,
    step: &Value,
) -> Result<Value, ExprError> {
    let bound = |value: &Value| match value {
        Value::None => Ok(None),
        Value::Int(n) => Ok(Some(*n)),
        _ => Err(mismatch("slice", &[container, value])),
    };
    let (lower, upper, step) = (bound(lower)?, bound(upper)?, bound(step)?);
    match container {
        Value::List(seq, dotted) => {
            let picked = slice_positions(seq.items().len(), lower, upper, step)?;
            let items = picked.filter_map(|at| seq.items().get(at).cloned());
            Ok(Value::List(Rc::new(Seq::new(items.collect())?), *dotted))
        }
        Value::Tuple(seq) => {
            let picked = slice_positions(seq.items().len(), lower, upper, step)?;
            let items = picked.filter_map(|at| seq.items().get(at).cloned());
            Ok(Value::Tuple(Rc::new(Seq::new(items.collect())?)))
        }
        Value::Str(text) => {
            let chars: Vec<char> = text.chars().collect();
            let picked = slice_positions(chars.len(), lower, upper, step)?;
            let sliced: String = picked.filter_map(|at| chars.get(at)).collect();
            Ok(Value::Str(sliced.into()))
        }
        _ => Err(mismatch("slice", &[container])),
    }
}

/// The positions the slice `lower:upper:step` picks from a sequence of
/// `len` elements, in order.
///
/// # Errors
///
/// [`ExprError::Domain`] for a zero step.
fn slice_positions(
    len: usize,
    lower: Option<i64>,
    upper: Option<i64>,
    step: Option<i64>,
) -> Result<impl Iterator<Item = usize>, ExprError> {
    let step = i128::from(step.unwrap_or(1));
    if step == 0 {
        return Err(ExprError::Domain { function: "slice" });
    }
    let len = i128::try_from(len).map_err(|_| ExprError::Overflow)?;
    let backwards = step < 0;
    // A bound counts from the end when negative and is clamped to the
    // sequence: to `0..=len` going forwards, to `-1..len` going backwards,
    // where `-1` stands before the first element.
    let clamp = |bound: Option<i64>, default: i128| match bound {
        None => default,
        Some(bound) => {
            let bound = i128::from(bound);
            let bound = if bound < 0 { bound + len } else { bound };
            if backwards {
                bound.clamp(-1, len - 1)
            } else {
                bound.clamp(0, len)
            }
        }
    };
    let start = clamp(lower, if backwards { len - 1 } else { 0 });
    let end = clamp(upper, if backwards { -1 } else { len });
    let positions = iter::successors(Some(start), move |&at| Some(at + step))
        .take_while(move |&at| if backwards { at > end } else { at < end })
        .filter_map(|at| usize::try_from(at).ok());
    Ok(positions)
}

#[cfg(test)]
mod tests;
