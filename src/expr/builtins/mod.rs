//! The global names an expression can see, and the modules, functions and
//! methods they name.

use super::{
    Env, ExprError, MAX_SEQUENCE_LEN, account,
    format::{repr, text},
    math::{self, Function},
    step,
    value::{Dict, Finite, Seq, Value, check_size, exact_f64},
};
use crate::{Warning, literal};
use std::rc::Rc;

/// A module an expression can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Module {
    /// `xacro`, whose members this crate implements are `arg`,
    /// `abs_filename`, `load_yaml`, `dotify`, `message`, `warning`, `error`,
    /// `fatal`, `print_location` and `tokenize`.
    Xacro,
    /// `python`, whose members this crate implements are `str`, `int` and
    /// `ord`.
    Python,
    /// `math`, with every member but `inf` and `nan`.
    Math,
}

impl Module {
    /// The member `name` of the module.
    ///
    /// # Errors
    ///
    /// [`ExprError::Unsupported`] for every name but those the module's
    /// variant lists.
    pub(crate) fn member(
        self,
        name: &str,
    ) -> Result<Value, ExprError> {
        let builtin = match (self, name) {
            (Self::Xacro, "arg") => Builtin::Arg,
            (Self::Xacro, "abs_filename") => Builtin::AbsFilename,
            (Self::Xacro, "load_yaml") => Builtin::LoadYaml,
            (Self::Xacro, "dotify") => Builtin::Dotify,
            (Self::Xacro, "message") => Builtin::Message,
            (Self::Xacro, "warning") => Builtin::Warning,
            (Self::Xacro, "error") => Builtin::Error,
            (Self::Xacro, "fatal") => Builtin::Fatal,
            (Self::Xacro, "print_location") => Builtin::PrintLocation,
            (Self::Xacro, "tokenize") => Builtin::Tokenize,
            (Self::Python, "str") => Builtin::Str,
            (Self::Python, "int") => Builtin::Int,
            (Self::Python, "ord") => Builtin::Ord,
            (Self::Math, _) => {
                return math::member(name).ok_or_else(|| ExprError::Unsupported {
                    construct: format!("name math.{name}"),
                });
            }
            (Self::Xacro, _) => return Err(unsupported_member("xacro", name)),
            (Self::Python, _) => return Err(unsupported_member("python", name)),
        };
        Ok(Value::Builtin(builtin))
    }
}

/// The error of reading the member `name` of the module `module`, which
/// this crate does not implement.
fn unsupported_member(
    module: &str,
    name: &str,
) -> ExprError {
    ExprError::Unsupported {
        construct: format!("name {module}.{name}"),
    }
}

/// A function an expression can call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Builtin {
    /// `len(x)`: the length of a string, list, tuple or dict.
    Len,
    /// `dict(k=v, …)`: a dict of the keyword arguments.
    Dict,
    /// `str(x)`, also `python.str`: the text of `x`.
    Str,
    /// `int(x)`, also `python.int`: `x` as an int.
    Int,
    /// `float(x)`: `x` as a float.
    Float,
    /// `round(x[, n])`: `x` rounded half to even, `n` by position only.
    Round,
    /// `python.ord(c)`: the code point of a one-character string.
    Ord,
    /// A function of the `math` module.
    Math(Function),
    /// `xacro.arg(name)`: the text of the argument `name`.
    Arg,
    /// `xacro.abs_filename(spec)`: `spec` resolved against the directory of
    /// the file being expanded.
    AbsFilename,
    /// `xacro.load_yaml(spec)`: the value of the YAML file `spec` names.
    LoadYaml,
    /// `load_yaml(spec)`, deprecated: [`Builtin::LoadYaml`] after a
    /// [`Warning::DeprecatedCall`].
    DeprecatedLoadYaml,
    /// `xacro.dotify(d)`: the dict `d`, dotted.
    Dotify,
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
    /// `xacro.tokenize(s, sep=',; ', skip_empty=True)`: the pieces of `s`
    /// between separator characters.
    Tokenize,
}

impl Builtin {
    /// The function's name as an expression writes it.
    fn name(self) -> &'static str {
        match self {
            Self::Len => "len",
            Self::Dict => "dict",
            Self::Str => "str",
            Self::Int => "int",
            Self::Float => "float",
            Self::Round => "round",
            Self::Ord => "python.ord",
            Self::Math(function) => function.name(),
            Self::Arg => "xacro.arg",
            Self::AbsFilename => "xacro.abs_filename",
            Self::LoadYaml => "xacro.load_yaml",
            Self::DeprecatedLoadYaml => "load_yaml",
            Self::Dotify => "xacro.dotify",
            Self::Message => "xacro.message",
            Self::Warning => "xacro.warning",
            Self::Error => "xacro.error",
            Self::Fatal => "xacro.fatal",
            Self::PrintLocation => "xacro.print_location",
            Self::Tokenize => "xacro.tokenize",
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
        (Value::Dict(dict, _), "get") => Method::Get(Rc::clone(dict)),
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
/// `str.split`, `xacro.tokenize`, the `print_location` keyword of
/// `xacro.message`, `xacro.warning`, `xacro.error` and
/// `xacro.print_location`, and the `math` functions [`math::call`] names
/// take keyword arguments.
///
/// `len(x)` is the number of characters of a string or elements of a list,
/// tuple or dict. `dict(k=v, …)` is a dict of its keyword arguments, keys
/// being their names, in order.
///
/// `str(x)` (also `python.str`) is the text of `x` as output writes it,
/// `str()` the empty string. `int(x)` (also `python.int`) is an int
/// itself, a bool 0 or 1, a float truncated towards zero, and a string as
/// [`literal::int_text`] reads it; `float(x)` is a number as a float,
/// exactly, and a string as [`literal::float_text`] reads it; `int()` and
/// `float()` are zero. `round(x)` is the int nearest the float `x`, an
/// exact half going to the even one; `round(x, n)` with `n` from 0 is the
/// float nearest to `x` written with `n` decimals, again ties to even; an
/// int or bool `x` is the int itself either way. `python.ord(c)` is the
/// code point of the one-character string `c`. The functions of `math` are
/// those of [`math::call`].
///
/// `xacro.arg(name)` is the argument's value as a string, unconverted,
/// which [`Env::arg`] reads and marks used; `xacro.abs_filename(spec)` is
/// the path text [`Env::abs_filename`] resolves; `xacro.load_yaml(spec)`
/// is the value [`Env::load_yaml`] loads, and the deprecated bare
/// `load_yaml(spec)` first reports [`Warning::DeprecatedCall`] through
/// [`Env::report`]. `xacro.dotify(d)` is the dict `d`, dotted (see
/// [`Value::dotted`]). `xacro.message`,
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
/// `xacro.tokenize(s, sep=',; ', skip_empty=True)` is the list of the
/// pieces of the string `s` between any two characters of the string
/// `sep`, without the empty ones if the truth of `skip_empty` holds.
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
/// `default`. Each string, list or dict a method, `str`, `dict` or
/// `xacro.tokenize` builds, and the text a split or tokenize reads, is
/// accounted for with [`Env::produced`].
///
/// # Errors
///
/// - [`ExprError::UserError`] carrying the text for `xacro.error` and
///   [`ExprError::Fatal`] for `xacro.fatal`, which stop the expansion;
/// - [`ExprError::TypeMismatch`] when `callee` is not a function or a
///   method, for a wrong number of arguments, a keyword argument the
///   function does not take, an argument given both by position and by
///   keyword, an argument of a type the function does not take (`len` of
///   an int, a non-string `xacro.arg`, a non-dict `xacro.dotify`, an int
///   `sep`, a bool `maxsplit`, a float `ndigits`, …), a string that `int`
///   or `float` does not read, and an unhashable key of `dict.get`;
/// - [`ExprError::Unsupported`] for a positional argument of `dict`, the
///   base argument of `int`, a negative `ndigits` of `round`, a `sep` of
///   `xacro.tokenize` that is empty or holds one of `\ ] [ ^ -` (which
///   upstream xacro reads as a regular expression), the start and end
///   arguments of `str.startswith`, and the keyword arguments `file`,
///   `alt_text` and `color` of the message functions;
/// - [`ExprError::Domain`] for an empty `sep` of `str.split`;
/// - [`ExprError::Overflow`] for an int result beyond `i64` and a float
///   result from an int beyond ±2⁵³;
/// - [`ExprError::UnrepresentableLiteral`] for a string that `float` reads
///   as a value that is not finite (`'inf'`, `'nan'`, `'1e400'`);
/// - [`ExprError::SequenceLimit`] for a split or tokenize into more than
///   [`MAX_SEQUENCE_LEN`] pieces, and [`ExprError::SizeLimit`] for a
///   lowercase string beyond [`MAX_STRING_BYTES`](super::MAX_STRING_BYTES);
/// - those of [`math::call`] for a function of `math`;
/// - the errors of writing an argument as text, and those of [`Env::arg`],
///   [`Env::abs_filename`], [`Env::load_yaml`], [`Env::report`] and
///   [`Env::produced`] as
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
            let dict = Dict::new(entries, &mut || step(env))?;
            account(env, Value::Dict(Rc::new(dict), false))
        }
        Builtin::Str => {
            no_keywords(name, keywords)?;
            match args {
                [] => Ok(Value::Str("".into())),
                [value] => account(env, Value::Str(text(value)?.into())),
                _ => Err(arity(name, args, "at most 1")),
            }
        }
        Builtin::Int | Builtin::Float | Builtin::Round | Builtin::Ord => {
            no_keywords(name, keywords)?;
            conversion(builtin, args)
        }
        Builtin::Math(function) => math::call(function, args, keywords),
        Builtin::Tokenize => tokenize(args, keywords, env),
        Builtin::Arg | Builtin::AbsFilename => {
            no_keywords(name, keywords)?;
            path_or_arg(builtin, args, env)
        }
        Builtin::LoadYaml | Builtin::DeprecatedLoadYaml => load_yaml(builtin, args, keywords, env),
        Builtin::Dotify => {
            no_keywords(name, keywords)?;
            match args {
                [dict @ Value::Dict(..)] => Ok(dict.clone().dotted()),
                [other] => Err(argument_type(name, other)),
                _ => Err(arity(name, args, "1")),
            }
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

/// `int`, `float`, `round` or `python.ord` of `args`, as [`call`]
/// describes.
fn conversion(
    builtin: Builtin,
    args: &[Value],
) -> Result<Value, ExprError> {
    let name = builtin.name();
    match (builtin, args) {
        (Builtin::Int, []) => Ok(Value::Int(0)),
        (Builtin::Int, [value]) => int(value),
        (Builtin::Int, [_, _]) => Err(ExprError::Unsupported {
            construct: "base argument of int".into(),
        }),
        (Builtin::Float, []) => Finite::new(0.0)
            .map(Value::Float)
            .ok_or(ExprError::Overflow),
        (Builtin::Float, [value]) => float(value),
        (Builtin::Round, [value] | [value, Value::None]) => round(value),
        (Builtin::Round, [value, digits]) => round_to(value, digits),
        (Builtin::Ord, [Value::Str(text)]) => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Ok(Value::Int(i64::from(u32::from(c)))),
                _ => Err(ExprError::TypeMismatch {
                    detail: format!("{name} on a str of {} characters", text.chars().count()),
                }),
            }
        }
        (Builtin::Ord, [value]) => Err(argument_type(name, value)),
        (Builtin::Round, _) => Err(arity(name, args, "1 or 2")),
        (Builtin::Int, _) => Err(arity(name, args, "at most 2")),
        (Builtin::Float, _) => Err(arity(name, args, "at most 1")),
        _ => Err(arity(name, args, "1")),
    }
}

/// `int(value)`, as [`call`] describes.
fn int(value: &Value) -> Result<Value, ExprError> {
    match value {
        Value::Int(_) => Ok(value.clone()),
        Value::Bool(b) => Ok(Value::Int(i64::from(*b))),
        Value::Float(x) => math::to_int(x.get()).map(Value::Int),
        Value::Str(text) => match literal::int_text(text) {
            Some(n) => n.map(Value::Int),
            None => Err(unreadable("int", text)),
        },
        _ => Err(argument_type("int", value)),
    }
}

/// `float(value)`, as [`call`] describes.
fn float(value: &Value) -> Result<Value, ExprError> {
    let x = match value {
        Value::Float(_) => return Ok(value.clone()),
        Value::Int(n) => exact_f64(*n)?,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Str(text) => {
            return match literal::float_text(text) {
                Some(x) => x.map(Value::Float),
                None => Err(unreadable("float", text)),
            };
        }
        _ => return Err(argument_type("float", value)),
    };
    Finite::new(x).map(Value::Float).ok_or(ExprError::Overflow)
}

/// The error of the conversion `name` of `text`, which it does not read
/// as a number.
fn unreadable(
    name: &str,
    text: &str,
) -> ExprError {
    // A string of up to 16 MiB is not repeated in full.
    let shown: String = text.chars().take(40).collect();
    let shown = repr(&Value::Str(shown.into())).unwrap_or_default();
    ExprError::TypeMismatch {
        detail: format!("{name} on str {shown}, which is not a decimal number"),
    }
}

/// `round(value)`: the int nearest to a float, ties to even; an int or
/// bool as an int.
fn round(value: &Value) -> Result<Value, ExprError> {
    match value {
        Value::Float(x) => math::to_int(x.get().round_ties_even()).map(Value::Int),
        _ => int_of_integer("round", value).map(Value::Int),
    }
}

/// `round(value, digits)` for a non-negative `digits`: the float nearest
/// to a float written with `digits` decimals, ties to even; an int or bool
/// as an int.
fn round_to(
    value: &Value,
    digits: &Value,
) -> Result<Value, ExprError> {
    let digits = int_of_integer("round", digits)?;
    if digits < 0 {
        return Err(ExprError::Unsupported {
            construct: "negative ndigits of round".into(),
        });
    }
    let Value::Float(x) = value else {
        return int_of_integer("round", value).map(Value::Int);
    };
    // Rust writes the decimal expansion correctly rounded, ties to even.
    // From 324 decimals on, the written number is within half the
    // smallest float spacing of `x` and reads back as `x`.
    let digits = usize::try_from(digits.min(324)).map_err(|_| ExprError::Overflow)?;
    let written = format!("{:.digits$}", x.get());
    written
        .parse()
        .ok()
        .and_then(Finite::new)
        .map(Value::Float)
        .ok_or(ExprError::Overflow)
}

/// The int or bool `value` as an int, for the function `name`.
fn int_of_integer(
    name: &str,
    value: &Value,
) -> Result<i64, ExprError> {
    match value {
        Value::Int(n) => Ok(*n),
        Value::Bool(b) => Ok(i64::from(*b)),
        _ => Err(argument_type(name, value)),
    }
}

/// `xacro.tokenize(s, sep=',; ', skip_empty=True)`, as [`call`]
/// describes.
fn tokenize(
    args: &[Value],
    keywords: &[(&str, Value)],
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    const NAME: &str = "xacro.tokenize";
    let [sep, skip_empty] = keyword_values(NAME, keywords, ["sep", "skip_empty"])?;
    let (text, sep, skip_empty) = match args {
        [text] => (text, sep, skip_empty),
        [text, by_position] => (text, once(NAME, "sep", by_position, sep)?, skip_empty),
        [text, sep_by_position, skip_by_position] => (
            text,
            once(NAME, "sep", sep_by_position, sep)?,
            once(NAME, "skip_empty", skip_by_position, skip_empty)?,
        ),
        _ => return Err(arity(NAME, args, "1 to 3")),
    };
    let Value::Str(text) = text else {
        return Err(argument_type(NAME, text));
    };
    let sep = match sep {
        None => ",; ",
        Some(Value::Str(sep)) => sep,
        Some(other) => return Err(argument_type(NAME, other)),
    };
    if sep.is_empty() || sep.contains(['\\', ']', '[', '^', '-']) {
        return Err(ExprError::Unsupported {
            construct: format!("separator {} of {NAME}", repr(&Value::Str(sep.into()))?),
        });
    }
    let skip_empty = match skip_empty {
        None => true,
        Some(value) => value.truth()?,
    };
    // One piece more than a list may hold is enough to fail.
    let items = text
        .split(|c| sep.contains(c))
        .filter(|piece| !skip_empty || !piece.is_empty())
        .take(MAX_SEQUENCE_LEN + 1)
        .map(|piece| Value::Str(piece.into()))
        .collect();
    if let Err(error) = env.produced(text.len()) {
        return Err(ExprError::Resolve(Box::new(error)));
    }
    account(env, Value::List(Rc::new(Seq::new(items)?), false))
}

/// The argument `param` of the function `name`, given by position as
/// `by_position` and perhaps by keyword as `by_keyword`.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] when it is given both ways.
fn once<'v>(
    name: &str,
    param: &str,
    by_position: &'v Value,
    by_keyword: Option<&'v Value>,
) -> Result<Option<&'v Value>, ExprError> {
    match by_keyword {
        None => Ok(Some(by_position)),
        Some(_) => Err(ExprError::TypeMismatch {
            detail: format!("{name} with argument {param} given twice"),
        }),
    }
}

/// `len(value)`, as [`call`] describes.
fn len(value: &Value) -> Result<Value, ExprError> {
    let len = match value {
        Value::Str(text) => text.chars().count(),
        Value::List(seq, _) | Value::Tuple(seq) => seq.items().len(),
        Value::Dict(dict, _) => dict.entries().len(),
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

/// `xacro.load_yaml(spec)` or the deprecated `load_yaml(spec)`, as [`call`]
/// describes.
fn load_yaml(
    builtin: Builtin,
    args: &[Value],
    keywords: &[(&str, Value)],
    env: &mut dyn Env,
) -> Result<Value, ExprError> {
    let name = builtin.name();
    if builtin == Builtin::DeprecatedLoadYaml {
        report(env, Warning::DeprecatedCall { name: name.into() })?;
    }
    no_keywords(name, keywords)?;
    match args {
        [Value::Str(spec)] => env
            .load_yaml(spec)
            .map_err(|error| ExprError::Resolve(Box::new(error))),
        [other] => Err(argument_type(name, other)),
        _ => Err(arity(name, args, "1")),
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
                [key] => Ok(dict
                    .get(key, &mut || step(env))?
                    .cloned()
                    .unwrap_or(Value::None)),
                [key, default] => Ok(dict.get(key, &mut || step(env))?.unwrap_or(default).clone()),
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
    Ok(Value::List(Rc::new(Seq::new(items)?), false))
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
pub(super) fn arity(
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
pub(super) fn argument_type(
    name: &str,
    value: &Value,
) -> ExprError {
    ExprError::TypeMismatch {
        detail: format!("{name} on {}", value.type_name()),
    }
}

/// [`ExprError::TypeMismatch`] for the first of `keywords`, none of which
/// the function `name` takes.
pub(super) fn no_keywords(
    name: &str,
    keywords: &[(&str, Value)],
) -> Result<(), ExprError> {
    match keywords.first() {
        Some((keyword, _)) => Err(unexpected_keyword(name, keyword)),
        None => Ok(()),
    }
}

/// The values of the keyword arguments `keywords` of the function `name`,
/// each in the slot of its name among `names`, the keyword arguments the
/// function takes.
///
/// # Errors
///
/// [`ExprError::TypeMismatch`] for a keyword argument not among `names`.
pub(super) fn keyword_values<'v, const N: usize>(
    name: &str,
    keywords: &'v [(&str, Value)],
    names: [&str; N],
) -> Result<[Option<&'v Value>; N], ExprError> {
    let mut values = [None; N];
    for (keyword, value) in keywords {
        let slot = names
            .iter()
            .position(|known| known == keyword)
            .and_then(|index| values.get_mut(index));
        match slot {
            Some(slot) => *slot = Some(value),
            None => return Err(unexpected_keyword(name, keyword)),
        }
    }
    Ok(values)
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

/// Resolves the global `name`: `xacro`, `python` and `math` are the
/// modules of [`Module`]; `len`, `dict`, `str`, `int`, `float`, `round` and
/// the deprecated `load_yaml` the functions of [`Builtin`]; and every
/// member of `math` (see [`math::member`]) is also a bare name.
///
/// # Errors
///
/// [`ExprError::Unsupported`] for any other name in [`UPSTREAM_GLOBALS`],
/// `inf` and `nan` among them, and [`ExprError::UndefinedName`] for a name
/// not in it.
pub(crate) fn lookup(name: &str) -> Result<Value, ExprError> {
    let builtin = match name {
        "xacro" => return Ok(Value::Module(Module::Xacro)),
        "python" => return Ok(Value::Module(Module::Python)),
        "math" => return Ok(Value::Module(Module::Math)),
        "len" => Builtin::Len,
        "dict" => Builtin::Dict,
        "str" => Builtin::Str,
        "int" => Builtin::Int,
        "float" => Builtin::Float,
        "round" => Builtin::Round,
        "load_yaml" => Builtin::DeprecatedLoadYaml,
        _ => {
            return match math::member(name) {
                Some(value) => Ok(value),
                None if is_upstream_global(name) => Err(ExprError::Unsupported {
                    construct: format!("name {name}"),
                }),
                None => Err(ExprError::UndefinedName { name: name.into() }),
            };
        }
    };
    Ok(Value::Builtin(builtin))
}

#[cfg(test)]
mod tests;
