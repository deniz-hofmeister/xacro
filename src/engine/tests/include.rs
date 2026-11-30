//! Document-level tests of `xacro:include`, namespaces and
//! `xacro.abs_filename`, on the files under `tests/fixtures/crate/include`.

use super::written;
use crate::{ExpandError, Expansion, XacroError, XacroOptions, process_str};
use std::{io, path::PathBuf};

/// The directory of the include fixtures, the base directory of every
/// expansion here.
fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crate/include")
}

/// The expansion of `body` inside a root element that declares the xacro
/// namespace.
fn run(body: &str) -> Result<Expansion, XacroError> {
    let source = format!(r#"<r xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</r>"#);
    process_str(&source, fixtures(), &XacroOptions::without_environment())
}

/// The XML of the expansion of `body`.
fn expanded(body: &str) -> String {
    run(body).unwrap().into_xml()
}

/// The error expanding `body` fails with.
fn fails(body: &str) -> ExpandError {
    run(body).unwrap_err().error
}

/// The written document whose root `r` has the `children`, one per line.
fn root(children: &[&str]) -> String {
    let lines: Vec<String> = children
        .iter()
        .map(|child| format!("  {child}\n"))
        .collect();
    written(&format!("<r>\n{}</r>\n", lines.concat()))
}

#[test]
fn the_content_of_the_included_root_replaces_the_include() {
    assert_eq!(
        expanded(r#"<b/><xacro:include filename="inner.xacro"/><c/>"#),
        root(&["<b/>", "<i/>", "<c/>"])
    );
}

#[test]
fn definitions_of_an_included_file_are_visible_after_it() {
    assert_eq!(
        expanded(r#"<xacro:include filename="inner.xacro"/><xacro:m x="${p + 1}"/>"#),
        root(&["<i/>", r#"<m p="1" x="2"/>"#])
    );
}

#[test]
fn a_glob_includes_every_match_in_sorted_order() {
    assert_eq!(
        expanded(r#"<xacro:include filename="glob/a*.xml"/>"#),
        root(&["<a1/>", "<a10/>", "<a2/>", "<a3/>"])
    );
}

#[test]
fn a_glob_without_a_match_is_an_error_unless_optional() {
    assert_eq!(
        fails(r#"<xacro:include filename="glob/z*.xml"/>"#),
        ExpandError::GlobNoMatch {
            pattern: "./glob/z*.xml".into()
        }
    );
    assert_eq!(
        expanded(r#"<xacro:include filename="glob/z*.xml" optional="true"/><b/>"#),
        root(&["<b/>"])
    );
}

#[test]
fn a_glob_ending_in_a_slash_matches_only_directories() {
    assert_eq!(
        fails(r#"<xacro:include filename="glob/a*/"/>"#),
        ExpandError::GlobNoMatch {
            pattern: "./glob/a*/".into()
        }
    );
    assert_eq!(
        fails(r#"<xacro:include filename="glob/s*/" optional="true"/>"#),
        ExpandError::Io {
            path: fixtures().join("./glob/sub1/"),
            kind: io::ErrorKind::IsADirectory,
        }
    );
}

#[test]
fn a_missing_file_is_an_error_unless_optional() {
    assert_eq!(
        fails(r#"<xacro:include filename="missing.xacro"/>"#),
        ExpandError::Io {
            path: fixtures().join("./missing.xacro"),
            kind: io::ErrorKind::NotFound,
        }
    );
    for optional in ["true", "True", "1"] {
        assert_eq!(
            expanded(&format!(
                r#"<xacro:include filename="missing.xacro" optional="{optional}"/><b/>"#
            )),
            root(&["<b/>"]),
            "{optional}"
        );
    }
}

#[test]
fn optional_does_not_hide_a_missing_file_a_nested_include_names() {
    assert_eq!(
        fails(r#"<xacro:include filename="nested_missing.xacro" optional="true"/>"#),
        ExpandError::Io {
            path: fixtures().join("./missing.xacro"),
            kind: io::ErrorKind::NotFound,
        }
    );
}

#[test]
fn optional_does_not_hide_a_directory_or_a_malformed_file() {
    assert_eq!(
        fails(r#"<xacro:include filename="glob" optional="true"/>"#),
        ExpandError::Io {
            path: fixtures().join("./glob"),
            kind: io::ErrorKind::IsADirectory,
        }
    );
    assert!(matches!(
        fails(r#"<xacro:include filename="broken.xml" optional="true"/>"#),
        ExpandError::XmlSyntax { .. }
    ));
}

#[test]
fn optional_is_read_as_written_as_a_boolean() {
    assert_eq!(
        fails(r#"<xacro:include filename="missing.xacro" optional="false"/>"#),
        ExpandError::Io {
            path: fixtures().join("./missing.xacro"),
            kind: io::ErrorKind::NotFound,
        }
    );
    assert_eq!(
        fails(r#"<xacro:include filename="inner.xacro" optional="yes"/>"#),
        ExpandError::NotBoolean {
            condition: "yes".into(),
            value: "yes".into(),
        }
    );
}

#[test]
fn an_include_needs_a_filename_and_takes_only_ns_and_optional() {
    assert_eq!(
        fails("<xacro:include/>"),
        ExpandError::MissingAttribute {
            element: "xacro:include".into(),
            attribute: "filename".into(),
        }
    );
    for attribute in ["file", "xmlns:p"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:include filename="inner.xacro" {attribute}="urn:p"/>"#
            )),
            ExpandError::UnknownAttribute {
                element: "xacro:include".into(),
                attribute: attribute.into(),
            },
            "{attribute}"
        );
    }
}

#[test]
fn children_of_an_include_other_than_comments_are_errors() {
    for content in ["<b/>", "text", "<![CDATA[x]]>"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:include filename="inner.xacro">{content}</xacro:include>"#
            )),
            ExpandError::UnexpectedContent {
                element: "xacro:include".into()
            },
            "{content}"
        );
    }
    assert_eq!(
        expanded(r#"<xacro:include filename="inner.xacro"> <!-- note --> </xacro:include>"#),
        root(&["<i/>"])
    );
}

#[test]
fn comments_directly_before_an_include_are_removed() {
    assert_eq!(
        expanded("\n<!-- gone -->\n<xacro:include filename=\"inner.xacro\"/><b/>"),
        root(&["<i/>", "<b/>"])
    );
}

#[test]
fn namespace_declarations_of_an_included_root_move_to_the_parent() {
    assert_eq!(
        expanded(r#"<p><xacro:include filename="ns_b.xml"/></p>"#),
        root(&["<p xmlns:b=\"urn:b\">", "  <b:c/>", "</p>"])
    );
    assert_eq!(
        expanded(r#"<p xmlns:b="urn:b"><xacro:include filename="ns_b.xml"/></p>"#),
        root(&["<p xmlns:b=\"urn:b\">", "  <b:c/>", "</p>"])
    );
}

#[test]
fn a_conflicting_namespace_declaration_of_an_included_root_is_an_error() {
    assert_eq!(
        fails(r#"<p xmlns:b="urn:other"><xacro:include filename="ns_b.xml"/></p>"#),
        ExpandError::NamespaceConflict {
            prefix: "b".into(),
            existing: "urn:other".into(),
            new: "urn:b".into(),
        }
    );
}

#[test]
fn a_namespace_declaration_conflicting_with_an_ancestor_is_an_error() {
    assert_eq!(
        fails(r#"<p xmlns:b="urn:other"><q><b:x/><xacro:include filename="ns_b.xml"/></q></p>"#),
        ExpandError::NamespaceConflict {
            prefix: "b".into(),
            existing: "urn:other".into(),
            new: "urn:b".into(),
        }
    );
    assert_eq!(
        expanded(r#"<p xmlns:b="urn:b"><q><xacro:include filename="ns_b.xml"/></q></p>"#),
        root(&[
            "<p xmlns:b=\"urn:b\">",
            "  <q xmlns:b=\"urn:b\">",
            "    <b:c/>",
            "  </q>",
            "</p>"
        ])
    );
}

#[test]
fn included_root_attributes_are_evaluated() {
    assert_eq!(
        fails(r#"<xacro:include filename="root_attr.xacro"/>"#),
        ExpandError::UndefinedArg {
            name: "nope".into()
        }
    );
}

#[test]
fn an_included_xacro_root_element_is_an_error() {
    assert_eq!(
        fails(r#"<xacro:include filename="xacro_root.xacro"/>"#),
        ExpandError::XacroRoot {
            name: "xacro:robot".into()
        }
    );
}

#[test]
fn errors_in_an_included_file_are_located_in_it() {
    let err = run(r#"<xacro:include filename="error.xacro"/>"#).unwrap_err();
    assert!(matches!(err.error, ExpandError::UndefinedName { .. }));
    assert_eq!(
        err.location.files,
        [None, Some(PathBuf::from("./error.xacro"))]
    );
    let err = run(r#"<xacro:include filename="missing.xacro"/>"#).unwrap_err();
    assert_eq!(err.location.files, [None]);
}

#[test]
fn a_namespace_holds_the_definitions_of_the_included_file() {
    assert_eq!(
        expanded(
            r#"<xacro:include filename="inner.xacro" ns="n"/><xacro:n.m x="${n.p + 1}"/><xacro:call macro="n.m" x="3"/>"#
        ),
        root(&["<i/>", r#"<m p="1" x="2"/>"#, r#"<m p="1" x="3"/>"#])
    );
    assert_eq!(
        fails(r#"<xacro:include filename="inner.xacro" ns="n"/><b v="${p}"/>"#),
        ExpandError::UndefinedName {
            expr: "p".into(),
            name: "p".into(),
        }
    );
}

#[test]
fn namespace_attributes_fall_back_to_the_including_scope() {
    assert_eq!(
        expanded(
            r#"<xacro:property name="q" value="2"/><xacro:include filename="inner.xacro" ns="n"/><b v="${n.q}" x="${n.xacro.arg is None}"/>"#
        ),
        root(&["<i/>", r#"<b v="2" x="false"/>"#])
    );
}

#[test]
fn macros_in_a_namespace_do_not_see_the_including_scopes_macros() {
    assert_eq!(
        fails(
            r#"<xacro:macro name="outer"><o/></xacro:macro><xacro:include filename="calls_outer.xacro" ns="n"/>"#
        ),
        ExpandError::UndefinedMacro {
            name: "outer".into()
        }
    );
    assert_eq!(
        expanded(
            r#"<xacro:macro name="outer"><o/></xacro:macro><xacro:include filename="calls_outer.xacro"/>"#
        ),
        root(&["<o/>"])
    );
}

#[test]
fn a_namespace_name_must_be_a_valid_name() {
    for (ns, rejected) in [
        ("${1}", "1"),
        ("a-b", "a-b"),
        ("if", "if"),
        ("${'a.b'}", "a.b"),
    ] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:include filename="inner.xacro" ns="{ns}"/>"#
            )),
            ExpandError::InvalidNamespaceName {
                ns: rejected.into()
            },
            "{ns}"
        );
    }
}

#[test]
fn a_namespace_collides_with_a_property_or_macro_of_its_name() {
    let collision = || ExpandError::NameCollision { name: "n".into() };
    for body in [
        r#"<xacro:property name="n" value="1"/><xacro:include filename="inner.xacro" ns="n"/>"#,
        r#"<xacro:include filename="inner.xacro" ns="n"/><xacro:property name="n" value="1"/>"#,
        r#"<xacro:macro name="n"/><xacro:include filename="inner.xacro" ns="n"/>"#,
        r#"<xacro:include filename="inner.xacro" ns="n"/><xacro:macro name="n"/>"#,
    ] {
        assert_eq!(fails(body), collision(), "{body}");
    }
    assert_eq!(
        expanded(
            r#"<xacro:property name="n" value="1"/><xacro:macro name="n"><b v="${n}"/></xacro:macro><xacro:n/>"#
        ),
        root(&[r#"<b v="1"/>"#])
    );
}

#[test]
fn a_dotted_call_through_something_other_than_a_namespace_is_undefined() {
    for body in [
        r#"<xacro:property name="p" value="1"/><xacro:p.m/>"#,
        r#"<xacro:macro name="p"/><xacro:p.m/>"#,
        r#"<xacro:include filename="inner.xacro" ns="n"/><xacro:n/>"#,
        r#"<xacro:include filename="inner.xacro" ns="n"/><xacro:n.q.m/>"#,
    ] {
        assert!(
            matches!(fails(body), ExpandError::UndefinedMacro { .. }),
            "{body}"
        );
    }
}

#[test]
fn table_attributes_of_a_namespace_are_shadowed() {
    for name in ["items", "keys", "parent", "depth", "top", "root"] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:include filename="inner.xacro" ns="n"/><b v="${{n.{name}}}"/>"#
            )),
            ExpandError::ShadowedAttribute {
                expr: format!("n.{name}"),
                name: name.into(),
            },
            "{name}"
        );
    }
}

#[test]
fn a_namespace_is_not_text_a_truth_value_or_comparable() {
    for (expr, expected) in [
        (
            "n",
            ExpandError::NotStringifiable {
                expr: "${n}".into(),
                type_name: "NameSpace".into(),
            },
        ),
        (
            "1 if n else 2",
            ExpandError::TypeMismatch {
                expr: "1 if n else 2".into(),
                detail: "truth value on NameSpace".into(),
            },
        ),
        (
            "n == n",
            ExpandError::TypeMismatch {
                expr: "n == n".into(),
                detail: "comparison of NameSpace and NameSpace".into(),
            },
        ),
    ] {
        assert_eq!(
            fails(&format!(
                r#"<xacro:include filename="inner.xacro" ns="n"/><b v="${{{expr}}}"/>"#
            )),
            expected,
            "{expr}"
        );
    }
}

#[test]
fn a_namespace_outlives_the_macro_call_that_created_it() {
    assert_eq!(
        expanded(
            r#"<xacro:macro name="load"><xacro:include filename="inner.xacro" ns="n"/><xacro:property name="kept" value="${n}" scope="parent"/></xacro:macro><xacro:load/><xacro:macro name="other" params="a"><o a="${a}"/></xacro:macro><xacro:other a="5"/><b v="${kept.p}"/>"#
        ),
        root(&["<i/>", r#"<o a="5"/>"#, r#"<b v="1"/>"#])
    );
}

#[test]
fn abs_filename_resolves_against_the_file_being_expanded_without_normalising() {
    assert_eq!(
        expanded(
            r#"<b a="${xacro.abs_filename('x')}" b="${xacro.abs_filename('./x')}" c="${xacro.abs_filename('../x')}" d="${xacro.abs_filename('/abs/./x')}"/>"#
        ),
        root(&[r#"<b a="./x" b="././x" c="./../x" d="/abs/./x"/>"#])
    );
}

#[test]
fn paths_inside_a_macro_resolve_against_the_call_site() {
    assert_eq!(
        expanded(r#"<xacro:include filename="sub/where.xacro"/><xacro:where/>"#),
        root(&[r#"<here f="./sub/x"/>"#, r#"<w f="./x"/>"#])
    );
}
