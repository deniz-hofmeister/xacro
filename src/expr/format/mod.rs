//! The text of a value, as Python's `str()` writes it, with bools in
//! lowercase.

use super::{ExprError, MAX_STRING_BYTES, value::Value};
use std::fmt::Write as _;

/// The text `value` becomes in output.
///
/// A bool is `true` or `false`, an int is decimal, a float is written as
/// Python's `repr` writes it (see [`float_repr`]), a string is itself, and
/// a list, tuple or dict is written as [`repr`] writes it.
///
/// # Errors
///
/// [`ExprError::NotStringifiable`] for `None`, which has no place in a robot
/// description, and for a namespace, a module, a function or a method,
/// whose Python text is a table dump or an object description; the errors
/// of [`repr`] for a container.
pub(crate) fn text(value: &Value) -> Result<String, ExprError> {
    Ok(match value {
        Value::None
        | Value::Namespace(_)
        | Value::Module(_)
        | Value::Builtin(_)
        | Value::Method(_) => {
            return Err(ExprError::NotStringifiable {
                type_name: value.type_name(),
            });
        }
        Value::Str(s) => s.to_string(),
        Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::List(..)
        | Value::Tuple(_)
        | Value::Dict(..) => repr(value)?,
    })
}

/// `value` as Python's `repr` writes it, with bools in lowercase: `None`,
/// `true`, `false`, numbers as [`text`] writes them, a string quoted (see
/// [`write_str_repr`]), and containers with their elements written so:
/// `[1, 'a']`, `(1,)`, `()`, `{'a': 1}`, dict entries in insertion order.
///
/// # Errors
///
/// [`ExprError::NotStringifiable`] for a namespace, a module, a function
/// or a method at any depth, and [`ExprError::SizeLimit`] for a text
/// beyond [`MAX_STRING_BYTES`].
pub(crate) fn repr(value: &Value) -> Result<String, ExprError> {
    let mut out = String::new();
    write_repr(&mut out, value)?;
    Ok(out)
}

/// Appends `value` as [`repr`] writes it to `out`.
///
/// # Errors
///
/// Those of [`repr`]; the size is checked after each element.
fn write_repr(
    out: &mut String,
    value: &Value,
) -> Result<(), ExprError> {
    match value {
        Value::None => out.push_str("None"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(n) => out.push_str(&n.to_string()),
        Value::Float(x) => out.push_str(&float_repr(x.get())),
        Value::Str(s) => write_str_repr(out, s),
        Value::List(seq, _) => {
            out.push('[');
            write_items(out, seq.items())?;
            out.push(']');
        }
        Value::Tuple(seq) => {
            out.push('(');
            write_items(out, seq.items())?;
            if seq.items().len() == 1 {
                out.push(',');
            }
            out.push(')');
        }
        Value::Dict(dict, _) => {
            out.push('{');
            for (index, (key, value)) in dict.entries().iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_repr(out, key)?;
                out.push_str(": ");
                write_repr(out, value)?;
            }
            out.push('}');
        }
        Value::Namespace(_) | Value::Module(_) | Value::Builtin(_) | Value::Method(_) => {
            return Err(ExprError::NotStringifiable {
                type_name: value.type_name(),
            });
        }
    }
    if out.len() > MAX_STRING_BYTES {
        return Err(ExprError::SizeLimit);
    }
    Ok(())
}

/// Appends `items` as [`repr`] writes them, separated by `, `, to `out`.
fn write_items(
    out: &mut String,
    items: &[Value],
) -> Result<(), ExprError> {
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        write_repr(out, item)?;
    }
    Ok(())
}

/// Appends `text` quoted as Python's `repr` writes a string to `out`: in
/// single quotes unless it contains a single quote and no double quote;
/// backslash, the quote, line feed, carriage return and tab escaped as
/// `\\`, `\'` or `\"`, `\n`, `\r`, `\t`; other control characters and
/// whitespace other than the space as `\xNN`, `\uNNNN` or `\UNNNNNNNN` in
/// lowercase hex; every other character as itself. Python also escapes
/// format, private-use and unassigned characters, which are written as
/// themselves here.
fn write_str_repr(
    out: &mut String,
    text: &str,
) {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ if c == quote => {
                out.push('\\');
                out.push(c);
            }
            _ if c.is_control() || (c.is_whitespace() && c != ' ') => {
                let code = u32::from(c);
                // Writing to a `String` cannot fail.
                let _ = if code < 0x100 {
                    write!(out, "\\x{code:02x}")
                } else if code < 0x1_0000 {
                    write!(out, "\\u{code:04x}")
                } else {
                    write!(out, "\\U{code:08x}")
                };
            }
            _ => out.push(c),
        }
    }
    out.push(quote);
}

/// `x`, finite, as Python's `repr` writes it.
///
/// The digits are the shortest that read back as `x`; among digit strings
/// of that length, the one closest to `x`, an exact tie going to the even
/// last digit. With the decimal point after `decpt` digits, the notation is
/// scientific when `decpt <= -4` or `decpt > 16` (`1e-05`, `1e+16`, with a
/// signed exponent of at least two digits), and fixed with at least one
/// fractional digit otherwise (`0.0001`, `21.0`). Zero keeps its sign.
fn float_repr(x: f64) -> String {
    let magnitude = x.abs();
    // Rust's `{:e}` gives the shortest round-trip digits, but not always the
    // closest string of that length; `{:.p$e}` gives the correctly rounded
    // (ties to even) string of a chosen length.
    let shortest = format!("{magnitude:e}");
    let (digits, exponent) = split_scientific(&shortest);
    let closest = format!("{magnitude:.*e}", digits.len().saturating_sub(1));
    let (digits, exponent) = match closest.parse::<f64>() {
        Ok(read) if read.to_bits() == magnitude.to_bits() => split_scientific(&closest),
        _ => (digits, exponent),
    };
    let decpt = exponent + 1;
    let mut out = String::new();
    if x.is_sign_negative() {
        out.push('-');
    }
    if decpt <= -4 || decpt > 16 {
        let mut chars = digits.chars();
        out.extend(chars.next());
        let rest = chars.as_str();
        if !rest.is_empty() {
            out.push('.');
            out.push_str(rest);
        }
        let sign = if exponent < 0 { '-' } else { '+' };
        // Writing to a `String` cannot fail.
        let _ = write!(out, "e{sign}{:02}", exponent.unsigned_abs());
    } else if decpt <= 0 {
        out.push_str("0.");
        for _ in decpt..0 {
            out.push('0');
        }
        out.push_str(&digits);
    } else {
        let mut written = 0;
        for digit in digits.chars() {
            if written == decpt {
                out.push('.');
            }
            out.push(digit);
            written += 1;
        }
        for _ in written..decpt {
            out.push('0');
        }
        if written <= decpt {
            out.push_str(".0");
        }
    }
    out
}

/// The significant digits and the decimal exponent of a non-negative number
/// written by `{:e}` (`d[.ddd]e[-]x`), the value being `d.ddd × 10^x`.
fn split_scientific(text: &str) -> (String, i64) {
    let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
    let digits = mantissa.chars().filter(char::is_ascii_digit).collect();
    let magnitude = exponent
        .chars()
        .filter_map(|c| c.to_digit(10))
        .fold(0, |value: i64, digit| value * 10 + i64::from(digit));
    let exponent = if exponent.starts_with('-') {
        -magnitude
    } else {
        magnitude
    };
    (digits, exponent)
}

#[cfg(test)]
mod tests;
