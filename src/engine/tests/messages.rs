//! Document-level tests of `xacro.message`, `xacro.warning`, `xacro.error`,
//! `xacro.fatal` and `xacro.print_location`, on the files under
//! `tests/fixtures/crate/messages`.

use super::written;
use crate::{
    Diagnostic, ExpandError, Expansion, Location, MacroFrame, Warning, XacroError, XacroOptions,
    process_str,
};
use std::path::PathBuf;

/// The directory of the message fixtures, the base directory of every
/// expansion here.
fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crate/messages")
}

/// The expansion of `body` inside a root element `r` that declares the
/// xacro namespace.
fn run(body: &str) -> Result<Expansion, XacroError> {
    let source = format!(r#"<r xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</r>"#);
    process_str(&source, fixtures(), &XacroOptions::without_environment())
}

/// The location in the `files` being expanded (`None` is the string input),
/// inside the macro calls `macros`, each a name and the file defining it.
fn located(
    files: &[Option<&str>],
    macros: &[(&str, Option<&str>)],
) -> Location {
    Location {
        files: files.iter().map(|file| file.map(PathBuf::from)).collect(),
        macros: macros
            .iter()
            .map(|(name, file)| MacroFrame {
                name: (*name).into(),
                file: file.map(PathBuf::from),
            })
            .collect(),
    }
}

#[test]
fn xacro_error_aborts() {
    // Upstream prints the message and goes on, writing the document without
    // the part the error guards; here expansion stops.
    let err = run(r"<a/>${xacro.error('missing', 'part', 3)}<b/>").unwrap_err();
    assert_eq!(
        err.error,
        ExpandError::UserError {
            message: "missing part 3".into()
        }
    );
    assert_eq!(*err.location, located(&[None], &[]));
}

#[test]
fn xacro_error_is_located_in_its_macro_and_file() {
    let err = run(r#"<xacro:include filename="stop.xacro"/><xacro:stop/>"#).unwrap_err();
    assert_eq!(
        err.error,
        ExpandError::UserError {
            message: "stopped 2".into()
        }
    );
    assert_eq!(
        *err.location,
        located(&[None], &[("stop", Some("./stop.xacro"))])
    );
}

#[test]
fn xacro_fatal_aborts_with_its_text() {
    assert_eq!(
        run(r#"<a b="${xacro.fatal('no', 1.5, False)}"/>"#)
            .unwrap_err()
            .error,
        ExpandError::Fatal {
            message: "no 1.5 false".into()
        }
    );
}

#[test]
fn message_functions_write_nothing() {
    let expansion =
        run(r#"<a b="${xacro.message('m')}">x${xacro.warning('w')}${xacro.print_location()}y</a>"#)
            .unwrap();
    assert_eq!(expansion.xml(), written("<r>\n  <a b=\"\">xy</a>\n</r>\n"));
}

#[test]
fn diagnostics_are_returned_in_the_order_they_occur() {
    let expansion = run(
        r#"<a b="${xacro.message('attribute')}">${xacro.message('text', 1)}<c>${xacro.warning('child')}</c></a>${xacro.print_location()}"#,
    )
    .unwrap();
    let warnings: Vec<&Warning> = expansion
        .diagnostics()
        .iter()
        .map(|diagnostic| &diagnostic.warning)
        .collect();
    assert_eq!(
        warnings,
        [
            &Warning::Message {
                text: "attribute".into()
            },
            &Warning::Message {
                text: "text 1".into()
            },
            &Warning::UserWarning {
                text: "child".into()
            },
            &Warning::PrintLocation,
            &Warning::PrintLocation,
        ]
    );
}

#[test]
fn diagnostics_carry_the_files_and_macro_calls_in_progress() {
    let expansion = run(concat!(
        r#"<xacro:include filename="defs.xacro"/>"#,
        r#"<xacro:macro name="top"><xacro:include filename="call.xacro"/></xacro:macro>"#,
        r#"${xacro.message('first')}<xacro:top/>${xacro.print_location()}"#,
    ))
    .unwrap();
    let nested = located(
        &[None, Some("./call.xacro")],
        &[
            ("top", None),
            ("outer", Some("./defs.xacro")),
            ("inner", Some("./defs.xacro")),
        ],
    );
    assert_eq!(
        expansion.diagnostics(),
        [
            Diagnostic {
                location: located(&[None], &[]),
                warning: Warning::Message {
                    text: "first".into()
                },
            },
            Diagnostic {
                location: nested.clone(),
                warning: Warning::UserWarning {
                    text: "deep 1".into()
                },
            },
            Diagnostic {
                location: nested,
                warning: Warning::PrintLocation,
            },
            Diagnostic {
                location: located(&[None], &[]),
                warning: Warning::PrintLocation,
            },
        ]
    );
    // The empty text the warning returns stays a child of `i`.
    assert_eq!(expansion.xml(), written("<r>\n  <i></i>\n</r>\n"));
}

#[test]
fn diagnostics_in_a_call_s_arguments_blocks_and_defaults_are_located_in_the_caller() {
    // A call is in progress once its arguments, blocks and defaults are
    // bound (as for errors), so `m` is not among the macro calls; upstream
    // already lists it there.
    let expansion = run(concat!(
        r#"<xacro:macro name="m" params="a *b d:=${xacro.print_location()}"><xacro:insert_block name="b"/></xacro:macro>"#,
        r#"<xacro:macro name="top"><xacro:m a="${xacro.message('a')}"><k>${xacro.message('b')}</k></xacro:m></xacro:macro>"#,
        r"<xacro:top/>",
    ))
    .unwrap();
    let caller = located(&[None], &[("top", None)]);
    assert_eq!(
        expansion.diagnostics(),
        [
            Diagnostic {
                location: caller.clone(),
                warning: Warning::Message { text: "a".into() },
            },
            Diagnostic {
                location: caller.clone(),
                warning: Warning::Message { text: "b".into() },
            },
            Diagnostic {
                location: caller,
                warning: Warning::PrintLocation,
            },
        ]
    );
}
