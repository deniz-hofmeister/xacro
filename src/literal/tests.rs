//! Tests of literal coercion and of condition truth values. Expected values
//! follow Python's documented `int()` and `float()` grammars and the
//! crate's stricter rules.

use super::{boolean, coerce, coerce_value};
use crate::expr::{ExprError, Finite, Value, text};

fn int(n: i64) -> Value {
    Value::Int(n)
}

fn float(x: f64) -> Value {
    Value::Float(Finite::new(x).unwrap())
}

fn string(s: &str) -> Value {
    Value::Str(s.into())
}

fn ambiguous(value: &str) -> ExprError {
    ExprError::AmbiguousLiteral {
        value: value.into(),
    }
}

fn unrepresentable(value: &str) -> ExprError {
    ExprError::UnrepresentableLiteral {
        value: value.into(),
    }
}

#[test]
fn quoted_text_is_the_string_inside_without_unescaping() {
    assert_eq!(coerce("'x'"), Ok(string("x")));
    assert_eq!(coerce("'1'"), Ok(string("1")));
    assert_eq!(coerce("''"), Ok(string("")));
    assert_eq!(coerce(r"'a\nb'"), Ok(string(r"a\nb")));
    assert_eq!(coerce("'"), Ok(string("'")));
    assert_eq!(coerce(" 'x' "), Ok(string(" 'x' ")));
}

#[test]
fn text_with_an_underscore_stays_a_string() {
    for source in ["1_000", "1_2_3", "_1", "1e1_0", "true_"] {
        assert_eq!(coerce(source), Ok(string(source)), "{source}");
    }
}

#[test]
fn ints_take_a_sign_and_surrounding_ascii_whitespace() {
    for (source, expected) in [
        ("42", 42),
        (" 42 ", 42),
        ("\t\n+7\r\x0b\x0c", 7),
        ("\x1c\x1d5\x1e\x1f", 5),
        ("-0", 0),
        ("0", 0),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
    ] {
        assert_eq!(coerce(source), Ok(int(expected)), "{source:?}");
    }
}

#[test]
fn a_number_with_a_leading_zero_is_ambiguous() {
    for source in ["007", "-01", "+00", "00.5", "01e3", "007.", " 01 "] {
        assert_eq!(coerce(source), Err(ambiguous(source.trim())), "{source}");
    }
    assert_eq!(coerce("0.5"), Ok(float(0.5)));
    assert_eq!(coerce("0e3"), Ok(float(0.0)));
}

#[test]
fn an_int_beyond_64_bits_is_unrepresentable() {
    for source in [
        "9223372036854775808",
        "-9223372036854775809",
        "1".repeat(40).as_str(),
    ] {
        assert_eq!(coerce(source), Err(unrepresentable(source)), "{source}");
    }
}

#[test]
fn floats_are_read_and_respelled_by_their_repr() {
    for (source, expected) in [
        ("1.50", "1.5"),
        ("1e3", "1000.0"),
        ("0.000041", "4.1e-05"),
        (".5", "0.5"),
        ("5.", "5.0"),
        ("-2.5E-3", "-0.0025"),
        ("+1.e2", "100.0"),
        (" 2.1 ", "2.1"),
        ("\x1f2.1\x1c", "2.1"),
        ("1e-400", "0.0"),
        ("-0.0", "-0.0"),
    ] {
        let value = coerce(source).unwrap();
        assert!(matches!(value, Value::Float(_)), "{source}");
        assert_eq!(text(&value).unwrap(), expected, "{source}");
    }
}

#[test]
fn non_finite_floats_are_unrepresentable() {
    for source in [
        "nan", "NaN", "-nan", "inf", "-inf", "+Inf", "Infinity", "infinity", "1e400", "-1e309",
    ] {
        assert_eq!(coerce(source), Err(unrepresentable(source)), "{source}");
    }
}

#[test]
fn non_ascii_digits_and_whitespace_in_numeric_text_are_ambiguous() {
    for source in [
        "\u{661}\u{662}",
        "\u{3000}12",
        "12\u{a0}",
        "1\u{ff10}",
        "\u{661}.5",
        "1e\u{662}",
        "\u{bd}",
    ] {
        assert_eq!(coerce(source), Err(ambiguous(source)), "{source}");
    }
    for source in ["🍔", "π", "1 π", "\u{661} 2"] {
        assert_eq!(coerce(source), Ok(string(source)), "{source}");
    }
}

#[test]
fn the_four_bool_words_are_bools() {
    assert_eq!(coerce("true"), Ok(Value::Bool(true)));
    assert_eq!(coerce("True"), Ok(Value::Bool(true)));
    assert_eq!(coerce("false"), Ok(Value::Bool(false)));
    assert_eq!(coerce("False"), Ok(Value::Bool(false)));
    for source in ["TRUE", " true", "yes", "on"] {
        assert_eq!(coerce(source), Ok(string(source)), "{source}");
    }
}

#[test]
fn other_text_stays_a_string() {
    for source in [
        "None",
        "",
        " ",
        "5 -2",
        "1 2",
        "[0, 1+1, 2]",
        "1+1",
        "e3",
        ".",
        "+",
        "1e",
        "1e+",
        "0x10",
        "1.2.3",
        "--1",
        "abc",
    ] {
        assert_eq!(coerce(source), Ok(string(source)), "{source:?}");
    }
}

#[test]
fn only_strings_are_coerced_as_values() {
    assert_eq!(coerce_value(string("2")), Ok(int(2)));
    assert_eq!(coerce_value(int(2)), Ok(int(2)));
    assert_eq!(coerce_value(Value::Bool(true)), Ok(Value::Bool(true)));
    assert_eq!(coerce_value(Value::None), Ok(Value::None));
    assert_eq!(coerce_value(string("007")), Err(ambiguous("007")));
}

#[test]
fn a_string_condition_is_a_bool_word_or_an_int() {
    for (source, expected) in [
        ("true", true),
        ("True", true),
        ("false", false),
        ("False", false),
        ("1", true),
        ("0", false),
        (" 1 ", true),
        ("\x1c0\x1f", false),
        ("-3", true),
        ("+0", false),
    ] {
        assert_eq!(boolean(&string(source)), Ok(expected), "{source}");
    }
    for source in ["1.0", "0.0", "yes", "", " ", "TRUE", "1e0", "None"] {
        assert_eq!(
            boolean(&string(source)),
            Err(ExprError::NotBoolean {
                value: source.into()
            }),
            "{source:?}"
        );
    }
    assert_eq!(boolean(&string("01")), Err(ambiguous("01")));
}

#[test]
fn bool_and_int_conditions_are_their_truth_and_others_are_not_boolean() {
    assert_eq!(boolean(&Value::Bool(true)), Ok(true));
    assert_eq!(boolean(&Value::Bool(false)), Ok(false));
    assert_eq!(boolean(&int(2)), Ok(true));
    assert_eq!(boolean(&int(0)), Ok(false));
    assert_eq!(
        boolean(&float(1.0)),
        Err(ExprError::NotBoolean {
            value: "1.0".into()
        })
    );
    assert_eq!(
        boolean(&Value::None),
        Err(ExprError::NotBoolean {
            value: "NoneType".into()
        })
    );
}

/// A fixed-seed xorshift generator: the same cases on every run and host.
struct Sweep(u64);

impl Sweep {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// One of `choices`.
    fn pick<'a>(
        &mut self,
        choices: &[&'a str],
    ) -> &'a str {
        let len = u64::try_from(choices.len()).unwrap();
        choices[usize::try_from(self.next() % len).unwrap()]
    }

    /// Up to `max` random ASCII digits.
    fn digits(
        &mut self,
        max: u64,
    ) -> String {
        let len = self.next() % (max + 1);
        (0..len)
            .map(|_| char::from(b'0' + u8::try_from(self.next() % 10).unwrap()))
            .collect()
    }
}

/// Spellings assembled from the pieces of Python's `int()` and `float()`
/// grammars are classified by the pieces they were built from: every
/// well-formed spelling is accepted with the value Rust's correctly rounded
/// parser gives (Python's `float()` rounds correctly too), and every
/// malformed one stays a string. 100,000 cases.
#[test]
fn sweep_of_ascii_number_spellings() {
    let mut sweep = Sweep(0x9e37_79b9_7f4a_7c15);
    for _ in 0..100_000 {
        let space = sweep.pick(&["", " ", "\t", "\n ", "\r\n"]);
        let sign = sweep.pick(&["", "+", "-"]);
        let integer = sweep.digits(25);
        let dot = sweep.pick(&["", "."]);
        // Digits after no dot, or after no `e`, would merge into the digits
        // before them.
        let fraction = if dot.is_empty() {
            String::new()
        } else {
            sweep.digits(4)
        };
        let e = sweep.pick(&["", "e", "E"]);
        let exponent_sign = sweep.pick(&["", "+", "-"]);
        let exponent = if e.is_empty() {
            String::new()
        } else {
            sweep.digits(3)
        };
        let source =
            format!("{space}{sign}{integer}{dot}{fraction}{e}{exponent_sign}{exponent}{space}");
        let literal = source.trim();
        let mantissa_ok = !integer.is_empty() || !fraction.is_empty();
        let exponent_ok = if e.is_empty() {
            exponent_sign.is_empty()
        } else {
            !exponent.is_empty()
        };
        let is_int = !integer.is_empty() && dot.is_empty() && e.is_empty() && exponent_ok;
        let is_float = mantissa_ok && exponent_ok;
        let leading_zero = integer.len() > 1 && integer.starts_with('0');
        let result = coerce(&source);
        if !is_int && !is_float {
            assert_eq!(result, Ok(string(&source)), "{source:?}");
        } else if leading_zero {
            assert_eq!(result, Err(ambiguous(literal)), "{source:?}");
        } else if is_int {
            let expected = literal
                .parse::<i64>()
                .map(int)
                .map_err(|_| unrepresentable(literal));
            assert_eq!(result, expected, "{source:?}");
        } else {
            let parsed: f64 = literal.parse().unwrap();
            let expected = Finite::new(parsed)
                .map(Value::Float)
                .ok_or_else(|| unrepresentable(literal));
            assert_eq!(result, expected, "{source:?}");
        }
    }
}
