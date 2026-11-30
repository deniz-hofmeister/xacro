//! Document-level tests of `xacro:if` and `xacro:unless`.

use super::{error, expand, written};
use crate::{
    ExpandError,
    dom::read::{Declared, parse},
    engine::comments::Marker,
};

/// `body` inside a root element that declares the xacro namespace.
fn doc(body: &str) -> String {
    format!(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</a>"#)
}

/// The expansion of `<xacro:if value="{condition}"><b/></xacro:if>` inside
/// a root element.
fn condition(condition: &str) -> Result<String, ExpandError> {
    let source = doc(&format!(r#"<xacro:if value="{condition}"><b/></xacro:if>"#));
    crate::process_str(&source, "/base", &super::options())
        .map(crate::Expansion::into_xml)
        .map_err(|error| error.error)
}

fn not_boolean(
    condition: &str,
    value: &str,
) -> ExpandError {
    ExpandError::NotBoolean {
        condition: condition.into(),
        value: value.into(),
    }
}

const KEPT: &str = "<a>\n  <b/>\n</a>\n";
const DROPPED: &str = "<a/>\n";

#[test]
fn float_condition_is_an_error() {
    assert_eq!(
        condition("${3*0.1}"),
        Err(not_boolean("${3*0.1}", "0.30000000000000004"))
    );
}

#[test]
fn a_zero_float_condition_is_an_error() {
    assert_eq!(condition("${0.0}"), Err(not_boolean("${0.0}", "0.0")));
}

#[test]
fn float_text_is_not_a_boolean() {
    assert_eq!(condition("1.0"), Err(not_boolean("1.0", "1.0")));
}

#[test]
fn an_empty_condition_is_not_a_boolean() {
    assert_eq!(condition(""), Err(not_boolean("", "")));
}

#[test]
fn a_none_condition_is_not_a_boolean() {
    assert_eq!(condition("${None}"), Err(not_boolean("${None}", "None")));
}

#[test]
fn an_int_with_a_leading_zero_is_ambiguous() {
    assert_eq!(
        condition("01"),
        Err(ExpandError::AmbiguousLiteral { value: "01".into() })
    );
}

#[test]
fn an_int_beyond_i64_is_unrepresentable() {
    assert_eq!(
        condition("99999999999999999999"),
        Err(ExpandError::UnrepresentableLiteral {
            value: "99999999999999999999".into()
        })
    );
}

#[test]
fn an_int_condition_may_be_surrounded_by_whitespace() {
    assert_eq!(condition(" 1 "), Ok(written(KEPT)));
    assert_eq!(condition(" 0 "), Ok(written(DROPPED)));
}

#[test]
fn bools_ints_and_the_four_words_select() {
    for (value, kept) in [
        ("true", true),
        ("True", true),
        ("false", false),
        ("False", false),
        ("${1 == 1}", true),
        ("${-3}", true),
        ("${0}", false),
        ("$(arg x)", true),
    ] {
        let expected = written(if kept { KEPT } else { DROPPED });
        assert_eq!(condition(value), Ok(expected), "{value}");
    }
}

#[test]
fn unless_keeps_its_content_when_the_condition_is_false() {
    assert_eq!(
        expand(&doc(
            r#"<xacro:unless value="0"><b/></xacro:unless><xacro:unless value="1"><c/></xacro:unless>"#
        )),
        written(KEPT)
    );
}

#[test]
fn a_false_branch_is_never_evaluated() {
    for tag in ["if", "unless"] {
        let value = if tag == "if" { "false" } else { "true" };
        let source = doc(&format!(
            r#"<xacro:{tag} value="{value}"><b c="${{undefined}}">${{undefined}}<xacro:foo/></b><xacro:foo/></xacro:{tag}>"#
        ));
        assert_eq!(expand(&source), written(DROPPED), "{tag}");
    }
}

#[test]
fn a_kept_branch_is_expanded_in_place_of_the_element() {
    assert_eq!(
        expand(&doc(
            r#"<x/><xacro:if value="1"><b c="${1+1}"/>t<!-- c --></xacro:if><y/>"#
        )),
        written("<a>\n  <x/>\n  <b c=\"2\"/>\n  t\n  <!-- c -->\n  <y/>\n</a>\n")
    );
}

#[test]
fn a_kept_branch_reports_its_errors() {
    assert_eq!(
        error(&doc(r#"<xacro:if value="1"><xacro:foo/></xacro:if>"#)),
        ExpandError::UndefinedMacro { name: "foo".into() }
    );
}

#[test]
fn a_conditional_opens_no_scope() {
    assert_eq!(
        expand(&doc(
            r#"<xacro:if value="1"><xacro:property name="p" value="2"/></xacro:if><b c="${p}"/>"#
        )),
        written("<a>\n  <b c=\"2\"/>\n</a>\n")
    );
}

#[test]
fn a_missing_value_is_an_error() {
    assert_eq!(
        error(&doc(r"<xacro:if><b/></xacro:if>")),
        ExpandError::MissingAttribute {
            element: "xacro:if".into(),
            attribute: "value".into(),
        }
    );
}

#[test]
fn another_attribute_is_an_error_before_evaluation() {
    assert_eq!(
        error(&doc(
            r#"<xacro:unless value="${undefined}" name="n"><b/></xacro:unless>"#
        )),
        ExpandError::UnknownAttribute {
            element: "xacro:unless".into(),
            attribute: "name".into(),
        }
    );
}

#[test]
fn a_namespace_declaration_on_a_conditional_is_an_error() {
    assert_eq!(
        error(&doc(
            r#"<xacro:if value="1" xmlns:f="urn:f"><f:b/></xacro:if>"#
        )),
        ExpandError::UnknownAttribute {
            element: "xacro:if".into(),
            attribute: "xmlns:f".into(),
        }
    );
}

#[test]
fn comments_before_a_conditional_are_removed() {
    for value in ["0", "1"] {
        let source = doc(&format!(
            "<x/>\n\n<!-- kept -->\n\n<!-- removed -->\n<xacro:if value=\"{value}\"><b/></xacro:if>"
        ));
        let content = if value == "1" { "\n  <b/>" } else { "" };
        assert_eq!(
            expand(&source),
            written(&format!("<a>\n  <x/>\n  <!-- kept -->{content}\n</a>\n")),
            "{value}"
        );
    }
}

#[test]
fn the_marker_follows_the_children_it_was_placed_among() {
    let mut doc = parse(
        b"<a><w><x/><t/><y/></w><b><z/><u/><v/></b></a>",
        Declared::Utf8Only,
    )
    .unwrap();
    let root = doc.root();
    let [w, b] = doc.children(root).try_into().unwrap();
    let [_, t, _] = doc.children(w).try_into().unwrap();
    let [_, u, _] = doc.children(b).try_into().unwrap();
    let mut marker = Marker::new(&mut doc);
    marker.remove_previous_comments(&mut doc, w, t);
    assert_eq!(doc.children(w).len(), 4);
    // Hoist the children of `w`, the marker among them, into the root.
    let hoisted = std::mem::take(doc.children_mut(w).unwrap());
    doc.children_mut(root).unwrap().splice(0..1, hoisted);
    marker.moved(w, root);
    marker.remove_previous_comments(&mut doc, b, u);
    assert_eq!(doc.children(root).len(), 4);
    assert_eq!(doc.children(b).len(), 4);
}
