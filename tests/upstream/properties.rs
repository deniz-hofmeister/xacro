//! Ports of upstream `xacro:property` tests (`test_xacro.py`, ros/xacro da4b384).
//!
//! Translated: where upstream checks that a warning is printed (`test_overwrite_globals`,
//! `test_redefine_global_symbol`), the port asserts the `RedefinedGlobal` diagnostic, since
//! this crate returns warnings instead of printing them. Where upstream compares the error
//! message (`test_double_underscore_property_name_raises`,
//! `test_invalid_property_definitions`), the port asserts the variant and the property name
//! the message carries.
use crate::common::{assert_matches, expand, xacro, xacro_err};
use xacro::{ExpandError, Warning};

/// Asserts that `src` expands to `expected` with a `RedefinedGlobal` diagnostic for `name`.
#[track_caller]
fn assert_redefines_global(
    src: &str,
    expected: &str,
    name: &str,
) {
    let expansion = expand(src);
    assert_matches(expansion.xml(), expected);
    assert!(
        expansion.diagnostics().iter().any(|diagnostic| matches!(
            diagnostic.warning,
            Warning::RedefinedGlobal { name: ref redefined, .. } if redefined == name
        )),
        "{:?}",
        expansion.diagnostics()
    );
}

#[test]
fn test_invalid_property_name() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:property name="invalid.name"/></a>"#,
    );
    assert!(matches!(err.error, ExpandError::InvalidPropertyName { .. }));
}

#[test]
fn test_double_underscore_property_name_raises() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:property name="__hidden"/></a>"#,
    );
    assert!(matches!(
        err.error,
        ExpandError::InvalidPropertyName { ref name, .. } if name == "__hidden"
    ));
}

#[test]
fn test_property_replacement() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="foo" value="42" />
  <the_foo result="${foo}" />
</a>"#;
    assert_matches(&xacro(src), r#"<a><the_foo result="42"/></a>"#);
}

#[test]
fn test_property_scope_parent() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="foo" params="factor">
  <xacro:property name="foo" value="${21*factor}" scope="parent"/>
  </xacro:macro>
  <xacro:foo factor="2"/><a foo="${foo}"/></a>"#;
    assert_matches(&xacro(src), r#"<a><a foo="42"/></a>"#);
}

#[test]
fn test_property_scope_global() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:macro name="foo" params="factor">
    <xacro:macro name="bar">
      <xacro:property name="foo" value="${21*factor}" scope="global"/>
    </xacro:macro>
    <xacro:bar/>
  </xacro:macro>
  <xacro:foo factor="2"/><a foo="${foo}"/></a>"#;
    assert_matches(&xacro(src), r#"<a><a foo="42"/></a>"#);
}

#[test]
fn test_property_in_comprehension() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
          <xacro:property name="abc" value="${[1,2,3]}"/>
          <xacro:property name="xyz" value="${[abc[i]*abc[i] for i in [0,1,2]]}"/>
          ${xyz}
        </a>"#;
    assert_matches(&xacro(src), "<a>[1, 4, 9]</a>");
}

#[test]
fn test_inorder_processing() {
    let src = r#"
<xml xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="foo" value="1.0"/>
  <xacro:macro name="m" params="foo"><a foo="${foo}"/></xacro:macro>
  <xacro:m foo="1 ${foo}"/>
  <!-- now redefining the property and macro -->
  <xacro:property name="foo" value="2.0"/>
  <xacro:macro name="m" params="foo"><b bar="${foo}"/></xacro:macro>
  <xacro:m foo="2 ${foo}"/>
</xml>"#;
    let expected = r#"
<xml>
  <a foo="1 1.0"/>
  <b bar="2 2.0"/>
</xml>
"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_insert_block_property() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:macro name="bar">bar</xacro:macro>
<xacro:property name="val" value="2" />
<xacro:property name="some_block">
  <some_block attr="${val}"><xacro:bar/></some_block>
</xacro:property>
<foo>
  <xacro:insert_block name="some_block" />
</foo>
</a>"#;
    let expected = r#"
<a>
<foo><some_block attr="2">bar</some_block></foo>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_no_evaluation() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="xyz" value="5 -2"/>
  <foo>${xyz}</foo>
</a>"#;
    let expected = r#"
<a>
  <foo>5 -2</foo>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_recursive_evaluation() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="a" value=" 42 "/>
  <xacro:property name="a2" value="${ 2 * a }"/>
  <a doubled="${a2}"/>
</robot>"#;
    let expected = r#"
<robot>
  <a doubled="84"/>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_recursive_evaluation_wrong_order() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="a2" value="${2*a}"/>
  <xacro:property name="a" value="42"/>
  <a doubled="${a2}"/>
</robot>"#;
    let expected = r#"
<robot>
  <a doubled="84"/>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_recursive_definition() {
    let err = xacro_err(
        r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="a" value="${a2}"/>
  <xacro:property name="a2" value="${2*a}"/>
  <a doubled="${a2}"/>
</robot>"#,
    );
    assert!(matches!(
        err.error,
        ExpandError::CircularProperty { ref chain, .. } if chain == &["a2", "a", "a2"]
    ));
}

#[test]
fn test_greedy_property_evaluation() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:property name="s" value="AbCd"/>
        <xacro:property name="s" value="${s.lower()}" lazy_eval="false"/>
        ${s}</a>"#;
    assert_matches(&xacro(src), "<a>abcd</a>");
}

#[test]
fn test_multiple_recursive_evaluation() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="a" value="1"/>
  <xacro:property name="b" value="2"/>
  <xacro:property name="c" value="3"/>
  <xacro:property name="product" value="${a*b*c}"/>
  <answer product="${product}"/>
</robot>"#;
    let expected = r#"
<robot>
  <answer product="6"/>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_multiple_definition_and_evaluation() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="a" value="42"/>
  <xacro:property name="b" value="${a}"/>
  <xacro:property name="b" value="${-a}"/>
  <xacro:property name="b" value="${a}"/>
  <answer b="${b} ${b} ${b}"/>
</robot>"#;
    let expected = r#"
<robot>
  <answer b="42 42 42"/>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_transitive_evaluation() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="a" value="42"/>
  <xacro:property name="b" value="${a}"/>
  <xacro:property name="c" value="${b}"/>
  <xacro:property name="d" value="${c}"/>
  <answer d="${d}"/>
</robot>"#;
    let expected = r#"
<robot>
  <answer d="42"/>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_multi_tree_evaluation() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="a" value="42"/>
  <xacro:property name="b" value="2.1"/>
  <xacro:property name="c" value="${a}"/>
  <xacro:property name="d" value="${b}"/>
  <xacro:property name="f" value="${c*d}"/>
  <answer f="${f}"/>
</robot>"#;
    let expected = r#"
<robot>
  <answer f="88.2"/>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_from_issue() {
    let src = r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="x" value="42"/>
  <xacro:property name="wheel_width" value="${x}"/>
  <link name="my_link">
    <origin xyz="0 0 ${wheel_width/2}"/>
  </link>
</robot>"#;
    let expected = r#"
<robot>
  <link name="my_link">
    <origin xyz="0 0 21.0"/>
  </link>
</robot>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_recursive_bad_math() {
    let err = xacro_err(
        r#"
<robot xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="x" value="0"/>
  <tag badness="${1/x}"/>
</robot>"#,
    );
    assert!(matches!(err.error, ExpandError::DivisionByZero { .. }));
}

#[test]
fn test_iterable_literals_plain() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="l" value="[0, 1+1, 2]"/>
  <xacro:property name="t" value="(0,1+1,2)"/>
  <xacro:property name="d" value="{'a':0, 'b':1+1, 'c':2}"/>
  <a list="${l}" tuple="${t}" dict="${d}"/>
</a>"#;
    let expected = r#"
<a>
  <a list="[0, 1+1, 2]" tuple="(0,1+1,2)" dict="{'a':0, 'b':1+1, 'c':2}"/>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_iterable_literals_eval() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="l" value="${[0, 1+1, 2]}"/>
  <xacro:property name="t" value="${(0,1+1,2)}"/>
  <xacro:property name="d" value="${dict(a=0, b=1+1, c=2)}"/>
  <a list="${l}" tuple="${t}" dict="${d}"/>
</a>"#;
    let expected = r#"
<a>
  <a list="[0, 2, 2]" tuple="(0, 2, 2)" dict="{'a': 0, 'c': 2, 'b': 2}"/>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_literals_eval() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="f" value="1.23"/>
  <xacro:property name="i" value="123"/>
  <xacro:property name="s" value="1_2_3"/>
  float=${f+1} int=${i+1} string=${s}
</a>"#;
    let expected = r#"
<a>
  float=2.23 int=124 string=1_2_3
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_unicode_property() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:property name="burger" value="🍔"/>
${burger}</a>"#;
    assert_matches(&xacro(src), "<a>🍔</a>");
}

#[test]
fn test_unicode_property_attribute() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:property name="burger" value="🍔"/>
<b c="${burger}"/></a>"#;
    assert_matches(&xacro(src), r#"<a><b c="🍔"/></a>"#);
}

#[test]
fn test_unicode_property_block() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
<xacro:property name="burger">
🍔
</xacro:property>
<xacro:insert_block name="burger"/></a>"#;
    assert_matches(&xacro(src), "<a>🍔</a>");
}

#[test]
fn test_overwrite_globals() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:property name="pi"  value="3.14"/></a>"#;
    assert_redefines_global(src, "<a/>", "pi");
}

#[test]
fn test_redefine_global_symbol() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:property name="str" value="sin"/>
        ${str}</a>"#;
    assert_redefines_global(src, "<a>sin</a>", "str");
}

#[test]
fn test_invalid_property_definitions() {
    let template = |attributes: &str| {
        format!(
            r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro"><xacro:property name="p" {attributes} /> ${{p}} </a>"#
        )
    };
    for attributes in [
        r#"value="" default="""#,
        r#"value="" remove="true""#,
        r#"default="" remove="true""#,
    ] {
        let err = xacro_err(&template(attributes));
        assert!(
            matches!(
                err.error,
                ExpandError::ConflictingPropertyAttributes { ref name, .. } if name == "p"
            ),
            "{attributes}: {:?}",
            err.error
        );
    }
    assert_matches(
        &xacro(&template(r#"default="42" remove="false""#)),
        "<a>42</a>",
    );
}

#[test]
fn test_remove_property() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="p" default="1st" />
  <xacro:property name="p" remove="true" />
  <xacro:property name="p" default="2nd" />
  ${p}</a>"#;
    assert_matches(&xacro(src), "<a>2nd</a>");
}
