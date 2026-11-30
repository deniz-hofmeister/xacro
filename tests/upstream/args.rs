//! Ports of upstream `xacro:arg`, `$(arg)` and `xacro.arg` tests (`test_xacro.py`,
//! ros/xacro da4b384).
use crate::common::{assert_matches, cli, xacro, xacro_err, xacro_with};
use xacro::ExpandError;

#[test]
fn test_substitution_args_arg() {
    let output = xacro_with(
        r#"<a><f v="$(arg sub_arg)" /></a>"#,
        &cli(&["sub_arg:=my_arg"]),
    );
    assert_matches(&output, r#"<a><f v="my_arg" /></a>"#);
}

#[test]
fn test_default_arg() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:arg name="foo" default="2"/>
  <link name="my_link">
    <origin xyz="0 0 $(arg foo)"/>
  </link>
</robot>
"#;
    let expected = r#"
<robot>
  <link name="my_link">
    <origin xyz="0 0 2"/>
  </link>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_default_arg_override() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:arg name="foo" default="2"/>
  <link name="my_link">
    <origin xyz="0 0 $(arg foo)"/>
  </link>
</robot>
"#;
    let expected = r#"
<robot>
  <link name="my_link">
    <origin xyz="0 0 4"/>
  </link>
</robot>"#;
    assert_matches(&xacro_with(src, &cli(&["foo:=4"])), expected);
}

#[test]
fn test_default_arg_missing() {
    let err = xacro_err(
        r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <a arg="$(arg foo)"/>
</a>
"#,
    );
    assert!(matches!(err.error, ExpandError::UndefinedArg { ref name, .. } if name == "foo"));
}

#[test]
fn test_default_arg_empty() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:arg name="foo" default=""/>$(arg foo)</a>"#;
    assert_matches(&xacro(src), "<a/>");
}

#[test]
fn test_arg_function() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:arg name="foo" default="bar"/>${xacro.arg('foo')}</a>"#;
    assert_matches(&xacro(src), "<a>bar</a>");
}

#[test]
fn test_dynamic_arg_default() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:property name="name" value="foo"/>
<xacro:arg name="${name}_arg" default="none"/>
$(arg ${name}_arg)</a>"#;
    assert_matches(&xacro(src), "<a>none</a>");
}

#[test]
fn test_dynamic_arg_specified() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:property name="name" value="foo"/>
<xacro:arg name="${name}_arg" default="none"/>
$(arg ${name}_arg)</a>"#;
    assert_matches(&xacro_with(src, &cli(&["foo_arg:=test"])), "<a>test</a>");
}

#[test]
fn test_issue_68_numeric_arg() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:arg name="foo" default="0.5"/>
  <xacro:property name="prop" value="$(arg foo)" />
  <a prop="${prop-0.3}"/>
</a>
"#;
    let expected = r#"
<a>
  <a prop="0.2"/>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_transitive_arg_evaluation() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:arg name="foo" default="0.5"/>
  <xacro:arg name="bar" default="$(arg foo)"/>
  <xacro:property name="prop" value="$(arg bar)" />
  <a prop="${prop-0.3}"/>
</a>
"#;
    let expected = r#"
<a>
  <a prop="0.2"/>
</a>"#;
    assert_matches(&xacro(src), expected);
}
