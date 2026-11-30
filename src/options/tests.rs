//! Tests of option construction.

use super::{OptionsError, XacroOptions};
use std::{collections::BTreeMap, path::PathBuf};

#[test]
fn without_environment_starts_empty() {
    let options = XacroOptions::without_environment();
    assert_eq!(options.args(), &BTreeMap::new());
    assert_eq!(options.package("xacro"), None);
}

#[test]
fn insert_arg_replaces_an_earlier_value() {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("a", "1");
    options.insert_arg("a", "2");
    assert_eq!(options.args().get("a").map(String::as_str), Some("2"));
}

#[test]
fn insert_package_keeps_the_path_text_verbatim() {
    let mut options = XacroOptions::without_environment();
    options.insert_package("p", "/opt/./p/../q/").unwrap();
    assert_eq!(options.package("p"), Some("/opt/./p/../q/"));
}

#[test]
fn insert_package_rejects_a_relative_path_and_keeps_the_options() {
    let mut options = XacroOptions::without_environment();
    assert_eq!(
        options.insert_package("p", "share/p"),
        Err(OptionsError::RelativePackagePath {
            package: "p".into(),
            path: PathBuf::from("share/p"),
        })
    );
    assert_eq!(options.package("p"), None);
}

#[cfg(unix)]
#[test]
fn insert_package_rejects_a_non_utf8_path() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let path = PathBuf::from(OsStr::from_bytes(b"/opt/\xff"));
    let mut options = XacroOptions::without_environment();
    assert_eq!(
        options.insert_package("p", path.clone()),
        Err(OptionsError::NonUtf8PackagePath {
            package: "p".into(),
            path,
        })
    );
    assert_eq!(options.package("p"), None);
}

#[test]
fn without_environment_provides_no_environment() {
    assert_eq!(XacroOptions::without_environment().environment(), None);
}

#[test]
fn with_environment_holds_exactly_the_given_variables() {
    let options = XacroOptions::with_environment([("B", "2"), ("A", "1"), ("B", "3")]);
    let expected = BTreeMap::from([("A".into(), "1".into()), ("B".into(), "3".into())]);
    assert_eq!(options.environment(), Some(&expected));
    assert_eq!(options.args(), &BTreeMap::new());
    assert_eq!(options.package("A"), None);
}

#[test]
fn with_environment_of_nothing_provides_an_empty_environment() {
    let options = XacroOptions::with_environment(Vec::<(String, String)>::new());
    assert_eq!(options.environment(), Some(&BTreeMap::new()));
}
