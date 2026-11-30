//! Ports of upstream `${...}` expression and escaping tests (`test_xacro.py`, ros/xacro
//! da4b384).
//!
//! Translated: `test_restricted_builtins_nested` (`test_xacro.py:828-836`, ros/xacro da4b384)
//! asserts `MissingParameters` for `arg`: upstream's generic `assertRaises` is satisfied by
//! that error before the `__import__` in the body is reached. `test_invalid_syntax`
//! (`test_xacro.py:1690-1695`, ros/xacro da4b384) asserts the four `InvalidExpression` inputs
//! in a loop and `${{}}`, which lexes as an expression and fails to parse
//! (`ExpressionSyntax`), after them; upstream checks the five inputs in a different order.
use crate::common::{assert_matches, cli, xacro, xacro_err, xacro_with};
use xacro::ExpandError;

#[test]
fn test_math_ignores_spaces() {
    assert_matches(
        &xacro(r#"<a><f v="${0.9 / 2 - 0.2}" /></a>"#),
        r#"<a><f v="0.25" /></a>"#,
    );
}

#[test]
fn test_math_expressions() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <foo function="${1. + sin(pi)}"/>
</a>"#;
    let expected = r#"
<a>
  <foo function="1.0"/>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_restricted_builtins() {
    let err =
        xacro_err(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">${__import__('math')}</a>"#);
    assert!(matches!(err.error, ExpandError::DunderName { .. }));
}

#[test]
fn test_restricted_builtins_nested() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:macro name="foo" params="arg">
  <xacro:property name="prop" value="${arg}"/>
  ${__import__('math')}
</xacro:macro>
<xacro:foo/>
</a>"#,
    );
    assert!(matches!(
        err.error,
        ExpandError::MissingParameters { ref params, .. } if params == &["arg"]
    ));
}

#[test]
fn test_safe_eval() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">${"".__class__.__base__.__subclasses__()}</a>"#,
    );
    assert!(matches!(err.error, ExpandError::DunderName { .. }));
}

#[test]
fn test_escaping_dollar_braces() {
    let src = r#"<a b="$${foo}" c="$$${foo}" d="text $${foo}" e="text $$${foo}" f="$$(pwd)" />"#;
    let expected = r#"<a b="${foo}" c="$${foo}" d="text ${foo}" e="text $${foo}" f="$(pwd)" />"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_just_a_dollar_sign() {
    let src = r#"<a b="$" c="text $" d="text $ text"/>"#;
    assert_matches(&xacro(src), src);
}

#[test]
fn test_extension_in_expression() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">${2*'$(arg var)'}</a>"#;
    assert_matches(&xacro_with(src, &cli(&["var:=xacro"])), "<a>xacroxacro</a>");
}

#[test]
fn test_expression_in_extension() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">$(arg ${'v'+'ar'})</a>"#;
    assert_matches(&xacro_with(src, &cli(&["var:=xacro"])), "<a>xacro</a>");
}

#[test]
fn test_invalid_syntax() {
    for src in ["<a>a${</a>", "<a>${b</a>", "<a>a$(</a>", "<a>$(b</a>"] {
        let err = xacro_err(src);
        assert!(
            matches!(err.error, ExpandError::InvalidExpression { .. }),
            "{src}"
        );
    }
    let err = xacro_err("<a>${{}}</a>");
    assert!(matches!(err.error, ExpandError::ExpressionSyntax { .. }));
}
