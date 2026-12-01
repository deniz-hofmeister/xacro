//! Ports of upstream `TestXacroFunctions` (`test_xacro.py:308-375`, ros/xacro da4b384), which
//! call Python functions of the xacro module directly. The ports reach the same behaviour
//! through documents, since this crate exposes no such functions.
//!
//! Not ported:
//! - `TestTable` (`test_xacro.py:218-273`: `test_top`, `test_contains`, `test_get`,
//!   `test_del`) checks the internals of upstream's Python symbol table class.
//! - `test_resolve_macro` (`test_xacro.py:322-344`), `test_parse_macro_arg`
//!   (`test_xacro.py:346-359`) and `test_parse_macro_whitespace` (`test_xacro.py:361-363`)
//!   call Python helpers that have no document-level surface; the crate tests of the scope
//!   table (`src/scope/tests.rs`) and of the macro parameter parser (`src/params/tests.rs`)
//!   cover their behaviour.
//!
//! Translated:
//! - `test_is_valid_name` (`test_xacro.py:309-320`): each `is_valid_name(x)` becomes
//!   `<xacro:property name="x" value="1"/>`, which expands for a valid name and fails with
//!   `InvalidPropertyName` for an invalid one.
//! - `test_tokenize` (`test_xacro.py:365-368`) and `test_tokenize_keep_empty`
//!   (`test_xacro.py:370-375`) call `xacro.tokenize` from an expression and compare the
//!   result with `==` inside it, in a `xacro:if` condition that keeps a marker element when
//!   the comparison holds. Upstream's `' '.join(results) == tokens` becomes equality with
//!   `['ab', '', '', 'cd', 'ef']`, because `str.join` is outside the supported expression
//!   subset.
use crate::common::{assert_matches, xacro, xacro_err};
use xacro::ExpandError;

/// A document that defines a property named `name`.
fn property_named(name: &str) -> String {
    format!(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro"><xacro:property name="{name}" value="1"/></a>"#
    )
}

#[test]
fn test_is_valid_name() {
    assert_matches(&xacro(&property_named("_valid_name_123")), "<a/>");
    for name in [
        "pass",    // syntactically correct keyword
        "foo ",    // trailing whitespace
        " foo",    // leading whitespace
        "1234",    // number
        "1234abc", // number and letters
        "",        // empty string
        "   ",     // whitespace only
        "foo bar", // several tokens
        "no-dashed-names-for-you",
        "invalid.too", // dot separates fields
    ] {
        let err = xacro_err(&property_named(name));
        assert!(
            matches!(err.error, ExpandError::InvalidPropertyName { .. }),
            "{name:?}: {:?}",
            err.error
        );
    }
}

#[test]
fn test_tokenize() {
    for sep in [" ", ",", ";", ", "] {
        let tokens = ["ab", "cd", "ef"].join(sep);
        let src = format!(
            r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro"><xacro:if value="${{xacro.tokenize('{tokens}') == ['ab', 'cd', 'ef']}}"><equal/></xacro:if></a>"#
        );
        assert_matches(&xacro(&src), "<a><equal/></a>");
    }
}

#[test]
fn test_tokenize_keep_empty() {
    let tokens = ["ab", " ", "cd", "ef"].join(" ");
    let src = format!(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:property name="results" value="${{xacro.tokenize('{tokens}', sep=' ', skip_empty=False)}}"/>
<xacro:if value="${{len(results) == 5}}"><five/></xacro:if>
<xacro:if value="${{results == ['ab', '', '', 'cd', 'ef']}}"><equal/></xacro:if>
</a>"#
    );
    assert_matches(&xacro(&src), "<a><five/><equal/></a>");
}
