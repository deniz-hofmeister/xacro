//! Ports of upstream tests of the message functions and of location reporting
//! (`test_xacro.py`, ros/xacro da4b384).
//!
//! Translated: upstream captures what these tests print; this crate prints nothing and returns
//! the same information as diagnostics and error locations, which the ports assert.
//! - `test_message_functions` (`test_xacro.py:1332-1339`) asserts a `Message` diagnostic for
//!   `xacro.message` and a `UserWarning` diagnostic for `xacro.warning`, each with a text that
//!   contains the printed words, and the `Fatal` variant for `xacro.fatal`.
//! - `test_error_reporting` (`test_xacro.py:1341-1353`) asserts the `UndefinedName` variant for
//!   `${undefined}`, where upstream accepts any error, and the error's `Location`: the
//!   string input as the only file, and the macro calls `outer` then `inner`, both defined in
//!   `./raise.xacro`.
//! - `test_print_location` (`test_xacro.py:1387-1398`) asserts a single `PrintLocation`
//!   diagnostic whose `Location` holds the string input, then `./location.xacro`, and the call
//!   of macro `scope`, defined in the string input.
//!
//! Dropped by maintainer ruling R9: the `error` iteration of `test_message_functions`
//! (`test_xacro.py:1335-1338`) expects `xacro.error` to print and continue; this crate aborts
//! with an error instead, which a crate test of the message functions added in milestone 12
//! (`engine::tests::messages`) will assert.
use crate::common::{assert_matches, expand, xacro_err};
use std::path::PathBuf;
use xacro::{ExpandError, Warning};

/// A document that calls `xacro.{function}` with upstream's arguments.
fn message_call(function: &str) -> String {
    format!(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">${{xacro.{function}('colored', 'text', 2, 3.14)}}</a>"#
    )
}

#[test]
fn test_message_functions() {
    let printed = "colored text 2 3.14";
    let message = expand(&message_call("message"));
    assert_matches(message.xml(), "<a/>");
    assert!(
        message.diagnostics().iter().any(|diagnostic| matches!(
            &diagnostic.warning,
            Warning::Message { text, .. } if text.contains(printed)
        )),
        "message: {:?}",
        message.diagnostics()
    );
    let warning = expand(&message_call("warning"));
    assert_matches(warning.xml(), "<a/>");
    assert!(
        warning.diagnostics().iter().any(|diagnostic| matches!(
            &diagnostic.warning,
            Warning::UserWarning { text, .. } if text.contains(printed)
        )),
        "warning: {:?}",
        warning.diagnostics()
    );
    let err = xacro_err(&message_call("fatal"));
    assert!(matches!(err.error, ExpandError::Fatal { .. }));
}

#[test]
fn test_error_reporting() {
    let err = xacro_err(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:include filename="raise.xacro"/>
        <xacro:outer/>
        </a>"#,
    );
    assert!(matches!(err.error, ExpandError::UndefinedName { .. }));
    assert_eq!(err.location.files, [None]);
    let raise = Some(PathBuf::from("./raise.xacro"));
    let macros: Vec<_> = err
        .location
        .macros
        .iter()
        .map(|frame| (frame.name.as_str(), &frame.file))
        .collect();
    assert_eq!(macros, [("outer", &raise), ("inner", &raise)]);
}

#[test]
fn test_print_location() {
    let expansion = expand(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro">
        <xacro:macro name="scope"><xacro:include filename="location.xacro"/></xacro:macro>
        <xacro:scope/>
        </a>"#,
    );
    assert_matches(expansion.xml(), "<a/>");
    let [diagnostic] = expansion.diagnostics() else {
        panic!("expected one diagnostic: {:?}", expansion.diagnostics());
    };
    assert_eq!(diagnostic.warning, Warning::PrintLocation);
    assert_eq!(
        diagnostic.location.files,
        [None, Some(PathBuf::from("./location.xacro"))]
    );
    let macros: Vec<_> = diagnostic
        .location
        .macros
        .iter()
        .map(|frame| (frame.name.as_str(), &frame.file))
        .collect();
    assert_eq!(macros, [("scope", &None)]);
}
