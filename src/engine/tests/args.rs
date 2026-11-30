//! Document-level tests of `xacro:arg`, `xacro.arg`, `$(env)` and
//! `$(optenv)`.

use super::written;
use crate::{ExpandError, Expansion, Warning, XacroOptions, process_str};

/// `body` inside a root element that declares the xacro namespace.
fn doc(body: &str) -> String {
    format!(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</a>"#)
}

/// The expansion of `body` inside a root element, with `options`.
fn expand_with(
    body: &str,
    options: &XacroOptions,
) -> Result<Expansion, ExpandError> {
    process_str(&doc(body), "/base", options).map_err(|error| error.error)
}

/// The XML of the expansion of `body` with the caller arguments `args`.
fn expand(
    body: &str,
    args: &[(&str, &str)],
) -> Result<String, ExpandError> {
    let mut options = XacroOptions::without_environment();
    for (name, value) in args {
        options.insert_arg(*name, *value);
    }
    expand_with(body, &options).map(Expansion::into_xml)
}

/// The warnings of the expansion of `body` with the caller arguments
/// `args`.
fn warnings(
    body: &str,
    args: &[(&str, &str)],
) -> Vec<Warning> {
    let mut options = XacroOptions::without_environment();
    for (name, value) in args {
        options.insert_arg(*name, *value);
    }
    expand_with(body, &options)
        .unwrap()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.warning.clone())
        .collect()
}

#[test]
fn a_declared_default_is_the_value_and_the_element_is_removed() {
    assert_eq!(
        expand(r#"<xacro:arg name="x" default="2"/><b v="$(arg x)"/>"#, &[]),
        Ok(written("<a>\n  <b v=\"2\"/>\n</a>\n"))
    );
}

#[test]
fn a_caller_argument_wins_over_the_default() {
    assert_eq!(
        expand(
            r#"<xacro:arg name="x" default="2"/><b v="$(arg x)"/>"#,
            &[("x", "4")]
        ),
        Ok(written("<a>\n  <b v=\"4\"/>\n</a>\n"))
    );
}

#[test]
fn the_default_of_a_set_argument_is_not_evaluated() {
    let body = r#"<xacro:arg name="x" default="$(arg undefined)"/><b v="$(arg x)"/>"#;
    assert_eq!(
        expand(body, &[("x", "4")]),
        Ok(written("<a>\n  <b v=\"4\"/>\n</a>\n"))
    );
    assert_eq!(
        expand(body, &[]),
        Err(ExpandError::UndefinedArg {
            name: "undefined".into()
        })
    );
}

#[test]
fn the_first_definition_wins_silently() {
    let body = r#"<xacro:arg name="x" default="1"/><xacro:arg name="x" default="2"/><xacro:arg name="x" default="$(arg nope)"/><b v="$(arg x)"/>"#;
    assert_eq!(
        expand(body, &[]),
        Ok(written("<a>\n  <b v=\"1\"/>\n</a>\n"))
    );
    assert_eq!(warnings(body, &[]), []);
}

#[test]
fn the_default_is_evaluated_once_and_stored_as_text() {
    // `${1.50}` is written `1.5`; `${True}` is written `true` (R4); the
    // stored text is what `$(arg)` and `xacro.arg` read, never re-evaluated.
    let body = r#"<xacro:property name="p" value="1"/><xacro:arg name="f" default="${1.50}"/><xacro:arg name="t" default="${True}"/><xacro:arg name="e" default="$${p}"/><xacro:property name="p" value="2"/><b f="$(arg f)" t="${xacro.arg('t')}" e="$(arg e)"/>"#;
    assert_eq!(
        expand(body, &[]),
        Ok(written(
            "<a>\n  <b e=\"${p}\" f=\"1.5\" t=\"true\"/>\n</a>\n"
        ))
    );
}

#[test]
fn defaults_read_earlier_arguments_and_properties_in_document_order() {
    let body = r#"<xacro:property name="p" value="0.5"/><xacro:arg name="foo" default="${p}"/><xacro:arg name="bar" default="$(arg foo)"/><b v="${xacro.arg('bar')}"/>"#;
    assert_eq!(
        expand(body, &[]),
        Ok(written("<a>\n  <b v=\"0.5\"/>\n</a>\n"))
    );
    assert_eq!(
        expand(body, &[("foo", "7")]),
        Ok(written("<a>\n  <b v=\"7\"/>\n</a>\n"))
    );
}

#[test]
fn the_name_is_evaluated() {
    let body = r#"<xacro:property name="n" value="foo"/><xacro:arg name="${n}_arg" default="none"/><b v="$(arg foo_arg)"/>"#;
    assert_eq!(
        expand(body, &[]),
        Ok(written("<a>\n  <b v=\"none\"/>\n</a>\n"))
    );
    assert_eq!(
        expand(body, &[("foo_arg", "set")]),
        Ok(written("<a>\n  <b v=\"set\"/>\n</a>\n"))
    );
}

#[test]
fn an_argument_is_undefined_before_its_declaration() {
    assert_eq!(
        expand(r#"<b v="$(arg x)"/><xacro:arg name="x" default="1"/>"#, &[]),
        Err(ExpandError::UndefinedArg { name: "x".into() })
    );
}

#[test]
fn arguments_declared_in_a_macro_or_conditional_are_global() {
    let body = r#"<xacro:macro name="m"><xacro:arg name="x" default="m"/></xacro:macro><xacro:if value="1"><xacro:arg name="y" default="if"/></xacro:if><xacro:m/><b x="$(arg x)" y="$(arg y)"/>"#;
    assert_eq!(
        expand(body, &[]),
        Ok(written("<a>\n  <b x=\"m\" y=\"if\"/>\n</a>\n"))
    );
}

#[test]
fn an_argument_in_a_dropped_conditional_is_not_declared() {
    let body =
        r#"<xacro:if value="0"><xacro:arg name="x" default="1"/></xacro:if><b v="$(arg x)"/>"#;
    assert_eq!(
        expand(body, &[]),
        Err(ExpandError::UndefinedArg { name: "x".into() })
    );
}

#[test]
fn name_and_default_are_required() {
    for (element, attribute) in [
        (r#"<xacro:arg default="1"/>"#, "name"),
        (r#"<xacro:arg name="x"/>"#, "default"),
        ("<xacro:arg/>", "name"),
    ] {
        assert_eq!(
            expand(element, &[]),
            Err(ExpandError::MissingAttribute {
                element: "xacro:arg".into(),
                attribute: attribute.into(),
            }),
            "{element}"
        );
    }
}

#[test]
fn other_attributes_are_errors_before_evaluation() {
    assert_eq!(
        expand(
            r#"<xacro:arg name="$(arg nope)" default="1" value="2"/>"#,
            &[]
        ),
        Err(ExpandError::UnknownAttribute {
            element: "xacro:arg".into(),
            attribute: "value".into(),
        })
    );
}

#[test]
fn namespace_declarations_are_accepted_and_dropped() {
    assert_eq!(
        expand(
            r#"<xacro:arg name="x" default="1" xmlns:p="urn:p"/><b v="$(arg x)"/>"#,
            &[]
        ),
        expand(r#"<b v="1"/>"#, &[])
    );
}

#[test]
fn content_inside_an_argument_is_an_error() {
    for content in ["<b/>", "text", "<![CDATA[c]]>", "<?p?>"] {
        let element = format!(r#"<xacro:arg name="x" default="1">{content}</xacro:arg>"#);
        assert_eq!(
            expand(&element, &[]),
            Err(ExpandError::UnexpectedContent {
                element: "xacro:arg".into()
            }),
            "{content}"
        );
    }
    let blank = r#"<xacro:arg name="x" default="1"> <!-- c --> </xacro:arg>$(arg x)"#;
    assert_eq!(expand(blank, &[]), Ok(written("<a>1</a>\n")));
}

#[test]
fn comments_before_an_argument_are_removed() {
    assert_eq!(
        expand(
            "<b/><!-- gone -->\n<xacro:arg name=\"x\" default=\"1\"/><c/>",
            &[]
        ),
        Ok(written("<a>\n  <b/>\n  <c/>\n</a>\n"))
    );
}

#[test]
fn an_empty_default_is_an_empty_value() {
    // The empty text the argument expands to stays the element's only
    // child, so the element is written with an end tag, as minidom does.
    assert_eq!(
        expand(r#"<xacro:arg name="x" default=""/>$(arg x)"#, &[]),
        Ok(written("<a></a>\n"))
    );
}

#[test]
fn declared_caller_arguments_are_not_reported_unused() {
    assert_eq!(
        warnings(
            r#"<xacro:arg name="x" default="1"/><xacro:arg name="${'y'}" default="1"/>"#,
            &[("x", "2"), ("y", "3"), ("z", "4")]
        ),
        [Warning::UnusedArgument { name: "z".into() }]
    );
}

#[test]
fn declared_defaults_are_never_reported_unused() {
    assert_eq!(warnings(r#"<xacro:arg name="x" default="1"/>"#, &[]), []);
}

#[test]
fn xacro_arg_reads_the_raw_text_and_marks_the_argument_used() {
    let body = r#"<b v="${xacro.arg('x')}" n="${xacro.arg('x') + '0'}"/>"#;
    assert_eq!(
        expand(body, &[("x", "01")]),
        Ok(written("<a>\n  <b n=\"010\" v=\"01\"/>\n</a>\n"))
    );
    assert_eq!(warnings(body, &[("x", "01")]), []);
}

#[test]
fn xacro_arg_of_an_undefined_argument_is_an_error() {
    assert_eq!(
        expand(r#"<b v="${xacro.arg('nope')}"/>"#, &[]),
        Err(ExpandError::UndefinedArg {
            name: "nope".into()
        })
    );
}

#[test]
fn other_xacro_members_are_unsupported() {
    assert_eq!(
        expand(r#"<b v="${xacro.nonexistent('a b')}"/>"#, &[]),
        Err(ExpandError::UnsupportedConstruct {
            expr: "xacro.nonexistent('a b')".into(),
            construct: "name xacro.nonexistent".into(),
        })
    );
}

#[test]
fn calling_a_non_function_is_a_type_mismatch() {
    assert_eq!(
        expand(
            r#"<xacro:property name="p" value="1"/><b v="${p(2)}"/>"#,
            &[]
        ),
        Err(ExpandError::TypeMismatch {
            expr: "p(2)".into(),
            detail: "call on int".into(),
        })
    );
}

#[test]
fn the_xacro_module_has_no_text() {
    assert_eq!(
        expand(r#"<b v="${xacro}"/>"#, &[]),
        Err(ExpandError::NotStringifiable {
            expr: "${xacro}".into(),
            type_name: "module".into(),
        })
    );
}

/// The expansion of `body` with the environment `vars`.
fn expand_env(
    body: &str,
    vars: &[(&str, &str)],
) -> Result<String, ExpandError> {
    let options = XacroOptions::with_environment(vars.iter().copied());
    expand_with(body, &options).map(Expansion::into_xml)
}

#[test]
fn env_and_optenv_read_the_provided_environment() {
    let body = r#"<b e="$(env ROBOT)" o="$(optenv MODEL)" d="$(optenv NONE a  b)"/>"#;
    assert_eq!(
        expand_env(body, &[("ROBOT", "r2"), ("MODEL", "d2")]),
        Ok(written("<a>\n  <b d=\"a b\" e=\"r2\" o=\"d2\"/>\n</a>\n"))
    );
}

#[test]
fn env_of_a_missing_variable_is_an_error() {
    assert_eq!(
        expand_env(r#"<b e="$(env ROBOT)"/>"#, &[("robot", "r2")]),
        Err(ExpandError::UndefinedEnv {
            name: "ROBOT".into()
        })
    );
}

#[test]
fn env_and_optenv_without_an_environment_are_errors() {
    for body in ["$(env ROBOT)", "$(optenv ROBOT)", "$(optenv ROBOT default)"] {
        assert_eq!(
            expand(body, &[]),
            Err(ExpandError::EnvironmentNotProvided),
            "{body}"
        );
    }
}

#[test]
fn an_environment_value_feeds_expressions_and_argument_defaults() {
    let body = r#"<xacro:arg name="w" default="$(optenv WIDTH 1)"/><b w="${$(arg w) * 2}"/>"#;
    assert_eq!(
        expand_env(body, &[("WIDTH", "0.25")]),
        Ok(written("<a>\n  <b w=\"0.5\"/>\n</a>\n"))
    );
    assert_eq!(
        expand_env(body, &[]),
        Ok(written("<a>\n  <b w=\"2\"/>\n</a>\n"))
    );
}
