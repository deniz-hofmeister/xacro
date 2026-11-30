//! The global names an expression can see, and the modules, functions and
//! methods they name.

use super::{
    Env, ExprError, MAX_SEQUENCE_LEN, account,
    format::text,
    value::{Dict, Seq, Value, check_size},
};
use crate::Warning;
use std::rc::Rc;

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
    /// `len(x)`: the length of a string, list, tuple or dict.
    Len,
    /// `dict(k=v, …)`: a dict of the keyword arguments.
    Dict,
    /// `xacro.arg(name)`: the text of the argument `name`.
    Arg,
    /// `xacro.abs_filename(spec)`: `spec` resolved against the directory of
    /// the file being expanded.
    AbsFilename,
    /// `xacro.message(text, …)`: a [`Warning::Message`].
    Message,
    /// `xacro.warning(text, …)`: a [`Warning::UserWarning`], then a
    /// [`Warning::PrintLocation`] unless its `print_location` argument is
    /// false.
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
            Self::Len => "len",
            Self::Dict => "dict",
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

/// A method of a string or a dict, bound to it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Method {
    /// `str.lower()`
    Lower(Rc<str>),
    /// `str.split(sep=None, maxsplit=-1)`
    Split(Rc<str>),
    /// `str.startswith(prefix)`
    StartsWith(Rc<str>),
    /// `str.rstrip(chars=None)`
    RStrip(Rc<str>),
    /// `dict.get(key, default=None)`
    Get(Rc<Dict>),
}

impl Method {
    /// The method's name as an expression writes it.
    fn name(&self) -> &'static str {
        match self {
            Self::Lower(_) => "str.lower",
            Self::Split(_) => "str.split",
            Self::StartsWith(_) => "str.startswith",
            Self::RStrip(_) => "str.rstrip",
            Self::Get(_) => "dict.get",
        }
    }
}

/// `value.name` for a string, list, tuple or dict: the method `name` of
/// `value`, bound to it.
///
/// # Errors
///
/// [`ExprError::Unsupported`] for every name but `lower`, `split`,
/// `startswith` and `rstrip` of a string and `get` of a dict, and for a
/// value of any other type.
pub(crate) fn method(
    value: &Value,
    name: &str,
) -> Result<Value, ExprError> {
    let method = match (value, name) {
        (Value::Str(text), "lower") => Method::Lower(Rc::clone(text)),
        (Value::Str(text), "split") => Method::Split(Rc::clone(text)),
        (Value::Str(text), "startswith") => Method::StartsWith(Rc::clone(text)),
        (Value::Str(text), "rstrip") => Method::RStrip(Rc::clone(text)),
        (Value::Dict(dict), "get") => Method::Get(Rc::clone(dict)),
        _ => {
            return Err(ExprError::Unsupported {
                construct: format!("attribute .{name} of {}", value.type_name()),
            });
        }
    };
    Ok(Value::Method(method))
}

/// Whether Python's `str.split()` and `str.strip()` treat `c` as
/// whitespace: Unicode whitespace and the separators `\x1c` to `\x1f`.
pub(crate) fn is_space(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\x1c'..='\x1f')
}

/// Calls `callee` with the positional arguments `args` and the keyword
/// arguments `keywords`, each a name and a value, in order. Only `dict`,
/// `str.split` and the `print_location` keyword of `xacro.message`,
/// `xacro.warning`, `xacro.error` and `xacro.print_location` take keyword
/// arguments.
///
/// `len(x)` is the number of characters of a string or elements of a list,
/// tuple or dict. `dict(k=v, …)` is a dict of its keyword arguments, keys
/// being their names, in order.
///
/// `xacro.arg(name)` is the argument's value as a string, unconverted,
/// which [`Env::arg`] reads and marks used; `xacro.abs_filename(spec)` is
/// the path text [`Env::abs_filename`] resolves. `xacro.message`,
/// `xacro.warning`, `xacro.error` and `xacro.fatal` take the text of each
/// argument, as output writes it, joined by single spaces: `message`
/// reports it as [`Warning::Message`] and `warning` as
/// [`Warning::UserWarning`], both through [`Env::report`], and both return
/// the empty string; `xacro.print_location()` reports
/// [`Warning::PrintLocation`] and returns the empty string. Each of
/// `message`, `warning` and `print_location` then reports
/// [`Warning::PrintLocation`] if the truth of its `print_location`
/// argument holds, which is false by default for `message` and
/// `print_location` and true for `warning`.
///
/// The methods follow Python: `s.lower()` is the lowercase of `s`;
/// `s.split(sep=None, maxsplit=-1)` the pieces of `s` between occurrences
/// of the string `sep`, or between runs of whitespace (see [`is_space`])
/// with none at either end when `sep` is `None`, splitting at most
/// `maxsplit` times when it is not negative; `s.startswith(prefix)` whether
/// `s` starts with the string `prefix` or with any string of the tuple
/// `prefix`; `s.rstrip(chars=None)` `s` without the trailing characters
/// that are in the string `chars`, or whitespace when `chars` is `None`;
/// and `d.get(key, default=None)` the value of `key` in `d`, else
/// `default`. Each string, list or dict a method or `dict` builds, and the
/// text a split reads, is accounted for with [`Env::produced`].
///
/// # Errors
///
/// - [`ExprError::UserError`] carrying the text for `xacro.error` and
///   [`ExprError::Fatal`] for `xacro.fatal`, which stop the expansion;
/// - [`ExprError::TypeMismatch`] when `callee` is not a function or a
///   method, for a wrong number of arguments, a keyword argument the
///   function does not take, an argument given both by position and by
///   keyword, an argument of a type the function does not take (`len` of
///   an int, a non-string `xacro.arg`, an int `sep`, a bool `maxsplit`, …)
///   and an unhashable key of `dict.get`;
/// - [`ExprError::Unsupported`] for a positional argument of `dict`, the
///   start and end arguments of `str.startswith`, and the keyword arguments
///   `file`, `alt_text` and `color` of the message functions;
/// - [`ExprError::Domain`] for an empty `sep`;
/// - [`ExprError::SequenceLimit`] for a split into more than
///   [`MAX_SEQUENCE_LEN`] pieces, and [`ExprError::SizeLimit`] for a
///   lowercase string beyond [`MAX_STRING_BYTES`](super::MAX_STRING_BYTES);
/// - the errors of writing an argument as text, and those of [`Env::arg`],
///   [`Env::abs_filename`], [`Env::report`] and [`Env::produced`] as
///   [`ExprError::Resolve`].
pub(crate) fn call(
    callee: &Value,
    args: &[Value],
    keywords: &[(&str, Value)],
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    match callee {
        Value::Builtin(builtin) => call_builtin(*builtin, args, keywords, env),
        Value::Method(method) => call_method(method, args, keywords, env),
        _ => Err(ExprError::TypeMismatch {
            detail: format!("call on {}", callee.type_name()),
        }),
    }
}

/// Calls `builtin`, as [`call`] describes.
fn call_builtin(
    builtin: Builtin,
    args: &[Value],
    keywords: &[(&str, Value)],
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let name = builtin.name();
    match builtin {
        Builtin::Len => {
            no_keywords(name, keywords)?;
            match args {
                [value] => len(value),
                _ => Err(arity(name, args, "1")),
            }
        }
        Builtin::Dict => {
            if !args.is_empty() {
                return Err(ExprError::Unsupported {
                    construct: "positional argument of dict".into(),
                });
            }
            let entries = keywords
                .iter()
                .map(|(key, value)| (Value::Str((*key).into()), value.clone()))
                .collect();
            account(env, Value::Dict(Rc::new(Dict::new(entries)?)))
        }
        Builtin::Arg | Builtin::AbsFilename => {
            no_keywords(name, keywords)?;
            path_or_arg(builtin, args, env)
        }
        Builtin::Message | Builtin::Warning => {
            let location = print_location(builtin, keywords)?;
            let text = joined(name, args, env)?;
            if builtin == Builtin::Message {
                report(env, Warning::Message { text })?;
            } else {
                report(env, Warning::UserWarning { text })?;
            }
            if location {
                report(env, Warning::PrintLocation)?;
            }
            Ok(Value::Str("".into()))
        }
        Builtin::Error => {
            // The location is that of the error itself.
            print_location(builtin, keywords)?;
            Err(ExprError::UserError {
                message: joined(name, args, env)?,
            })
        }
        Builtin::Fatal => {
            no_keywords(name, keywords)?;
            Err(ExprError::Fatal {
                message: text_of(args, env)?,
            })
        }
        Builtin::PrintLocation => {
            let again = print_location(builtin, keywords)?;
            if !args.is_empty() {
                return Err(arity(name, args, "0"));
            }
            report(env, Warning::PrintLocation)?;
            if again {
                report(env, Warning::PrintLocation)?;
            }
            Ok(Value::Str("".into()))
        }
    }
}

/// The truth of the `print_location` keyword argument among `keywords` of
/// the message function `builtin`: true by default for `xacro.warning` and
/// `xacro.error`, false for `xacro.message` and `xacro.print_location`.
///
/// # Errors
///
/// [`ExprError::Unsupported`] for the keyword arguments `file`, `alt_text`
/// and `color`, which only change how upstream xacro prints, and
/// [`ExprError::TypeMismatch`] for any other keyword argument and for a
/// value without a truth value.
fn print_location(
    builtin: Builtin,
    keywords: &[(&str, Value)],
) -> Result<bool, ExprError> {
    let mut location = matches!(builtin, Builtin::Warning | Builtin::Error);
    for (keyword, value) in keywords {
        match *keyword {
            "print_location" => location = value.truth()?,
            "file" | "alt_text" | "color" => {
                return Err(ExprError::Unsupported {
                    construct: format!("keyword argument {keyword} of {}", builtin.name()),
                });
            }
            _ => return Err(unexpected_keyword(builtin.name(), keyword)),
        }
    }
    Ok(location)
}

/// `len(value)`, as [`call`] describes.
fn len(value: &Value) -> Result<Value, ExprError> {
    let len = match value {
        Value::Str(text) => text.chars().count(),
        Value::List(seq) | Value::Tuple(seq) => seq.items().len(),
        Value::Dict(dict) => dict.entries().len(),
        _ => {
            return Err(ExprError::TypeMismatch {
                detail: format!("len on {}", value.type_name()),
            });
        }
    };
    i64::try_from(len)
        .map(Value::Int)
        .map_err(|_| ExprError::Overflow)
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
        _ => return Err(arity(builtin.name(), args, "1")),
    };
    match result {
        Ok(value) => Ok(Value::Str(value.into())),
        Err(error) => Err(ExprError::Resolve(Box::new(error))),
    }
}

/// Calls the bound `method`, as [`call`] describes.
fn call_method(
    method: &Method,
    args: &[Value],
    keywords: &[(&str, Value)],
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let name = method.name();
    if !matches!(method, Method::Split(_)) {
        no_keywords(name, keywords)?;
    }
    let result = match method {
        Method::Lower(text) => match args {
            // Lowercasing can lengthen a string: `İ` becomes `i\u{307}`.
            [] => {
                let lower = text.to_lowercase();
                check_size(lower.len())?;
                Value::Str(lower.into())
            }
            _ => return Err(arity(name, args, "0")),
        },
        Method::Split(text) => {
            let pieces = split(text, args, keywords)?;
            if let Err(error) = env.produced(text.len()) {
                return Err(ExprError::Resolve(Box::new(error)));
            }
            pieces
        }
        Method::StartsWith(text) => match args {
            [prefix] => Value::Bool(starts_with(text, prefix)?),
            [_, _] | [_, _, _] => {
                return Err(ExprError::Unsupported {
                    construct: "start and end arguments of str.startswith".into(),
                });
            }
            _ => return Err(arity(name, args, "1")),
        },
        Method::RStrip(text) => {
            let stripped = match args {
                [] | [Value::None] => text.trim_end_matches(is_space),
                [Value::Str(chars)] => text.trim_end_matches(|c| chars.contains(c)),
                [other] => return Err(argument_type(name, other)),
                _ => return Err(arity(name, args, "at most 1")),
            };
            Value::Str(stripped.into())
        }
        // The value is shared, not built, so it is not accounted for again.
        Method::Get(dict) => {
            return match args {
                [key] => Ok(dict.get(key)?.cloned().unwrap_or(Value::None)),
                [key, default] => Ok(dict.get(key)?.unwrap_or(default).clone()),
                _ => Err(arity(name, args, "1 or 2")),
            };
        }
    };
    account(env, result)
}

/// `text.split(…)` with the arguments `args` and `keywords`, as [`call`]
/// describes.
fn split(
    text: &str,
    args: &[Value],
    keywords: &[(&str, Value)],
) -> Result<Value, ExprError> {
    const NAME: &str = "str.split";
    if args.len() > 2 {
        return Err(arity(NAME, args, "at most 2"));
    }
    let (mut sep, mut maxsplit) = (args.first(), args.get(1));
    for (keyword, value) in keywords {
        let slot = match *keyword {
            "sep" => &mut sep,
            "maxsplit" => &mut maxsplit,
            _ => return Err(unexpected_keyword(NAME, keyword)),
        };
        if slot.is_some() {
            return Err(ExprError::TypeMismatch {
                detail: format!("{NAME} with argument {keyword} given twice"),
            });
        }
        *slot = Some(value);
    }
    // At most this many splits; `None` for no limit.
    let limit = match maxsplit {
        None => None,
        Some(Value::Int(n)) => usize::try_from(*n).ok(),
        Some(other) => return Err(argument_type(NAME, other)),
    };
    // One piece more than a list may hold is enough to fail.
    let bound = MAX_SEQUENCE_LEN + 1;
    let pieces: Vec<&str> = match sep {
        None | Some(Value::None) => split_whitespace(text, limit, bound),
        Some(Value::Str(sep)) if sep.is_empty() => {
            return Err(ExprError::Domain { function: NAME });
        }
        Some(Value::Str(sep)) => match limit {
            None => text.split(&**sep).take(bound).collect(),
            Some(limit) => text
                .splitn(limit.saturating_add(1), &**sep)
                .take(bound)
                .collect(),
        },
        Some(other) => return Err(argument_type(NAME, other)),
    };
    let items = pieces
        .into_iter()
        .map(|piece| Value::Str(piece.into()))
        .collect();
    Ok(Value::List(Rc::new(Seq::new(items)?)))
}

/// The pieces of `text` between runs of whitespace, none at either end,
/// after at most `limit` splits (the last piece then keeps any trailing
/// whitespace), and at most `bound` of them.
fn split_whitespace(
    text: &str,
    limit: Option<usize>,
    bound: usize,
) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut rest = text.trim_start_matches(is_space);
    while !rest.is_empty() && pieces.len() < bound {
        if limit == Some(pieces.len()) {
            pieces.push(rest);
            break;
        }
        let Some((piece, after)) = rest.split_once(is_space) else {
            pieces.push(rest);
            break;
        };
        pieces.push(piece);
        rest = after.trim_start_matches(is_space);
    }
    pieces
}

/// Whether `text` starts with `prefix`, a string or a tuple of strings
/// any of which may match.
fn starts_with(
    text: &str,
    prefix: &Value,
) -> Result<bool, ExprError> {
    const NAME: &str = "str.startswith";
    match prefix {
        Value::Str(prefix) => Ok(text.starts_with(&**prefix)),
        Value::Tuple(seq) => {
            for item in seq.items() {
                match item {
                    Value::Str(prefix) if text.starts_with(&**prefix) => return Ok(true),
                    Value::Str(_) => {}
                    other => return Err(argument_type(NAME, other)),
                }
            }
            Ok(false)
        }
        other => Err(argument_type(NAME, other)),
    }
}

/// The text of `args` as [`text_of`] joins it, of which the function
/// `name` needs at least one.
fn joined(
    name: &str,
    args: &[Value],
    env: &mut dyn Env,
) -> Result<String, ExprError> {
    if args.is_empty() {
        return Err(arity(name, args, "at least 1"));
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

/// The error of calling the function `name` with `args`, which it does
/// not take `expected` of.
fn arity(
    name: &str,
    args: &[Value],
    expected: &str,
) -> ExprError {
    ExprError::TypeMismatch {
        detail: format!("{name} with {} arguments, expected {expected}", args.len()),
    }
}

/// The error of passing the function `name` an argument of `value`'s type,
/// which it does not take.
fn argument_type(
    name: &str,
    value: &Value,
) -> ExprError {
    ExprError::TypeMismatch {
        detail: format!("{name} on {}", value.type_name()),
    }
}

/// [`ExprError::TypeMismatch`] for the first of `keywords`, none of which
/// the function `name` takes.
fn no_keywords(
    name: &str,
    keywords: &[(&str, Value)],
) -> Result<(), ExprError> {
    match keywords.first() {
        Some((keyword, _)) => Err(unexpected_keyword(name, keyword)),
        None => Ok(()),
    }
}

/// The error of passing the function `name` the keyword argument `keyword`,
/// which it does not take.
fn unexpected_keyword(
    name: &str,
    keyword: &str,
) -> ExprError {
    ExprError::TypeMismatch {
        detail: format!("{name} with unexpected keyword argument {keyword}"),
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

/// Resolves the global `name`: `xacro` is the [`Module::Xacro`] module,
/// `len` and `dict` are [`Builtin::Len`] and [`Builtin::Dict`].
///
/// # Errors
///
/// [`ExprError::Unsupported`] for any other name in [`UPSTREAM_GLOBALS`],
/// and [`ExprError::UndefinedName`] for a name not in it.
pub(crate) fn lookup(name: &str) -> Result<Value, ExprError> {
    match name {
        "xacro" => Ok(Value::Module(Module::Xacro)),
        "len" => Ok(Value::Builtin(Builtin::Len)),
        "dict" => Ok(Value::Builtin(Builtin::Dict)),
        _ if is_upstream_global(name) => Err(ExprError::Unsupported {
            construct: format!("name {name}"),
        }),
        _ => Err(ExprError::UndefinedName { name: name.into() }),
    }
}

#[cfg(test)]
mod tests;
