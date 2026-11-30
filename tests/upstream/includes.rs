//! Ports of upstream `xacro:include` and `$(find)` tests (`test_xacro.py`, ros/xacro da4b384).
//!
//! Translated: `test_substitution_args_find` (`test_xacro.py:570-572`) resolves
//! `$(find xacro)/test/include1.xml` instead of `test/test_xacro.py`, which is not vendored (no
//! Python in the repository). `test_broken_include_error_reporting` (`test_xacro.py:1127-1131`)
//! compares upstream's file stack with the error's `Location::files`.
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
fn test_include_glob() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/xacro"><xacro:include filename="include{glob}.xml"/></a>"#;
    for pattern in ["*", "?", "[1-2]"] {
        assert_matches(
            &xacro(&src.replace("{glob}", pattern)),
            "<a><inc1/><inc2/></a>",
        );
    }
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

#[test]
fn test_include_recursive() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/xacro">
    <xacro:include filename="include1.xml"/>
    <xacro:include filename="./include1.xml"/>
    <xacro:include filename="subdir/include-recursive.xacro"/>
</a>"#;
    let expected = r#"
<a><inc1/><inc1/><subdir_inc1/><subdir_inc1/><inc1/></a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_include_with_namespace() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="var" value="main"/>
  <xacro:include filename="include1.xacro" ns="A"/>
  <xacro:include filename="include2.xacro" ns="B"/>
  <xacro:A.foo/><xacro:B.foo/>
  <main var="${var}" A="${2*A.var}" B="${B.var+1}"/>
</a>"#;
    let expected = r#"
<a>
    <inc1/><inc2/><main var="main" A="2" B="3"/>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_xml_namespace_lifting() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro" xmlns:a="http://www.ros.org/a">
  <xacro:macro name="test">
    <xacro:include filename="namespace.xml"></xacro:include>
  </xacro:macro>
  <xacro:test />
</a>"#;
    assert_matches(
        &xacro(src),
        r#"<a xmlns:a="http://www.ros.org/a" xmlns:b="http://www.ros.org/b" />"#,
    );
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
fn test_property_resolution_with_namespaced_include() {
    let src = r#"<a version="1.0" xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:include filename="./include2.xacro" ns="B"/>
  <xacro:property name="ext" value="main"/>
  <xacro:property name="var" value="main"/>
  <xacro:B.bar arg="${ext}"/>
  <xacro:B.bar arg="${var}"/>
</a>"#;
    let expected = r#"<a version="1.0">
  <a arg="main" ext="main" var="2"/>
  <a arg="main" ext="main" var="2"/>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_include_from_macro() {
    let src = r#"
    <a xmlns:xacro="http://www.ros.org/xacro">
      <xacro:macro name="foo" params="file:=include1.xml"><xacro:include filename="${file}"/></xacro:macro>
      <xacro:foo/>
      <xacro:foo file="${xacro.abs_filename('include1.xml')}"/>
      <xacro:include filename="subdir/foo.xacro"/>
      <xacro:foo file="$(cwd)/subdir/include1.xml"/>
    </a>"#;
    assert_matches(
        &xacro(src),
        "<a><inc1/><inc1/><subdir_inc1/><subdir_inc1/></a>",
    );
}

#[test]
fn test_namespace_propagation() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
          <xacro:include filename="include3.xacro" ns="C"/><xacro:C.foo/></a>"#;
    assert_matches(&xacro(src), r#"<a><inc3 included="inner"/><inner/></a>"#);
}

#[test]
fn test_property_scope_parent_namespaced() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="prop" value="root"/>
  <root prop="${prop}"/>

  <xacro:include filename="A.xacro" ns="A"/>
  <root prop="${prop}" A.prop="${A.prop}" A.B.prop="${A.B.prop}" />

  <xacro:A.B.set/>
  <root prop="${prop}"/>
</a>"#;
    let expected = r#"<a>
  <root prop="root"/>
  <A prop="B"/>
  <root A.B.prop="b" A.prop="B" prop="root"/>
  <root prop="macro"/>
</a>"#;
    assert_matches(&xacro(src), expected);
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
fn test_xacro_exist_optional() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:include filename="non-existent.xacro" optional="True"/>
</a>"#;
    assert_matches(&xacro(src), "<a></a>");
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
