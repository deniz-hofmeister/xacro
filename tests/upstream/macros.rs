//! Ports of upstream macro, `xacro:call` and `insert_block` tests (`test_xacro.py`, ros/xacro
//! da4b384).
//!
//! Dropped by maintainer ruling R9; crate tests of the macro processor (`engine::tests::macros`:
//! `text_inside_macro_call_is_an_error`, `xacro_prefixed_macro_name_is_an_error`,
//! `default_naming_sibling_parameter_is_an_error`) assert each strict behaviour:
//! - `test_consider_non_elements_block` (`test_xacro.py:849-866`) expects non-whitespace text
//!   inside a macro call to be discarded; this crate rejects it with an error.
//! - `test_macro_name_with_colon` (`test_xacro.py:1273-1281`) expects a macro named
//!   `xacro:my_macro` to be defined with a warning; this crate rejects the name with an error.
//! - `test_no_double_evaluation` (`test_xacro.py:1290-1298`) expects the default `b:=${a}` to
//!   read the caller's `a` although `a` is a sibling parameter; this crate rejects a default
//!   naming a sibling parameter with an error.
//!
//! Translated, each asserting a specific variant where upstream accepts any error:
//! - `test_dynamic_macro_name_clash` (`test_xacro.py:448-453`) asserts the `InvalidMacroName`
//!   variant for `call`.
//! - `test_dynamic_macro_undefined` (`test_xacro.py:455-459`) asserts the `UndefinedMacro`
//!   variant for `foo`.
use crate::common::{assert_matches, xacro, xacro_err};
use xacro::ExpandError;

#[test]
fn test_dynamic_macro_names() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="foo"><a>foo</a></xacro:macro>
  <xacro:macro name="bar"><b>bar</b></xacro:macro>
  <xacro:property name="var" value="{VAR}"/>
  <xacro:call macro="${var}"/></a>"#;
    assert_matches(&xacro(&src.replace("{VAR}", "foo")), "<a><a>foo</a></a>");
    assert_matches(&xacro(&src.replace("{VAR}", "bar")), "<a><b>bar</b></a>");
}

#[test]
fn test_dynamic_macro_name_clash() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="foo"><a name="foo"/></xacro:macro>
  <xacro:macro name="call"><a name="bar"/></xacro:macro>
  <xacro:call macro="foo"/></a>"#,
    );
    assert!(matches!(err.error, ExpandError::InvalidMacroName { ref name, .. } if name == "call"));
}

#[test]
fn test_dynamic_macro_undefined() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
                          <xacro:call macro="foo"/></a>"#,
    );
    assert!(matches!(err.error, ExpandError::UndefinedMacro { ref name, .. } if name == "foo"));
}

#[test]
fn test_macro_undefined() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
                          <xacro:undefined><foo/><bar/></xacro:undefined></a>"#,
    );
    assert!(
        matches!(err.error, ExpandError::UndefinedMacro { ref name, .. } if name == "undefined")
    );
}

#[test]
fn test_should_replace_before_macroexpand() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:macro name="inner" params="*the_block">
  <in_the_inner><xacro:insert_block name="the_block" /></in_the_inner>
</xacro:macro>
<xacro:macro name="outer" params="*the_block">
  <in_the_outer><xacro:inner><xacro:insert_block name="the_block" /></xacro:inner></in_the_outer>
</xacro:macro>
<xacro:outer><woot /></xacro:outer></a>"#;
    let expected = r#"<a><in_the_outer><in_the_inner><woot /></in_the_inner></in_the_outer></a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_evaluate_macro_params_before_body() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="foo" params="lst">${lst[-1]}</xacro:macro>
  <xacro:foo lst="${[1,2,3]}"/></a>"#;
    assert_matches(&xacro(src), "<a>3</a>");
}

#[test]
fn test_macro_params_escaped_string() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
    <xacro:macro name="foo" params="a='1 -2' c=3"><bar a="${a}" c="${c}"/></xacro:macro>
    <xacro:foo/></a>"#;
    assert_matches(&xacro(src), r#"<a><bar a="1 -2" c="3"/></a>"#);
}

#[test]
fn test_multiple_insert_blocks() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:macro name="foo" params="*block">
  <xacro:insert_block name="block" />
  <xacro:insert_block name="block" />
</xacro:macro>
<xacro:foo>
  <a_block />
</xacro:foo>
</a>"#;
    let expected = r#"<a>
  <a_block />
  <a_block />
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_multiple_blocks() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:macro name="foo" params="*block{A} *block{B}">
  <xacro:insert_block name="block1" />
  <xacro:insert_block name="block2" />
</xacro:macro>
<xacro:foo>
  <block1/>
  <block2/>
</xacro:foo>
</a>"#;
    let expected = r#"<a>
<block{A}/>
<block{B}/>
</a>"#;
    // test both, reversal and non-reversal of block order
    for (a, b) in [("1", "2"), ("2", "1")] {
        let fill = |s: &str| s.replace("{A}", a).replace("{B}", b);
        assert_matches(&xacro(&fill(src)), &fill(expected));
    }
}

#[test]
fn test_integer_stays_integer() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:macro name="m" params="num">
  <test number="${num}" />
</xacro:macro>
<xacro:m num="100" />
</a>"#;
    let expected = r#"
<a>
  <test number="100" />
</a>"#;
    assert_matches(&xacro(src), expected);
}

// Upstream defines the expected result but never asserts it
#[test]
fn test_macro_has_new_scope() {
    let src = r#"<root xmlns:xacro="http://www.ros.org/wiki/xacro">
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
</root>"#;
    let expected = r#"<root>
  <outer prop="outer"/>
  <inner prop="inner"/>
  <outer prop="outer"/>
  <inner prop="inner"/>
</root>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_default_param() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="fixed_link" params="parent_link:=base_link child_link *joint_pose">
    <link name="${child_link}"/>
    <joint name="${child_link}_joint" type="fixed">
      <xacro:insert_block name="joint_pose" />
      <parent link="${parent_link}"/>
      <child link="${child_link}" />
    </joint>
  </xacro:macro>
  <xacro:fixed_link child_link="foo">
    <origin xyz="0 0 0" rpy="0 0 0" />
  </xacro:fixed_link >
</robot>"#;
    let expected = r#"
<robot>
  <link name="foo"/>
  <joint name="foo_joint" type="fixed">
    <origin rpy="0 0 0" xyz="0 0 0"/>
    <parent link="base_link"/>
    <child link="foo"/>
  </joint>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_default_param_override() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="fixed_link" params="parent_link:=base_link child_link *joint_pose">
    <link name="${child_link}"/>
    <joint name="${child_link}_joint" type="fixed">
      <xacro:insert_block name="joint_pose" />
      <parent link="${parent_link}"/>
      <child link="${child_link}" />
    </joint>
  </xacro:macro>
  <xacro:fixed_link child_link="foo" parent_link="bar">
    <origin xyz="0 0 0" rpy="0 0 0" />
  </xacro:fixed_link >
</robot>"#;
    let expected = r#"
<robot>
  <link name="foo"/>
  <joint name="foo_joint" type="fixed">
    <origin rpy="0 0 0" xyz="0 0 0"/>
    <parent link="bar"/>
    <child link="foo"/>
  </joint>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_param_missing() {
    let err = xacro_err(
        r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="fixed_link" params="parent_link child_link *joint_pose">
    <link name="${child_link}"/>
    <joint name="${child_link}_joint" type="fixed">
      <xacro:insert_block name="joint_pose" />
      <parent link="${parent_link}"/>
      <child link="${child_link}" />
    </joint>
  </xacro:macro>
  <xacro:fixed_link child_link="foo">
    <origin xyz="0 0 0" rpy="0 0 0" />
  </xacro:fixed_link >
</robot>"#,
    );
    assert!(matches!(err.error, ExpandError::MissingParameters { .. }));
}

#[test]
fn test_property_forwarding() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:property name="arg" value="42"/>
        <xacro:macro name="foo" params="arg:=^{FWD}">${arg}</xacro:macro>
        <xacro:foo/>
        </a>"#;
    for forward in ["", "|", "|6"] {
        assert_matches(&xacro(&src.replace("{FWD}", forward)), "<a>42</a>");
    }
}

#[test]
fn test_macro_default_param_evaluation_order() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:macro name="foo" params="arg:=${2*foo}">
    <xacro:property name="foo" value="-"/>
    <f val="${arg}"/>
</xacro:macro>
<xacro:property name="foo" value="${3*7}"/>
<xacro:foo/>
<xacro:property name="foo" value="*"/>
<xacro:foo/>
</a>"#;
    let expected = r#"<a>
<f val="42"/><f val="**"/></a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_unicode_macro() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:macro name="burger" params="how_many">
${u'🍔' * how_many}
</xacro:macro>
<xacro:burger how_many="4"/>
</a>"#;
    assert_matches(&xacro(src), "<a>🍔🍔🍔🍔</a>");
}
