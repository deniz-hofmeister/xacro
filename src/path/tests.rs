//! Tests of lexical normalisation, include path resolution and globs.

use super::normalise;
use std::path::{Path, PathBuf};

fn norm(path: &str) -> PathBuf {
    normalise(Path::new(path))
}

#[test]
fn current_directory_components_are_dropped() {
    assert_eq!(norm("/a/./b/."), Path::new("/a/b"));
}

#[test]
fn parent_components_remove_the_preceding_component() {
    assert_eq!(norm("/a/b/../c/d/.."), Path::new("/a/c"));
}

#[test]
fn parent_components_stop_at_the_root() {
    assert_eq!(norm("/.."), Path::new("/"));
    assert_eq!(norm("/a/../../b"), Path::new("/b"));
}

#[test]
fn repeated_and_trailing_separators_are_collapsed() {
    assert_eq!(norm("/a//b///c/"), Path::new("/a/b/c"));
    assert_eq!(norm("/"), Path::new("/"));
}

#[test]
fn the_text_is_rebuilt_from_components() {
    assert_eq!(norm("/a/./b//").to_str(), Some("/a/b"));
}

#[test]
fn relative_specs_join_the_directory_of_the_file_being_expanded() {
    let resolve = |spec, top: Option<&str>| super::resolve(spec, top.map(Path::new)).unwrap();
    assert_eq!(resolve("x.xacro", None), "./x.xacro");
    assert_eq!(resolve("./x", None), "././x");
    assert_eq!(resolve("../x", None), "./../x");
    assert_eq!(resolve("x", Some("a.xacro")), "x");
    assert_eq!(resolve("../x", Some("a.xacro")), "../x");
    assert_eq!(resolve("x", Some("./sub/a.xacro")), "./sub/x");
    assert_eq!(resolve("../x", Some("sub/a.xacro")), "sub/../x");
    assert_eq!(resolve("x", Some("/a.xacro")), "/x");
    assert_eq!(resolve("x", Some("//a.xacro")), "//x");
    assert_eq!(resolve("x", Some("/r/s//a.xacro")), "/r/s/x");
}

#[test]
fn absolute_specs_stay_as_they_are() {
    assert_eq!(
        super::resolve("/abs//x/../y", Some(Path::new("/r/a.xacro"))),
        Ok("/abs//x/../y".into())
    );
}

#[cfg(unix)]
#[test]
fn a_relative_spec_in_a_file_with_a_non_utf8_path_is_an_error() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let top = Path::new(OsStr::from_bytes(b"/r/\xff/a.xacro"));
    assert_eq!(
        super::resolve("x", Some(top)),
        Err(crate::ExpandError::NonUtf8Path {
            path: top.to_path_buf()
        })
    );
    assert_eq!(super::resolve("/x", Some(top)), Ok("/x".into()));
}

#[test]
fn wildcards_are_star_question_mark_and_bracket() {
    for text in ["a*", "a?", "a[1]", "[", "**"] {
        assert!(super::has_wildcard(text), "{text}");
    }
    for text in ["a", "a]", "a{1}", "!a"] {
        assert!(!super::has_wildcard(text), "{text}");
    }
}

#[test]
fn star_matches_any_run_and_question_mark_one_character() {
    let cases = [
        ("*", "", true),
        ("*", "abc", true),
        ("a*c", "abbc", true),
        ("a*c", "abcd", false),
        ("*.xml", "a.xml", true),
        ("*.xml", "a.xmlx", false),
        ("a**b", "axyb", true),
        ("?", "a", true),
        ("?", "", false),
        ("?", "ab", false),
        ("a?c", "abc", true),
        ("?", "é", true),
        ("a*b*c", "aXbYbZc", true),
        ("abc", "abd", false),
        ("ABC", "abc", false),
    ];
    for (pattern, name, expected) in cases {
        assert_eq!(super::matches(pattern, name), expected, "{pattern} {name}");
    }
}

#[test]
fn sets_match_one_listed_or_ranged_character() {
    let cases = [
        ("[1-2]", "1", true),
        ("[1-2]", "2", true),
        ("[1-2]", "3", false),
        ("[ab]", "b", true),
        ("[!1]", "1", false),
        ("[!1]", "2", true),
        ("[]]", "]", true),
        ("[!]]", "]", false),
        ("[!]]", "a", true),
        ("[-a]", "-", true),
        ("[a-]", "-", true),
        ("[2-1]", "1", false),
        ("[2-1]", "2", false),
        ("[a-c-e]", "-", true),
        ("[a-c-e]", "d", false),
        ("[", "[", true),
        ("[a", "[a", true),
        ("[!]", "[!]", true),
        ("x[0-9][0-9]", "x42", true),
    ];
    for (pattern, name, expected) in cases {
        assert_eq!(super::matches(pattern, name), expected, "{pattern} {name}");
    }
}

/// The crate's glob fixtures.
fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crate/include")
}

/// The matches of `pattern` below `dir` among the fixtures.
fn glob(
    dir: &str,
    pattern: &str,
) -> Vec<String> {
    let base = fixtures();
    super::glob(dir, pattern, &|text| base.join(text)).unwrap()
}

#[test]
fn globs_list_matches_sorted_by_their_text() {
    assert_eq!(
        glob(".", "glob/a*.xml"),
        [
            "./glob/a1.xml",
            "./glob/a10.xml",
            "./glob/a2.xml",
            "./glob/a3.xml"
        ]
    );
    assert_eq!(
        glob(".", "glob/a?.xml"),
        ["./glob/a1.xml", "./glob/a2.xml", "./glob/a3.xml"]
    );
    assert_eq!(
        glob(".", "glob/a[1-2].xml"),
        ["./glob/a1.xml", "./glob/a2.xml"]
    );
    assert_eq!(
        glob(".", "glob/a[!1].xml"),
        ["./glob/a2.xml", "./glob/a3.xml"]
    );
}

#[test]
fn dotfiles_match_only_a_component_starting_with_a_dot() {
    assert!(
        glob(".", "glob/*")
            .iter()
            .all(|found| !found.contains("/."))
    );
    assert_eq!(glob(".", "glob/.a*"), ["./glob/.a4.xml"]);
    assert_eq!(
        glob(".", "glob/*/x.xml"),
        ["./glob/sub1/x.xml", "./glob/sub2/x.xml"]
    );
    assert_eq!(glob(".", "glob/.h*/x.xml"), ["./glob/.hidden/x.xml"]);
}

#[test]
fn a_double_star_is_not_recursive() {
    assert_eq!(glob(".", "glob/**.xml").len(), 5);
    assert_eq!(glob(".", "**/x.xml"), Vec::<String>::new());
    assert_eq!(
        glob(".", "glob/**/x.xml"),
        ["./glob/sub1/x.xml", "./glob/sub2/x.xml"]
    );
}

#[test]
fn the_literal_text_before_the_wildcard_is_kept() {
    assert_eq!(glob("./glob", "../glob/b*"), ["./glob/../glob/b.xml"]);
    assert_eq!(glob("[x]", "../glob/b*"), Vec::<String>::new());
    let base = fixtures();
    let absolute = format!("{}/glob/b*", base.display());
    assert_eq!(
        super::glob("", &absolute, &|text| PathBuf::from(text)).unwrap(),
        [format!("{}/glob/b.xml", base.display())]
    );
}

#[test]
fn a_missing_directory_or_a_file_matches_nothing() {
    assert_eq!(glob(".", "missing/*"), Vec::<String>::new());
    assert_eq!(glob(".", "glob/b.xml/*"), Vec::<String>::new());
    assert_eq!(glob(".", "glob/s*/missing.xml"), Vec::<String>::new());
}

#[test]
fn without_a_directory_part_entries_are_listed_in_the_current_directory() {
    assert_eq!(glob("", "g*"), ["glob"]);
    assert_eq!(glob("", "glob/b*"), ["glob/b.xml"]);
}

#[test]
fn a_pattern_ending_in_a_slash_matches_only_directories() {
    assert_eq!(glob(".", "glob/*/"), ["./glob/sub1/", "./glob/sub2/"]);
    assert_eq!(glob(".", "glob/a*/"), Vec::<String>::new());
    assert_eq!(glob(".", "glob/*/x.xml/"), Vec::<String>::new());
}
