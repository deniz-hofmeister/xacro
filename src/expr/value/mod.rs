//! Expression values and Python's arithmetic and comparison on them.

use super::{
    ExprError, MAX_STRING_BYTES,
    builtins::{Builtin, Module},
};
use crate::scope::TableId;
use std::{borrow::Cow, cmp::Ordering, rc::Rc};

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
    /// The namespace an include with `ns` defined: the table holding its
    /// properties, macros and inner namespaces.
    Namespace(TableId),
    /// A module, such as `xacro`.
    Module(Module),
    /// A built-in function, such as `xacro.arg`.
    Builtin(Builtin),
}

impl Value {
    /// The Python name of the value's type.
    #[must_use]
    pub(crate) fn type_name(&self) -> &'static str {
        match self {
            Self::None => "NoneType",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::Str(_) => "str",
            Self::Namespace(_) => "NameSpace",
            Self::Module(_) => "module",
            Self::Builtin(_) => "builtin_function_or_method",
        }
    }

    /// The value's truth in Python: `None`, `False`, zero and the empty
    /// string are false, every other number and string is true.
    ///
    /// # Errors
    ///
    /// [`ExprError::TypeMismatch`] for a namespace, which Python would hold
    /// true unless it is empty, and for a module or a function, which Python
    /// would hold true merely for being an object.
    pub(crate) fn truth(&self) -> Result<bool, ExprError> {
        match self {
            Self::None => Ok(false),
            Self::Bool(value) => Ok(*value),
            Self::Int(value) => Ok(*value != 0),
            Self::Float(value) => Ok(value.get() != 0.0),
            Self::Str(value) => Ok(!value.is_empty()),
            Self::Namespace(_) | Self::Module(_) | Self::Builtin(_) => {
                Err(mismatch("truth value", &[self]))
            }
        }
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
fn exact_f64(n: i64) -> Result<f64, ExprError> {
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
        | Value::Namespace(_)
        | Value::Module(_)
        | Value::Builtin(_) => None,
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
        | Value::Namespace(_)
        | Value::Module(_)
        | Value::Builtin(_) => Err(mismatch("unary -", &[value])),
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
        | Value::Namespace(_)
        | Value::Module(_)
        | Value::Builtin(_) => Err(mismatch("unary +", &[value])),
    }
}

/// `left op right` with Python's semantics.
///
/// Two ints give an int (checked), except that `/` and `**` with a negative
/// exponent give a float. An int meeting a float converts exactly. `str + str`
/// concatenates and `str * int` / `int * str` repeat, a negative count giving
/// the empty string.
///
/// # Errors
///
/// - [`ExprError::DivisionByZero`] for a zero divisor and for zero raised to
///   a negative power;
/// - [`ExprError::Overflow`] for an int result beyond `i64`, a non-finite
///   float result, and an int beyond ±2⁵³ that has to become a float;
/// - [`ExprError::Domain`] for a negative float raised to a non-integral
///   power, whose result is complex;
/// - [`ExprError::SizeLimit`] for a string beyond [`MAX_STRING_BYTES`];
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
        _ => match (number(left), number(right)) {
            (Some(a), Some(b)) => float_arith(op, a?, b?),
            _ => Err(mismatch(op.symbol(), &[left, right])),
        },
    }
}

/// [`ExprError::SizeLimit`] if a string of `len` bytes is too large.
fn check_size(len: usize) -> Result<(), ExprError> {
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
/// 1), strings by content, `None` only with `None`, a module or function
/// only with itself; other kinds are unequal.
pub(crate) fn equals(
    left: &Value,
    right: &Value,
) -> bool {
    let (left, right) = (bool_as_int(left), bool_as_int(right));
    match (&*left, &*right) {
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
        _ => false,
    }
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
/// value, strings by code point.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] for any other pair, bools included, and
/// [`ExprError::Overflow`] when an int beyond ±2⁵³ meets a float.
pub(crate) fn order(
    op: Order,
    left: &Value,
    right: &Value,
) -> Result<bool, ExprError> {
    let ordering = match (left, right) {
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => {
            compare_numbers(left, right)?
        }
        _ => return Err(mismatch(op.symbol(), &[left, right])),
    };
    Ok(op.holds(ordering))
}

/// Python's `needle in haystack` for two strings: whether `needle` is a
/// substring of `haystack`.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] unless both are strings.
pub(crate) fn contains(
    needle: &Value,
    haystack: &Value,
) -> Result<bool, ExprError> {
    match (needle, haystack) {
        (Value::Str(needle), Value::Str(haystack)) => Ok(haystack.contains(&**needle)),
        _ => Err(mismatch("in", &[needle, haystack])),
    }
}

#[cfg(test)]
mod tests;
