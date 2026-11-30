//! Builds a [`Document`] from XML bytes with xml-rs.

use super::{Document, Node, NodeId};
use crate::ExpandError;
use std::collections::BTreeMap;
use xml::{
    ParserConfig,
    common::Position,
    name::OwnedName,
    reader::{Error, XmlEvent},
};

/// Deepest element nesting a parsed file may have.
pub(crate) const MAX_XML_DEPTH: usize = 256;

/// Most namespace bindings that may be in scope at one element, not counting
/// the predefined `xml` and `xmlns` prefixes.
pub(crate) const MAX_XML_NAMESPACES: usize = 256;

/// Which encoding declarations the input may carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Declared {
    /// Bytes read from a file: xml-rs decodes them per the declaration.
    AnyEncoding,
    /// The bytes of a Rust string: a declaration naming any encoding other
    /// than UTF-8 is an error, since it would make xml-rs re-decode them.
    Utf8Only,
}

/// Parses `bytes` into a document.
///
/// Whitespace text is kept as text, adjacent character data is coalesced,
/// CDATA sections, comments and processing instructions are kept, and
/// whitespace outside the root element is dropped. Each element carries the
/// namespace bindings that differ from its parent's as `xmlns` / `xmlns:p`
/// attributes before its other attributes.
///
/// # Errors
///
/// [`ExpandError::XmlSyntax`] for malformed XML (including an undeclared
/// prefix, several root elements and text outside the root element),
/// [`ExpandError::DoctypeNotSupported`] for a document type declaration,
/// [`ExpandError::UnsupportedEncoding`] for a non-UTF-8 declaration under
/// [`Declared::Utf8Only`], [`ExpandError::XmlTooDeep`] /
/// [`ExpandError::XmlNamespaceLimit`] beyond [`MAX_XML_DEPTH`] /
/// [`MAX_XML_NAMESPACES`], and [`ExpandError::MisboundXacroNamespace`] at
/// the first element where a prefix other than `xacro`, or the default
/// namespace, is bound to the namespace `xacro` is bound to: an element or
/// attribute using it would be written to the output as an ordinary one.
pub(crate) fn parse(
    bytes: &[u8],
    declared: Declared,
) -> Result<Document, ExpandError> {
    let mut reader = ParserConfig::new()
        .trim_whitespace(false)
        .whitespace_to_characters(true)
        .cdata_to_characters(false)
        .ignore_comments(false)
        .coalesce_characters(true)
        .ignore_root_level_whitespace(true)
        .allow_multiple_root_elements(false)
        // Otherwise xml-rs rejects a declared UTF-16 or unknown encoding as a
        // syntax error before `StartDocument`, where the check below runs
        // ahead of any further decoding.
        .ignore_invalid_encoding_declarations(declared == Declared::Utf8Only)
        .create_reader(bytes);
    let mut builder = Builder::default();
    loop {
        match reader.next().map_err(|error| syntax_error(&error))? {
            XmlEvent::StartDocument { encoding, .. } => {
                if declared == Declared::Utf8Only && !encoding.eq_ignore_ascii_case("utf-8") {
                    return Err(ExpandError::UnsupportedEncoding { encoding });
                }
            }
            XmlEvent::Doctype { .. } => return Err(ExpandError::DoctypeNotSupported),
            XmlEvent::StartElement {
                name,
                attributes,
                namespace,
            } => {
                let attrs = attributes
                    .into_iter()
                    .map(|attribute| (qualified(attribute.name), attribute.value));
                builder.start(qualified(name), attrs, namespace.0)?;
            }
            XmlEvent::EndElement { .. } => builder.end(),
            XmlEvent::Characters(text) | XmlEvent::Whitespace(text) => {
                builder.push(Node::Text(text));
            }
            XmlEvent::CData(text) => builder.push(Node::CData(text)),
            XmlEvent::Comment(text) => builder.push(Node::Comment(text)),
            // The whitespace between target and data separates them (XML 1.0
            // production 16); xml-rs drops only its first character.
            XmlEvent::ProcessingInstruction { name, data } => builder.push(Node::Pi {
                target: name,
                data: data
                    .as_deref()
                    .unwrap_or_default()
                    .trim_start_matches([' ', '\t', '\r', '\n'])
                    .into(),
            }),
            XmlEvent::EndDocument => return builder.finish(),
        }
    }
}

/// Converts an xml-rs error into [`ExpandError::XmlSyntax`] with a 1-based
/// position.
fn syntax_error(error: &Error) -> ExpandError {
    let position = error.position();
    // xml-rs's message starts with the position, which the variant carries
    // separately.
    let text = error.to_string();
    let message = text
        .strip_prefix(&format!("{position} "))
        .unwrap_or(&text)
        .into();
    ExpandError::XmlSyntax {
        line: position.row + 1,
        column: position.column + 1,
        message,
    }
}

/// The document under construction.
#[derive(Debug, Default)]
struct Builder {
    /// Every node created so far.
    nodes: Vec<Node>,
    /// Nodes before the root element.
    prolog: Vec<NodeId>,
    /// The root element, once it started.
    root: Option<NodeId>,
    /// Nodes after the root element.
    epilog: Vec<NodeId>,
    /// The open elements, outermost first, each with its in-scope namespace
    /// bindings.
    open: Vec<(NodeId, BTreeMap<String, String>)>,
}

impl Builder {
    /// Opens an element named `qname` whose in-scope namespace bindings are
    /// `bindings`, as a child of the innermost open element or as the root.
    ///
    /// # Errors
    ///
    /// [`ExpandError::XmlTooDeep`], [`ExpandError::XmlNamespaceLimit`] and
    /// [`ExpandError::MisboundXacroNamespace`] as [`parse`] describes them.
    fn start(
        &mut self,
        qname: String,
        attrs: impl Iterator<Item = (String, String)>,
        bindings: BTreeMap<String, String>,
    ) -> Result<(), ExpandError> {
        if self.open.len() >= MAX_XML_DEPTH {
            return Err(ExpandError::XmlTooDeep {
                limit: MAX_XML_DEPTH,
            });
        }
        let declared = bindings
            .iter()
            .filter(|(prefix, uri)| !is_predefined(prefix) && !uri.is_empty())
            .count();
        if declared > MAX_XML_NAMESPACES {
            return Err(ExpandError::XmlNamespaceLimit {
                limit: MAX_XML_NAMESPACES,
            });
        }
        if let Some(xacro) = bindings.get("xacro").filter(|uri| !uri.is_empty()) {
            if bindings
                .iter()
                .any(|(prefix, uri)| prefix != "xacro" && uri == xacro)
            {
                return Err(ExpandError::MisboundXacroNamespace { name: qname });
            }
        }
        let parent = self.open.last().map(|(_, parent)| parent);
        let declarations = bindings
            .iter()
            .filter(|(prefix, uri)| {
                let inherited = parent
                    .and_then(|parent| parent.get(prefix.as_str()))
                    .map_or("", String::as_str);
                !is_predefined(prefix) && inherited != uri.as_str()
            })
            .map(|(prefix, uri)| {
                let name = if prefix.is_empty() {
                    "xmlns".into()
                } else {
                    format!("xmlns:{prefix}")
                };
                (name, uri.clone())
            });
        let node = Node::Element {
            qname,
            attrs: declarations.chain(attrs).collect(),
            children: Vec::new(),
        };
        let id = self.alloc(node);
        if self.open.is_empty() {
            self.root = Some(id);
        } else {
            self.attach(id);
        }
        self.open.push((id, bindings));
        Ok(())
    }

    /// Closes the innermost open element.
    fn end(&mut self) {
        self.open.pop();
    }

    /// Adds `node` to the arena and attaches it to the innermost open
    /// element, or to the prolog or epilog outside the root element.
    fn push(
        &mut self,
        node: Node,
    ) {
        let id = self.alloc(node);
        self.attach(id);
    }

    /// Adds `node` to the arena, attached nowhere.
    fn alloc(
        &mut self,
        node: Node,
    ) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    /// Attaches `id` to the innermost open element, or to the prolog or
    /// epilog outside the root element.
    fn attach(
        &mut self,
        id: NodeId,
    ) {
        match self.open.last() {
            Some((parent, _)) => {
                if let Some(Node::Element { children, .. }) = self.nodes.get_mut(parent.0) {
                    children.push(id);
                }
            }
            None if self.root.is_none() => self.prolog.push(id),
            None => self.epilog.push(id),
        }
    }

    /// The finished document.
    fn finish(self) -> Result<Document, ExpandError> {
        // xml-rs reports a document without a root element as a syntax error
        // before `EndDocument`; this keeps the conversion total regardless.
        let root = self.root.ok_or_else(|| ExpandError::XmlSyntax {
            line: 1,
            column: 1,
            message: "no root element".into(),
        })?;
        Ok(Document {
            nodes: self.nodes,
            prolog: self.prolog,
            root,
            epilog: self.epilog,
        })
    }
}

/// The qualified name `prefix:local` or `local` of `name`.
fn qualified(name: OwnedName) -> String {
    match name.prefix {
        Some(prefix) => format!("{prefix}:{}", name.local_name),
        None => name.local_name,
    }
}

/// Whether `prefix` is one of the prefixes XML binds by definition.
fn is_predefined(prefix: &str) -> bool {
    prefix == "xml" || prefix == "xmlns"
}

#[cfg(test)]
mod tests;
