//! Document-level tests of lists, tuples, dicts and their methods in
//! expressions: values kept by properties and macro arguments, the text
//! they become, and the errors they raise with the expression named.

use super::{error, expand, written};
use crate::{ExpandError, Warning, XacroOptions, process_str};

/// `body` inside a root element that declares the xacro namespace.
fn doc(body: &str) -> String {
    format!(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</a>"#)
}

/// The content of `<a>…</a>` after expanding `body` in it, with each run
/// of whitespace as one space and none at either end.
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

#[test]
fn membership_in_a_dict_is_written_in_lowercase() {
    // Replaces upstream's `test_yaml_support_key_in_dict`, dropped by
    // ruling R4, with a dict built by `dict` in place of the YAML file.
    let body = r#"<xacro:property name="settings" value="${dict(arms=2, legs=0)}"/>${'arms' in settings} ${'baz' in settings}"#;
    assert_eq!(text(body), "true false");
}

#[test]
fn properties_and_arguments_keep_containers() {
    let body = r#"<xacro:property name="l" value="${[1, 2]}"/><xacro:property name="t" value="${(l, 'x')}"/>${l} ${t} ${t[0][-1]}"#;
    assert_eq!(text(body), "[1, 2] ([1, 2], 'x') 2");
    let call = r#"<xacro:macro name="m" params="d">${d['k']}</xacro:macro><xacro:m d="${dict(k=[True])}"/>"#;
    assert_eq!(text(call), "[true]");
    let attribute = r#"<b c="${dict(a=1.5, b=None)}" d="${()}"/>"#;
    assert_eq!(
        expand(&doc(attribute)),
        written("<a>\n  <b c=\"{'a': 1.5, 'b': None}\" d=\"()\"/>\n</a>\n")
    );
}

#[test]
fn comprehension_names_hide_properties_only_inside() {
    let body = r#"<xacro:property name="i" value="10"/><xacro:property name="abc" value="${[1, 2, 3]}"/>${[abc[i] * i for i in [0, 1, 2] if i]} ${i}"#;
    assert_eq!(text(body), "[2, 6] 10");
}

#[test]
fn the_corpus_methods_work_on_properties() {
    // As `husarion_rosbot_ros` uses them in `camera_mount.urdf.xacro`.
    let body = r#"<xacro:property name="parent_link" value="base_link"/><xacro:property name="component" value="${dict(camera_mount_angle_1=0.5)}"/>${parent_link.rstrip('_link')} ${component.get('camera_mount_angle_1', 0.0)} ${component.get('camera_mount_angle_2', 0.0)}"#;
    assert_eq!(text(body), "base 0.5 0.0");
    let lower = r#"<xacro:property name="s" value="AbCd"/><xacro:property name="s" value="${s.lower()}" lazy_eval="false"/>${s} ${'x y'.split()} ${'x,y'.split(',')[1]} ${'xy'.startswith(('a', 'x'))}"#;
    assert_eq!(text(lower), "abcd ['x', 'y'] y true");
}

#[test]
fn container_errors_name_the_expression() {
    assert_eq!(
        fails("${[1, 2][2]}"),
        ExpandError::IndexOutOfRange {
            expr: "[1, 2][2]".into()
        }
    );
    assert_eq!(
        fails("${dict(a=1)['b']}"),
        ExpandError::MissingKey {
            expr: "dict(a=1)['b']".into(),
            key: "'b'".into()
        }
    );
    assert_eq!(
        fails("${[0] * 1048577}"),
        ExpandError::SizeLimit { limit: 1 << 20 }
    );
    assert_eq!(
        fails("${'a'.upper()}"),
        ExpandError::UnsupportedConstruct {
            expr: "'a'.upper()".into(),
            construct: "attribute .upper of str".into()
        }
    );
}

#[test]
fn the_first_closing_brace_ends_an_expression() {
    // As upstream: a dict display cannot be written inside `${…}`.
    assert_eq!(
        fails("${{'a': 1}}"),
        ExpandError::ExpressionSyntax {
            expr: "{'a': 1".into(),
            offset: 7
        }
    );
}

#[test]
fn a_container_is_not_a_condition() {
    assert_eq!(
        fails(r#"<xacro:if value="${[1]}"/>"#),
        ExpandError::NotBoolean {
            condition: "${[1]}".into(),
            value: "[1]".into()
        }
    );
    assert_eq!(
        fails(r#"<xacro:if value="${'a'.lower}"/>"#),
        ExpandError::NotBoolean {
            condition: "${'a'.lower}".into(),
            value: "builtin_function_or_method".into()
        }
    );
}

#[test]
fn print_location_keyword_controls_the_location_diagnostic() {
    let source = doc(
        "${xacro.warning('w', print_location=False)}${xacro.message('m', print_location=True)}",
    );
    let expansion = process_str(&source, "/base", &XacroOptions::without_environment()).unwrap();
    let warnings: Vec<&Warning> = expansion
        .diagnostics()
        .iter()
        .map(|diagnostic| &diagnostic.warning)
        .collect();
    assert_eq!(
        warnings,
        [
            &Warning::UserWarning { text: "w".into() },
            &Warning::Message { text: "m".into() },
            &Warning::PrintLocation
        ]
    );
}

#[test]
fn a_keyword_argument_in_a_default_does_not_read_a_sibling_parameter() {
    let body = r#"<xacro:macro name="m" params="a:=2 b:=${dict(a=1)['a']}">${a} ${b}</xacro:macro><xacro:m/>"#;
    assert_eq!(text(body), "2 1");
    let reads =
        r#"<xacro:macro name="m" params="a:=2 b:=${dict(c=a)}">${b}</xacro:macro><xacro:m/>"#;
    assert_eq!(
        fails(reads),
        ExpandError::SiblingDefault {
            macro_name: "m".into(),
            param: "b".into(),
            referenced: "a".into()
        }
    );
}
