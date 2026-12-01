//! Document-level tests of `xacro:element`, `xacro:attribute`, the root's
//! `xacro:targetNamespace` and namespaces misbound to the xacro namespace.

use super::{error, expand, written};
use crate::{ExpandError, XacroOptions, process_str};
use std::path::PathBuf;

/// `body` inside a root element that declares the xacro namespace.
fn doc(body: &str) -> String {
    format!(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</a>"#)
}

fn invalid_name(name: &str) -> ExpandError {
    ExpandError::InvalidXmlName { name: name.into() }
}

fn on_wrapper(name: &str) -> ExpandError {
    ExpandError::AttributeOnWrapper { name: name.into() }
}

#[test]
fn an_element_takes_its_computed_name_and_keeps_its_attributes_and_children() {
    assert_eq!(
        expand(&doc(
            r#"<xacro:property name="n" value="link"/><xacro:element xacro:name="${n}_1" k="${1+1}"><c/></xacro:element>"#
        )),
        written("<a>\n  <link_1 k=\"2\">\n    <c/>\n  </link_1>\n</a>\n")
    );
}

#[test]
fn an_element_named_with_the_xacro_prefix_is_handled_as_that_tag() {
    assert_eq!(
        expand(&doc(
            r#"<xacro:macro name="m" params="v"><m v="${v}"/></xacro:macro><xacro:element xacro:name="xacro:m" v="3"/><xacro:element xacro:name="xacro:if" value="1"><b/></xacro:element>"#
        )),
        written("<a>\n  <m v=\"3\"/>\n  <b/>\n</a>\n")
    );
}

#[test]
fn an_element_renamed_to_xacro_element_again_lacks_its_name() {
    assert_eq!(
        error(&doc(r#"<xacro:element xacro:name="xacro:element"/>"#)),
        ExpandError::MissingAttribute {
            element: "xacro:element".into(),
            attribute: "xacro:name".into(),
        }
    );
}

#[test]
fn an_element_without_a_name_is_an_error() {
    assert_eq!(
        error(&doc(r#"<xacro:element name="b"/>"#)),
        ExpandError::MissingAttribute {
            element: "xacro:element".into(),
            attribute: "xacro:name".into(),
        }
    );
}

#[test]
fn an_element_name_that_is_not_an_xml_name_is_an_error() {
    for (name, rejected) in [
        ("", ""),
        ("a b", "a b"),
        ("1a", "1a"),
        ("a:b:c", "a:b:c"),
        (":a", ":a"),
        ("a:", "a:"),
        ("${3}", "3"),
        ("${True}", "true"),
        ("${None}", "NoneType"),
    ] {
        assert_eq!(
            error(&doc(&format!(r#"<xacro:element xacro:name="{name}"/>"#))),
            invalid_name(rejected),
            "{name}"
        );
    }
}

#[test]
fn an_element_name_with_an_unbound_prefix_is_an_error() {
    assert_eq!(
        error(&doc(r#"<xacro:element xacro:name="p:b"/>"#)),
        invalid_name("p:b")
    );
}

#[test]
fn an_element_name_may_use_a_prefix_bound_in_scope_or_on_the_element() {
    let source = r#"<a xmlns:xacro="urn:x" xmlns:p="urn:p"><b><xacro:element xacro:name="p:c"/><xacro:element xacro:name="q:d" xmlns:q="urn:q"/></b></a>"#;
    assert_eq!(
        expand(source),
        written(
            "<a xmlns:p=\"urn:p\">\n  <b>\n    <p:c/>\n    <q:d xmlns:q=\"urn:q\"/>\n  </b>\n</a>\n"
        )
    );
}

#[test]
fn an_element_name_may_use_non_ascii_name_characters() {
    assert_eq!(
        expand(&doc(r#"<xacro:element xacro:name="é-1.x·"/>"#)),
        written("<a>\n  <é-1.x·/>\n</a>\n")
    );
}

#[test]
fn an_attribute_is_set_on_the_enclosing_element() {
    assert_eq!(
        expand(&doc(
            r#"<b c="1"><xacro:attribute name="${'d'}" value="${1.5 * 2}"/><e/></b>"#
        )),
        written("<a>\n  <b c=\"1\" d=\"3.0\">\n    <e/>\n  </b>\n</a>\n")
    );
}

#[test]
fn an_attribute_value_is_written_as_str_writes_it() {
    assert_eq!(
        expand(&doc(
            r#"<b><xacro:attribute name="i" value="${3}"/><xacro:attribute name="t" value="${True}"/></b>"#
        )),
        written("<a>\n  <b i=\"3\" t=\"true\"/>\n</a>\n")
    );
}

#[test]
fn an_attribute_with_an_unknown_attribute_is_an_error_before_evaluation() {
    assert_eq!(
        error(&doc(
            r#"<b><xacro:attribute name="${nope}" value="1" extra="2"/></b>"#
        )),
        ExpandError::UnknownAttribute {
            element: "xacro:attribute".into(),
            attribute: "extra".into(),
        }
    );
}

#[test]
fn an_attribute_lacking_name_or_value_is_an_error() {
    for (attrs, missing) in [(r#"value="1""#, "name"), (r#"name="n""#, "value")] {
        assert_eq!(
            error(&doc(&format!("<b><xacro:attribute {attrs}/></b>"))),
            ExpandError::MissingAttribute {
                element: "xacro:attribute".into(),
                attribute: missing.into(),
            }
        );
    }
}

#[test]
fn an_attribute_with_content_is_an_error() {
    assert_eq!(
        error(&doc(
            r#"<b><xacro:attribute name="n" value="1"><c/></xacro:attribute></b>"#
        )),
        ExpandError::UnexpectedContent {
            element: "xacro:attribute".into(),
        }
    );
}

#[test]
fn an_attribute_the_element_already_has_is_an_error() {
    for body in [
        r#"<b n="0"><xacro:attribute name="n" value="1"/></b>"#,
        r#"<b><xacro:attribute name="n" value="1"/><xacro:attribute name="n" value="2"/></b>"#,
    ] {
        assert_eq!(
            error(&doc(body)),
            ExpandError::DuplicateAttribute {
                element: "b".into(),
                attribute: "n".into(),
            }
        );
    }
}

#[test]
fn an_attribute_name_that_is_not_a_bound_xml_name_is_an_error() {
    for (name, rejected) in [
        ("", ""),
        ("a b", "a b"),
        ("p:n", "p:n"),
        ("xacro:n", "xacro:n"),
        ("${3}", "3"),
    ] {
        assert_eq!(
            error(&doc(&format!(
                r#"<b><xacro:attribute name="{name}" value="1"/></b>"#
            ))),
            invalid_name(rejected),
            "{name}"
        );
    }
}

#[test]
fn an_attribute_naming_a_namespace_declaration_is_an_error() {
    for name in ["xmlns", "xmlns:p", "xmlns:xacro"] {
        assert_eq!(
            error(&format!(
                r#"<a xmlns:xacro="urn:x" xmlns:p="urn:p"><b><xacro:attribute name="{name}" value="urn:x"/><p:c/><c/></b></a>"#
            )),
            invalid_name(name),
            "{name}"
        );
    }
}

#[test]
fn an_attribute_name_may_use_a_bound_or_predefined_prefix() {
    let source = r#"<a xmlns:xacro="urn:x" xmlns:p="urn:p"><b><xacro:attribute name="p:n" value="1"/><xacro:attribute name="xml:lang" value="en"/></b></a>"#;
    assert_eq!(
        expand(source),
        written("<a xmlns:p=\"urn:p\">\n  <b p:n=\"1\" xml:lang=\"en\"/>\n</a>\n")
    );
}

#[test]
fn an_attribute_directly_inside_a_conditional_is_an_error() {
    for tag in ["if", "unless"] {
        let value = if tag == "if" { "1" } else { "0" };
        assert_eq!(
            error(&doc(&format!(
                r#"<b><xacro:{tag} value="{value}"><xacro:attribute name="n" value="1"/></xacro:{tag}></b>"#
            ))),
            on_wrapper("n")
        );
    }
}

#[test]
fn an_attribute_directly_inside_a_macro_body_is_an_error() {
    assert_eq!(
        error(&doc(
            r#"<xacro:macro name="m"><xacro:attribute name="n" value="1"/></xacro:macro><b><xacro:m/></b>"#
        )),
        on_wrapper("n")
    );
}

#[test]
fn an_attribute_directly_inside_a_macro_call_is_an_error() {
    assert_eq!(
        error(&doc(
            r#"<xacro:macro name="m"><c/></xacro:macro><b><xacro:m><xacro:attribute name="n" value="1"/></xacro:m></b>"#
        )),
        on_wrapper("n")
    );
    assert_eq!(
        error(&doc(
            r#"<xacro:macro name="m"><c/></xacro:macro><b><xacro:call macro="m"><xacro:attribute name="n" value="1"/></xacro:call></b>"#
        )),
        on_wrapper("n")
    );
}

#[test]
fn an_attribute_directly_inside_a_property_block_is_an_error() {
    assert_eq!(
        error(&doc(
            r#"<xacro:property name="blk"><xacro:attribute name="n" value="1"/></xacro:property><b><xacro:insert_block name="blk"/></b>"#
        )),
        on_wrapper("n")
    );
}

#[test]
fn an_attribute_on_the_element_of_a_block_list_is_an_error() {
    let macro_def =
        r#"<xacro:macro name="m" params="**c"><r><xacro:insert_block name="c"/></r></xacro:macro>"#;
    assert_eq!(
        error(&doc(&format!(
            r#"{macro_def}<xacro:m><c><xacro:attribute name="n" value="1"/><d/></c></xacro:m>"#
        ))),
        on_wrapper("n")
    );
    assert_eq!(
        error(&doc(&format!(
            r#"{macro_def}<xacro:m><c k="1"><d/></c></xacro:m>"#
        ))),
        on_wrapper("k")
    );
}

#[test]
fn an_attribute_inside_a_single_block_is_kept() {
    assert_eq!(
        expand(&doc(
            r#"<xacro:macro name="m" params="*c"><xacro:insert_block name="c"/></xacro:macro><xacro:m><c><xacro:attribute name="n" value="1"/></c></xacro:m>"#
        )),
        written("<a>\n  <c n=\"1\"/>\n</a>\n")
    );
}

#[test]
fn an_attribute_directly_inside_an_included_root_is_an_error() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crate/include");
    let source = doc(r#"<b><xacro:include filename="attribute.xacro"/></b>"#);
    let failure = process_str(&source, fixtures, &XacroOptions::without_environment())
        .unwrap_err()
        .error;
    assert_eq!(failure, on_wrapper("n"));
}

#[test]
fn an_attribute_inside_an_element_inside_a_wrapper_is_kept() {
    assert_eq!(
        expand(&doc(
            r#"<xacro:macro name="m"><c><xacro:attribute name="n" value="1"/></c></xacro:macro><xacro:if value="1"><xacro:m/></xacro:if>"#
        )),
        written("<a>\n  <c n=\"1\"/>\n</a>\n")
    );
}

#[test]
fn a_root_target_namespace_becomes_the_default_namespace() {
    assert_eq!(
        expand(r#"<a xmlns:xacro="urn:x" xacro:targetNamespace="urn:t"><b/></a>"#),
        written("<a xmlns=\"urn:t\">\n  <b/>\n</a>\n")
    );
}

/// Pins a known gap the README and changelog document: the XML reader
/// reports in-scope bindings only, so the undeclaration is lost.
#[test]
fn an_empty_default_namespace_below_a_root_target_namespace_is_not_kept() {
    assert_eq!(
        expand(r#"<a xmlns:xacro="urn:x" xacro:targetNamespace="urn:t"><b xmlns=""><c/></b></a>"#),
        written("<a xmlns=\"urn:t\">\n  <b>\n    <c/>\n  </b>\n</a>\n")
    );
}

#[test]
fn a_root_target_namespace_is_evaluated() {
    assert_eq!(
        expand(r#"<a xmlns:xacro="urn:x" xacro:targetNamespace="${'urn:'+'t'}"/>"#),
        written("<a xmlns=\"urn:t\"/>\n")
    );
    assert_eq!(
        expand(r#"<a xmlns:xacro="urn:x" xacro:targetNamespace="urn:$${t}"/>"#),
        written("<a xmlns=\"urn:${t}\"/>\n")
    );
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x" xacro:targetNamespace="urn:$(arg missing)"/>"#),
        ExpandError::UndefinedArg {
            name: "missing".into()
        }
    );
}

#[test]
fn a_root_target_namespace_evaluated_to_nothing_conflicts_with_the_default_namespace() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x" xmlns="urn:d" xacro:targetNamespace="${''}"/>"#),
        ExpandError::NamespaceConflict {
            prefix: String::new(),
            existing: "urn:d".into(),
            new: String::new(),
        }
    );
}

#[test]
fn an_empty_root_target_namespace_does_nothing() {
    assert_eq!(
        expand(r#"<a xmlns:xacro="urn:x" xacro:targetNamespace=""/>"#),
        written("<a/>\n")
    );
}

#[test]
fn a_root_target_namespace_equal_to_the_default_namespace_is_kept_once() {
    assert_eq!(
        expand(r#"<a xmlns:xacro="urn:x" xmlns="urn:t" xacro:targetNamespace="urn:t"/>"#),
        written("<a xmlns=\"urn:t\"/>\n")
    );
}

#[test]
fn a_root_target_namespace_conflicting_with_the_default_namespace_is_an_error() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x" xmlns="urn:d" xacro:targetNamespace="urn:t"/>"#),
        ExpandError::NamespaceConflict {
            prefix: String::new(),
            existing: "urn:d".into(),
            new: "urn:t".into(),
        }
    );
}

#[test]
fn a_root_target_namespace_naming_the_xacro_namespace_is_an_error() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x" xacro:targetNamespace="urn:x"/>"#),
        ExpandError::MisboundXacroNamespace { name: "a".into() }
    );
}

#[test]
fn another_prefix_bound_to_the_xacro_namespace_is_an_error() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x"><b xmlns:x="urn:x"><x:foo/></b></a>"#),
        ExpandError::MisboundXacroNamespace { name: "b".into() }
    );
    assert_eq!(
        error(r#"<a xmlns:x="urn:x"><b xmlns:xacro="urn:x" x:k="1"/></a>"#),
        ExpandError::MisboundXacroNamespace { name: "b".into() }
    );
}

#[test]
fn a_default_namespace_equal_to_the_xacro_namespace_is_an_error() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x"><b xmlns="urn:x"><foo/></b></a>"#),
        ExpandError::MisboundXacroNamespace { name: "b".into() }
    );
}

#[test]
fn another_prefix_bound_to_another_namespace_is_fine() {
    assert_eq!(
        expand(r#"<a xmlns:xacro="urn:x" xmlns:y="urn:y"><y:b/></a>"#),
        written("<a xmlns:y=\"urn:y\">\n  <y:b/>\n</a>\n")
    );
}
