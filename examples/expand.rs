//! Expand a small xacro document from a string: a property, a macro with a
//! default parameter, a conditional and a caller-supplied argument, then
//! check the URDF text and that expansion reported nothing.

use xacro::XacroOptions;

/// A two-link arm whose second link exists only when `with_tool` is true.
const DOCUMENT: &str = r#"<?xml version="1.0"?>
<robot name="arm" xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:arg name="with_tool" default="false"/>
  <xacro:property name="length" value="0.25"/>
  <xacro:macro name="link" params="name scale:=1">
    <link name="${name}">
      <visual>
        <geometry>
          <box size="${length * scale} 0.05 0.05"/>
        </geometry>
      </visual>
    </link>
  </xacro:macro>
  <xacro:link name="base"/>
  <xacro:if value="$(arg with_tool)">
    <xacro:link name="tool" scale="0.5"/>
  </xacro:if>
</robot>"#;

/// The expansion with `with_tool` set to `true`.
const EXPECTED: &str = r#"<?xml version="1.0" ?>
<robot name="arm">
  <link name="base">
    <visual>
      <geometry>
        <box size="0.25 0.05 0.05"/>
      </geometry>
    </visual>
  </link>
  <link name="tool">
    <visual>
      <geometry>
        <box size="0.125 0.05 0.05"/>
      </geometry>
    </visual>
  </link>
</robot>
"#;

fn main() {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("with_tool", "true");

    // Relative includes and `xacro.load_yaml` paths in the document would
    // resolve below this absolute directory.
    let expansion = xacro::process_str(DOCUMENT, env!("CARGO_MANIFEST_DIR"), &options).unwrap();

    assert_eq!(expansion.xml(), EXPECTED);
    assert_eq!(expansion.diagnostics(), []);
}
