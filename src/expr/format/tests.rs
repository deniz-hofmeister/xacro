//! Tests of value text and the float repr. Exact expected texts follow
//! Python's documented `repr` rules; the sweep checks the rules themselves on
//! fixed-seed random and edge values.

use super::{float_repr, text};
use crate::expr::{
    ExprError,
    value::{Finite, Value},
};

#[test]
fn scalars_become_text_with_lowercase_bools() {
    assert_eq!(text(&Value::Bool(true)), Ok("true".into()));
    assert_eq!(text(&Value::Bool(false)), Ok("false".into()));
    assert_eq!(text(&Value::Int(-42)), Ok("-42".into()));
    assert_eq!(
        text(&Value::Float(Finite::new(2.5).unwrap())),
        Ok("2.5".into())
    );
    assert_eq!(text(&Value::Str("a b".into())), Ok("a b".into()));
}

#[test]
fn none_has_no_text() {
    assert_eq!(
        text(&Value::None),
        Err(ExprError::NotStringifiable {
            type_name: "NoneType"
        })
    );
}

#[test]
fn floats_print_as_python_repr() {
    for (value, expected) in [
        (21.0, "21.0"),
        (0.0, "0.0"),
        (-0.0, "-0.0"),
        (1.5, "1.5"),
        (-2.25, "-2.25"),
        (0.1, "0.1"),
        (0.1 + 0.2, "0.30000000000000004"),
        (1.0 + f64::EPSILON, "1.0000000000000002"),
        (1e16, "1e+16"),
        (1e15, "1000000000000000.0"),
        (9_999_999_999_999_998.0, "9999999999999998.0"),
        (123_456_789_012_345_680.0, "1.2345678901234568e+17"),
        (1e22, "1e+22"),
        (1e23, "1e+23"),
        (1e-4, "0.0001"),
        (1e-5, "1e-05"),
        (9.999_999_999_999_999e-5, "9.999999999999999e-05"),
        (0.000_123, "0.000123"),
        (1.5e-7, "1.5e-07"),
        (1e100, "1e+100"),
        (f64::MAX, "1.7976931348623157e+308"),
        (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
        (5e-324, "5e-324"),
        (-1e-300, "-1e-300"),
    ] {
        assert_eq!(float_repr(value), expected, "{value:e}");
    }
}

#[test]
fn an_exact_tie_rounds_to_the_even_digit() {
    // 2⁻²⁵ = 2.98023223876953125e-8: seventeen digits tie between …312 and
    // …313, and Python writes the even one.
    assert_eq!(
        float_repr(f64::from_bits(998 << 52)),
        "2.9802322387695312e-08"
    );
}

/// A fixed-seed xorshift generator, so the sweep is reproducible.
struct Sweep(u64);

impl Sweep {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// The significant digits of a repr and its decimal point position: the
/// value is `0.d₁d₂… × 10^decpt`.
fn parts(repr: &str) -> (String, i64) {
    let unsigned = repr.trim_start_matches('-');
    let (mantissa, exponent) = if let Some((mantissa, exponent)) = unsigned.split_once('e') {
        (mantissa, exponent.parse::<i64>().unwrap() + 1)
    } else {
        let (whole, _) = unsigned.split_once('.').unwrap();
        (unsigned, i64::try_from(whole.len()).unwrap())
    };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let leading = digits.len() - digits.trim_start_matches('0').len();
    let significant = digits.trim_matches('0');
    let decpt = exponent - i64::try_from(leading).unwrap();
    (significant.into(), decpt)
}

/// Checks every repr rule on `x`.
fn check(x: f64) {
    let repr = float_repr(x);
    assert_eq!(
        repr.parse::<f64>().unwrap().to_bits(),
        x.to_bits(),
        "{repr}"
    );
    let scientific = repr.contains('e');
    let unsigned = repr.strip_prefix('-').unwrap_or(&repr);
    assert_eq!(repr.starts_with('-'), x.is_sign_negative(), "{repr}");
    if scientific {
        let (mantissa, exponent) = unsigned.split_once('e').unwrap();
        let (first, rest) = mantissa.split_at(1);
        assert!(
            first.bytes().all(|b| b.is_ascii_digit() && b != b'0'),
            "{repr}"
        );
        if let Some(fraction) = rest.strip_prefix('.') {
            assert!(!fraction.is_empty() && !fraction.ends_with('0'), "{repr}");
            assert!(fraction.bytes().all(|b| b.is_ascii_digit()), "{repr}");
        } else {
            assert_eq!(rest, "", "{repr}");
        }
        let digits = exponent.strip_prefix(['+', '-']).unwrap();
        assert!(
            digits.len() >= 2 && digits.bytes().all(|b| b.is_ascii_digit()),
            "{repr}"
        );
    } else {
        let (whole, fraction) = unsigned.split_once('.').unwrap();
        assert!(!whole.is_empty() && !fraction.is_empty(), "{repr}");
        assert!(whole == "0" || !whole.starts_with('0'), "{repr}");
        assert!(fraction == "0" || !fraction.ends_with('0'), "{repr}");
        assert!(
            (whole.bytes().chain(fraction.bytes())).all(|b| b.is_ascii_digit()),
            "{repr}"
        );
    }
    if x == 0.0 {
        assert_eq!(unsigned, "0.0");
        return;
    }
    let (digits, decpt) = parts(&repr);
    assert_eq!(scientific, decpt <= -4 || decpt > 16, "{repr}");
    // No shorter digit string reads back as `x`: the closest one with one
    // digit fewer does not.
    if digits.len() > 1 {
        let shorter = format!("{:.*e}", digits.len() - 2, x);
        assert_ne!(
            shorter.parse::<f64>().unwrap().to_bits(),
            x.to_bits(),
            "{repr}"
        );
    }
    // Among strings of the shortest length, the correctly rounded one wins
    // whenever it reads back as `x`.
    let closest = format!("{:.*e}", digits.len() - 1, x.abs());
    if closest.parse::<f64>().unwrap().to_bits() == x.abs().to_bits() {
        assert_eq!(parts(&closest).0, digits, "{repr}");
    }
}

#[test]
fn the_repr_rules_hold_over_a_sweep() {
    let mut sweep = Sweep(0x2545_F491_4F6C_DD1D);
    let mut checked = 0;
    for _ in 0..100_000 {
        let x = f64::from_bits(sweep.next());
        if x.is_finite() {
            check(x);
            checked += 1;
        }
    }
    assert!(checked > 99_000, "{checked}");
}

#[test]
fn the_repr_rules_hold_on_edge_values() {
    let mut edges = vec![0.0, -0.0, f64::MAX, f64::MIN, f64::MIN_POSITIVE];
    edges.extend((1..=2000).map(f64::from_bits));
    for bits in 1..=2000_u64 {
        edges.push(f64::from_bits(f64::MAX.to_bits() - bits));
        edges.push(f64::from_bits(f64::MIN_POSITIVE.to_bits() - bits));
    }
    for exponent in -1074..=1023 {
        let power = power_of_two(exponent);
        edges.extend([
            power,
            f64::from_bits(power.to_bits() - 1),
            f64::from_bits(power.to_bits() + 1),
        ]);
    }
    for exponent in -6..=18 {
        let power: f64 = format!("1e{exponent}").parse().unwrap();
        edges.extend([
            power,
            f64::from_bits(power.to_bits() - 1),
            f64::from_bits(power.to_bits() + 1),
        ]);
    }
    let mut sweep = Sweep(0x9E37_79B9_7F4A_7C15);
    for _ in 0..10_000 {
        let integer = sweep.next() >> 11;
        edges.push(format!("{integer}").parse().unwrap());
    }
    for x in edges {
        check(x);
        check(-x);
    }
}

/// 2 to the power `exponent`, for `-1074 <= exponent <= 1023`, built from
/// its bits.
fn power_of_two(exponent: i32) -> f64 {
    if exponent < -1022 {
        f64::from_bits(1 << (exponent + 1074))
    } else {
        f64::from_bits(u64::try_from(exponent + 1023).unwrap() << 52)
    }
}
