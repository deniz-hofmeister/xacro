//! The global names an expression can see, and the modules and functions
//! they name.

use super::{Env, ExprError, format::text, value::Value};
use crate::Warning;

/// A module an expression can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Module {
    /// `xacro`, whose members this crate implements are `arg`,
    /// `abs_filename`, `message`, `warning`, `error`, `fatal` and
    /// `print_location`.
    Xacro,
}

impl Module {
    /// The member `name` of the module.
    ///
    /// # Errors
    ///
    /// [`ExprError::Unsupported`] for every name but those [`Module::Xacro`]
    /// lists.
    pub(crate) fn member(
        self,
        name: &str,
    ) -> Result<Value, ExprError> {
        let builtin = match (self, name) {
            (Self::Xacro, "arg") => Builtin::Arg,
            (Self::Xacro, "abs_filename") => Builtin::AbsFilename,
            (Self::Xacro, "message") => Builtin::Message,
            (Self::Xacro, "warning") => Builtin::Warning,
            (Self::Xacro, "error") => Builtin::Error,
            (Self::Xacro, "fatal") => Builtin::Fatal,
            (Self::Xacro, "print_location") => Builtin::PrintLocation,
            (Self::Xacro, _) => {
                return Err(ExprError::Unsupported {
                    construct: format!("name xacro.{name}"),
                });
            }
        };
        Ok(Value::Builtin(builtin))
    }
}

/// A function an expression can call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Builtin {
    /// `xacro.arg(name)`: the text of the argument `name`.
    Arg,
    /// `xacro.abs_filename(spec)`: `spec` resolved against the directory of
    /// the file being expanded.
    AbsFilename,
    /// `xacro.message(text, …)`: a [`Warning::Message`].
    Message,
    /// `xacro.warning(text, …)`: a [`Warning::UserWarning`], then a
    /// [`Warning::PrintLocation`].
    Warning,
    /// `xacro.error(text, …)`: stops expansion with
    /// [`ExprError::UserError`].
    Error,
    /// `xacro.fatal(…)`: stops expansion with [`ExprError::Fatal`].
    Fatal,
    /// `xacro.print_location()`: a [`Warning::PrintLocation`].
    PrintLocation,
}

impl Builtin {
    /// The function's name as an expression writes it.
    fn name(self) -> &'static str {
        match self {
            Self::Arg => "xacro.arg",
            Self::AbsFilename => "xacro.abs_filename",
            Self::Message => "xacro.message",
            Self::Warning => "xacro.warning",
            Self::Error => "xacro.error",
            Self::Fatal => "xacro.fatal",
            Self::PrintLocation => "xacro.print_location",
        }
    }
}

/// Calls `callee` with the positional arguments `args`.
///
/// `xacro.arg(name)` is the argument's value as a string, unconverted,
/// which [`Env::arg`] reads and marks used; `xacro.abs_filename(spec)` is
/// the path text [`Env::abs_filename`] resolves. `xacro.message`,
/// `xacro.warning`, `xacro.error` and `xacro.fatal` take the text of each
/// argument, as output writes it, joined by single spaces: `message`
/// reports it as [`Warning::Message`] and `warning` as
/// [`Warning::UserWarning`] followed by [`Warning::PrintLocation`], both
/// through [`Env::report`], and both return the empty string;
/// `xacro.print_location()` reports [`Warning::PrintLocation`] and returns
/// the empty string.
///
/// # Errors
///
/// [`ExprError::UserError`] carrying the text for `xacro.error` and
/// [`ExprError::Fatal`] for `xacro.fatal`, which stop the expansion.
/// [`ExprError::TypeMismatch`] when `callee` is not a function, for a wrong
/// number of arguments (one for `arg` and `abs_filename`, at least one for
/// `message`, `warning` and `error`, none for `print_location`) and for an
/// argument of `arg` or `abs_filename` that is not a string; the errors of
/// writing an argument as text; the errors of [`Env::arg`],
/// [`Env::abs_filename`], [`Env::report`] and of accounting for the joined
/// text with [`Env::produced`] as [`ExprError::Resolve`].
pub(crate) fn call(
    callee: &Value,
    args: &[Value],
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let Value::Builtin(builtin) = callee else {
        return Err(ExprError::TypeMismatch {
            detail: format!("call on {}", callee.type_name()),
        });
    };
    let builtin = *builtin;
    match builtin {
        Builtin::Arg | Builtin::AbsFilename => path_or_arg(builtin, args, env),
        Builtin::Message => {
            let text = joined(builtin, args, env)?;
            report(env, Warning::Message { text })?;
            Ok(Value::Str("".into()))
        }
        Builtin::Warning => {
            let text = joined(builtin, args, env)?;
            report(env, Warning::UserWarning { text })?;
            report(env, Warning::PrintLocation)?;
            Ok(Value::Str("".into()))
        }
        Builtin::Error => Err(ExprError::UserError {
            message: joined(builtin, args, env)?,
        }),
        Builtin::Fatal => Err(ExprError::Fatal {
            message: text_of(args, env)?,
        }),
        Builtin::PrintLocation => {
            if !args.is_empty() {
                return Err(arity(builtin, args, "0"));
            }
            report(env, Warning::PrintLocation)?;
            Ok(Value::Str("".into()))
        }
    }
}

/// `xacro.arg(name)` or `xacro.abs_filename(spec)`, as [`call`] describes.
fn path_or_arg(
    builtin: Builtin,
    args: &[Value],
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let result = match args {
        [Value::Str(text)] if builtin == Builtin::Arg => env.arg(text),
        [Value::Str(text)] => env.abs_filename(text),
        [other] => {
            return Err(ExprError::TypeMismatch {
                detail: format!("{} on {}", builtin.name(), other.type_name()),
            });
        }
        _ => return Err(arity(builtin, args, "1")),
    };
    match result {
        Ok(value) => Ok(Value::Str(value.into())),
        Err(error) => Err(ExprError::Resolve(Box::new(error))),
    }
}

/// The text of `args` as [`text_of`] joins it, of which `builtin` needs at
/// least one.
fn joined(
    builtin: Builtin,
    args: &[Value],
    env: &mut dyn Env,
) -> Result<String, ExprError> {
    if args.is_empty() {
        return Err(arity(builtin, args, "at least 1"));
    }
    text_of(args, env)
}

/// The text of each of `args`, as output writes it, joined by single
/// spaces and accounted for with [`Env::produced`].
fn text_of(
    args: &[Value],
    env: &mut dyn Env,
) -> Result<String, ExprError> {
    let mut joined = String::new();
    for (index, arg) in args.iter().enumerate() {
        if index > 0 {
            joined.push(' ');
        }
        joined.push_str(&text(arg)?);
    }
    match env.produced(joined.len()) {
        Ok(()) => Ok(joined),
        Err(error) => Err(ExprError::Resolve(Box::new(error))),
    }
}

/// Reports `warning` through `env`.
fn report(
    env: &mut dyn Env,
    warning: Warning,
) -> Result<(), ExprError> {
    env.report(warning)
        .map_err(|error| ExprError::Resolve(Box::new(error)))
}

/// The error of calling `builtin` with `args`, which it does not take
/// `expected` of.
fn arity(
    builtin: Builtin,
    args: &[Value],
    expected: &str,
) -> ExprError {
    ExprError::TypeMismatch {
        detail: format!(
            "{} with {} arguments, expected {expected}",
            builtin.name(),
            args.len()
        ),
    }
}

/// Every name upstream xacro puts into the global scope of an expression:
/// its direct globals, its deprecated direct globals, the `python`, `math`
/// and `xacro` modules, and every member of Python 3.12's `math` module,
/// which upstream also exposes as a bare name.
///
/// A name in this list that the crate does not resolve is outside the
/// supported subset rather than undefined.
const UPSTREAM_GLOBALS: &[&str] = &[
    "list",
    "dict",
    "map",
    "len",
    "str",
    "float",
    "int",
    "bool",
    "True",
    "False",
    "min",
    "max",
    "round",
    "sorted",
    "range",
    "python",
    "math",
    "xacro",
    "load_yaml",
    "abs_filename",
    "dotify",
    "acos",
    "acosh",
    "asin",
    "asinh",
    "atan",
    "atan2",
    "atanh",
    "cbrt",
    "ceil",
    "comb",
    "copysign",
    "cos",
    "cosh",
    "degrees",
    "dist",
    "e",
    "erf",
    "erfc",
    "exp",
    "exp2",
    "expm1",
    "fabs",
    "factorial",
    "floor",
    "fmod",
    "frexp",
    "fsum",
    "gamma",
    "gcd",
    "hypot",
    "inf",
    "isclose",
    "isfinite",
    "isinf",
    "isnan",
    "isqrt",
    "lcm",
    "ldexp",
    "lgamma",
    "log",
    "log10",
    "log1p",
    "log2",
    "modf",
    "nan",
    "nextafter",
    "perm",
    "pi",
    "pow",
    "prod",
    "radians",
    "remainder",
    "sin",
    "sinh",
    "sqrt",
    "sumprod",
    "tan",
    "tanh",
    "tau",
    "trunc",
    "ulp",
];

/// Whether `name` is one of upstream xacro's global names
/// ([`UPSTREAM_GLOBALS`]), whether or not this crate resolves it.
pub(crate) fn is_upstream_global(name: &str) -> bool {
    UPSTREAM_GLOBALS.contains(&name)
}

/// Resolves the global `name`: `xacro` is the [`Module::Xacro`] module.
///
/// # Errors
///
/// [`ExprError::Unsupported`] for any other name in [`UPSTREAM_GLOBALS`],
/// and [`ExprError::UndefinedName`] for a name not in it.
pub(crate) fn lookup(name: &str) -> Result<Value, ExprError> {
    if name == "xacro" {
        Ok(Value::Module(Module::Xacro))
    } else if is_upstream_global(name) {
        Err(ExprError::Unsupported {
            construct: format!("name {name}"),
        })
    } else {
        Err(ExprError::UndefinedName { name: name.into() })
    }
}

#[cfg(test)]
mod tests;
