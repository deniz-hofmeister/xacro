//! The global names an expression can see, and the modules and functions
//! they name.

use super::{Env, ExprError, value::Value};

/// A module an expression can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Module {
    /// `xacro`, whose members this crate implements are `arg` and
    /// `abs_filename`.
    Xacro,
}

impl Module {
    /// The member `name` of the module.
    ///
    /// # Errors
    ///
    /// [`ExprError::Unsupported`] for every name but `arg` and
    /// `abs_filename`.
    pub(crate) fn member(
        self,
        name: &str,
    ) -> Result<Value, ExprError> {
        match (self, name) {
            (Self::Xacro, "arg") => Ok(Value::Builtin(Builtin::XacroArg)),
            (Self::Xacro, "abs_filename") => Ok(Value::Builtin(Builtin::XacroAbsFilename)),
            (Self::Xacro, _) => Err(ExprError::Unsupported {
                construct: format!("name xacro.{name}"),
            }),
        }
    }
}

/// A function an expression can call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Builtin {
    /// `xacro.arg(name)`: the text of the argument `name`.
    XacroArg,
    /// `xacro.abs_filename(spec)`: `spec` resolved against the directory of
    /// the file being expanded.
    XacroAbsFilename,
}

impl Builtin {
    /// The function's name as an expression writes it.
    fn name(self) -> &'static str {
        match self {
            Self::XacroArg => "xacro.arg",
            Self::XacroAbsFilename => "xacro.abs_filename",
        }
    }
}

/// Calls `callee` with the positional arguments `args`.
///
/// `xacro.arg(name)` is the argument's value as a string, unconverted,
/// which [`Env::arg`] reads and marks used; `xacro.abs_filename(spec)` is
/// the path text [`Env::abs_filename`] resolves.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] when `callee` is not a function, for a wrong
/// number of arguments and for an argument that is not a string; the
/// errors of [`Env::arg`] and [`Env::abs_filename`] as
/// [`ExprError::Resolve`].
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
    let result = match (builtin, args) {
        (Builtin::XacroArg, [Value::Str(name)]) => env.arg(name),
        (Builtin::XacroAbsFilename, [Value::Str(spec)]) => env.abs_filename(spec),
        (_, [other]) => {
            return Err(ExprError::TypeMismatch {
                detail: format!("{} on {}", builtin.name(), other.type_name()),
            });
        }
        _ => {
            return Err(ExprError::TypeMismatch {
                detail: format!(
                    "{} with {} arguments, expected 1",
                    builtin.name(),
                    args.len()
                ),
            });
        }
    };
    match result {
        Ok(value) => Ok(Value::Str(value.into())),
        Err(error) => Err(ExprError::Resolve(Box::new(error))),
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
