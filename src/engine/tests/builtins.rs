//! Document-level tests of the conversion functions, `xacro.tokenize` and
//! the `math` family: the text their results become and the errors they
//! raise with the expression named. Expected texts follow Python's
//! documented rules.

use super::{error, expand};
use crate::ExpandError;

/// `body` inside a root element that declares the xacro namespace.
fn doc(body: &str) -> String {
    format!(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</a>"#)
}

/// The text content of `<a>…</a>` after expanding `body` in it.
fn text(body: &str) -> String {
    let xml = expand(&doc(body));
    xml.strip_prefix("<?xml version=\"1.0\" ?>\n<a>")
        .and_then(|rest| rest.strip_suffix("</a>\n"))
        .unwrap_or_else(|| panic!("unexpected layout: {xml}"))
        .to_owned()
}

/// The error of expanding `body` in a root element.
fn fails(body: &str) -> ExpandError {
    error(&doc(body))
}

/// [`ExpandError::UnsupportedConstruct`] for `expr` using `construct`.
fn unsupported(
    expr: &str,
    construct: &str,
) -> ExpandError {
    ExpandError::UnsupportedConstruct {
        expr: expr.into(),
        construct: construct.into(),
    }
}

#[test]
fn round_halves_to_even() {
    assert_eq!(
        text("${round(2.5)} ${round(3.5)} ${round(-0.5)} ${round(7)} ${round(True)}"),
        "2 4 0 7 1"
    );
    // The decimal digits of the float itself decide: 2.675 is stored
    // slightly below 2.675, and 0.125 is an exact tie.
    assert_eq!(
        text(
            "${round(0.125, 2)} ${round(2.675, 2)} ${round(1.5, 0)} ${round(-0.4, 0)} ${round(7, 3)} ${round(2.5, None)}"
        ),
        "0.12 2.67 2.0 -0.0 7 2"
    );
    assert_eq!(text("${round(5e-324, 400)}"), "5e-324");
    assert_eq!(
        fails("${round(25.0, -1)}"),
        unsupported("round(25.0, -1)", "negative ndigits of round")
    );
    assert_eq!(
        fails("${round(1e300)}"),
        ExpandError::Overflow {
            expr: "round(1e300)".into()
        }
    );
    assert!(matches!(
        fails("${round(2.5, 1.0)}"),
        ExpandError::TypeMismatch { .. }
    ));
}

#[test]
fn str_writes_the_text_of_a_value() {
    assert_eq!(
        text(
            "${str(1.0)} ${str(True)} ${str([1, None])} ${python.str(2) + str()} ${str(0.1 + 0.2)}"
        ),
        "1.0 true [1, None] 2 0.30000000000000004"
    );
    assert_eq!(
        fails("${str(None)}"),
        ExpandError::NotStringifiable {
            expr: "str(None)".into(),
            type_name: "NoneType".into()
        }
    );
}

#[test]
fn int_and_float_read_numbers_and_decimal_text() {
    assert_eq!(
        text(
            "${int(' 42 ')} ${int('-1_000')} ${python.int('007')} ${int(2.9)} ${int(-2.9)} ${int(True)} ${int()}"
        ),
        "42 -1000 7 2 -2 1 0"
    );
    assert_eq!(
        text(
            "${float('1e3')} ${float(' -.5 ')} ${float('1_0.5')} ${float(3)} ${float(False)} ${float()}"
        ),
        "1000.0 -0.5 10.5 3.0 0.0 0.0"
    );
    for source in [
        "int('4.2')",
        "int('1e3')",
        "int('١')",
        "int('1__0')",
        "float('0x1p3')",
        "float('_1')",
        "int([1])",
    ] {
        assert!(
            matches!(
                fails(&format!("${{{source}}}")),
                ExpandError::TypeMismatch { .. }
            ),
            "{source}"
        );
    }
    for source in [
        "int('99999999999999999999')",
        "int(1e19)",
        "float(9007199254740993)",
    ] {
        assert_eq!(
            fails(&format!("${{{source}}}")),
            ExpandError::Overflow {
                expr: source.into()
            },
            "{source}"
        );
    }
    for (source, value) in [
        ("float('inf')", "inf"),
        ("float(' -NaN ')", "-NaN"),
        ("float('1e400')", "1e400"),
    ] {
        assert_eq!(
            fails(&format!("${{{source}}}")),
            ExpandError::UnrepresentableLiteral {
                value: value.into()
            },
            "{source}"
        );
    }
    assert_eq!(
        fails("${int('10', 2)}"),
        unsupported("int('10', 2)", "base argument of int")
    );
}

#[test]
fn ord_is_the_code_point_of_one_character() {
    assert_eq!(text("${python.ord('a')} ${python.ord('é')}"), "97 233");
    assert!(matches!(
        fails("${python.ord('ab')}"),
        ExpandError::TypeMismatch { .. }
    ));
}

#[test]
fn tokenize_splits_at_any_separator_character() {
    assert_eq!(
        text("${xacro.tokenize('a,b;;c d')} ${xacro.tokenize('a.b-c', '.')}"),
        "['a', 'b', 'c', 'd'] ['a', 'b-c']"
    );
    assert_eq!(
        text(
            "${xacro.tokenize(',a,,b', skip_empty=False)} ${xacro.tokenize('a b', sep=' ', skip_empty=0)}"
        ),
        "['', 'a', '', 'b'] ['a', 'b']"
    );
    for sep in ["", "-", "[", "]", "^", "\\\\", "a-z"] {
        let source = format!("xacro.tokenize('a', '{sep}')");
        assert_eq!(
            fails(&format!("${{{source}}}")),
            unsupported(&source, &format!("separator '{sep}' of xacro.tokenize")),
            "{sep}"
        );
    }
    assert!(matches!(
        fails("${xacro.tokenize('a', ',', sep=',')}"),
        ExpandError::TypeMismatch { .. }
    ));
}

#[test]
fn math_functions_and_constants_are_bare_names_and_members() {
    // Upstream's `test_math_expressions` compares within 1e-9; the exact
    // text shows the last bit `sin(pi)` contributes.
    assert_eq!(
        text("${1. + sin(pi)} ${math.pi} ${radians(-180)} ${math.floor(-0.5)} ${sqrt(2)}"),
        "1.0000000000000002 3.141592653589793 -3.141592653589793 -1 1.4142135623730951"
    );
    assert_eq!(
        text("${math.fsum([0.1] * 10)} ${tau / 2 == pi}"),
        "1.0 true"
    );
    assert_eq!(
        fails("${sqrt(-1)}"),
        ExpandError::DomainError {
            expr: "sqrt(-1)".into(),
            function: "math.sqrt".into()
        }
    );
    assert_eq!(
        fails("${math.inf}"),
        unsupported("math.inf", "name math.inf")
    );
    assert_eq!(fails("${nan}"), unsupported("nan", "name nan"));
    assert_eq!(fails("${max(1, 2)}"), unsupported("max(1, 2)", "name max"));
}

#[test]
fn a_property_hides_a_math_name() {
    let body = r#"<xacro:property name="e" value="1"/>${e} ${math.e}"#;
    assert_eq!(text(body), "1 2.718281828459045");
}

#[test]
fn exactly_zero_sums_and_norms_are_written_as_positive_zero_and_correctly_rounded() {
    // Python's `fsum` and `sumprod` give `0.0` for an exactly zero sum, and
    // `hypot` and `dist` round the exact norm: 1.40414279900585604684… and
    // 1.95868782607132161455… for these inputs.
    assert_eq!(
        text(
            "${fsum([-0.0])} ${sumprod([-0.0], [1.0])} ${hypot(-0.476, -1.321)} ${dist((0, 0, 0), (-0.123, 0.105, -1.952))}"
        ),
        "0.0 0.0 1.4041427990058561 1.9586878260713216"
    );
}
