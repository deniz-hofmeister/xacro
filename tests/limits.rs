//! Size and nesting limits, each reached exactly and exceeded on a thread
//! with a 2 MiB stack, the smallest common default, so a limit that is too
//! high for the stack shows up as an overflow here.

use std::thread;
use xacro::{ExpandError, Expansion, XacroError, XacroOptions, process_str};

/// Expands `source` on a thread with a 2 MiB stack.
fn expand_small_stack(source: String) -> Result<Expansion, XacroError> {
    thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || process_str(&source, "/", &XacroOptions::without_environment()))
        .unwrap()
        .join()
        .unwrap()
}

/// Elements nested `depth` deep.
fn nested(depth: usize) -> String {
    format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth))
}

/// A root element declaring `count` namespace prefixes.
fn namespaces(count: usize) -> String {
    let declarations: String = (0..count)
        .map(|i| format!(" xmlns:p{i}=\"urn:{i}\""))
        .collect();
    format!("<a{declarations}><b/></a>")
}

#[test]
fn xml_nesting_at_the_limit_expands() {
    let expansion = expand_small_stack(nested(256)).unwrap();
    assert_eq!(expansion.xml().matches("<a>").count(), 255);
}

#[test]
fn xml_nesting_beyond_the_limit_is_an_error() {
    for depth in [257, 100_000] {
        let err = expand_small_stack(nested(depth)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::XmlTooDeep { limit: 256, .. }),
            "{depth}: {err:?}"
        );
    }
}

#[test]
fn namespace_bindings_at_the_limit_expand() {
    let expansion = expand_small_stack(namespaces(256)).unwrap();
    assert_eq!(expansion.xml().matches(" xmlns:p").count(), 256);
}

#[test]
fn namespace_bindings_beyond_the_limit_are_an_error() {
    for count in [257, 300] {
        let err = expand_small_stack(namespaces(count)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::XmlNamespaceLimit { limit: 256, .. }),
            "{count}: {err:?}"
        );
    }
}

/// An attribute holding the expression `source`.
fn expression(source: &str) -> String {
    format!("<a b=\"${{{source}}}\"/>")
}

/// `1` inside `depth` pairs of parentheses.
fn parenthesised(depth: usize) -> String {
    format!("{}1{}", "(".repeat(depth), ")".repeat(depth))
}

#[test]
fn expression_nesting_at_the_limit_evaluates() {
    let expansion = expand_small_stack(expression(&parenthesised(64))).unwrap();
    assert!(expansion.xml().contains("<a b=\"1\"/>"));
}

#[test]
fn expression_nesting_beyond_the_limit_is_an_error() {
    for depth in [65, 10_000] {
        let err = expand_small_stack(expression(&parenthesised(depth))).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::ExpressionTooDeep { limit: 64, .. }),
            "{depth}: {err:?}"
        );
    }
}

#[test]
fn a_string_at_the_size_limit_is_produced() {
    let expansion = expand_small_stack(expression("'a' * 16777216")).unwrap();
    assert!(expansion.xml().contains(&"a".repeat(16 << 20)));
}

#[test]
fn a_string_beyond_the_size_limit_is_an_error() {
    for count in ["16777217", "100000000"] {
        let err = expand_small_stack(expression(&format!("'a' * {count}"))).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 16 << 20),
            "{count}: {err:?}"
        );
    }
}

#[test]
fn an_operator_chain_at_the_limit_evaluates_and_beyond_it_is_an_error() {
    let sum = |terms: usize| expression(&vec!["1"; terms].join("+"));
    let expansion = expand_small_stack(sum(65)).unwrap();
    assert!(expansion.xml().contains("<a b=\"65\"/>"));
    let err = expand_small_stack(sum(66)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::ExpressionTooDeep { limit: 64, .. }),
        "{err:?}"
    );
}

#[test]
fn long_operator_and_attribute_chains_are_an_error() {
    let sum = vec!["1"; 100_000].join("+");
    let attributes = format!("x{}", ".a".repeat(100_000));
    for source in [sum, attributes] {
        let err = expand_small_stack(expression(&source)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::ExpressionTooDeep { limit: 64, .. }),
            "{err:?}"
        );
    }
}
