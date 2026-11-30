//! The text of a value, as Python's `str()` writes it, with bools in
//! lowercase.

use super::{ExprError, value::Value};
use std::fmt::Write as _;

/// The text `value` becomes in output.
///
/// A bool is `true` or `false`, an int is decimal, a float is written as
/// Python's `repr` writes it (see [`float_repr`]), and a string is itself.
///
/// # Errors
///
/// [`ExprError::NotStringifiable`] for `None`, which has no place in a robot
/// description, and for a namespace, a module or a function, whose Python
/// text is a table dump or an object description.
pub(crate) fn text(value: &Value) -> Result<String, ExprError> {
    Ok(match value {
        Value::None | Value::Namespace(_) | Value::Module(_) | Value::Builtin(_) => {
            return Err(ExprError::NotStringifiable {
                type_name: value.type_name(),
            });
        }
        Value::Bool(true) => "true".into(),
        Value::Bool(false) => "false".into(),
        Value::Int(n) => n.to_string(),
        Value::Float(x) => float_repr(x.get()),
        Value::Str(s) => s.to_string(),
    })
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
