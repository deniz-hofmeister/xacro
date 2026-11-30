//! Ports of upstream's bazel integration tests (`bazel/integration_test/BUILD.bazel`, ros/xacro
//! da4b384): each `diff_test` compares the expansion of an input byte for byte with an expected
//! file.
//!
//! The expected files start with upstream's four-line banner comment, which this crate does not
//! write (maintainer ruling R5). Each port checks that lines 2 to 5 of the expected file are
//! comments, deletes exactly those lines, and compares the rest byte for byte.
//!
//! Not ported: `complex_example_test` (`BUILD.bazel:20-26,53-57`) depends on
//! `deeply/nested/dependency.xml`, which exists only as a bazel build product; generating it
//! with this crate would make the expectation self-referential.
use crate::common::{cli, options};
use std::{fs, path::PathBuf};
use xacro::XacroOptions;

/// The vendored `bazel/integration_test` directory.
fn integration_test_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ros_xacro/bazel/integration_test")
}

/// Asserts that `inputs/{input}` expands with `options` to `expected/{expected}` without its
/// banner.
#[track_caller]
fn assert_expands_to(
    input: &str,
    expected: &str,
    options: &XacroOptions,
) {
    let dir = integration_test_dir();
    let expansion = xacro::process_file(dir.join("inputs").join(input), options)
        .unwrap_or_else(|error| panic!("expansion failed: {error}: {:?}", error.error));
    let expected = fs::read_to_string(dir.join("expected").join(expected)).unwrap();
    let lines: Vec<&str> = expected.split_inclusive('\n').collect();
    let banner = &lines[1..5];
    assert!(
        banner
            .iter()
            .all(|line| line.starts_with("<!-- ") && line.trim_end().ends_with(" -->")),
        "{banner:?}"
    );
    let without_banner: String = lines[..1].iter().chain(&lines[5..]).copied().collect();
    assert_eq!(expansion.xml(), without_banner);
}

#[test]
fn sample1_test() {
    assert_expands_to("sample1.xml.xacro", "sample1.xml", &options());
}

#[test]
fn sample2_test() {
    assert_expands_to("sample2.xml.xacro", "sample2.xml", &options());
}

#[test]
fn conditional_default_test() {
    assert_expands_to(
        "conditional.xml.xacro",
        "conditional_default.xml",
        &options(),
    );
}

#[test]
fn conditional_false_test() {
    assert_expands_to(
        "conditional.xml.xacro",
        "conditional_false.xml",
        &cli(&["myarg:=false"]),
    );
}
