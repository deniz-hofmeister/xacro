//! Document-level tests of `xacro:property`, lazy evaluation, coercion and
//! the removal of comments before a property.

use super::{error, expand, written};
use crate::{
    ExpandError, Warning, XacroOptions,
    dom::{
        Node,
        read::{Declared, parse},
        write::write,
    },
    engine::comments::Marker,
    process_str,
};

/// `body` inside a root element that declares the xacro namespace.
fn doc(body: &str) -> String {
    format!(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</a>"#)
}

/// The content of `<a>…</a>` after expanding `body` in it, with each run
/// of whitespace as one space and none at either end: the layout puts
/// text nodes that a removed property separates on lines of their own.
fn text(body: &str) -> String {
    let xml = expand(&doc(body));
    xml.strip_prefix("<?xml version=\"1.0\" ?>\n<a>")
        .and_then(|rest| rest.strip_suffix("</a>\n"))
        .unwrap_or_else(|| panic!("unexpected layout: {xml}"))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The error of expanding `body` in a root element.
fn fails(body: &str) -> ExpandError {
    error(&doc(body))
}

fn conflict(
    name: &str,
    first: &str,
    second: &str,
) -> ExpandError {
    ExpandError::ConflictingPropertyAttributes {
        name: name.into(),
        first: first.into(),
        second: second.into(),
    }
}

#[test]
fn a_property_is_evaluated_at_first_use_and_then_kept() {
    let body = r#"<xacro:property name="a" value="1"/><xacro:property name="b" value="${a}"/>${b} <xacro:property name="a" value="2"/>${b} ${a}"#;
    assert_eq!(text(body), "1 1 2");
    let unused = r#"<xacro:property name="a" value="1"/><xacro:property name="b" value="${a}"/><xacro:property name="a" value="2"/>${b}"#;
    assert_eq!(text(unused), "2");
}

#[test]
fn a_lazy_property_may_refer_to_a_later_one() {
    let body =
        r#"<xacro:property name="b" value="${a * 2}"/><xacro:property name="a" value="21"/>${b}"#;
    assert_eq!(text(body), "42");
}

#[test]
fn a_cycle_names_every_resolution_in_progress_outermost_first() {
    assert_eq!(
        fails(r#"<xacro:property name="a" value="${a}"/>${a}"#),
        ExpandError::CircularProperty {
            chain: vec!["a".into(), "a".into()]
        }
    );
    let body = r#"<xacro:property name="c" value="${a2}"/><xacro:property name="a" value="${a2}"/><xacro:property name="a2" value="${2*a}"/>${c}"#;
    assert_eq!(
        fails(body),
        ExpandError::CircularProperty {
            chain: vec!["c".into(), "a2".into(), "a".into(), "a2".into()]
        }
    );
}

#[test]
fn an_error_in_lazy_text_names_that_text() {
    assert_eq!(
        fails(r#"<xacro:property name="a" value="${1/0}"/>${a + 1}"#),
        ExpandError::DivisionByZero { expr: "1/0".into() }
    );
    assert_eq!(
        fails(r#"<xacro:property name="a" value="$(arg nope)"/>${a}"#),
        ExpandError::UndefinedArg {
            name: "nope".into()
        }
    );
}

#[test]
fn eager_evaluation_happens_at_definition() {
    let body = r#"<xacro:property name="a" value="1"/><xacro:property name="b" value="${a}" lazy_eval="false"/><xacro:property name="a" value="2"/>${b}"#;
    assert_eq!(text(body), "1");
    assert_eq!(
        fails(r#"<xacro:property name="b" value="${a}" lazy_eval="${1 == 2}"/>"#),
        ExpandError::UndefinedName {
            expr: "a".into(),
            name: "a".into(),
        }
    );
}

#[test]
fn an_empty_lazy_eval_or_remove_counts_as_absent() {
    let body = r#"<xacro:property name="b" value="${a}" lazy_eval=""/><xacro:property name="a" value="1" remove=""/>${b}"#;
    assert_eq!(text(body), "1");
}

#[test]
fn the_name_is_evaluated_and_must_be_a_string() {
    let body = r#"<xacro:property name="n" value="p"/><xacro:property name="${n}" value="1"/>${p}"#;
    assert_eq!(text(body), "1");
    assert_eq!(
        fails(r#"<xacro:property name="${1}" value="1"/>"#),
        ExpandError::InvalidPropertyName { name: "1".into() }
    );
    assert_eq!(
        fails(r#"<xacro:property name="${True}" value="1"/>"#),
        ExpandError::InvalidPropertyName {
            name: "true".into()
        }
    );
}

#[test]
fn non_ascii_and_keyword_names_are_invalid() {
    for name in ["π", "naïve", "lambda", "None", "__x", "a.b"] {
        assert_eq!(
            fails(&format!(r#"<xacro:property name="{name}" value="1"/>"#)),
            ExpandError::InvalidPropertyName { name: name.into() },
            "{name}"
        );
    }
}

#[test]
fn removing_a_property_the_current_table_lacks_is_an_error() {
    for name in ["p", "pi", "str"] {
        assert_eq!(
            fails(&format!(r#"<xacro:property name="{name}" remove="true"/>"#)),
            ExpandError::CannotRemove { name: name.into() },
            "{name}"
        );
    }
    let body = r#"<xacro:property name="p" value="1"/><xacro:property name="p" remove="1"/><xacro:property name="p" remove="true"/>"#;
    assert_eq!(fails(body), ExpandError::CannotRemove { name: "p".into() });
}

#[test]
fn a_default_applies_only_to_an_undefined_name() {
    let body =
        r#"<xacro:property name="p" default="1"/><xacro:property name="p" default="2"/>${p}"#;
    assert_eq!(text(body), "1");
    let body =
        r#"<xacro:property name="p" value="${q}"/><xacro:property name="p" default="${1/0}"/>${p}"#;
    assert_eq!(
        fails(body),
        ExpandError::UndefinedName {
            expr: "q".into(),
            name: "q".into(),
        }
    );
}

#[test]
fn a_default_for_an_upstream_global_is_an_error() {
    for body in [
        r#"<xacro:property name="pi" default="3"/>"#,
        r#"<xacro:property name="pi" value="3"/><xacro:property name="pi" default="3"/>"#,
        r#"<xacro:property name="len" default="3"/>"#,
    ] {
        let name = if body.contains("len") { "len" } else { "pi" };
        assert_eq!(
            fails(body),
            ExpandError::ShadowedGlobal { name: name.into() },
            "{body}"
        );
    }
}

#[test]
fn value_default_and_a_true_remove_exclude_each_other() {
    assert_eq!(
        fails(r#"<xacro:property name="p" value="1" default="1" remove="true"/>"#),
        conflict("p", "value", "default")
    );
    assert_eq!(
        fails(r#"<xacro:property name="p" value="1" remove="true"/>"#),
        conflict("p", "value", "remove")
    );
    assert_eq!(
        text(r#"<xacro:property name="p" value="1" remove="false"/>${p}"#),
        "1"
    );
}

#[test]
fn a_default_with_a_scope_is_an_error() {
    for scope in ["local", "parent", "global"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:property name="p" default="1" scope="{scope}"/>"#
            )),
            conflict("p", "default", "scope"),
            "{scope}"
        );
    }
}

#[test]
fn a_removal_with_a_scope_or_lazy_eval_is_an_error() {
    for (attribute, second) in [
        ("scope=\"local\"", "scope"),
        ("scope=\"parent\"", "scope"),
        ("scope=\"global\"", "scope"),
        ("lazy_eval=\"false\"", "lazy_eval"),
        ("lazy_eval=\"true\"", "lazy_eval"),
    ] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:property name="p" value="1"/><xacro:property name="p" remove="true" {attribute}/>"#
            )),
            conflict("p", "remove", second),
            "{attribute}"
        );
    }
    let body = r#"<xacro:property name="p" value="1"/><xacro:property name="p" remove="true" lazy_eval=""/><xacro:property name="p" default="2"/>${p}"#;
    assert_eq!(text(body), "2");
}

#[test]
fn an_explicitly_lazy_property_in_another_scope_is_an_error() {
    for lazy in ["true", "1", "${True}"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:property name="p" value="1" scope="global" lazy_eval="{lazy}"/>"#
            )),
            conflict("p", "lazy_eval", "scope"),
            "{lazy}"
        );
    }
    let body = r#"<xacro:property name="p" value="1" scope="local" lazy_eval="true"/><xacro:property name="q" value="2" scope="global" lazy_eval="false"/>${p}${q}"#;
    assert_eq!(text(body), "12");
}

#[test]
fn global_scope_at_the_top_level_evaluates_eagerly() {
    let body = r#"<xacro:property name="a" value="1"/><xacro:property name="b" value="${a}" scope="global"/><xacro:property name="a" value="2"/>${b}"#;
    assert_eq!(text(body), "1");
    assert_eq!(
        fails(r#"<xacro:property name="b" value="${a}" scope="global"/>"#),
        ExpandError::UndefinedName {
            expr: "a".into(),
            name: "a".into(),
        }
    );
}

#[test]
fn an_unknown_scope_is_an_error() {
    for scope in ["Global", "", "outer"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:property name="p" value="1" scope="{scope}"/>"#
            )),
            ExpandError::InvalidScope {
                value: scope.into()
            },
            "{scope}"
        );
    }
}

#[test]
fn the_parent_scope_at_the_top_level_is_an_error() {
    assert_eq!(
        fails(r#"<xacro:property name="p" value="1" scope="parent"/>"#),
        ExpandError::NoParentScope { name: "p".into() }
    );
}

#[test]
fn content_inside_a_property_is_an_error() {
    for content in ["<b/>", "x", "<![CDATA[x]]>", "<?p x?>"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:property name="p" value="1">{content}</xacro:property>"#
            )),
            ExpandError::UnexpectedContent {
                element: "xacro:property".into()
            },
            "{content}"
        );
    }
    let body = "<xacro:property name=\"p\" value=\"1\">\n  <!-- note -->\n</xacro:property>${p}";
    assert_eq!(text(body), "1");
}

#[test]
fn missing_and_unknown_attributes_are_errors() {
    assert_eq!(
        fails(r#"<xacro:property value="1"/>"#),
        ExpandError::MissingAttribute {
            element: "xacro:property".into(),
            attribute: "name".into(),
        }
    );
    assert_eq!(
        fails(r#"<xacro:property name="p"/>"#),
        ExpandError::MissingAttribute {
            element: "xacro:property".into(),
            attribute: "value".into(),
        }
    );
    assert_eq!(
        fails(r#"<xacro:property name="p" remove="0"/>"#),
        ExpandError::MissingAttribute {
            element: "xacro:property".into(),
            attribute: "value".into(),
        }
    );
    for attribute in ["foo", "xacro:name", "params"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:property name="p" value="1" {attribute}="1"/>"#
            )),
            ExpandError::UnknownAttribute {
                element: "xacro:property".into(),
                attribute: attribute.into(),
            },
            "{attribute}"
        );
    }
    assert_eq!(
        text(r#"<xacro:property xmlns:o="urn:o" name="p" value="1"/>${p}"#),
        "1"
    );
}

#[test]
fn remove_and_lazy_eval_must_be_booleans() {
    for (raw, value) in [
        ("yes", "yes"),
        ("1.0", "1.0"),
        ("${1.0}", "1.0"),
        ("${None}", "NoneType"),
    ] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:property name="p" value="1" lazy_eval="{raw}"/>"#
            )),
            ExpandError::NotBoolean {
                condition: raw.into(),
                value: value.into(),
            },
            "{raw}"
        );
    }
    assert_eq!(
        fails(r#"<xacro:property name="p" remove="on"/>"#),
        ExpandError::NotBoolean {
            condition: "on".into(),
            value: "on".into(),
        }
    );
}

#[test]
fn stored_text_is_coerced() {
    let body = r#"<xacro:property name="f" value="1.50"/><xacro:property name="e" value="1e3"/><xacro:property name="s" value="0.000041"/><xacro:property name="b" value="True"/><xacro:property name="n" value="None"/><xacro:property name="q" value="'x y'"/>${f} ${e} ${s} ${b} ${n} ${q} ${f + 1} ${b and 7}"#;
    assert_eq!(text(body), "1.5 1000.0 4.1e-05 true None x y 2.5 7");
}

#[test]
fn quoted_lazy_text_is_coerced_again_when_evaluated() {
    // The quotes go at store, and the lazy result `1` is coerced to an int.
    assert_eq!(
        text(r#"<xacro:property name="p" value="'1'"/>${p + 1}"#),
        "2"
    );
    // Evaluated eagerly, the text keeps its quotes until coercion removes
    // them, so the string stays a string.
    assert!(matches!(
        fails(r#"<xacro:property name="p" value="'1'" lazy_eval="false"/>${p + 1}"#),
        ExpandError::TypeMismatch { .. }
    ));
}

#[test]
fn a_string_result_is_coerced() {
    let body = r#"<xacro:property name="a" value="${'4' + '2'}"/><xacro:property name="b" value="${'4' + '2'}" lazy_eval="false"/>${a + 1} ${b + 1}"#;
    assert_eq!(text(body), "43 43");
    let separators = r#"<xacro:property name="q" value="${'\x1c5\x1f'}"/>${q == 5} ${q}"#;
    assert_eq!(text(separators), "true 5");
}

#[test]
fn ambiguous_and_unrepresentable_literals_are_errors() {
    for (value, error) in [
        (
            "007",
            ExpandError::AmbiguousLiteral {
                value: "007".into(),
            },
        ),
        (
            "\u{661}\u{662}",
            ExpandError::AmbiguousLiteral {
                value: "\u{661}\u{662}".into(),
            },
        ),
        (
            "\u{3000}12",
            ExpandError::AmbiguousLiteral {
                value: "\u{3000}12".into(),
            },
        ),
        (
            "9223372036854775808",
            ExpandError::UnrepresentableLiteral {
                value: "9223372036854775808".into(),
            },
        ),
        (
            "nan",
            ExpandError::UnrepresentableLiteral {
                value: "nan".into(),
            },
        ),
        (
            "Infinity",
            ExpandError::UnrepresentableLiteral {
                value: "Infinity".into(),
            },
        ),
        (
            "1e400",
            ExpandError::UnrepresentableLiteral {
                value: "1e400".into(),
            },
        ),
    ] {
        assert_eq!(
            fails(&format!(r#"<xacro:property name="p" value="{value}"/>"#)),
            error,
            "{value}"
        );
    }
    assert_eq!(
        fails(r#"<xacro:property name="p" value="0${7}"/>${p}"#),
        ExpandError::AmbiguousLiteral { value: "07".into() }
    );
}

#[test]
fn defining_an_upstream_global_warns_once_per_definition() {
    let source = doc(
        r#"<xacro:property name="pi" value="3"/><xacro:property name="x" value="1"/><xacro:property name="pi" value="${pi}" lazy_eval="false"/>${pi}"#,
    );
    let expansion = process_str(&source, "/base", &XacroOptions::without_environment()).unwrap();
    let warnings: Vec<&Warning> = expansion
        .diagnostics()
        .iter()
        .map(|diagnostic| &diagnostic.warning)
        .collect();
    let redefined = Warning::RedefinedGlobal { name: "pi".into() };
    assert_eq!(warnings, [&redefined, &redefined]);
    assert_eq!(expansion.xml(), written("<a>3</a>\n"));
}

#[test]
fn comments_directly_before_a_property_are_removed() {
    let source = doc(
        "\n  <!-- A -->\n\n  <!-- B -->\n  <!-- C --><!-- D -->\n  <xacro:property name=\"p\" value=\"1\"/>\n  <!-- E -->\n  <xacro:property name=\"q\" value=\"1\"/>\n  <b/>\n",
    );
    assert_eq!(
        expand(&source),
        written("<a>\n  <!-- A -->\n  <b/>\n</a>\n")
    );
}

#[test]
fn the_marker_stops_later_removals() {
    let mut doc = parse(b"<a><b/><x/><y/></a>", Declared::Utf8Only).unwrap();
    let root = doc.root();
    let [b, x, y] = doc.children(root).try_into().unwrap();
    let mut marker = Marker::new(&mut doc);
    marker.remove_previous_comments(&mut doc, root, x);
    assert_eq!(doc.children(root).len(), 4);
    assert_eq!(doc.children(root)[..2], [b, x]);
    assert_eq!(doc.children(root)[3], y);
    // A comment now in place of `x` sits before the marker, which stops the
    // removal of the comments before `y`.
    let kept = doc.create(Node::Comment(" kept ".into()));
    for child in doc.children_mut(root).unwrap() {
        if *child == x {
            *child = kept;
        }
    }
    marker.remove_previous_comments(&mut doc, root, y);
    assert_eq!(doc.children(root).len(), 4);
    assert_eq!(doc.children(root)[1], kept);
    assert_eq!(
        write(&doc),
        "<?xml version=\"1.0\" ?>\n<a>\n  <b/>\n  <!-- kept -->\n  <y/>\n</a>\n"
    );
}

#[test]
fn the_marker_is_placed_only_where_the_walk_stops() {
    for (source, placed) in [
        (&b"<a><x/><y/></a>"[..], false),
        (b"<a><!--c--><x/><y/></a>", false),
        (b"<a> <x/><y/></a>", true),
        (b"<a><b/><!--c--><x/><y/></a>", true),
    ] {
        let mut doc = parse(source, Declared::Utf8Only).unwrap();
        let root = doc.root();
        let [.., x, y] = doc.children(root)[..] else {
            panic!("too few children");
        };
        let mut marker = Marker::new(&mut doc);
        marker.remove_previous_comments(&mut doc, root, x);
        let children = doc.children(root);
        let at = children.iter().position(|&child| child == x).unwrap();
        assert_eq!(
            children.len() - at,
            if placed { 3 } else { 2 },
            "{source:?}"
        );
        assert_eq!(children.last(), Some(&y));
        assert!(
            children
                .iter()
                .all(|&child| !matches!(doc.node(child), Some(Node::Comment(_)))),
            "{source:?}"
        );
    }
}

#[test]
fn a_property_that_is_the_first_child_leaves_the_text_after_it_inline() {
    assert_eq!(
        expand(&doc(
            r#"<c><xacro:property name="y" value="/ns"/>${y}</c><d><!--c--><xacro:property name="z" value="/ns"/>${z}</d>"#
        )),
        written("<a>\n  <c>/ns</c>\n  <d>/ns</d>\n</a>\n")
    );
}
