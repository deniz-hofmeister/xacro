//! Ports of upstream `test_pr2` (`test_xacro.py:404-418`, ros/xacro da4b384): the PR2 robot
//! description snapshot must expand to the golden output.
//!
//! Translated: upstream defines `test_pr2` once in `TestXacroCommentsIgnored`, which ignores
//! comments, and inherits it into `TestXacro` (`test_xacro.py:421-424`), which compares them;
//! the two runs are `test_pr2` and `test_pr2_comments_compared`.
use crate::common::{assert_matches, assert_matches_ignoring_comments, test_dir, xacro};
use std::fs;

/// The expansion of the PR2 snapshot and its golden output.
fn pr2_expansion_and_golden() -> (String, String) {
    let pr2_dir = test_dir().join("robots/pr2");
    let src = fs::read_to_string(pr2_dir.join("pr2.urdf.xacro")).unwrap();
    let golden = fs::read_to_string(pr2_dir.join("pr2_1.11.4.xml")).unwrap();
    (xacro(&src), golden)
}

#[test]
fn test_pr2() {
    let (expansion, golden) = pr2_expansion_and_golden();
    assert_matches_ignoring_comments(&expansion, &golden);
}

#[test]
fn test_pr2_comments_compared() {
    let (expansion, golden) = pr2_expansion_and_golden();
    assert_matches(&expansion, &golden);
}
