//! Writes a [`Document`] in the pretty-print layout of upstream xacro.

use super::{Document, Node, NodeId};

/// Indentation added per nesting level.
const INDENT: &str = "  ";

/// Writes `document` as XML text.
///
/// The layout is upstream xacro's: an XML declaration line, then the prolog,
/// the root element and the epilog, one node per line. An element indents
/// its children by two spaces and writes its attributes sorted by qualified
/// name; it is written `<x/>` without children and on one line when its
/// only child is text. Otherwise whitespace-only text children are skipped
/// and every other child gets its own line, text unstripped. CDATA sections
/// are written raw, without indentation or line break.
pub(crate) fn write(document: &Document) -> String {
    let mut out = String::from("<?xml version=\"1.0\" ?>\n");
    let top = document
        .prolog
        .iter()
        .chain([&document.root])
        .chain(&document.epilog);
    for &id in top {
        write_node(document, id, &mut out);
    }
    out
}

/// A step of the iterative walk.
enum Step {
    /// Write the node at the given indentation depth.
    Open(NodeId, usize),
    /// Write the closing tag of the element at the given depth.
    Close(NodeId, usize),
}

/// Writes the node `id` and its subtree at indentation depth zero.
fn write_node(
    document: &Document,
    id: NodeId,
    out: &mut String,
) {
    let mut steps = vec![Step::Open(id, 0)];
    while let Some(step) = steps.pop() {
        match step {
            Step::Open(id, depth) => {
                if let Some(node) = document.node(id) {
                    open(document, id, node, depth, out, &mut steps);
                }
            }
            Step::Close(id, depth) => {
                if let Some(Node::Element { qname, .. }) = document.node(id) {
                    indent(out, depth);
                    out.push_str("</");
                    out.push_str(qname);
                    out.push_str(">\n");
                }
            }
        }
    }
}

/// Writes `node` (behind `id`) at `depth`, and schedules its children and
/// closing tag on `steps`.
fn open(
    document: &Document,
    id: NodeId,
    node: &Node,
    depth: usize,
    out: &mut String,
    steps: &mut Vec<Step>,
) {
    match node {
        Node::Element {
            qname,
            attrs,
            children,
        } => {
            indent(out, depth);
            out.push('<');
            out.push_str(qname);
            let mut sorted: Vec<&(String, String)> = attrs.iter().collect();
            sorted.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            for (name, value) in sorted {
                out.push(' ');
                out.push_str(name);
                out.push_str("=\"");
                escape(value, true, out);
                out.push('"');
            }
            let only_text = match children.as_slice() {
                [only] => match document.node(*only) {
                    Some(Node::Text(text)) => Some(text),
                    _ => None,
                },
                _ => None,
            };
            if children.is_empty() {
                out.push_str("/>\n");
            } else if let Some(text) = only_text {
                out.push('>');
                escape(text, false, out);
                out.push_str("</");
                out.push_str(qname);
                out.push_str(">\n");
            } else {
                out.push_str(">\n");
                steps.push(Step::Close(id, depth));
                let shown = children.iter().rev().filter(|child| {
                        !matches!(document.node(**child), Some(Node::Text(text)) if text.chars().all(char::is_whitespace))
                    });
                steps.extend(shown.map(|&child| Step::Open(child, depth + 1)));
            }
        }
        Node::Text(text) => {
            indent(out, depth);
            escape(text, false, out);
            out.push('\n');
        }
        Node::Comment(text) => {
            indent(out, depth);
            out.push_str("<!--");
            out.push_str(text);
            out.push_str("-->\n");
        }
        Node::CData(text) => {
            out.push_str("<![CDATA[");
            out.push_str(text);
            out.push_str("]]>");
        }
        Node::Pi { target, data } => {
            indent(out, depth);
            out.push_str("<?");
            out.push_str(target);
            out.push(' ');
            out.push_str(data);
            out.push_str("?>\n");
        }
    }
}

/// Appends `depth` indentation levels.
fn indent(
    out: &mut String,
    depth: usize,
) {
    for _ in 0..depth {
        out.push_str(INDENT);
    }
}

/// Appends `text` with `&`, `<`, `"` and `>` escaped, and in an attribute
/// value also line feed, carriage return and tab, which a parser would
/// otherwise normalise to spaces.
fn escape(
    text: &str,
    attribute: bool,
    out: &mut String,
) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '>' => out.push_str("&gt;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\r' if attribute => out.push_str("&#13;"),
            '\t' if attribute => out.push_str("&#9;"),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests;
