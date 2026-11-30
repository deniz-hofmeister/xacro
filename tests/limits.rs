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
