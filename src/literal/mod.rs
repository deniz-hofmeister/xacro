//! Coercion of stored text to numbers and bools, and the truth value of a
//! condition.

use crate::expr::{ExprError, Finite, Value};

/// The value `text` stands for when a property or argument stores it.
///
/// The rules apply in order:
/// 1. text of at least two characters between single quotes is the string
///    inside them, without unescaping;
/// 2. text containing `_` stays a string;
/// 3. text that, without its surrounding ASCII whitespace (space, `\t`,
///    `\n`, `\r`, `\x0b`, `\x0c` and `\x1c` to `\x1f`, as Python strips),
///    is an optionally signed run of ASCII digits is an int;
/// 4. text that, without that whitespace, is an optionally signed decimal
///    float (`1.5`, `.5`, `1.`, `1e3`, `2.5E-3`) is a float;
/// 5. `true`, `True`, `false` and `False` are bools;
/// 6. anything else stays a string, `None` included.
///
/// # Errors
///
/// - [`ExprError::AmbiguousLiteral`] for an int or float whose integer
///   digits have a leading zero (`007`, `00`, `00.5`): Python's `int()`
///   reads `007` as decimal 7 where a Python int literal is a syntax
///   error, and the rule rejects every leading zero alike, even in `00`
///   and floats, which a Python literal reads as `int()` and `float()` do;
///   and for otherwise numeric text holding
///   non-ASCII digits or whitespace, which Python reads by Unicode rules
///   this crate does not reproduce. The second check over-approximates:
///   any non-ASCII numeric or whitespace character in text that would be a
///   number were it an ASCII digit or space is an error;
/// - [`ExprError::UnrepresentableLiteral`] for an int beyond `i64`, and for
///   a float spelling that is not finite (`inf`, `nan`, `1e400`).
pub(crate) fn coerce(text: &str) -> Result<Value, ExprError> {
    if let Some(inner) = text
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        return Ok(Value::Str(inner.into()));
    }
    if text.contains('_') {
        return Ok(Value::Str(text.into()));
    }
    let trimmed = trim(text);
    if let Some(digits) = int_spelling(trimmed) {
        return int(trimmed, digits).map(Value::Int);
    }
    if let Some(integer_part) = float_spelling(trimmed) {
        return float(trimmed, integer_part);
    }
    if !trimmed.is_ascii() && looks_numeric(trimmed) {
        return Err(ExprError::AmbiguousLiteral {
            value: trimmed.into(),
        });
    }
    Ok(match text {
        "true" | "True" => Value::Bool(true),
        "false" | "False" => Value::Bool(false),
        _ => Value::Str(text.into()),
    })
}

/// `value` coerced as [`coerce`] does if it is a string, else unchanged.
///
/// # Errors
///
/// Those of [`coerce`].
pub(crate) fn coerce_value(value: Value) -> Result<Value, ExprError> {
    match value {
        Value::Str(text) => coerce(&text),
        other => Ok(other),
    }
}

/// The truth value of a condition that evaluated to `value`.
///
/// A bool is itself and an int is true unless zero. A string is true for
/// `true` and `True`, false for `false` and `False`, and otherwise read as an
/// int by the rules of [`coerce`] (`"1"`, `" 0 "`), true unless zero.
///
/// # Errors
///
/// [`ExprError::NotBoolean`] for a string that is none of these (`"1.0"`,
/// `"yes"`, `""`) and for every other value, floats included; for a string
/// that is an int spelling, the errors of [`coerce`].
pub(crate) fn boolean(value: &Value) -> Result<bool, ExprError> {
    match value {
        Value::Bool(truth) => Ok(*truth),
        Value::Int(n) => Ok(*n != 0),
        Value::Str(text) => match &**text {
            "true" | "True" => Ok(true),
            "false" | "False" => Ok(false),
            _ => {
                let trimmed = trim(text);
                match int_spelling(trimmed) {
                    Some(digits) => int(trimmed, digits).map(|n| n != 0),
                    None => Err(ExprError::NotBoolean {
                        value: text.to_string(),
                    }),
                }
            }
        },
        Value::None => Err(ExprError::NotBoolean {
            value: "None".into(),
        }),
        Value::Namespace(_) | Value::Module(_) | Value::Builtin(_) | Value::Method(_) => {
            Err(ExprError::NotBoolean {
                value: value.type_name().into(),
            })
        }
        Value::Float(_) | Value::List(..) | Value::Tuple(_) | Value::Dict(..) => {
            Err(ExprError::NotBoolean {
                value: crate::expr::text(value)?,
            })
        }
    }
}

/// The int Python's `int(text)` reads: an optionally signed run of ASCII
/// digits, leading zeros allowed, with single underscores between digits
/// and surrounding ASCII whitespace as [`coerce`] strips it; `None` for any
/// other text, non-ASCII digits and whitespace included.
///
/// # Errors
///
/// [`ExprError::Overflow`] for an int beyond `i64`.
pub(crate) fn int_text(text: &str) -> Option<Result<i64, ExprError>> {
    let digits = without_underscores(trim(text))?;
    int_spelling(&digits)?;
    Some(digits.parse().map_err(|_| ExprError::Overflow))
}

/// The float Python's `float(text)` reads: a decimal float as [`coerce`]
/// reads one, leading zeros allowed, with single underscores between
/// digits; `None` for any other text.
///
/// # Errors
///
/// [`ExprError::UnrepresentableLiteral`] for a spelling that is not finite
/// (`inf`, `nan`, `1e400`).
pub(crate) fn float_text(text: &str) -> Option<Result<Finite, ExprError>> {
    let trimmed = trim(text);
    let spelling = without_underscores(trimmed)?;
    float_spelling(&spelling)?;
    Some(spelling.parse().ok().and_then(Finite::new).ok_or_else(|| {
        ExprError::UnrepresentableLiteral {
            value: trimmed.into(),
        }
    }))
}

/// `text` without its underscores, if each stands between two ASCII
/// digits.
fn without_underscores(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let separates_digits = |at: usize| {
        let digit = |index: Option<usize>| {
            index
                .and_then(|index| bytes.get(index))
                .is_some_and(u8::is_ascii_digit)
        };
        digit(at.checked_sub(1)) && digit(at.checked_add(1))
    };
    text.match_indices('_')
        .all(|(at, _)| separates_digits(at))
        .then(|| text.replace('_', ""))
}

/// `text` without the ASCII whitespace Python's `int()` and `float()` strip:
/// space, tab, line feed, carriage return, vertical tab, form feed and the
/// four separators `\x1c` to `\x1f`.
fn trim(text: &str) -> &str {
    text.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b'..='\x0c' | '\x1c'..='\x1f'))
}

/// The digits of `text` if it is an optional sign followed by one or more
/// ASCII digits.
fn int_spelling(text: &str) -> Option<&str> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

/// [`ExprError::AmbiguousLiteral`] for `literal` if `digits`, the integer
/// digits of a number, have a leading zero.
fn check_leading_zero(
    literal: &str,
    digits: &str,
) -> Result<(), ExprError> {
    let mut bytes = digits.bytes();
    match (bytes.next(), bytes.next()) {
        (Some(b'0'), Some(next)) if next.is_ascii_digit() => Err(ExprError::AmbiguousLiteral {
            value: literal.into(),
        }),
        _ => Ok(()),
    }
}

/// The int spelled by `literal`, whose digits are `digits`.
fn int(
    literal: &str,
    digits: &str,
) -> Result<i64, ExprError> {
    check_leading_zero(literal, digits)?;
    literal
        .parse()
        .map_err(|_| ExprError::UnrepresentableLiteral {
            value: literal.into(),
        })
}

/// The integer-part digits of `text`, possibly empty, if it is a decimal
/// float spelling or one of `inf`, `infinity` and `nan` in any case, each
/// with an optional sign.
///
/// A decimal float spelling is digits with an optional `.` and fraction, or
/// `.` and a fraction, followed by an optional exponent `e` or `E` with an
/// optional sign and digits.
fn float_spelling(text: &str) -> Option<&str> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if ["inf", "infinity", "nan"]
        .iter()
        .any(|word| unsigned.eq_ignore_ascii_case(word))
    {
        return Some("");
    }
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let integer_len = digits(unsigned);
    let (integer_part, rest) = unsigned.split_at(integer_len);
    let (fraction_len, rest) = match rest.strip_prefix('.') {
        Some(fraction) => {
            let len = digits(fraction);
            (len, fraction.get(len..)?)
        }
        None => (0, rest),
    };
    if integer_len + fraction_len == 0 {
        return None;
    }
    let complete = match rest.strip_prefix(['e', 'E']) {
        Some(exponent) => int_spelling(exponent).is_some(),
        None => rest.is_empty(),
    };
    complete.then_some(integer_part)
}

/// The float spelled by `literal`, whose integer-part digits are
/// `integer_part`.
fn float(
    literal: &str,
    integer_part: &str,
) -> Result<Value, ExprError> {
    check_leading_zero(literal, integer_part)?;
    literal
        .parse()
        .ok()
        .and_then(Finite::new)
        .map(Value::Float)
        .ok_or_else(|| ExprError::UnrepresentableLiteral {
            value: literal.into(),
        })
}

/// Whether `text` would be an int or float spelling if every non-ASCII
/// whitespace character were a space and every non-ASCII numeric character
/// a digit.
fn looks_numeric(text: &str) -> bool {
    let ascii: String = text
        .chars()
        .map(|c| match c {
            c if c.is_ascii() => c,
            c if c.is_whitespace() => ' ',
            c if c.is_numeric() => '0',
            c => c,
        })
        .collect();
    let trimmed = trim(&ascii);
    int_spelling(trimmed).is_some() || float_spelling(trimmed).is_some()
}

#[cfg(test)]
mod tests;
