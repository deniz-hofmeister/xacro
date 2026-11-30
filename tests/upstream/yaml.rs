//! Ports of upstream `xacro.load_yaml` and `xacro.dotify` tests (`test_xacro.py`, ros/xacro
//! da4b384).
//!
//! Translated:
//! - `test_yaml_custom_constructors_illegal_expr` (`test_xacro.py:1564-1571`): upstream's loop
//!   only builds the documents and checks the last one after it, and passes the file name
//!   unquoted, so upstream raises because the name `constructors_bad2` is undefined. The port
//!   asserts exactly that, `UndefinedName` for `constructors_bad2`; the crate test
//!   `the_constructor_files_upstream_rejects_fail_in_the_evaluator` loads both files.
//! - `test_yaml_hasattr_support` (`test_xacro.py:1573-1576`) calls `xacro.load_yaml` and
//!   `hasattr` from Python; the port loads the file in a document, where `settings.arms`
//!   evaluates and `settings.this_key_does_not_exist` fails with `MissingKey`.
//!
//! Dropped by maintainer ruling R4: `test_yaml_support_key_in_dict` (`test_xacro.py:1529-1536`)
//! expects the booleans `True False` in the output; this crate writes booleans as `true` and
//! `false`, which the crate test `membership_in_a_loaded_mapping_is_written_in_lowercase`
//! asserts.
use crate::common::{assert_matches, cli, xacro, xacro_err, xacro_with};
use xacro::ExpandError;

#[test]
fn test_dotify() {
    let src = r#"
    <a xmlns:xacro="http://www.ros.org/xacro">
      <xacro:property name="settings" value="${xacro.dotify(dict(a=1, b=2))}"/>
      ${settings.a + settings.b}
    </a>"#;
    assert_matches(&xacro(src), "<a>3</a>");
}

#[test]
fn test_yaml_support() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="settings" value="${xacro.load_yaml('settings.yaml')}"/>
  <xacro:property name="type" value="$(arg type)"/>
  <xacro:include filename="${settings['arms'][type]['file']}"/>
  <xacro:call macro="${settings['arms'][type]['macro']}"/>
</a>"#;
    for tag in ["inc1", "inc2"] {
        let output = xacro_with(src, &cli(&[&format!("type:={tag}")]));
        assert_matches(&output, &format!("<a><{tag}/></a>"));
    }
}

#[test]
fn test_yaml_support_dotted() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="settings" value="${xacro.load_yaml('settings.yaml')}"/>
  <xacro:property name="type" value="$(arg type)"/>
  <xacro:include filename="${settings.arms[type].file}"/>
  <xacro:call macro="${settings.arms[type].macro}"/>
</a>"#;
    for tag in ["inc1", "inc2"] {
        let output = xacro_with(src, &cli(&[&format!("type:={tag}")]));
        assert_matches(&output, &format!("<a><{tag}/></a>"));
    }
}

#[test]
fn test_yaml_support_dotted_key_error() {
    let err = xacro_err(
        r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="settings" value="${xacro.load_yaml('settings.yaml')}"/>
  <xacro:property name="bar" value="${settings.baz}"/>
  ${bar}
</a>"#,
    );
    assert!(matches!(err.error, ExpandError::MissingKey { .. }));
}

#[test]
fn test_yaml_support_dotted_arith() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="settings" value="${xacro.load_yaml('settings.yaml')}"/>
  <xacro:property name="bar" value="${settings.arms.inc2.props.port + 1}"/>
  ${bar}
</a>"#;
    assert_matches(&xacro(src), "<a>4243</a>");
}

#[test]
fn test_yaml_support_list_of_x() {
    let src = r#"
    <a xmlns:xacro="http://www.ros.org/wiki/xacro">
      <xacro:property name="l" value="${xacro.load_yaml('list.yaml')}"/>
      ${l[0][1]} ${l[1][0]} ${l[2].a.A} ${l[2].a.B[0]} ${l[2].a.B[1]} ${l[2].b[0]}
    </a>"#;
    assert_matches(&xacro(src), "<a>A2 B1 1 2 3 4</a>");
}

#[test]
fn test_yaml_support_dotted_list_iterator() {
    let src = r#"
    <a xmlns:xacro="http://www.ros.org/wiki/xacro">
      ${[2*item.val.x for item in xacro.load_yaml('list2.yaml')]}
    </a>"#;
    assert_matches(&xacro(src), "<a>[2, 4]</a>");
}

// Upstream formats the expected lists with Python: `[math.pi]*2` and `[25.0]*4`
#[test]
fn test_yaml_custom_constructors() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="values" value="${xacro.load_yaml('constructors.yaml')}"/>
  <values no_tag="${values.no_tag}" angles="${values.angles}" lengths="${values.lengths}"/>
</a>"#;
    let expected = r#"<a><values no_tag="42" angles="[3.141592653589793, 3.141592653589793]" lengths="[25.0, 25.0, 25.0, 25.0]"/></a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_yaml_custom_constructors_illegal_expr() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="values" value="${xacro.load_yaml(constructors_bad2.yaml)}"/>
  <values a="${values.a}" />
</a>"#;
    let err = xacro_err(src);
    assert!(matches!(
        err.error,
        ExpandError::UndefinedName { ref name, .. } if name == "constructors_bad2"
    ));
}

#[test]
fn test_yaml_hasattr_support() {
    let src = |key: &str| {
        format!(
            r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="settings" value="${{xacro.load_yaml('settings.yaml')}}"/>
  <xacro:property name="value" value="${{settings.{key}}}" lazy_eval="false"/>
</a>"#
        )
    };
    assert_matches(&xacro(&src("arms")), "<a/>");
    let err = xacro_err(&src("this_key_does_not_exist"));
    assert!(matches!(err.error, ExpandError::MissingKey { .. }));
}
