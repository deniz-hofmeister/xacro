//! Size and nesting limits, each reached exactly and exceeded on a thread
//! with a 2 MiB stack, the smallest common default, so a limit that is too
//! high for the stack shows up as an overflow here.

use std::thread;
use xacro::{ExpandError, Expansion, XacroError, XacroOptions, process_str};

/// Expands `source` on a thread with a 2 MiB stack.
fn expand_small_stack(source: String) -> Result<Expansion, XacroError> {
    expand_small_stack_with(source, XacroOptions::without_environment())
}

/// Expands `source` with `options` on a thread with a 2 MiB stack.
fn expand_small_stack_with(
    source: String,
    options: XacroOptions,
) -> Result<Expansion, XacroError> {
    thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || process_str(&source, "/", &options))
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
/// `${name}`.
fn plain(name: &str) -> String {
    format!("${{{name}}}")
}

/// `${+…+name}`: `name` under 63 unary operators, one fewer than an
/// expression may nest, so that resolving it counts `MAX_DEPTH` (64)
/// levels.
fn under_operators(name: &str) -> String {
    format!("${{{}{name}}}", "+".repeat(63))
}

/// `$(arg ${name})`, which evaluates `name` inside a substitution.
fn through_arg(name: &str) -> String {
    format!("$(arg ${{{name}}})")
}

/// Properties `p0` to `p{length}`, the first holding `innermost` and each
/// other one `link` of the one before it, and `link` of `p{length}` inside
/// `nesting` elements. Each lazy resolution counts one level plus one per
/// operator `link` puts around the name.
fn lazy_chain(
    length: usize,
    link: fn(&str) -> String,
    innermost: &str,
    nesting: usize,
) -> String {
    let properties: String = (1..=length)
        .map(|i| {
            let value = link(&format!("p{}", i - 1));
            format!("<xacro:property name=\"p{i}\" value=\"{value}\"/>")
        })
        .collect();
    format!(
        "<a xmlns:xacro=\"urn:x\"><xacro:property name=\"p0\" value=\"{innermost}\"/>{properties}{}{}{}</a>",
        "<b>".repeat(nesting),
        link(&format!("p{length}")),
        "</b>".repeat(nesting)
    )
}

#[test]
fn a_lazy_chain_at_the_limit_resolves_even_in_the_deepest_element() {
    let expansion = expand_small_stack(lazy_chain(64, plain, "7", 0)).unwrap();
    assert!(expansion.xml().contains("<a>7</a>"));
    let expansion = expand_small_stack(lazy_chain(64, plain, "7", 255)).unwrap();
    assert!(expansion.xml().contains(">7</b>"));
}

#[test]
fn the_costliest_lazy_chain_at_the_limit_resolves() {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("7", "7");
    let source = lazy_chain(63, through_arg, &under_operators("7"), 255);
    let expansion = expand_small_stack_with(source, options).unwrap();
    assert!(expansion.xml().contains(">7</b>"));
}

#[test]
fn lazy_resolutions_count_the_operators_enclosing_them() {
    let expansion = expand_small_stack(lazy_chain(1, under_operators, "7", 255)).unwrap();
    assert!(expansion.xml().contains(">7</b>"));
    let err = expand_small_stack(lazy_chain(2, under_operators, "7", 0)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::RecursionLimit { limit: 64, .. }),
        "{err:?}"
    );
}

#[test]
fn a_lazy_chain_beyond_the_limit_is_an_error() {
    for length in [65, 10_000] {
        let err = expand_small_stack(lazy_chain(length, plain, "7", 0)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::RecursionLimit { limit: 64, .. }),
            "{length}: {err:?}"
        );
    }
}
