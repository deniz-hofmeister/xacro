//! Ports of upstream document-level tests: comments, namespaces, unicode text and the file API
//! (`test_xacro.py`, ros/xacro da4b384).
//!
//! Not ported: `test_broken_input_doesnt_create_empty_output_file` (`test_xacro.py:1133-1143`),
//! `test_create_subdirs` (`test_xacro.py:1145-1156`), `test_set_root_directory`
//! (`test_xacro.py:1158-1196`) and `test_unicode_file` (`test_xacro.py:1673-1683`) run the
//! command line tool and check the files it writes; this crate has no command line tool and
//! writes nothing.
//!
//! Translated: `test_process_return_value` (`test_xacro.py:1685-1688`) and
//! `test_process_file_types` (`test_xacro.py:1720-1728`) call [`xacro::process_file`] where
//! upstream calls `xacro.process` and `xacro.process_file`.
use crate::common::{assert_matches, options, test_dir, xacro};

#[test]
fn test_ignore_xacro_comments() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <!-- A -->

  <!-- ignore multiline comments before any xacro tag -->
  <!-- ignored -->
  <xacro:property name="foo" value="1"/>
  <!-- ignored -->
  <xacro:if value="1"><!-- B --></xacro:if>
  <!-- ignored -->
  <xacro:macro name="foo"><!-- C --></xacro:macro>
  <!-- ignored -->
  <xacro:foo/>
</a>"#;
    assert_matches(&xacro(src), "<a><!-- A --><!-- B --><!-- C --></a>");
}

// Upstream passes `xacro_ns=False`, which the ROS 2 processor ignores: tags without the
// `xacro:` prefix are never processed
#[test]
fn test_enforce_xacro_ns() {
    let src = r#"
<a xmlns:xacro="http://www.ros.org/wiki/xacro">
  <arg name="foo" value="bar"/>
  <include filename="foo"/>
</a>"#;
    let expected = r#"
<a>
  <arg name="foo" value="bar"/>
  <include filename="foo"/>
</a>"#;
    assert_matches(&xacro(src), expected);
}

#[test]
fn test_target_namespace() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro" xacro:targetNamespace="http://www.ros.org"/>"#;
    assert_matches(&xacro(src), r#"<a xmlns="http://www.ros.org"/>"#);
}

#[test]
fn test_target_namespace_only_from_root() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro"><b xacro:targetNamespace="http://www.ros.org"/></a>"#;
    assert_matches(&xacro(src), "<a><b/></a>");
}

#[test]
fn test_comments() {
    let original = "<!-- ${name} -->";
    let processed = "<!-- foo -->";
    let enabler = |suffix: &str| format!("<!-- xacro:eval-comments{suffix} -->");
    let disabler = enabler(":off");
    for enable in [false, true] {
        for suffix in ["", ":on", ":off"] {
            for text in ["", " ", " text ", "<tag/>", &disabler] {
                let src = format!(
                    r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:property name="name" value="foo"/>
        {enabler}{original}{text}{original}</a>"#,
                    enabler = if enable {
                        enabler(suffix)
                    } else {
                        String::new()
                    },
                );
                let enabled = enable && suffix != ":off";
                let c1 = if enabled { processed } else { original };
                let kept_text = if text == disabler { "" } else { text };
                let c2 = if enabled && text.trim().is_empty() && text != disabler {
                    processed
                } else {
                    original
                };
                assert_matches(&xacro(&src), &format!("<a>{c1}{kept_text}{c2}</a>"));
            }
        }
    }
}

#[test]
fn test_unicode_literal_parsing() {
    let src = r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">🍔 </a>"#;
    assert_matches(&xacro(src), "<a>🍔 </a>");
}

#[test]
fn test_process_return_value() {
    let expansion = xacro::process_file(test_dir().join("emoji.xacro"), &options()).unwrap();
    assert_matches(expansion.xml(), "<robot>🍔</robot>");
}

// Upstream passes the path as `str` and as `pathlib.Path`; both are `impl AsRef<Path>` here
#[test]
fn test_process_file_types() {
    let path = test_dir().join("emoji.xacro");
    let expansion = xacro::process_file(path.to_str().unwrap(), &options()).unwrap();
    assert_matches(expansion.xml(), "<robot>🍔</robot>");
    let expansion = xacro::process_file(&path, &options()).unwrap();
    assert_matches(expansion.xml(), "<robot>🍔</robot>");
}
