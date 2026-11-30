//! Removal of the comments that document a xacro tag.

use crate::dom::{Document, Node, NodeId};

/// The text node that stops comment removal: two line feeds, created once
/// per expansion and moved, never copied, to wherever it last stopped a
/// removal.
#[derive(Debug)]
pub(crate) struct Marker {
    /// The marker's text node.
    node: NodeId,
    /// The element whose children hold the marker, if it is placed.
    parent: Option<NodeId>,
}

impl Marker {
    /// A new, unplaced marker in `doc`.
    #[must_use]
    pub(crate) fn new(doc: &mut Document) -> Self {
        Self {
            node: doc.create(Node::Text("\n\n".into())),
            parent: None,
        }
    }

    /// Removes the comments directly before `tag`, a child of `parent` that
    /// is about to be removed or replaced, and places the marker directly
    /// before `tag`'s next sibling.
    ///
    /// Walking back from `tag` while siblings remain, each round steps over
    /// one whitespace-only text node holding at most one line feed, then
    /// deletes a comment and continues before it, or stops at anything else,
    /// including no sibling left after the text node. The marker holds two
    /// line feeds, so it is never stepped over, and the comments before it
    /// survive later removals. It is placed only when the walk stopped, so
    /// not when `tag` is the first child or the comments removed reach the
    /// first child, and it is not moved when `tag` is the last child or
    /// already followed by it.
    pub(crate) fn remove_previous_comments(
        &mut self,
        doc: &mut Document,
        parent: NodeId,
        tag: NodeId,
    ) {
        let siblings = doc.children(parent);
        let Some(position) = siblings.iter().position(|&child| child == tag) else {
            return;
        };
        let mut removed = Vec::new();
        let mut before = siblings.get(..position).unwrap_or_default();
        let mut stopped = false;
        while let [rest @ .., last] = before {
            if matches!(doc.node(*last), Some(Node::Text(text)) if is_small_blank(text)) {
                before = rest;
            }
            match before {
                [rest @ .., last] if matches!(doc.node(*last), Some(Node::Comment(_))) => {
                    removed.push(*last);
                    before = rest;
                }
                _ => {
                    stopped = true;
                    break;
                }
            }
        }
        let next = siblings.get(position + 1).copied();
        if let Some(children) = doc.children_mut(parent) {
            children.retain(|child| !removed.contains(child));
        }
        if let Some(next) = next.filter(|&next| stopped && next != self.node) {
            self.place_before(doc, parent, next);
        }
    }

    /// Records that the children of `from`, the marker among them if it is
    /// placed there, now belong to `to`.
    pub(crate) fn moved(
        &mut self,
        from: NodeId,
        to: NodeId,
    ) {
        if self.parent == Some(from) {
            self.parent = Some(to);
        }
    }

    /// Moves the marker from wherever it is to directly before `next`, a
    /// child of `parent`.
    fn place_before(
        &mut self,
        doc: &mut Document,
        parent: NodeId,
        next: NodeId,
    ) {
        let marker = self.node;
        if let Some(old) = self.parent.and_then(|old| doc.children_mut(old)) {
            old.retain(|&child| child != marker);
        }
        if let Some(children) = doc.children_mut(parent) {
            let index = children
                .iter()
                .position(|&child| child == next)
                .unwrap_or(children.len());
            children.insert(index, marker);
            self.parent = Some(parent);
        }
    }
}

/// Whether `text` is whitespace only, not empty, and holds at most one line
/// feed.
fn is_small_blank(text: &str) -> bool {
    !text.is_empty() && text.chars().all(char::is_whitespace) && text.matches('\n').count() <= 1
}
