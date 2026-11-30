//! Ports of upstream `xacro:element` and `xacro:attribute` tests (`test_xacro.py`, ros/xacro
//! da4b384).
use crate::common::{assert_matches, xacro};

#[test]
fn test_xacro_element() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="foo" params="name"><xacro:element xacro:name="${name}"/></xacro:macro>
  <xacro:foo name="A"/>
  <xacro:foo name="B"/>
</a>"#;
    assert_matches(&xacro(src), "<a><A/><B/></a>");
}

#[test]
fn test_xacro_attribute() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="foo" params="name value">
  <tag><xacro:attribute name="${name}" value="${value}"/></tag>
  </xacro:macro>
  <xacro:foo name="A" value="foo"/>
  <xacro:foo name="B" value="bar"/>
</a>"#;
    assert_matches(&xacro(src), r#"<a><tag A="foo"/><tag B="bar"/></a>"#);
}
