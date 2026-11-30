//! Ports of upstream `xacro:include` and `$(find)` tests within the minimal feature set.
//! Not ported: `test_include_glob` (glob patterns), `test_include_with_namespace`,
//! `test_namespace_propagation`, `test_property_resolution_with_namespaced_include` (`ns`),
//! `test_xacro_exist_optional` (`optional`), `test_include_from_macro` (`$(cwd)`),
//! `test_xml_namespace_lifting`, `test_yaml_*` (`load_yaml`).
//! Translated: `test_substitution_args_find` (`test_xacro.py:570-572`, ros/xacro da4b384)
//! resolves `$(find xacro)/test/include1.xml` instead of `test/test_xacro.py`, which is not
//! vendored (no Python in the repository).
use crate::common::{assert_matches, test_dir, xacro, xacro_err};
use std::{fs, io, path::PathBuf};
use xacro::ExpandError;

#[test]
fn test_include() {
    let src =
        r#"<a xmlns:xacro="http://www.ros.org/xacro"><xacro:include filename="include1.xml"/></a>"#;
    assert_matches(&xacro(src), "<a><inc1/></a>");
}

#[test]
fn test_include_nonexistent() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/xacro">
                             <xacro:include filename="include-nada.xml" /></a>"#,
    );
    assert!(matches!(
        err.error,
        ExpandError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }
    ));
}

// Upstream additionally checks that no deprecation warning is printed
#[test]
fn test_include_deprecated() {
    let src = r#"<a><include filename="nada"><tag/></include></a>"#;
    assert_matches(&xacro(src), src);
}

#[test]
fn test_include_from_variable() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/xacro">
        <xacro:property name="file" value="include1.xml"/>
        <xacro:include filename="${file}" /></a>"#;
    assert_matches(&xacro(src), "<a><inc1/></a>");
}

// The fixture drops upstream's third include, `$(cwd)/include1.xml`, and with it the trailing <inc1/>
#[test]
fn test_include_recursive() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/xacro">
    <xacro:include filename="include1.xml"/>
    <xacro:include filename="./include1.xml"/>
    <xacro:include filename="subdir/include-recursive.xacro"/>
</a>"#;
    let expected = r#"
<a><inc1/><inc1/><subdir_inc1/><subdir_inc1/></a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_include_lazy() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/xacro">
        <xacro:if value="false"><xacro:include filename="non-existent"/></xacro:if></a>"#;
    assert_matches(&xacro(src), "<a/>");
}

#[test]
fn test_issue_63_fixed_with_inorder_processing() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:arg name="has_stuff" default="false"/>
  <xacro:if value="$(arg has_stuff)">
    <xacro:include file="$(find nonexistent_package)/stuff.urdf" />
  </xacro:if>
</a>"#;
    assert_matches(&xacro(src), "<a/>");
}

#[test]
fn test_broken_include_error_reporting() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
           <xacro:include filename="broken.xacro"/></a>"#,
    );
    assert!(matches!(err.error, ExpandError::XmlSyntax { .. }));
    assert_eq!(
        err.location.files,
        [None, Some(PathBuf::from("./broken.xacro"))]
    );
}

#[test]
fn test_xacro_exist_required() {
    let err = xacro_err(
        r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:include filename="non-existent.xacro"/>
</a>"#,
    );
    assert!(matches!(
        err.error,
        ExpandError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }
    ));
}

#[test]
fn test_substitution_args_find() {
    let output = xacro("<a>$(find xacro)/test/include1.xml</a>");
    let document = roxmltree::Document::parse(&output).unwrap();
    let resolved = document.root_element().text().unwrap();
    assert_eq!(
        fs::canonicalize(resolved.trim()).unwrap(),
        fs::canonicalize(test_dir().join("include1.xml")).unwrap()
    );
}
