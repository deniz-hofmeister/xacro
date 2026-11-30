//! The public API as a downstream crate sees it.
//!
//! Everything here goes through `use xacro::{..}` only. Error variants are
//! `#[non_exhaustive]`, so the assertions bind their fields in patterns with
//! `..` instead of constructing expected values.

use std::{error::Error, io, path::PathBuf};
use xacro::{ExpandError, OptionsError, Warning, XacroOptions, process_file, process_str};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ros_xacro/test")
        .join(name)
}

#[test]
fn process_str_round_trips_a_plain_document() {
    let source = "<?xml version=\"1.0\" ?>\n<!--c-->\n<robot name=\"r\">\n  <link name=\"a\"/>\n  <joint name=\"j\" type=\"fixed\">\n    <origin xyz=\"0 0 1\"/>\n  </joint>\n</robot>\n";
    let options = XacroOptions::without_environment();
    let expansion = process_str(source, "/", &options).unwrap();
    assert_eq!(expansion.xml(), source);
    assert_eq!(expansion.diagnostics(), []);
}

#[test]
fn into_xml_returns_the_same_text_as_xml() {
    let options = XacroOptions::without_environment();
    let expansion = process_str("<a>x</a>", "/", &options).unwrap();
    let text = expansion.xml().to_owned();
    assert_eq!(expansion.into_xml(), text);
}

#[test]
fn process_str_rejects_a_relative_base_dir_before_parsing() {
    let options = XacroOptions::without_environment();
    let err = process_str("not xml", "relative/dir", &options).unwrap_err();
    assert!(matches!(
        err.error,
        ExpandError::RelativeBaseDir { ref path, .. } if path == &PathBuf::from("relative/dir")
    ));
    assert_eq!(err.location.files, [None]);
    assert_eq!(err.location.macros, []);
}

#[test]
fn process_file_expands_and_locates_errors_in_the_file() {
    let path = fixture("include1.xml");
    let options = XacroOptions::without_environment();
    let expansion = process_file(&path, &options).unwrap();
    assert_eq!(
        expansion.xml(),
        "<?xml version=\"1.0\" ?>\n<a>\n  <inc1/>\n</a>\n"
    );

    let path = fixture("broken.xacro");
    let err = process_file(&path, &options).unwrap_err();
    assert!(matches!(
        err.error,
        ExpandError::XmlSyntax {
            line: 1,
            column: 1,
            ..
        }
    ));
    assert_eq!(err.location.files, [Some(path)]);
}

#[test]
fn expressions_evaluate_and_report_errors_with_their_text() {
    let options = XacroOptions::without_environment();
    let expansion = process_str(r#"<a b="${7 // 2} ${7 / 2} ${2 > 1}"/>"#, "/", &options).unwrap();
    assert_eq!(
        expansion.xml(),
        "<?xml version=\"1.0\" ?>\n<a b=\"3 3.5 true\"/>\n"
    );

    let err = process_str("<a>${ 1 / 0 }</a>", "/", &options).unwrap_err();
    assert!(matches!(
        err.error,
        ExpandError::DivisionByZero { ref expr, .. } if expr == "1 / 0"
    ));
}

#[test]
fn process_file_reports_an_unreadable_file() {
    let path = fixture("does-not-exist.xacro");
    let err = process_file(&path, &XacroOptions::without_environment()).unwrap_err();
    assert!(matches!(
        err.error,
        ExpandError::Io { path: ref p, kind: io::ErrorKind::NotFound, .. } if p == &path
    ));
    assert_eq!(err.location.files, [Some(path)]);
}

#[test]
fn insert_package_rejects_a_relative_path() {
    let mut options = XacroOptions::without_environment();
    let err = options.insert_package("p", "share/p").unwrap_err();
    assert!(matches!(
        err,
        OptionsError::RelativePackagePath { ref package, ref path, .. }
            if package == "p" && path == &PathBuf::from("share/p")
    ));
}

#[cfg(unix)]
#[test]
fn insert_package_rejects_a_non_utf8_path() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let mut options = XacroOptions::without_environment();
    let path = PathBuf::from(OsStr::from_bytes(b"/opt/\xff"));
    let err = options.insert_package("p", path.clone()).unwrap_err();
    assert!(matches!(
        err,
        OptionsError::NonUtf8PackagePath { path: ref p, .. } if p == &path
    ));
}

#[test]
fn find_and_arg_substitute_the_options() {
    let mut options = XacroOptions::without_environment();
    options.insert_package("pkg", "/opt/pkg").unwrap();
    options.insert_arg("name", "r2");
    let expansion = process_str(
        r#"<robot name="$(arg name)"><mesh file="$(find pkg)/m.stl"/></robot>"#,
        "/",
        &options,
    )
    .unwrap();
    assert_eq!(
        expansion.xml(),
        "<?xml version=\"1.0\" ?>\n<robot name=\"r2\">\n  <mesh file=\"/opt/pkg/m.stl\"/>\n</robot>\n"
    );
}

#[test]
fn xacro_error_displays_its_location_and_sources_the_expand_error() {
    let options = XacroOptions::without_environment();
    let err = process_str("<a>$(arg missing)</a>", "/", &options).unwrap_err();
    assert_eq!(err.to_string(), "expansion failed in string input");
    let source = err.source().unwrap();
    assert_eq!(source.to_string(), "argument missing is not defined");
    assert!(matches!(
        source.downcast_ref::<ExpandError>(),
        Some(ExpandError::UndefinedArg { name, .. }) if name == "missing"
    ));
}

#[test]
fn an_argument_nothing_reads_is_a_warning() {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("unused", "1");
    let expansion = process_str("<a/>", "/", &options).unwrap();
    let [diagnostic] = expansion.diagnostics() else {
        panic!("expected one diagnostic: {:?}", expansion.diagnostics());
    };
    assert!(matches!(
        &diagnostic.warning,
        Warning::UnusedArgument { name, .. } if name == "unused"
    ));
    assert_eq!(
        diagnostic.warning.to_string(),
        "argument unused is never used"
    );
    assert_eq!(diagnostic.location.files, [None]);
}

#[test]
fn with_environment_supplies_env_and_optenv() {
    let mut options = XacroOptions::with_environment([("ROBOT", "r2")]);
    options.insert_arg("unused", "1");
    let expansion = process_str(
        r#"<robot name="$(env ROBOT)" model="$(optenv MODEL astro mech)"/>"#,
        "/",
        &options,
    )
    .unwrap();
    assert_eq!(
        expansion.xml(),
        "<?xml version=\"1.0\" ?>\n<robot model=\"astro mech\" name=\"r2\"/>\n"
    );
    // The environment is no argument: only `unused` is reported.
    assert_eq!(expansion.diagnostics().len(), 1);
}

#[test]
fn env_of_a_variable_not_provided_is_an_error() {
    let options = XacroOptions::with_environment([("ROBOT", "r2")]);
    let err = process_str(r#"<robot name="$(env HOME)"/>"#, "/", &options).unwrap_err();
    assert!(matches!(
        err.error,
        ExpandError::UndefinedEnv { ref name, .. } if name == "HOME"
    ));
    assert_eq!(
        err.error.to_string(),
        "environment variable HOME is not set"
    );
}

#[test]
fn env_without_an_environment_is_an_error() {
    let options = XacroOptions::without_environment();
    for source in [
        r#"<robot name="$(env HOME)"/>"#,
        r#"<robot name="$(optenv HOME r)"/>"#,
    ] {
        let err = process_str(source, "/", &options).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::EnvironmentNotProvided),
            "{source}"
        );
    }
}

#[test]
fn a_declared_argument_is_not_reported_unused() {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("width", "2");
    let expansion = process_str(
        r#"<robot xmlns:xacro="http://www.ros.org/wiki/xacro"><xacro:arg name="width" default="1"/></robot>"#,
        "/",
        &options,
    )
    .unwrap();
    assert_eq!(expansion.diagnostics(), []);
}
