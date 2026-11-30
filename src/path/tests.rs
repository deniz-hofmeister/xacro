//! Tests of lexical normalisation.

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
