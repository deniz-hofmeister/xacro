//! Document-level tests of macro definitions and calls, `xacro:call`,
//! blocks and `xacro:insert_block`.

use super::{error, expand, written};
use crate::{ExpandError, MacroFrame, Warning, XacroOptions, process_str};

/// `body` inside a root element that declares the xacro namespace.
fn doc(body: &str) -> String {
    format!(r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</a>"#)
}

/// The expansion of `body` inside a root element.
fn expanded(body: &str) -> String {
    expand(&doc(body))
}

/// The error of expanding `body` in a root element.
fn fails(body: &str) -> ExpandError {
    error(&doc(body))
}

/// `<a>{inner}</a>` as the expansion writes it, `inner` on lines of its
/// own.
fn root(inner: &[&str]) -> String {
    let lines: String = inner.iter().flat_map(|line| ["  ", line, "\n"]).collect();
    written(&format!("<a>\n{lines}</a>\n"))
}

#[test]
fn a_call_expands_the_body_with_its_arguments() {
    assert_eq!(
        expanded(
            r#"<xacro:macro name="m" params="x y"><b x="${x}" y="${y}"/></xacro:macro><xacro:m x="1" y="${1 + 1}"/>"#
        ),
        root(&[r#"<b x="1" y="2"/>"#])
    );
}

#[test]
fn arguments_are_evaluated_eagerly_in_the_caller_and_coerced() {
    let body = r#"<xacro:property name="p" value="1"/><xacro:macro name="m" params="x q s"><b x="${x}" q="${q * 2}" s="${s}"/></xacro:macro><xacro:m x="${p}" q="21" s="'a b'"/><xacro:property name="p" value="2"/>"#;
    assert_eq!(expanded(body), root(&[r#"<b q="42" s="a b" x="1"/>"#]));
}

#[test]
fn macro_has_new_scope_output() {
    let body = r#"
  <xacro:property name="prop" value="outer"/>
  <xacro:macro name="foo">
    <outer prop="${prop}"/>
    <xacro:property name="prop" value="inner"/>
    <xacro:macro name="foo">
      <inner prop="${prop}"/>
    </xacro:macro>
    <xacro:foo/>
  </xacro:macro>
  <xacro:foo/>
  <xacro:foo/>
"#;
    let xml = expanded(body);
    let elements: Vec<&str> = xml
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("<outer") || line.starts_with("<inner"))
        .collect();
    assert_eq!(
        elements,
        [
            r#"<outer prop="outer"/>"#,
            r#"<inner prop="inner"/>"#,
            r#"<outer prop="outer"/>"#,
            r#"<inner prop="inner"/>"#,
        ]
    );
}

#[test]
fn a_redefinition_replaces_the_macro_for_later_calls() {
    assert_eq!(
        expanded(
            r#"<xacro:macro name="m"><b/></xacro:macro><xacro:m/><xacro:macro name="m"><c/></xacro:macro><xacro:m/>"#
        ),
        root(&["<b/>", "<c/>"])
    );
}

#[test]
fn the_body_runs_with_dynamic_scoping() {
    // The body sees the caller's properties and macros, not those where
    // the macro was defined.
    let body = r#"<xacro:macro name="m"><b v="${v}"/><xacro:n/></xacro:macro><xacro:macro name="outer"><xacro:property name="v" value="2"/><xacro:macro name="n"><c/></xacro:macro><xacro:m/></xacro:macro><xacro:outer/>"#;
    assert_eq!(expanded(body), root(&[r#"<b v="2"/>"#, "<c/>"]));
}

#[test]
fn text_inside_macro_call_is_an_error() {
    // test_consider_non_elements_block (test_xacro.py:849-866, ros/xacro
    // da4b384) expects the text to be dropped; ruling R9 makes it an error.
    let source = |content: &str| {
        doc(&format!(
            r#"
<xacro:macro name="foo" params="*block">
  <!-- comment -->
  foo
  <xacro:insert_block name="block" />
</xacro:macro>
<xacro:foo>
  <!-- ignored comment -->{content}
  <a_block />
</xacro:foo>
"#
        ))
    };
    assert_eq!(
        error(&source("\n  ignored text")),
        ExpandError::UnexpectedContent {
            element: "xacro:foo".into()
        }
    );
    let xml = expand(&source(""));
    assert_eq!(
        xml.split_whitespace().collect::<Vec<_>>().join(" "),
        "<?xml version=\"1.0\" ?> <a> <!-- comment --> foo <a_block/> </a>"
    );
}

#[test]
fn cdata_and_text_from_expanded_call_children_are_errors() {
    for content in [
        "<![CDATA[x]]>",
        "<?p x?>",
        r#"<xacro:if value="1">x</xacro:if>"#,
    ] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:macro name="m"/><xacro:m>{content}</xacro:m>"#
            )),
            ExpandError::UnexpectedContent {
                element: "xacro:m".into()
            },
            "{content}"
        );
    }
}

#[test]
fn definitions_as_direct_children_of_a_call_are_errors() {
    for child in [
        r#"<xacro:property name="p" value="1"/>"#,
        r#"<xacro:macro name="n"/>"#,
        r#"<xacro:arg name="x" default="1"/>"#,
    ] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:macro name="m" params="*b"/><xacro:m>{child}<c/></xacro:m>"#
            )),
            ExpandError::UnexpectedContent {
                element: "xacro:m".into()
            },
            "{child}"
        );
    }
}

#[test]
fn call_children_are_expanded_in_the_caller_before_binding() {
    let body = r#"<xacro:property name="v" value="1"/><xacro:macro name="m" params="*b"><xacro:property name="v" value="2"/><xacro:insert_block name="b"/></xacro:macro><xacro:m><c v="${v}"/></xacro:m>"#;
    assert_eq!(expanded(body), root(&[r#"<c v="1"/>"#]));
}

#[test]
fn call_site_blocks_are_evaluated_once() {
    // The block's text `$${v}` becomes `${v}` in the caller and is inserted
    // as it is; upstream evaluates it again, reading `v`.
    let body = r#"<xacro:macro name="m" params="*b **c"><xacro:property name="v" value="1"/><xacro:insert_block name="b"/><xacro:insert_block name="c"/></xacro:macro><xacro:m><b t="$${v}"/><c>$${v}</c></xacro:m>"#;
    assert_eq!(expanded(body), root(&[r#"<b t="${v}"/>"#, "${v}"]));
}

#[test]
fn blocks_bind_in_declaration_order() {
    let body = r#"<xacro:macro name="m" params="*x **y"><p><xacro:insert_block name="y"/></p><xacro:insert_block name="x"/></xacro:macro><xacro:m><first/><second><z/></second></xacro:m>"#;
    assert_eq!(expanded(body), root(&["<p>", "  <z/>", "</p>", "<first/>"]));
}

#[test]
fn too_few_or_too_many_blocks_are_errors() {
    assert_eq!(
        fails(r#"<xacro:macro name="m" params="*x *y"/><xacro:m><b/></xacro:m>"#),
        ExpandError::NotEnoughBlocks {
            macro_name: "m".into()
        }
    );
    assert_eq!(
        fails(r#"<xacro:macro name="m" params="*x"/><xacro:m><b/><c/></xacro:m>"#),
        ExpandError::UnusedBlock {
            macro_name: "m".into(),
            element: "c".into(),
        }
    );
}

#[test]
fn an_attribute_that_names_no_parameter_is_an_error() {
    for attribute in ["z", "b", "xmlns:p", "xacro:x"] {
        let attribute_text = format!(r#"{attribute}="1""#);
        let body = format!(
            r#"<xacro:macro name="m" params="x *b"/><xacro:m x="1" {attribute_text}><c/></xacro:m>"#
        );
        let source = doc(&body).replace("<a xmlns:xacro", r#"<a xmlns:p="urn:p" xmlns:xacro"#);
        assert_eq!(
            error(&source),
            ExpandError::UnknownParameter {
                macro_name: "m".into(),
                param: attribute.into(),
            },
            "{attribute}"
        );
    }
}

#[test]
fn missing_parameters_are_listed_in_declaration_order() {
    assert_eq!(
        fails(r#"<xacro:macro name="m" params="c a:=1 b *x"/><xacro:m><x/></xacro:m>"#),
        ExpandError::MissingParameters {
            macro_name: "m".into(),
            params: vec!["c".into(), "b".into()],
        }
    );
}

#[test]
fn defaults_are_evaluated_in_the_callers_scope_at_each_call() {
    let body = r#"<xacro:macro name="m" params="x:=${p * 2} y:='q r'"><b x="${x}" y="${y}"/></xacro:macro><xacro:property name="p" value="1"/><xacro:m/><xacro:property name="p" value="2"/><xacro:m y="s"/>"#;
    assert_eq!(
        expanded(body),
        root(&[r#"<b x="2" y="q r"/>"#, r#"<b x="4" y="s"/>"#])
    );
}

#[test]
fn default_naming_sibling_parameter_is_an_error() {
    // test_no_double_evaluation (test_xacro.py:1290-1298, ros/xacro
    // da4b384) expects `b:=${a}` to read the caller's `a`; ruling R9 makes
    // a default naming another parameter an error.
    let source = r#"
<a xmlns:xacro="http://www.ros.org/xacro">
  <xacro:macro name="foo" params="a b:=${a} c:=$${a}"> a=${a} b=${b} c=${c} </xacro:macro>
  <xacro:property name="a" value="1"/>
  <xacro:property name="d" value="$${a}"/>
  <d d="${d}"><xacro:foo a="2"/></d>
</a>"#;
    assert_eq!(
        error(source),
        ExpandError::SiblingDefault {
            macro_name: "foo".into(),
            param: "b".into(),
            referenced: "a".into(),
        }
    );
    assert_eq!(
        fails(r#"<xacro:macro name="m" params="a b:=^|${a + 1}"/><xacro:m a="1"/>"#),
        ExpandError::SiblingDefault {
            macro_name: "m".into(),
            param: "b".into(),
            referenced: "a".into(),
        }
    );
}

#[test]
fn a_sibling_named_through_a_substitution_is_an_error() {
    // Each default would read the caller's `a` (1), not the argument 100.
    let mut options = XacroOptions::without_environment();
    options.insert_arg("n", "a");
    options.insert_arg("one", "1");
    options.insert_arg("1", "outer");
    for default in ["${a + $(arg one)}", "$(arg ${a})", "${$(arg n)}"] {
        let source = doc(&format!(
            r#"<xacro:property name="a" value="1"/><xacro:macro name="m" params="a b:={default}"><v b="${{b}}"/></xacro:macro><xacro:m a="100"/>"#
        ));
        assert_eq!(
            process_str(&source, "/base", &options).unwrap_err().error,
            ExpandError::SiblingDefault {
                macro_name: "m".into(),
                param: "b".into(),
                referenced: "a".into(),
            },
            "{default}"
        );
    }
}

#[test]
fn a_default_may_resolve_a_property_that_reads_a_name_like_a_sibling() {
    let body = r#"<xacro:property name="a" value="1"/><xacro:property name="q" value="${a + 1}"/><xacro:macro name="m" params="a b:=${q}"><v a="${a}" b="${b}"/></xacro:macro><xacro:m a="100"/>"#;
    assert_eq!(expanded(body), root(&[r#"<v a="100" b="2"/>"#]));
}

#[test]
fn escaped_default_and_property_are_not_reevaluated() {
    let source = r#"
<a xmlns:xacro="http://www.ros.org/xacro">
  <xacro:macro name="foo" params="a c:=$${a}"> a=${a} c=${c} </xacro:macro>
  <xacro:property name="a" value="1"/>
  <xacro:property name="d" value="$${a}"/>
  <d d="${d}"><xacro:foo a="2"/></d>
</a>"#;
    assert_eq!(expand(source), root(&[r#"<d d="${a}"> a=2 c=${a} </d>"#]));
}

#[test]
fn forwarding_reads_the_callers_property_else_the_default() {
    let body = r#"<xacro:macro name="m" params="x:=^|7 y:=^"><b x="${x}" y="${y}"/></xacro:macro><xacro:property name="y" value="1"/><xacro:m/><xacro:property name="x" value="2"/><xacro:m/>"#;
    assert_eq!(
        expanded(body),
        root(&[r#"<b x="7" y="1"/>"#, r#"<b x="2" y="1"/>"#])
    );
    assert_eq!(
        fails(r#"<xacro:macro name="m" params="x:=^"/><xacro:m/>"#),
        ExpandError::UndefinedForward {
            macro_name: "m".into(),
            param: "x".into(),
        }
    );
}

#[test]
fn forwarding_a_global_no_property_defines_is_an_error() {
    for params in ["pi:=^", "pi:=^|3"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:macro name="m" params="{params}"/><xacro:m/>"#
            )),
            ExpandError::ShadowedGlobal { name: "pi".into() },
            "{params}"
        );
    }
}

#[test]
fn parameters_named_like_globals_warn_at_each_call() {
    let source =
        doc(r#"<xacro:macro name="m" params="pi str:=1"/><xacro:m pi="1"/><xacro:m pi="2"/>"#);
    let expansion = process_str(&source, "/base", &XacroOptions::without_environment()).unwrap();
    let warnings: Vec<&Warning> = expansion
        .diagnostics()
        .iter()
        .map(|diagnostic| &diagnostic.warning)
        .collect();
    let pi = Warning::RedefinedGlobal { name: "pi".into() };
    let str = Warning::RedefinedGlobal { name: "str".into() };
    assert_eq!(warnings, [&pi, &str, &pi, &str]);
}

#[test]
fn the_macro_elements_own_attributes_are_never_evaluated() {
    // `params` holds a `$(arg)` that would fail if evaluated as text.
    let body =
        r#"<xacro:macro name="m" params="x:=$(arg y)"><b x="${x}"/></xacro:macro><xacro:m x="1"/>"#;
    assert_eq!(expanded(body), root(&[r#"<b x="1"/>"#]));
}

#[test]
fn xacro_prefixed_macro_name_is_an_error() {
    // test_macro_name_with_colon (test_xacro.py:1273-1281, ros/xacro
    // da4b384) expects the prefix to be stripped with a warning; ruling R9
    // makes it an error.
    assert_eq!(
        fails(r#"<xacro:macro name="xacro:my_macro"><foo/></xacro:macro><xacro:my_macro/>"#),
        ExpandError::InvalidMacroName {
            name: "xacro:my_macro".into()
        }
    );
}

#[test]
fn empty_reserved_and_dotted_macro_names_are_errors() {
    for name in [
        "",
        "call",
        "if",
        "unless",
        "property",
        "include",
        "arg",
        "macro",
        "insert_block",
        "element",
        "attribute",
        "a.b",
    ] {
        assert_eq!(
            fails(&format!(r#"<xacro:macro name="{name}"/>"#)),
            ExpandError::InvalidMacroName { name: name.into() },
            "{name}"
        );
    }
}

#[test]
fn macro_definitions_check_their_attributes() {
    assert_eq!(
        fails(r#"<xacro:macro params="x"/>"#),
        ExpandError::MissingAttribute {
            element: "xacro:macro".into(),
            attribute: "name".into(),
        }
    );
    assert_eq!(
        fails(r#"<xacro:macro name="m" value="1"/>"#),
        ExpandError::UnknownAttribute {
            element: "xacro:macro".into(),
            attribute: "value".into(),
        }
    );
}

#[test]
fn parameter_grammar_errors_surface_at_definition() {
    let m = || "m".to_owned();
    for (params, expected) in [
        (
            "x:=",
            ExpandError::EmptyDefault {
                macro_name: m(),
                param: "x".into(),
            },
        ),
        (
            "x x",
            ExpandError::DuplicateParameter {
                macro_name: m(),
                param: "x".into(),
            },
        ),
        (
            "*x:=1",
            ExpandError::BlockParameterDefault {
                macro_name: m(),
                param: "x".into(),
            },
        ),
        (
            "x-y",
            ExpandError::InvalidParameterName {
                macro_name: m(),
                param: "x-y".into(),
            },
        ),
    ] {
        assert_eq!(
            fails(&format!(r#"<xacro:macro name="m" params="{params}"/>"#)),
            expected,
            "{params}"
        );
    }
}

#[test]
fn whitespace_only_params_declare_none_and_line_feeds_separate() {
    assert_eq!(
        expanded(r#"<xacro:macro name="m" params=" &#10; "><b/></xacro:macro><xacro:m/>"#),
        root(&["<b/>"])
    );
    // Upstream drops `z:=3`: after a parameter with a default it keeps the
    // text only up to the first line feed that follows more text.
    assert_eq!(
        expanded(
            r#"<xacro:macro name="m" params="x:=1&#10;y:=2&#10;z:=3"><b x="${x}" y="${y}" z="${z}"/></xacro:macro><xacro:m/>"#
        ),
        root(&[r#"<b x="1" y="2" z="3"/>"#])
    );
}

#[test]
fn comments_before_definitions_and_calls_are_removed() {
    let body = "\n  <!-- kept -->\n\n  <!-- gone -->\n  <xacro:macro name=\"m\"><b/></xacro:macro>\n  <!-- gone too -->\n  <xacro:m/>\n  <c/>\n";
    assert_eq!(expanded(body), root(&["<!-- kept -->", "<b/>", "<c/>"]));
}

#[test]
fn dynamic_calls_evaluate_the_macro_name() {
    let body = r#"<xacro:macro name="m" params="x"><b x="${x}"/></xacro:macro><xacro:property name="n" value="m"/><xacro:call macro="${n}" x="1"/>"#;
    assert_eq!(expanded(body), root(&[r#"<b x="1"/>"#]));
}

#[test]
fn dynamic_calls_need_a_macro_name_no_macro_reserves() {
    for call in ["<xacro:call/>", r#"<xacro:call macro=""/>"#] {
        assert_eq!(
            fails(call),
            ExpandError::MissingAttribute {
                element: "xacro:call".into(),
                attribute: "macro".into(),
            },
            "{call}"
        );
    }
    for name in ["call", "if", "property", "insert_block", "xacro:m", ""] {
        let body =
            format!(r#"<xacro:property name="n" value="'{name}'"/><xacro:call macro="${{n}}"/>"#);
        assert_eq!(
            fails(&body),
            ExpandError::InvalidMacroName { name: name.into() },
            "{name}"
        );
    }
}

#[test]
fn an_undefined_macro_is_an_error() {
    assert_eq!(
        fails("<xacro:ns.m/>"),
        ExpandError::UndefinedMacro {
            name: "ns.m".into()
        }
    );
}

#[test]
fn errors_in_a_body_name_the_macro_calls_in_progress() {
    let err = process_str(
        &doc(r#"<xacro:macro name="inner">${nope}</xacro:macro><xacro:macro name="outer"><xacro:inner/></xacro:macro><xacro:outer/>"#),
        "/base",
        &XacroOptions::without_environment(),
    )
    .unwrap_err();
    let frame = |name: &str| MacroFrame {
        name: name.into(),
        file: None,
    };
    assert_eq!(err.location.macros, [frame("outer"), frame("inner")]);
    assert!(matches!(err.error, ExpandError::UndefinedName { .. }));
}

#[test]
fn namespace_declarations_of_the_body_are_lifted_to_the_parent() {
    let body = r#"<xacro:macro name="m" xmlns:p="urn:p"><p:b/></xacro:macro><c><xacro:m/></c>"#;
    assert_eq!(
        expanded(body),
        root(&[r#"<c xmlns:p="urn:p">"#, "  <p:b/>", "</c>"])
    );
    // Through a body that calls another macro, and a kept conditional.
    let nested = r#"<xacro:macro name="m" xmlns:p="urn:p"><p:b/></xacro:macro><xacro:macro name="n"><xacro:if value="1"><xacro:m/></xacro:if></xacro:macro><c><xacro:n/></c>"#;
    assert_eq!(
        expanded(nested),
        root(&[r#"<c xmlns:p="urn:p">"#, "  <p:b/>", "</c>"])
    );
}

#[test]
fn namespace_declarations_of_a_block_list_element_are_lifted_to_the_parent() {
    // Upstream inserts only the children of the `**` block's element, so its
    // declaration is lost and `p:c` is written with an unbound prefix.
    let body = r#"<xacro:macro name="m" params="**b"><d><xacro:insert_block name="b"/></d></xacro:macro><xacro:m><w xmlns:p="urn:p"><p:c/></w></xacro:m>"#;
    assert_eq!(
        expanded(body),
        root(&[r#"<d xmlns:p="urn:p">"#, "  <p:c/>", "</d>"])
    );
}

#[test]
fn an_inconsistent_lifted_namespace_is_an_error() {
    let body = r#"<xacro:macro name="m" xmlns:p="urn:p"><p:b/></xacro:macro><c xmlns:p="urn:other"><xacro:m/></c>"#;
    assert_eq!(
        fails(body),
        ExpandError::NamespaceConflict {
            prefix: "p".into(),
            existing: "urn:other".into(),
            new: "urn:p".into(),
        }
    );
}

#[test]
fn a_property_without_a_value_is_a_block_expanded_where_inserted() {
    let body = r#"<xacro:property name="v" value="1"/><xacro:property name="b"><c v="${v}"/>t</xacro:property><xacro:macro name="m"><xacro:property name="v" value="2"/><d><xacro:insert_block name="b"/></d></xacro:macro><xacro:m/><xacro:insert_block name="b"/>"#;
    assert_eq!(
        expanded(body),
        root(&[
            "<d>",
            r#"  <c v="2"/>"#,
            "  t",
            "</d>",
            r#"<c v="1"/>"#,
            "t"
        ])
    );
}

#[test]
fn a_block_and_a_property_may_share_a_name() {
    let body = r#"<xacro:property name="b" value="1"/><xacro:property name="b"><c/></xacro:property><d v="${b}"><xacro:insert_block name="b"/></d>"#;
    assert_eq!(expanded(body), root(&[r#"<d v="1">"#, "  <c/>", "</d>"]));
}

#[test]
fn single_and_multi_blocks_of_one_name_are_ambiguous() {
    let body = r#"<xacro:property name="b"><c/></xacro:property><xacro:macro name="m" params="*b"><xacro:insert_block name="b"/></xacro:macro><xacro:m><d/></xacro:m>"#;
    assert_eq!(
        fails(body),
        ExpandError::AmbiguousBlock { name: "b".into() }
    );
}

#[test]
fn an_undefined_block_is_an_error() {
    assert_eq!(
        fails(r#"<xacro:insert_block name="b"/>"#),
        ExpandError::UndefinedBlock { name: "b".into() }
    );
}

#[test]
fn insert_block_checks_its_attributes_and_content() {
    assert_eq!(
        fails("<xacro:insert_block/>"),
        ExpandError::MissingAttribute {
            element: "xacro:insert_block".into(),
            attribute: "name".into(),
        }
    );
    assert_eq!(
        fails(r#"<xacro:insert_block name="b" x="1"/>"#),
        ExpandError::UnknownAttribute {
            element: "xacro:insert_block".into(),
            attribute: "x".into(),
        }
    );
    assert_eq!(
        fails(
            r#"<xacro:property name="b"><c/></xacro:property><xacro:insert_block name="b">x</xacro:insert_block>"#
        ),
        ExpandError::UnexpectedContent {
            element: "xacro:insert_block".into()
        }
    );
}

#[test]
fn parent_and_global_scopes_reach_the_callers_tables() {
    let body = r#"<xacro:macro name="inner"><xacro:property name="p" value="1" scope="parent"/><xacro:property name="g" value="2" scope="global"/></xacro:macro><xacro:macro name="outer"><xacro:inner/><b p="${p}"/></xacro:macro><xacro:outer/><c g="${g}"/>"#;
    assert_eq!(expanded(body), root(&[r#"<b p="1"/>"#, r#"<c g="2"/>"#]));
    assert_eq!(
        expanded(
            r#"<xacro:macro name="m"><xacro:property name="p" value="1" scope="parent"/></xacro:macro><xacro:m/>${p}"#
        ),
        written("<a>1</a>\n")
    );
}
