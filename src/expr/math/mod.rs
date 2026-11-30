//! The `math` module: its constants and functions, which expressions also
//! reach as bare names.
//!
//! Transcendental functions use the `libm` crate, so that their results do
//! not depend on the host; every other function is computed exactly. An
//! argument is converted to a float exactly, a result that is not finite is
//! an error, and so is every argument outside a function's domain.

use super::{
    ExprError,
    builtins::{Builtin, argument_type, arity, keyword_values, no_keywords},
    value::{self, Arith, Finite, Seq, Value, exact_f64},
};
use std::{
    cmp::Ordering,
    f64::consts::{E, PI, TAU},
    rc::Rc,
};

/// A function of the `math` module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Function {
    /// `acos(x)`
    Acos,
    /// `acosh(x)`
    Acosh,
    /// `asin(x)`
    Asin,
    /// `asinh(x)`
    Asinh,
    /// `atan(x)`
    Atan,
    /// `atan2(y, x)`
    Atan2,
    /// `atanh(x)`
    Atanh,
    /// `cbrt(x)`
    Cbrt,
    /// `ceil(x)`
    Ceil,
    /// `comb(n, k)`
    Comb,
    /// `copysign(x, y)`
    Copysign,
    /// `cos(x)`
    Cos,
    /// `cosh(x)`
    Cosh,
    /// `degrees(x)`
    Degrees,
    /// `dist(p, q)`
    Dist,
    /// `erf(x)`
    Erf,
    /// `erfc(x)`
    Erfc,
    /// `exp(x)`
    Exp,
    /// `exp2(x)`
    Exp2,
    /// `expm1(x)`
    Expm1,
    /// `fabs(x)`
    Fabs,
    /// `factorial(n)`
    Factorial,
    /// `floor(x)`
    Floor,
    /// `fmod(x, y)`
    Fmod,
    /// `frexp(x)`
    Frexp,
    /// `fsum(iterable)`
    Fsum,
    /// `gamma(x)`
    Gamma,
    /// `gcd(*integers)`
    Gcd,
    /// `hypot(*coordinates)`
    Hypot,
    /// `isclose(a, b, *, rel_tol=1e-09, abs_tol=0.0)`
    Isclose,
    /// `isfinite(x)`
    Isfinite,
    /// `isinf(x)`
    Isinf,
    /// `isnan(x)`
    Isnan,
    /// `isqrt(n)`
    Isqrt,
    /// `lcm(*integers)`
    Lcm,
    /// `ldexp(x, i)`
    Ldexp,
    /// `lgamma(x)`
    Lgamma,
    /// `log(x[, base])`
    Log,
    /// `log10(x)`
    Log10,
    /// `log1p(x)`
    Log1p,
    /// `log2(x)`
    Log2,
    /// `modf(x)`
    Modf,
    /// `nextafter(x, y, *, steps=None)`
    Nextafter,
    /// `perm(n, k=None)`
    Perm,
    /// `pow(x, y)`
    Pow,
    /// `prod(iterable, *, start=1)`
    Prod,
    /// `radians(x)`
    Radians,
    /// `remainder(x, y)`
    Remainder,
    /// `sin(x)`
    Sin,
    /// `sinh(x)`
    Sinh,
    /// `sqrt(x)`
    Sqrt,
    /// `sumprod(p, q)`
    Sumprod,
    /// `tan(x)`
    Tan,
    /// `tanh(x)`
    Tanh,
    /// `trunc(x)`
    Trunc,
    /// `ulp(x)`
    Ulp,
}

/// Every function of the `math` module.
const FUNCTIONS: [Function; 56] = [
    Function::Acos,
    Function::Acosh,
    Function::Asin,
    Function::Asinh,
    Function::Atan,
    Function::Atan2,
    Function::Atanh,
    Function::Cbrt,
    Function::Ceil,
    Function::Comb,
    Function::Copysign,
    Function::Cos,
    Function::Cosh,
    Function::Degrees,
    Function::Dist,
    Function::Erf,
    Function::Erfc,
    Function::Exp,
    Function::Exp2,
    Function::Expm1,
    Function::Fabs,
    Function::Factorial,
    Function::Floor,
    Function::Fmod,
    Function::Frexp,
    Function::Fsum,
    Function::Gamma,
    Function::Gcd,
    Function::Hypot,
    Function::Isclose,
    Function::Isfinite,
    Function::Isinf,
    Function::Isnan,
    Function::Isqrt,
    Function::Lcm,
    Function::Ldexp,
    Function::Lgamma,
    Function::Log,
    Function::Log10,
    Function::Log1p,
    Function::Log2,
    Function::Modf,
    Function::Nextafter,
    Function::Perm,
    Function::Pow,
    Function::Prod,
    Function::Radians,
    Function::Remainder,
    Function::Sin,
    Function::Sinh,
    Function::Sqrt,
    Function::Sumprod,
    Function::Tan,
    Function::Tanh,
    Function::Trunc,
    Function::Ulp,
];

impl Function {
    /// The function's name as an expression writes it, with its module.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Acos => "math.acos",
            Self::Acosh => "math.acosh",
            Self::Asin => "math.asin",
            Self::Asinh => "math.asinh",
            Self::Atan => "math.atan",
            Self::Atan2 => "math.atan2",
            Self::Atanh => "math.atanh",
            Self::Cbrt => "math.cbrt",
            Self::Ceil => "math.ceil",
            Self::Comb => "math.comb",
            Self::Copysign => "math.copysign",
            Self::Cos => "math.cos",
            Self::Cosh => "math.cosh",
            Self::Degrees => "math.degrees",
            Self::Dist => "math.dist",
            Self::Erf => "math.erf",
            Self::Erfc => "math.erfc",
            Self::Exp => "math.exp",
            Self::Exp2 => "math.exp2",
            Self::Expm1 => "math.expm1",
            Self::Fabs => "math.fabs",
            Self::Factorial => "math.factorial",
            Self::Floor => "math.floor",
            Self::Fmod => "math.fmod",
            Self::Frexp => "math.frexp",
            Self::Fsum => "math.fsum",
            Self::Gamma => "math.gamma",
            Self::Gcd => "math.gcd",
            Self::Hypot => "math.hypot",
            Self::Isclose => "math.isclose",
            Self::Isfinite => "math.isfinite",
            Self::Isinf => "math.isinf",
            Self::Isnan => "math.isnan",
            Self::Isqrt => "math.isqrt",
            Self::Lcm => "math.lcm",
            Self::Ldexp => "math.ldexp",
            Self::Lgamma => "math.lgamma",
            Self::Log => "math.log",
            Self::Log10 => "math.log10",
            Self::Log1p => "math.log1p",
            Self::Log2 => "math.log2",
            Self::Modf => "math.modf",
            Self::Nextafter => "math.nextafter",
            Self::Perm => "math.perm",
            Self::Pow => "math.pow",
            Self::Prod => "math.prod",
            Self::Radians => "math.radians",
            Self::Remainder => "math.remainder",
            Self::Sin => "math.sin",
            Self::Sinh => "math.sinh",
            Self::Sqrt => "math.sqrt",
            Self::Sumprod => "math.sumprod",
            Self::Tan => "math.tan",
            Self::Tanh => "math.tanh",
            Self::Trunc => "math.trunc",
            Self::Ulp => "math.ulp",
        }
    }
}

/// The member `name` of the `math` module: the constants `pi`, `e` and
/// `tau`, or a function; `None` for `inf` and `nan`, which are not finite,
/// and for any other name.
pub(crate) fn member(name: &str) -> Option<Value> {
    let constant = match name {
        "pi" => PI,
        "e" => E,
        "tau" => TAU,
        _ => {
            return FUNCTIONS
                .into_iter()
                .find(|function| function.name().strip_prefix("math.") == Some(name))
                .map(|function| Value::Builtin(Builtin::Math(function)));
        }
    };
    Finite::new(constant).map(Value::Float)
}

/// Calls `function` with the positional arguments `args` and the keyword
/// arguments `keywords`, with the semantics of Python's `math` module.
///
/// Arguments are ints, bools or floats, converted to floats exactly; the
/// integer functions `comb`, `factorial`, `gcd`, `isqrt`, `lcm` and `perm`,
/// and the exponent of `ldexp`, take ints and bools only, and compute with
/// checked 64-bit integers. Only `isclose` (`rel_tol`, `abs_tol`),
/// `nextafter` (`steps`) and `prod` (`start`) take keyword arguments.
///
/// The constants are those of [`std::f64::consts`]. These functions use the
/// `libm` crate: `acos acosh asin asinh atan atan2 atanh cbrt cos cosh erf
/// erfc exp exp2 expm1 lgamma log log10 log1p log2 pow sin sinh tan tanh`,
/// and `gamma` (`tgamma`); `log(x, base)` is `log(x) / log(base)`. Every
/// other function is exact: `sqrt` and the rounding, sign and
/// decomposition functions are correctly rounded by IEEE 754, `degrees(x)`
/// is `x * (180 / pi)` and `radians(x)` is `x * (pi / 180)`, each one
/// rounding, `fsum` and `sumprod` round the exact sum once, a zero sum
/// being `0.0`, and `hypot` and `dist` are the correctly rounded square
/// root of the exact sum of the squares, `dist` of the rounded
/// differences of the coordinates. `ceil`, `floor` and `trunc` return ints, `frexp` the tuple
/// `(mantissa, exponent)`, `modf` the floats `(fraction, integer part)`,
/// `isfinite`, `isinf`, `isnan` and `isclose` bools, `prod` an int when
/// every factor is one, and `sumprod` an int when every element is one.
///
/// # Errors
///
/// - [`ExprError::Domain`] naming the function where Python raises a
///   `ValueError`: an argument outside the domain (`sqrt(-1)`, `log(0)`,
///   `asin(2)`, `acosh(0)`, `atanh(1)`, `gamma(0)`, `lgamma(-1)`,
///   `pow(0, -1)`, `pow(-8, 1/3)`, `fmod(x, 0)`, `remainder(x, 0)`), a
///   negative argument of an integer function, a negative tolerance of
///   `isclose` or `steps` of `nextafter`, and points of `dist` or
///   iterables of `sumprod` of different lengths;
/// - [`ExprError::Overflow`] for a result beyond the finite floats or
///   beyond `i64`, and for an int beyond ±2⁵³ that has to become a float;
/// - [`ExprError::DivisionByZero`] for `log(x, 1)`;
/// - [`ExprError::TypeMismatch`] for a wrong number of arguments, an
///   unknown keyword argument, an argument of another type (a float for an
///   integer function, a string, …) and an element of an iterable that is
///   not a number;
/// - those of [`value::iterate`] for an argument that cannot be iterated.
pub(crate) fn call(
    function: Function,
    args: &[Value],
    keywords: &[(&str, Value)],
) -> Result<Value, ExprError> {
    let name = function.name();
    match function {
        Function::Isclose => return isclose(args, keywords),
        Function::Nextafter => return nextafter(args, keywords),
        Function::Prod => return prod(args, keywords),
        _ => no_keywords(name, keywords)?,
    }
    match function {
        Function::Gcd | Function::Lcm => return gcd_lcm(function, args),
        Function::Hypot => {
            let coordinates = args
                .iter()
                .map(|arg| real(function, arg))
                .collect::<Result<Vec<_>, _>>()?;
            return float(hypot(&coordinates)?);
        }
        _ => {}
    }
    match args {
        [x] => unary(function, x),
        [x, y] => binary(function, x, y),
        _ => Err(arity(name, args, expected(function))),
    }
}

/// The number of arguments `function`, called with a number it does not
/// take, takes.
fn expected(function: Function) -> &'static str {
    match function {
        Function::Atan2
        | Function::Comb
        | Function::Copysign
        | Function::Dist
        | Function::Fmod
        | Function::Ldexp
        | Function::Pow
        | Function::Remainder
        | Function::Sumprod => "2",
        Function::Log | Function::Perm => "1 or 2",
        _ => "1",
    }
}

/// `function(x)`, for a function of one argument (or of an optional
/// second one).
fn unary(
    function: Function,
    x: &Value,
) -> Result<Value, ExprError> {
    match function {
        Function::Ceil | Function::Floor | Function::Trunc => return rounded(function, x),
        // `perm(n)` arranges all `n` items.
        Function::Factorial | Function::Perm => return factorial(integer(function, x)?),
        Function::Isqrt => return isqrt(integer(function, x)?),
        Function::Fsum => return float(sum(function, x)?),
        _ => {}
    }
    let value = real(function, x)?;
    // Whether an infinite result from a finite argument is an overflow,
    // where Python's `math` raises `OverflowError`, rather than a pole.
    let (result, overflows) = match function {
        Function::Acos => (libm::acos(value), false),
        Function::Acosh => (libm::acosh(value), false),
        Function::Asin => (libm::asin(value), false),
        Function::Asinh => (libm::asinh(value), false),
        Function::Atan => (libm::atan(value), false),
        Function::Atanh => (libm::atanh(value), false),
        Function::Cbrt => (libm::cbrt(value), false),
        Function::Cos => (libm::cos(value), false),
        Function::Cosh => (libm::cosh(value), true),
        Function::Erf => (libm::erf(value), false),
        Function::Erfc => (libm::erfc(value), false),
        Function::Exp => (libm::exp(value), true),
        Function::Exp2 => (libm::exp2(value), true),
        Function::Expm1 => (libm::expm1(value), true),
        Function::Log => (log(value)?, false),
        Function::Log10 => (libm::log10(value), false),
        Function::Log1p => (libm::log1p(value), false),
        Function::Log2 => (libm::log2(value), false),
        Function::Sin => (libm::sin(value), false),
        Function::Sinh => (libm::sinh(value), true),
        Function::Tan => (libm::tan(value), false),
        Function::Tanh => (libm::tanh(value), false),
        Function::Gamma | Function::Lgamma => {
            if value <= 0.0 && value.fract() == 0.0 {
                return Err(domain(function));
            }
            let result = if function == Function::Gamma {
                libm::tgamma(value)
            } else {
                libm::lgamma(value)
            };
            (result, true)
        }
        Function::Sqrt => (value.sqrt(), false),
        Function::Degrees => (value * (180.0 / PI), true),
        Function::Radians => (value * (PI / 180.0), true),
        Function::Fabs => (value.abs(), true),
        Function::Isfinite => return Ok(Value::Bool(true)),
        Function::Isinf | Function::Isnan => return Ok(Value::Bool(false)),
        Function::Ulp => (ulp(value), true),
        Function::Frexp => {
            let (mantissa, exponent) = libm::frexp(value);
            return pair(float(mantissa)?, Value::Int(i64::from(exponent)));
        }
        Function::Modf => {
            let whole = value.trunc();
            // The fraction keeps the sign of `value`, also when it is zero.
            let fraction = (value - whole).copysign(value);
            return pair(float(fraction)?, float(whole)?);
        }
        _ => {
            return Err(arity(
                function.name(),
                std::slice::from_ref(x),
                expected(function),
            ));
        }
    };
    checked(function, result, overflows)
}

/// `function(x, y)`, for a function of two arguments (or of an optional
/// second one).
fn binary(
    function: Function,
    x: &Value,
    y: &Value,
) -> Result<Value, ExprError> {
    match function {
        Function::Perm if *y == Value::None => return factorial(integer(function, x)?),
        Function::Comb | Function::Perm => {
            let (n, k) = (integer(function, x)?, integer(function, y)?);
            return comb_perm(function, n, k);
        }
        Function::Ldexp => {
            let (x, i) = (real(function, x)?, integer(function, y)?);
            // Beyond these exponents every non-zero result overflows or
            // rounds to zero, so clamping keeps the result.
            let i = i32::try_from(i.clamp(-2200, 2200)).map_err(|_| ExprError::Overflow)?;
            return checked(function, libm::scalbn(x, i), true);
        }
        Function::Dist => return float(dist(function, x, y)?),
        Function::Sumprod => return sumprod(x, y),
        _ => {}
    }
    let (a, b) = (real(function, x)?, real(function, y)?);
    let result = match function {
        Function::Atan2 => libm::atan2(a, b),
        Function::Copysign => a.copysign(b),
        Function::Fmod | Function::Remainder if b == 0.0 => return Err(domain(function)),
        // Rust's `%` on floats is the exact remainder with the sign of `a`.
        Function::Fmod => a % b,
        Function::Remainder => libm::remainder(a, b),
        Function::Log => {
            if b <= 0.0 {
                return Err(domain(function));
            }
            let base = libm::log(b);
            if base == 0.0 {
                return Err(ExprError::DivisionByZero);
            }
            log(a)? / base
        }
        Function::Pow => {
            if (a == 0.0 && b < 0.0) || (a < 0.0 && b.fract() != 0.0) {
                return Err(domain(function));
            }
            libm::pow(a, b)
        }
        _ => {
            return Err(arity(
                function.name(),
                &[x.clone(), y.clone()],
                expected(function),
            ));
        }
    };
    checked(function, result, true)
}

/// The natural logarithm of `x`, for `log`.
///
/// # Errors
///
/// [`ExprError::Domain`] unless `x` is positive.
fn log(x: f64) -> Result<f64, ExprError> {
    if x <= 0.0 {
        return Err(domain(Function::Log));
    }
    Ok(libm::log(x))
}

/// The error of an argument outside the domain of `function`.
fn domain(function: Function) -> ExprError {
    ExprError::Domain {
        function: function.name(),
    }
}

/// `result`, which `function` computed from finite arguments, as a value:
/// [`ExprError::Domain`] if it is NaN, and if it is infinite
/// [`ExprError::Overflow`] when `overflows`, else [`ExprError::Domain`] (a
/// pole, such as `atanh(1)`).
fn checked(
    function: Function,
    result: f64,
    overflows: bool,
) -> Result<Value, ExprError> {
    match Finite::new(result) {
        Some(finite) => Ok(Value::Float(finite)),
        None if result.is_infinite() && overflows => Err(ExprError::Overflow),
        None => Err(domain(function)),
    }
}

/// `x` as a value, or [`ExprError::Overflow`] if it is not finite.
fn float(x: f64) -> Result<Value, ExprError> {
    Finite::new(x).map(Value::Float).ok_or(ExprError::Overflow)
}

/// The tuple `(a, b)`.
fn pair(
    a: Value,
    b: Value,
) -> Result<Value, ExprError> {
    Ok(Value::Tuple(Rc::new(Seq::new(vec![a, b])?)))
}

/// The number `value` as a float, exactly, for `function`.
///
/// # Errors
///
/// [`ExprError::Overflow`] for an int beyond ±2⁵³, and
/// [`ExprError::TypeMismatch`] for anything but an int, a bool or a float.
fn real(
    function: Function,
    value: &Value,
) -> Result<f64, ExprError> {
    match value {
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        Value::Int(n) => exact_f64(*n),
        Value::Float(x) => Ok(x.get()),
        _ => Err(argument_type(function.name(), value)),
    }
}

/// The int or bool `value`, for `function`.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] for anything else, floats included.
fn integer(
    function: Function,
    value: &Value,
) -> Result<i64, ExprError> {
    match value {
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Int(n) => Ok(*n),
        _ => Err(argument_type(function.name(), value)),
    }
}

/// `ceil(x)`, `floor(x)` or `trunc(x)`: an int or bool as an int, a float
/// rounded to an integer as `function` rounds.
fn rounded(
    function: Function,
    x: &Value,
) -> Result<Value, ExprError> {
    let x = match x {
        Value::Float(x) => x.get(),
        _ => return integer(function, x).map(Value::Int),
    };
    let integral = match function {
        Function::Ceil => x.ceil(),
        Function::Floor => x.floor(),
        _ => x.trunc(),
    };
    to_int(integral).map(Value::Int)
}

/// The float `x` truncated towards zero, as an int.
///
/// # Errors
///
/// [`ExprError::Overflow`] beyond `i64`.
pub(crate) fn to_int(x: f64) -> Result<i64, ExprError> {
    let x = x.trunc();
    if x == 0.0 {
        return Ok(0);
    }
    // `|x| = significand × 2^shift`, with the implicit bit set for the
    // normal numbers that every non-zero integral float is.
    let bits = x.to_bits();
    let significand = (bits & ((1 << 52) - 1)) | (1 << 52);
    let shift = i64::try_from((bits >> 52) & 0x7FF).map_err(|_| ExprError::Overflow)? - 1075;
    let magnitude = if shift >= 0 {
        // Beyond a shift of 10 the magnitude reaches 2⁶³.
        if shift > 10 {
            return if shift == 11 && significand == 1 << 52 && x < 0.0 {
                Ok(i64::MIN)
            } else {
                Err(ExprError::Overflow)
            };
        }
        significand << shift
    } else {
        // An integral float has no set bits below its point.
        significand >> -shift
    };
    let magnitude = i64::try_from(magnitude).map_err(|_| ExprError::Overflow)?;
    Ok(if x < 0.0 { -magnitude } else { magnitude })
}

/// `ulp(x)`: the gap between `|x|` and the next larger float, or the next
/// smaller one for the largest finite float.
fn ulp(x: f64) -> f64 {
    let x = x.abs();
    let next = f64::from_bits(x.to_bits() + 1);
    if next.is_finite() {
        next - x
    } else {
        x - f64::from_bits(x.to_bits() - 1)
    }
}

/// `nextafter(x, y, *, steps=None)`: the float `steps` (default 1) floats
/// after `x` towards `y`, stopping at `y`; `x` for zero steps, and `y`
/// when `x` equals it.
fn nextafter(
    args: &[Value],
    keywords: &[(&str, Value)],
) -> Result<Value, ExprError> {
    const FUNCTION: Function = Function::Nextafter;
    let [steps] = keyword_values(FUNCTION.name(), keywords, ["steps"])?;
    let [x, y] = args else {
        return Err(arity(FUNCTION.name(), args, "2"));
    };
    let (x, y) = (real(FUNCTION, x)?, real(FUNCTION, y)?);
    let steps = match steps {
        None | Some(Value::None) => 1,
        Some(steps) => integer(FUNCTION, steps)?,
    };
    let steps = u64::try_from(steps).map_err(|_| domain(FUNCTION))?;
    if steps == 0 {
        return float(x);
    }
    let (from, to) = (ordinal(x), ordinal(y));
    if from.abs_diff(to) <= steps {
        return float(y);
    }
    // Strictly between the two ordinals, so within `i64`.
    let reached = if from < to {
        i128::from(from) + i128::from(steps)
    } else {
        i128::from(from) - i128::from(steps)
    };
    let reached = i64::try_from(reached).map_err(|_| ExprError::Overflow)?;
    // The ordinal 0 stands for both zeros: stepping onto it from `x` keeps
    // the sign `x` had, as IEEE 754's `nextafter` does.
    let magnitude = f64::from_bits(reached.unsigned_abs());
    float(if reached < 0 || (reached == 0 && x.is_sign_negative()) {
        -magnitude
    } else {
        magnitude
    })
}

/// The position of the finite `x` among the floats in increasing order,
/// both zeros at 0: its bits as an integer, negated for a negative `x`.
fn ordinal(x: f64) -> i64 {
    // A finite float's bits without the sign are below 2⁶³.
    let magnitude = i64::try_from(x.abs().to_bits()).unwrap_or(i64::MAX);
    if x.is_sign_negative() {
        -magnitude
    } else {
        magnitude
    }
}

/// `isclose(a, b, *, rel_tol=1e-09, abs_tol=0.0)`: whether `a` and `b` are
/// equal, or differ by at most `rel_tol` times the larger magnitude or by
/// at most `abs_tol`.
fn isclose(
    args: &[Value],
    keywords: &[(&str, Value)],
) -> Result<Value, ExprError> {
    const FUNCTION: Function = Function::Isclose;
    let [relative, absolute] = keyword_values(FUNCTION.name(), keywords, ["rel_tol", "abs_tol"])?;
    let [a, b] = args else {
        return Err(arity(FUNCTION.name(), args, "2"));
    };
    let (a, b) = (real(FUNCTION, a)?, real(FUNCTION, b)?);
    let relative = relative.map_or(Ok(1e-9), |value| real(FUNCTION, value))?;
    let absolute = absolute.map_or(Ok(0.0), |value| real(FUNCTION, value))?;
    if relative < 0.0 || absolute < 0.0 {
        return Err(domain(FUNCTION));
    }
    if a.partial_cmp(&b) == Some(Ordering::Equal) {
        return Ok(Value::Bool(true));
    }
    // An infinite difference or bound compares as Python's would.
    let difference = (b - a).abs();
    Ok(Value::Bool(
        difference <= (relative * b).abs()
            || difference <= (relative * a).abs()
            || difference <= absolute,
    ))
}

/// `prod(iterable, *, start=1)`: `start` times each element of `iterable`
/// in turn, with Python's `*` on ints and floats, bools counting as ints.
fn prod(
    args: &[Value],
    keywords: &[(&str, Value)],
) -> Result<Value, ExprError> {
    const FUNCTION: Function = Function::Prod;
    let [start] = keyword_values(FUNCTION.name(), keywords, ["start"])?;
    let [iterable] = args else {
        return Err(arity(FUNCTION.name(), args, "1"));
    };
    let mut product = match start {
        None => Value::Int(1),
        Some(start) => number(FUNCTION, start)?,
    };
    for factor in value::iterate(iterable)? {
        product = value::arith(Arith::Mul, &product, &number(FUNCTION, &factor)?)?;
    }
    Ok(product)
}

/// The int or float `value`, a bool becoming an int, for `function`.
fn number(
    function: Function,
    value: &Value,
) -> Result<Value, ExprError> {
    match value {
        Value::Bool(b) => Ok(Value::Int(i64::from(*b))),
        Value::Int(_) | Value::Float(_) => Ok(value.clone()),
        _ => Err(argument_type(function.name(), value)),
    }
}

/// `fsum(iterable)`: the sum of the numbers `iterable` yields, rounded
/// once.
fn sum(
    function: Function,
    iterable: &Value,
) -> Result<f64, ExprError> {
    let mut sum = ExactSum::new();
    for item in value::iterate(iterable)? {
        sum.add(real(function, &item)?, 1.0);
    }
    sum.round()
}

/// `sumprod(p, q)`: the sum of the products of the elements of `p` and `q`
/// in pairs, an int if every element is an int or bool, else rounded once.
fn sumprod(
    p: &Value,
    q: &Value,
) -> Result<Value, ExprError> {
    const FUNCTION: Function = Function::Sumprod;
    let p: Vec<Value> = value::iterate(p)?.collect();
    let q: Vec<Value> = value::iterate(q)?.collect();
    if p.len() != q.len() {
        return Err(domain(FUNCTION));
    }
    let integers = p
        .iter()
        .chain(&q)
        .all(|value| matches!(value, Value::Int(_) | Value::Bool(_)));
    if integers {
        let mut total: i64 = 0;
        for (a, b) in p.iter().zip(&q) {
            let product = integer(FUNCTION, a)?
                .checked_mul(integer(FUNCTION, b)?)
                .ok_or(ExprError::Overflow)?;
            total = total.checked_add(product).ok_or(ExprError::Overflow)?;
        }
        return Ok(Value::Int(total));
    }
    let mut sum = ExactSum::new();
    for (a, b) in p.iter().zip(&q) {
        sum.add(real(FUNCTION, a)?, real(FUNCTION, b)?);
    }
    float(sum.round()?)
}

/// `dist(p, q)`: the Euclidean distance between the points `p` and `q`,
/// lists or tuples of as many coordinates.
fn dist(
    function: Function,
    p: &Value,
    q: &Value,
) -> Result<f64, ExprError> {
    let (Value::List(p, _) | Value::Tuple(p), Value::List(q, _) | Value::Tuple(q)) = (p, q) else {
        return Err(ExprError::TypeMismatch {
            detail: format!(
                "{} on {} and {}",
                function.name(),
                p.type_name(),
                q.type_name()
            ),
        });
    };
    if p.items().len() != q.items().len() {
        return Err(domain(function));
    }
    let differences = p
        .items()
        .iter()
        .zip(q.items())
        .map(|(a, b)| Ok(real(function, a)? - real(function, b)?))
        .collect::<Result<Vec<_>, ExprError>>()?;
    hypot(&differences)
}

/// The Euclidean norm of `coordinates`, correctly rounded, ties to even.
///
/// An estimate within a few floats of it, `libm::hypot` for two
/// coordinates and otherwise the largest magnitude times the square root
/// of the rounded sum of the squares of the coordinates divided by it, is
/// moved one float at a time until the exact sum of the squares lies
/// between the squares of the midpoints to its neighbours.
///
/// # Errors
///
/// [`ExprError::Overflow`] for a coordinate or a result that is not finite.
fn hypot(coordinates: &[f64]) -> Result<f64, ExprError> {
    if coordinates.iter().any(|x| !x.is_finite()) {
        return Err(ExprError::Overflow);
    }
    // Four times the sum of the squares, which `rounds_above` compares
    // with the square of twice a midpoint.
    let mut squares = ExactSum::new();
    for x in coordinates {
        for _ in 0..4 {
            squares.add(*x, *x);
        }
    }
    let estimate = if let [x, y] = coordinates {
        libm::hypot(*x, *y)
    } else {
        let largest = coordinates
            .iter()
            .fold(0.0, |largest: f64, x| largest.max(x.abs()));
        if largest == 0.0 {
            return Ok(0.0);
        }
        let mut scaled = ExactSum::new();
        for x in coordinates {
            scaled.add(x / largest, x / largest);
        }
        largest * scaled.round()?.sqrt()
    };
    // An estimate beyond the finite floats starts at the largest one.
    let mut root = estimate.abs().min(f64::MAX);
    while root > 0.0 {
        let below = f64::from_bits(root.to_bits() - 1);
        if rounds_above(&squares, below) {
            break;
        }
        root = below;
    }
    while rounds_above(&squares, root) {
        root = f64::from_bits(root.to_bits() + 1);
        if root.is_infinite() {
            return Err(ExprError::Overflow);
        }
    }
    Ok(root)
}

/// Whether the square root of a quarter of `squares` rounds, ties to even,
/// to a float above the non-negative `root`: whether `squares` exceeds the
/// square of twice the midpoint between `root` and the next larger float,
/// or equals it with `root` odd.
fn rounds_above(
    squares: &ExactSum,
    root: f64,
) -> bool {
    let gap = ulp(root);
    // (2 root + gap)² = 4 root² + 4 root gap + gap².
    let mut excess = squares.clone();
    for _ in 0..4 {
        excess.add(-root, root);
        excess.add(-root, gap);
    }
    excess.add(-gap, gap);
    match excess.sign() {
        Ordering::Greater => true,
        Ordering::Equal => root.to_bits() & 1 == 1,
        Ordering::Less => false,
    }
}

/// `gcd(*integers)` (0 for none) or `lcm(*integers)` (1 for none), always
/// non-negative.
fn gcd_lcm(
    function: Function,
    args: &[Value],
) -> Result<Value, ExprError> {
    let mut result: u64 = u64::from(function != Function::Gcd);
    for arg in args {
        let n = integer(function, arg)?.unsigned_abs();
        result = if function == Function::Gcd {
            gcd(result, n)
        } else if n == 0 || result == 0 {
            0
        } else {
            (result / gcd(result, n))
                .checked_mul(n)
                .ok_or(ExprError::Overflow)?
        };
    }
    i64::try_from(result)
        .map(Value::Int)
        .map_err(|_| ExprError::Overflow)
}

/// The greatest common divisor of `a` and `b`, by Euclid's algorithm.
fn gcd(
    mut a: u64,
    mut b: u64,
) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `factorial(n)`.
fn factorial(n: i64) -> Result<Value, ExprError> {
    if n < 0 {
        return Err(domain(Function::Factorial));
    }
    // Every factor from 2 on at least doubles the product, so this ends
    // within 63 steps.
    let mut product: i64 = 1;
    for factor in 2..=n {
        product = product.checked_mul(factor).ok_or(ExprError::Overflow)?;
    }
    Ok(Value::Int(product))
}

/// `comb(n, k)`, the ways to choose `k` of `n` items, or `perm(n, k)`, the
/// ways to arrange them; zero when `k > n`.
fn comb_perm(
    function: Function,
    n: i64,
    k: i64,
) -> Result<Value, ExprError> {
    if n < 0 || k < 0 {
        return Err(domain(function));
    }
    if k > n {
        return Ok(Value::Int(0));
    }
    let n = u128::from(n.unsigned_abs());
    let k = u128::from(k.unsigned_abs());
    let limit = u128::from(i64::MAX.unsigned_abs());
    let mut result: u128 = 1;
    if function == Function::Perm {
        // `n (n-1) … (n-k+1)`: every factor but a last 1 at least doubles
        // the product, so this ends within 64 steps.
        for factor in (n - k + 1..=n).rev() {
            result *= factor;
            if result > limit {
                return Err(ExprError::Overflow);
            }
        }
    } else {
        // `C(n-k+i, i)` for `i` up to `k`, each exact; with `k` at most
        // `n-k` it at least doubles at each step, so this ends within 64
        // steps, and it never exceeds `limit` times `n`.
        let k = k.min(n - k);
        for i in 1..=k {
            result = result * (n - k + i) / i;
            if result > limit {
                return Err(ExprError::Overflow);
            }
        }
    }
    i64::try_from(result)
        .map(Value::Int)
        .map_err(|_| ExprError::Overflow)
}

/// `isqrt(n)`: the largest integer whose square is at most `n`.
fn isqrt(n: i64) -> Result<Value, ExprError> {
    let n = u64::try_from(n).map_err(|_| domain(Function::Isqrt))?;
    if n < 2 {
        return Ok(Value::Int(
            i64::try_from(n).map_err(|_| ExprError::Overflow)?,
        ));
    }
    // Newton's iteration from above, starting at a power of two that is at
    // least the root, decreases to it.
    let mut root: u64 = 1 << (64 - n.leading_zeros()).div_ceil(2);
    loop {
        let next = u64::midpoint(root, n / root);
        if next >= root {
            break;
        }
        root = next;
    }
    i64::try_from(root)
        .map(Value::Int)
        .map_err(|_| ExprError::Overflow)
}

/// The exact sum of products of finite floats, in fixed point.
///
/// The sum is kept as two non-negative integers, of the positive and the
/// negative terms, in base 2³² digits, each digit the multiple of
/// 2^(32 i − [`ExactSum::OFFSET`]); a term adds less than 2³⁵ to a digit,
/// so a digit holds the sum of 2²⁹ terms, far more than a sum takes: at
/// most four per element of a sequence of 2²⁰, and nine more.
#[derive(Clone, Debug)]
struct ExactSum {
    /// The digits of the positive terms, least significant first.
    positive: Vec<u64>,
    /// The digits of the negative terms, least significant first.
    negative: Vec<u64>,
}

impl ExactSum {
    /// The exponent of the least digit's unit: below the least bit of a
    /// product of two floats, 2⁻²¹⁴⁸.
    const OFFSET: i64 = 2176;

    /// Digits enough for the largest product of two floats, below 2²⁰⁴⁸,
    /// with room for carries.
    const DIGITS: usize = 136;

    /// The empty sum.
    #[must_use]
    fn new() -> Self {
        Self {
            positive: vec![0; Self::DIGITS],
            negative: vec![0; Self::DIGITS],
        }
    }

    /// Adds the exact product `a × b`.
    fn add(
        &mut self,
        a: f64,
        b: f64,
    ) {
        let negative = a.is_sign_negative() != b.is_sign_negative();
        let (sa, ea) = decompose(a);
        let (sb, eb) = decompose(b);
        // The product of the 53-bit significands, in four products of
        // 32-bit halves that each fit 64 bits.
        let halves = |s: u64| [(s & 0xFFFF_FFFF, 0), (s >> 32, 32)];
        let digits = if negative {
            &mut self.negative
        } else {
            &mut self.positive
        };
        for (a_half, a_shift) in halves(sa) {
            for (b_half, b_shift) in halves(sb) {
                add_shifted(digits, a_half * b_half, ea + eb + a_shift + b_shift);
            }
        }
    }

    /// The sign of the sum: whether it is above, at or below zero.
    fn sign(mut self) -> Ordering {
        normalize(&mut self.positive);
        normalize(&mut self.negative);
        compare_digits(&self.positive, &self.negative)
    }

    /// The sum rounded to the nearest float, ties to even; `0.0`, never
    /// `-0.0`, when it is zero, as Python's `fsum` and `sumprod` give.
    ///
    /// # Errors
    ///
    /// [`ExprError::Overflow`] if it is beyond the finite floats.
    fn round(mut self) -> Result<f64, ExprError> {
        normalize(&mut self.positive);
        normalize(&mut self.negative);
        let (larger, smaller, negative) = match compare_digits(&self.positive, &self.negative) {
            Ordering::Less => (self.negative, self.positive, true),
            Ordering::Equal => return Ok(0.0),
            Ordering::Greater => (self.positive, self.negative, false),
        };
        let magnitude = subtract(larger, &smaller);
        let rounded = round_digits(&magnitude)?;
        Ok(if negative { -rounded } else { rounded })
    }
}

/// The significand and exponent of the finite `x`: `|x| = significand ×
/// 2^exponent`.
fn decompose(x: f64) -> (u64, i64) {
    let bits = x.to_bits();
    let fraction = bits & ((1 << 52) - 1);
    let biased = i64::try_from((bits >> 52) & 0x7FF).unwrap_or(0);
    if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1 << 52), biased - 1075)
    }
}

/// Adds `value × 2^exponent` to `digits`, whose least digit's unit is
/// 2^−[`ExactSum::OFFSET`].
fn add_shifted(
    digits: &mut [u64],
    value: u64,
    exponent: i64,
) {
    let position = exponent + ExactSum::OFFSET;
    // Exponents of products of floats are at least -2148.
    let (Ok(index), Ok(shift)) = (
        usize::try_from(position.div_euclid(32)),
        u32::try_from(position.rem_euclid(32)),
    ) else {
        return;
    };
    for (offset, half) in [(0, value & 0xFFFF_FFFF), (1, value >> 32)] {
        let shifted = half << shift;
        for (carry, part) in [(0, shifted & 0xFFFF_FFFF), (1, shifted >> 32)] {
            if let Some(digit) = digits.get_mut(index + offset + carry) {
                *digit += part;
            }
        }
    }
}

/// Carries every digit of `digits` above 2³² into the next one.
fn normalize(digits: &mut [u64]) {
    let mut carry = 0;
    for digit in digits {
        let total = *digit + carry;
        *digit = total & 0xFFFF_FFFF;
        carry = total >> 32;
    }
}

/// The order of the normalised numbers `a` and `b`, of equally many digits.
fn compare_digits(
    a: &[u64],
    b: &[u64],
) -> Ordering {
    a.iter().rev().cmp(b.iter().rev())
}

/// `larger − smaller`, both normalised and `larger` not the smaller.
fn subtract(
    mut larger: Vec<u64>,
    smaller: &[u64],
) -> Vec<u64> {
    let mut borrow = 0;
    for (digit, &other) in larger.iter_mut().zip(smaller) {
        let taken = other + borrow;
        if *digit >= taken {
            *digit -= taken;
            borrow = 0;
        } else {
            *digit = *digit + (1 << 32) - taken;
            borrow = 1;
        }
    }
    larger
}

/// The bit of the normalised `digits` at `position`.
fn bit(
    digits: &[u64],
    position: i64,
) -> u64 {
    let (Ok(index), Ok(shift)) = (
        usize::try_from(position.div_euclid(32)),
        u32::try_from(position.rem_euclid(32)),
    ) else {
        return 0;
    };
    digits.get(index).map_or(0, |digit| (digit >> shift) & 1)
}

/// The positive number of the normalised `digits` rounded to the nearest
/// float, ties to even.
///
/// # Errors
///
/// [`ExprError::Overflow`] if it is beyond the finite floats.
fn round_digits(digits: &[u64]) -> Result<f64, ExprError> {
    let Some((index, top_digit)) = digits.iter().enumerate().rev().find(|(_, d)| **d != 0) else {
        return Ok(0.0);
    };
    let index = i64::try_from(index).map_err(|_| ExprError::Overflow)?;
    let top = 32 * index + i64::from(63 - top_digit.leading_zeros());
    if top - ExactSum::OFFSET > 1023 {
        return Err(ExprError::Overflow);
    }
    // The lowest bit kept: 53 bits from the top, but none below 2⁻¹⁰⁷⁴.
    let low = (top - 52).max(ExactSum::OFFSET - 1074);
    let mut kept: u64 = 0;
    for position in (low..=top).rev() {
        kept = (kept << 1) | bit(digits, position);
    }
    let half = bit(digits, low - 1) == 1;
    let below = (0..low - 1).any(|position| bit(digits, position) == 1);
    if half && (below || kept & 1 == 1) {
        kept += 1;
    }
    // `kept` is at most 2⁵³, so both halves convert exactly.
    let high = u32::try_from(kept >> 32).map_err(|_| ExprError::Overflow)?;
    let low_half = u32::try_from(kept & 0xFFFF_FFFF).map_err(|_| ExprError::Overflow)?;
    let kept = f64::from(high) * 4_294_967_296.0 + f64::from(low_half);
    let exponent = i32::try_from(low - ExactSum::OFFSET).map_err(|_| ExprError::Overflow)?;
    let result = libm::scalbn(kept, exponent);
    if result.is_finite() {
        Ok(result)
    } else {
        Err(ExprError::Overflow)
    }
}

#[cfg(test)]
mod tests;
