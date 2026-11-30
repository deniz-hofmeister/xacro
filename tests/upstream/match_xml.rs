//! Port of upstream `TestMatchXML` (`test_xacro.py:275-306`, ros/xacro da4b384), which checks
//! the comparison helper itself.
use crate::common::{text_matches, xml_matches};

#[test]
fn test_normalize_whitespace_text() {
    assert!(text_matches("", " \t\n\r"));
}

#[test]
fn test_normalize_whitespace_trim() {
    assert!(text_matches(" foo bar ", "foo \t\n\r bar"));
}

#[test]
fn test_match_similar_numbers() {
    assert!(text_matches("0.123456789", "0.123456788"));
}

#[test]
fn test_mismatch_different_numbers() {
    assert!(!text_matches("0.123456789", "0.1234567879"));
}

#[test]
fn test_match_unordered_dicts() {
    assert!(text_matches(
        "{'a': 1, 'b': 2, 'c': 3}",
        "{'c': 3, 'b': 2, 'a': 1}"
    ));
}

#[test]
fn test_mismatch_different_dicts() {
    assert!(!text_matches(
        "{'a': 1, 'b': 2, 'c': 3}",
        "{'c': 3, 'b': 2, 'a': 0}"
    ));
}

#[test]
fn test_empty_node_vs_whitespace() {
    assert_eq!(xml_matches("<foo/>", "<foo> \t\n\r </foo>", false), Ok(()));
}

#[test]
fn test_whitespace_vs_empty_node() {
    assert_eq!(xml_matches("<foo> \t\n\r </foo>", "<foo/>", false), Ok(()));
}

#[test]
fn test_normalize_whitespace_nested() {
    assert_eq!(
        xml_matches("<a><b/></a>", "<a>\n<b> </b> </a>", false),
        Ok(())
    );
}

#[test]
fn test_ignore_comments() {
    assert_eq!(
        xml_matches("<a><b/><!-- foo --> <!-- bar --></a>", "<a><b/></a>", true),
        Ok(())
    );
}
