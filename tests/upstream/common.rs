//! The harness shared by the ports: expansion helpers and a behavioural port
//! of upstream's `xml_matches` (`test/test_xacro.py`, ros/xacro da4b384).
//!
//! Both documents are re-parsed with roxmltree, a parser independent of the
//! one the crate uses, so a reader bug cannot hide on both sides. The
//! comparison follows upstream: element names and attribute names by
//! qualified name, namespace declarations counted as attributes, whitespace
//! normalised, whitespace-only text skipped, Python dict displays equal
//! regardless of key order, numeric tokens equal within 1e-9, and comments
//! optionally ignored. A mismatch is returned as a description with the path
//! of the differing node; the harness prints nothing.

use roxmltree::{Document, Node, NodeType};
use std::{collections::BTreeMap, path::PathBuf};
use xacro::{Expansion, XacroError, XacroOptions};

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
    expand_with(src, options).into_xml()
}

/// The expansion of `src` with `options`, based in [`test_dir`], including
/// its diagnostics.
pub fn expand_with(
    src: &str,
    options: &XacroOptions,
) -> Expansion {
    match xacro::process_str(src, test_dir(), options) {
        Ok(expansion) => expansion,
        Err(error) => panic!("expansion failed: {error}: {:?}", error.error),
    }
}

/// [`expand_with`] with [`options`].
pub fn expand(src: &str) -> Expansion {
    expand_with(src, &options())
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

/// Whether two texts are equal as upstream's `text_values_match` decides:
/// equal after whitespace normalisation, equal as Python dict displays
/// ignoring key order, or equal token by token with numeric tokens within
/// 1e-9.
pub fn text_matches(
    a: &str,
    b: &str,
) -> bool {
    dicts_match(a, b) || tokens_match(a, b)
}

/// Whether both texts are Python dict displays of scalars that compare
/// equal, as `ast.literal_eval(a) == ast.literal_eval(b)` decides.
fn dicts_match(
    a: &str,
    b: &str,
) -> bool {
    match (dict_literal(a), dict_literal(b)) {
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter().all(|(key, value)| {
                    b.iter()
                        .any(|(other_key, other_value)| key == other_key && value == other_value)
                })
        }
        _ => false,
    }
}

/// Whether the whitespace-separated tokens of both texts are equal, or equal
/// as numbers within 1e-9.
fn tokens_match(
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

/// A scalar of a Python literal, with Python's equality: `True` and `False`
/// are the integers 1 and 0, and an integer equals a float of the same
/// value.
#[derive(Debug)]
enum Scalar {
    /// `None`.
    None,
    /// An integer or a bool.
    Int(i64),
    /// A float.
    Float(f64),
    /// A string.
    Str(String),
}

impl PartialEq for Scalar {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::Int(int), Self::Float(float)) | (Self::Float(float), Self::Int(int)) => {
                // i64 spans [-2^63, 2^63), where the cast below is exact for
                // integral floats
                float.fract() == 0.0
                    && (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(float)
                    && *float as i64 == *int
            }
            (Self::Str(a), Self::Str(b)) => a == b,
            _ => false,
        }
    }
}

/// The entries of `text` read as a Python dict display whose keys and values
/// are string, integer, float, bool or `None` literals, with a later
/// duplicate key replacing the earlier one as in Python; `None` if `text` is
/// anything else, or uses a literal form this reader does not know.
fn dict_literal(text: &str) -> Option<Vec<(Scalar, Scalar)>> {
    // `ast.literal_eval` strips leading spaces and tabs only; anything else
    // before the brace fails the read, at worst a false mismatch
    let mut reader = LiteralReader {
        rest: text.trim_start_matches([' ', '\t']),
    };
    reader.expect('{')?;
    let mut entries: Vec<(Scalar, Scalar)> = Vec::new();
    loop {
        reader.skip_whitespace();
        if reader.eat('}') {
            break;
        }
        let key = reader.scalar()?;
        reader.skip_whitespace();
        reader.expect(':')?;
        let value = reader.scalar()?;
        entries.retain(|(existing, _)| *existing != key);
        entries.push((key, value));
        reader.skip_whitespace();
        if !reader.eat(',') {
            reader.expect('}')?;
            break;
        }
    }
    reader.skip_whitespace();
    reader.rest.is_empty().then_some(entries)
}

/// A cursor over the text of a Python literal.
struct LiteralReader<'a> {
    /// The text not read yet.
    rest: &'a str,
}

impl LiteralReader<'_> {
    /// Skips the whitespace Python accepts between the tokens of a bracketed
    /// display: space, tab, form feed and line breaks. Other Unicode
    /// whitespace is a syntax error in Python, so it is left to fail the
    /// read.
    fn skip_whitespace(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches([' ', '\t', '\x0c', '\n', '\r']);
    }

    /// Consumes `c` if the rest starts with it.
    fn eat(
        &mut self,
        c: char,
    ) -> bool {
        match self.rest.strip_prefix(c) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// Consumes `c`, or returns `None` if the rest does not start with it.
    fn expect(
        &mut self,
        c: char,
    ) -> Option<()> {
        self.eat(c).then_some(())
    }

    /// Reads a scalar literal after optional whitespace.
    fn scalar(&mut self) -> Option<Scalar> {
        self.skip_whitespace();
        let first = self.rest.chars().next()?;
        if first == '\'' || first == '"' {
            return self.string(first).map(Scalar::Str);
        }
        if first.is_ascii_alphabetic() || first == '_' {
            let end = self
                .rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(self.rest.len());
            let (word, rest) = self.rest.split_at(end);
            self.rest = rest;
            return match word {
                "None" => Some(Scalar::None),
                "True" => Some(Scalar::Int(1)),
                "False" => Some(Scalar::Int(0)),
                _ => None,
            };
        }
        let negative = self.eat('-');
        if !negative {
            self.eat('+');
        }
        self.skip_whitespace();
        match self.number()? {
            Scalar::Int(int) if negative => int.checked_neg().map(Scalar::Int),
            Scalar::Float(float) if negative => Some(Scalar::Float(-float)),
            number => Some(number),
        }
    }

    /// Reads a string literal delimited by `quote`, which starts the rest.
    fn string(
        &mut self,
        quote: char,
    ) -> Option<String> {
        let mut chars = self.rest.char_indices().skip(1);
        let mut value = String::new();
        while let Some((index, c)) = chars.next() {
            match c {
                '\\' => match chars.next()?.1 {
                    '\n' => {}
                    'n' => value.push('\n'),
                    't' => value.push('\t'),
                    'r' => value.push('\r'),
                    escaped @ ('\\' | '\'' | '"') => value.push(escaped),
                    _ => return None,
                },
                // Python reads a carriage return as a line break, which ends
                // a single-quoted string with a syntax error
                '\n' | '\r' => return None,
                c if c == quote => {
                    self.rest = &self.rest[index + c.len_utf8()..];
                    return Some(value);
                }
                c => value.push(c),
            }
        }
        None
    }

    /// Reads an unsigned decimal integer or float literal.
    fn number(&mut self) -> Option<Scalar> {
        let mut end = 0;
        let mut previous = None;
        for (index, c) in self.rest.char_indices() {
            let exponent_sign = matches!(previous, Some('e' | 'E')) && matches!(c, '+' | '-');
            if !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || exponent_sign) {
                break;
            }
            end = index + c.len_utf8();
            previous = Some(c);
        }
        let (token, rest) = self.rest.split_at(end);
        self.rest = rest;
        let bytes = token.as_bytes();
        let underscores_between_digits = bytes.iter().enumerate().all(|(index, &byte)| {
            byte != b'_'
                || (index > 0
                    && bytes.get(index - 1).is_some_and(u8::is_ascii_digit)
                    && bytes.get(index + 1).is_some_and(u8::is_ascii_digit))
        });
        let digits = token.replace('_', "");
        let decimal = !digits.is_empty()
            && digits
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
        if !underscores_between_digits || !decimal {
            return None;
        }
        if digits.contains(['.', 'e', 'E']) {
            digits.parse().ok().map(Scalar::Float)
        } else if digits.len() > 1 && digits.starts_with('0') && digits.contains(|c| c != '0') {
            // Python rejects leading zeros on a nonzero decimal integer
            None
        } else {
            digits.parse().ok().map(Scalar::Int)
        }
    }
}

#[test]
fn text_matches_rejects_dicts_with_whitespace_python_cannot_read() {
    // Python rejects these displays, so upstream falls back to comparing
    // tokens, which differ
    assert!(!text_matches("{'a':\u{a0}1, 'b': 2}", "{'b': 2, 'a': 1}"));
    assert!(!text_matches("{'a':\u{b}1, 'b': 2}", "{'b': 2, 'a': 1}"));
    assert!(!text_matches("{'x\r': 1, 'y': 2}", "{'y': 2, 'x\r': 1}"));
}

#[test]
fn text_matches_accepts_dicts_with_whitespace_python_reads() {
    assert!(text_matches(
        " \t{'a':\x0c1,\r\n'b': 2}\n",
        "{'b': 2, 'a': 1}"
    ));
}
