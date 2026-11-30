//! Document-level tests of the expansion pass.

use crate::{ExpandError, Location, Warning, XacroError, XacroOptions, process_str};
use std::path::PathBuf;

fn options() -> XacroOptions {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("x", "1");
    options
}

fn expand(source: &str) -> String {
    process_str(source, "/base", &options()).unwrap().into_xml()
}

fn error(source: &str) -> ExpandError {
    process_str(source, "/base", &options()).unwrap_err().error
}

/// `body` as the expansion writes it.
fn written(body: &str) -> String {
    format!("<?xml version=\"1.0\" ?>\n{body}")
}

#[test]
fn xacro_namespace_declaration_is_removed_and_others_kept() {
    assert_eq!(
        expand(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro" xmlns:o="urn:o" o:b="2"/>"#),
        written("<a o:b=\"2\" xmlns:o=\"urn:o\"/>\n")
    );
}

#[test]
fn attributes_and_text_are_evaluated() {
    assert_eq!(
        expand(r#"<a b="$(arg x)"><c d="[$(arg x)]">$(arg x)$${y}</c></a>"#),
        written("<a b=\"1\">\n  <c d=\"[1]\">1${y}</c>\n</a>\n")
    );
}

#[test]
fn namespace_declarations_are_evaluated_too() {
    assert_eq!(
        expand(r#"<a xmlns:p="urn:$(arg x)"/>"#),
        written("<a xmlns:p=\"urn:1\"/>\n")
    );
}

#[test]
fn a_xacro_attribute_on_an_ordinary_element_is_an_error() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x"><b xacro:foo="1"/></a>"#),
        ExpandError::UnknownAttribute {
            element: "b".into(),
            attribute: "xacro:foo".into(),
        }
    );
}

#[test]
fn attribute_checks_precede_evaluation() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x"><b c="$(arg nope)" xacro:foo="1"/></a>"#),
        ExpandError::UnknownAttribute {
            element: "b".into(),
            attribute: "xacro:foo".into(),
        }
    );
}

#[test]
fn target_namespace_below_the_root_is_dropped() {
    assert_eq!(
        expand(r#"<a xmlns:xacro="urn:x"><b xacro:targetNamespace="urn:t" c="1"/></a>"#),
        written("<a>\n  <b c=\"1\"/>\n</a>\n")
    );
}

#[test]
fn target_namespace_on_the_root_is_not_supported_yet() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x" xacro:targetNamespace="urn:t"/>"#),
        ExpandError::UnknownAttribute {
            element: "a".into(),
            attribute: "xacro:targetNamespace".into(),
        }
    );
}

#[test]
fn every_other_xacro_element_is_an_undefined_macro_named_without_prefix() {
    for tag in ["element", "attribute", "foo"] {
        assert_eq!(
            error(&format!(
                r#"<a xmlns:xacro="urn:x"><b><xacro:{tag}/></b></a>"#
            )),
            ExpandError::UndefinedMacro { name: tag.into() }
        );
    }
}

#[test]
fn xacro_tags_are_recognised_by_prefix_whatever_the_namespace() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:not-xacro"><xacro:foo/></a>"#),
        ExpandError::UndefinedMacro { name: "foo".into() }
    );
}

#[test]
fn unprefixed_xacro_tag_names_pass_through() {
    let source = r#"<a><include filename="f"/><property name="p"/><arg name="a"/></a>"#;
    assert_eq!(
        expand(source),
        written(
            "<a>\n  <include filename=\"f\"/>\n  <property name=\"p\"/>\n  <arg name=\"a\"/>\n</a>\n"
        )
    );
}

#[test]
fn a_xacro_root_element_is_an_error() {
    assert_eq!(
        error(r#"<xacro:robot xmlns:xacro="urn:x"/>"#),
        ExpandError::XacroRoot {
            name: "xacro:robot".into()
        }
    );
}

#[test]
fn root_attributes_are_evaluated_before_the_children() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x" b="$(arg nope)"><xacro:foo/></a>"#),
        ExpandError::UndefinedArg {
            name: "nope".into()
        }
    );
}

#[test]
fn the_first_failure_in_document_order_wins() {
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x"><b>$(arg nope)</b><xacro:foo/></a>"#),
        ExpandError::UndefinedArg {
            name: "nope".into()
        }
    );
    assert_eq!(
        error(r#"<a xmlns:xacro="urn:x"><xacro:foo/><b>$(arg nope)</b></a>"#),
        ExpandError::UndefinedMacro { name: "foo".into() }
    );
}

#[test]
fn cdata_comments_and_processing_instructions_are_not_evaluated() {
    let source = "<!--$(arg y)--><a><![CDATA[$(arg y)]]><!--$(arg y)--><?p $(arg y)?></a>";
    assert_eq!(
        expand(source),
        written(
            "<!--$(arg y)-->\n<a>\n<![CDATA[$(arg y)]]>  <!--$(arg y)-->\n  <?p $(arg y)?>\n</a>\n"
        )
    );
}

#[test]
fn cwd_is_the_normalised_base_directory() {
    let expansion = process_str("<a>$(cwd)</a>", "/x/./y/../z/", &options()).unwrap();
    assert_eq!(expansion.xml(), written("<a>/x/z</a>\n"));
}

#[test]
fn errors_are_located_in_the_string_input() {
    let err = process_str("<a>$(arg nope)</a>", "/base", &options()).unwrap_err();
    assert_eq!(
        err,
        XacroError {
            location: Box::new(Location {
                files: vec![None],
                macros: vec![],
            }),
            error: ExpandError::UndefinedArg {
                name: "nope".into()
            },
        }
    );
}

#[test]
fn unused_arguments_are_reported_in_key_order_after_expansion() {
    let mut options = XacroOptions::without_environment();
    for name in ["c", "a", "b"] {
        options.insert_arg(name, "v");
    }
    let expansion = process_str("<r>$(arg b)</r>", "/base", &options).unwrap();
    let warnings: Vec<&Warning> = expansion
        .diagnostics()
        .iter()
        .map(|diagnostic| &diagnostic.warning)
        .collect();
    assert_eq!(
        warnings,
        [
            &Warning::UnusedArgument { name: "a".into() },
            &Warning::UnusedArgument { name: "c".into() },
        ]
    );
    for diagnostic in expansion.diagnostics() {
        assert_eq!(diagnostic.location.files, [None::<PathBuf>]);
    }
}

#[test]
fn argument_use_is_tracked_per_expansion() {
    let options = options();
    let read = process_str("<r>$(arg x)</r>", "/base", &options).unwrap();
    let unread = process_str("<r/>", "/base", &options).unwrap();
    assert_eq!(read.diagnostics(), []);
    assert_eq!(unread.diagnostics().len(), 1);
}

mod args;
mod comments;
mod conditional;
mod include;
mod macros;
mod properties;
