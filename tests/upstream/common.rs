//! The harness shared by the ports: expansion helpers and a behavioural port
//! of upstream's `xml_matches` (`test/test_xacro.py`, ros/xacro da4b384).
//!
//! Both documents are re-parsed with roxmltree, a parser independent of the
//! one the crate uses, so a reader bug cannot hide on both sides. The
//! comparison follows upstream: element names and attribute names by
//! qualified name, namespace declarations counted as attributes, whitespace
//! normalised, whitespace-only text skipped, numeric tokens equal within
//! 1e-9, and comments optionally ignored. A mismatch is returned as a
//! description with the path of the differing node; the harness prints
//! nothing.

use roxmltree::{Document, Node, NodeType};
use std::{collections::BTreeMap, path::PathBuf};
use xacro::{XacroError, XacroOptions};

/// Root of the `xacro` package, which `$(find xacro)` resolves to.
pub fn package_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ros_xacro")
}

/// Directory upstream runs its tests from, and thus the base for relative
/// includes.
pub fn test_dir() -> PathBuf {
    package_dir().join("test")
}

/// Options without environment in which `$(find xacro)` is
/// [`package_dir`].
pub fn options() -> XacroOptions {
    let mut options = XacroOptions::without_environment();
    options.insert_package("xacro", package_dir()).unwrap();
    options
}

/// [`options`] plus upstream-style command line mappings such as `foo:=4`.
pub fn cli(mappings: &[&str]) -> XacroOptions {
    let mut options = options();
    for mapping in mappings {
        let (name, value) = mapping
            .split_once(":=")
            .unwrap_or_else(|| panic!("invalid mapping: {mapping}"));
        options.insert_arg(name, value);
    }
    options
}

/// Expands `src` with `options`, based in [`test_dir`].
pub fn xacro_with(
    src: &str,
    options: &XacroOptions,
) -> String {
    match xacro::process_str(src, test_dir(), options) {
        Ok(expansion) => expansion.into_xml(),
        Err(error) => panic!("expansion failed: {error}: {:?}", error.error),
    }
}

/// Expands `src` with [`options`], based in [`test_dir`].
pub fn xacro(src: &str) -> String {
    xacro_with(src, &options())
}

/// The error expanding `src` with [`options`] fails with.
pub fn xacro_err(src: &str) -> XacroError {
    match xacro::process_str(src, test_dir(), &options()) {
        Ok(expansion) => panic!("expected an error, got:\n{}", expansion.xml()),
        Err(error) => error,
    }
}

/// Asserts that `actual` and `expected` match as upstream's `assert_matches`.
#[track_caller]
pub fn assert_matches(
    actual: &str,
    expected: &str,
) {
    if let Err(mismatch) = xml_matches(actual, expected, false) {
        panic!("{mismatch}\n--- actual:\n{actual}\n--- expected:\n{expected}");
    }
}

/// [`assert_matches`] with comments ignored on both sides.
#[track_caller]
pub fn assert_matches_ignoring_comments(
    actual: &str,
    expected: &str,
) {
    if let Err(mismatch) = xml_matches(actual, expected, true) {
        panic!("{mismatch}\n--- actual:\n{actual}\n--- expected:\n{expected}");
    }
}

/// Compares the root elements of the documents `a` and `b`.
///
/// # Errors
///
/// A description of the first difference, or of a parse failure.
pub fn xml_matches(
    a: &str,
    b: &str,
    ignore_comments: bool,
) -> Result<(), String> {
    let a = Document::parse(a).map_err(|e| format!("first document does not parse: {e}"))?;
    let b = Document::parse(b).map_err(|e| format!("second document does not parse: {e}"))?;
    nodes_match(a.root_element(), b.root_element(), ignore_comments, "")
}

/// Whether two texts are equal as upstream's `text_matches` decides.
pub fn text_matches(
    a: &str,
    b: &str,
) -> bool {
    let a: Vec<&str> = a.split_whitespace().collect();
    let b: Vec<&str> = b.split_whitespace().collect();
    a.len() == b.len()
        && a.iter().zip(&b).all(|(a, b)| {
            a == b
                || matches!(
                    (a.parse::<f64>(), b.parse::<f64>()),
                    (Ok(a), Ok(b)) if (a - b).abs() <= 1e-9
                )
        })
}

/// Compares two nodes and their subtrees; `path` names the parent.
fn nodes_match(
    a: Node,
    b: Node,
    ignore_comments: bool,
    path: &str,
) -> Result<(), String> {
    match (a.node_type(), b.node_type()) {
        (NodeType::Text, NodeType::Text) | (NodeType::Comment, NodeType::Comment) => {
            let (a, b) = (a.text().unwrap_or(""), b.text().unwrap_or(""));
            if text_matches(a, b) {
                Ok(())
            } else {
                Err(format!("different text in {path}: {a:?} and {b:?}"))
            }
        }
        // upstream compares neither target nor data of processing instructions
        (NodeType::PI, NodeType::PI) => Ok(()),
        (NodeType::Element, NodeType::Element) => {
            let name = qname(a);
            let path = format!("{path}/{name}");
            if name != qname(b) {
                return Err(format!("different element names at {path}: {}", qname(b)));
            }
            let (a_attrs, b_attrs) = (attributes(a), attributes(b));
            if a_attrs.keys().ne(b_attrs.keys()) {
                return Err(format!(
                    "different attributes at {path}: {a_attrs:?} and {b_attrs:?}"
                ));
            }
            for ((key, a_value), b_value) in a_attrs.iter().zip(b_attrs.values()) {
                if !text_matches(a_value, b_value) {
                    return Err(format!(
                        "different values of {key} at {path}: {a_value:?} and {b_value:?}"
                    ));
                }
            }
            let a_children = significant(a, ignore_comments);
            let b_children = significant(b, ignore_comments);
            if a_children.len() != b_children.len() {
                return Err(format!(
                    "different numbers of children at {path}: {} and {}",
                    a_children.len(),
                    b_children.len()
                ));
            }
            a_children
                .into_iter()
                .zip(b_children)
                .try_for_each(|(a, b)| nodes_match(a, b, ignore_comments, &path))
        }
        (a_type, b_type) => Err(format!(
            "different node types in {path}: {a_type:?} and {b_type:?}"
        )),
    }
}

/// The children of `node` upstream compares: no whitespace-only text, and no
/// comments if they are ignored.
fn significant<'a, 'input>(
    node: Node<'a, 'input>,
    ignore_comments: bool,
) -> Vec<Node<'a, 'input>> {
    node.children()
        .filter(|child| match child.node_type() {
            NodeType::Text => !child.text().unwrap_or("").trim().is_empty(),
            NodeType::Comment => !ignore_comments,
            NodeType::Element | NodeType::PI => true,
            NodeType::Root => false,
        })
        .collect()
}

/// The qualified name of the element `node` as written in its source.
fn qname<'input>(node: Node<'_, 'input>) -> &'input str {
    let source = node.document().input_text();
    let tag = source.get(node.range()).unwrap_or("");
    let tag = tag.strip_prefix('<').unwrap_or(tag);
    let end = tag
        .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .unwrap_or(tag.len());
    &tag[..end]
}

/// The attributes of the element `node` by qualified name, including its
/// namespace declarations, rebuilt as the in-scope bindings that differ from
/// its parent's.
fn attributes(node: Node) -> BTreeMap<String, String> {
    let source = node.document().input_text();
    let mut attrs: BTreeMap<String, String> = node
        .attributes()
        .map(|attr| {
            (
                source[attr.range_qname()].to_owned(),
                attr.value().to_owned(),
            )
        })
        .collect();
    let parent: BTreeMap<Option<&str>, &str> = node
        .parent_element()
        .map(|parent| {
            parent
                .namespaces()
                .map(|ns| (ns.name(), ns.uri()))
                .collect()
        })
        .unwrap_or_default();
    for ns in node.namespaces() {
        if ns.name() != Some("xml") && parent.get(&ns.name()) != Some(&ns.uri()) {
            let key = ns
                .name()
                .map_or_else(|| "xmlns".into(), |p| format!("xmlns:{p}"));
            attrs.insert(key, ns.uri().to_owned());
        }
    }
    attrs
}
