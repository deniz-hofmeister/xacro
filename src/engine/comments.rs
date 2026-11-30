//! Removal of the comments that document a xacro tag, and the evaluation
//! of comments after `xacro:eval-comments`.

use super::{Ctx, ExpandError};
use crate::{
    dom::{Document, Node, NodeId},
    expr::Env,
    text,
};

impl Ctx<'_> {
    /// Handles the comment `id`, which is to follow the children `parent`
    /// has now, while `evaluating` says whether the comments of this
    /// sibling loop are being evaluated.
    ///
    /// A comment containing `xacro:eval-comments` is dropped and turns
    /// evaluation on, or off when it also contains
    /// `xacro:eval-comments:off`. Any other comment is kept, its text
    /// evaluated as text while evaluation is on.
    ///
    /// # Errors
    ///
    /// [`ExpandError::InvalidComment`] for an evaluated comment that
    /// contains `--` or ends with `-`, which XML cannot write as a comment,
    /// and the errors of evaluating its text.
    pub(super) fn comment(
        &mut self,
        parent: NodeId,
        id: NodeId,
        evaluating: &mut bool,
    ) -> Result<(), ExpandError> {
        let Some(Node::Comment(data)) = self.doc.node_mut(id) else {
            self.append(parent, id);
            return Ok(());
        };
        if data.contains("xacro:eval-comments") {
            *evaluating = !data.contains("xacro:eval-comments:off");
            return Ok(());
        }
        if *evaluating {
            let data = std::mem::take(data);
            let evaluated = text::eval_string(self, &data)?;
            self.produced(evaluated.len())?;
            if evaluated.contains("--") || evaluated.ends_with('-') {
                return Err(ExpandError::InvalidComment { text: evaluated });
            }
            if let Some(Node::Comment(slot)) = self.doc.node_mut(id) {
                *slot = evaluated;
            }
        }
        self.append(parent, id);
        Ok(())
    }
}

/// Whether `text` holds only characters that Python's `str.strip()`
/// strips: Unicode whitespace and the separators `\x1c` to `\x1f`.
pub(super) fn is_blank(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_whitespace() || matches!(c, '\x1c'..='\x1f'))
}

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

    /// Removes the comments directly before a xacro tag that is about to
    /// be removed or replaced and that would follow the current children of
    /// `parent`, places the marker where the tag's next sibling will follow
    /// when `has_next` says there is one, and returns whether it placed it.
    ///
    /// Walking back from the last child while children remain, each round
    /// steps over one whitespace-only text node holding at most one line
    /// feed, then deletes a comment and continues before it, or stops at
    /// anything else, including no child left after the text node. The
    /// marker holds two line feeds, so it is never stepped over, and the
    /// comments before it survive later removals. It is placed only when the
    /// walk stopped, so not when the tag is the first child or the comments
    /// removed reach the first child.
    ///
    /// The walk visits only the children it removes or steps over, and the
    /// marker is searched for from the end of the children holding it, so
    /// a run of sibling tags costs time linear in its length.
    pub(crate) fn remove_previous_comments(
        &mut self,
        doc: &mut Document,
        parent: NodeId,
        has_next: bool,
    ) -> bool {
        let mut before = doc.children(parent);
        let mut removed = Vec::new();
        let mut stopped = false;
        while let [rest @ .., last] = before {
            if matches!(doc.node(*last), Some(Node::Text(text)) if is_small_blank(text)) {
                before = rest;
            }
            match before {
                [rest @ .., last] if matches!(doc.node(*last), Some(Node::Comment(_))) => {
                    removed.push(rest.len());
                    before = rest;
                }
                _ => {
                    stopped = true;
                    break;
                }
            }
        }
        let kept = before.len();
        if !removed.is_empty() {
            if let Some(children) = doc.children_mut(parent) {
                let tail = children.split_off(kept);
                let mut keep = vec![true; tail.len()];
                for at in removed {
                    if let Some(slot) = at.checked_sub(kept).and_then(|at| keep.get_mut(at)) {
                        *slot = false;
                    }
                }
                let survivors = tail
                    .into_iter()
                    .zip(keep)
                    .filter_map(|(child, keep)| keep.then_some(child));
                children.extend(survivors);
            }
        }
        let place = stopped && has_next;
        if place {
            self.place_last(doc, parent);
        }
        place
    }

    /// Whether the marker is the last child of `parent`.
    pub(crate) fn is_last_of(
        &self,
        doc: &Document,
        parent: NodeId,
    ) -> bool {
        self.parent == Some(parent) && doc.children(parent).last() == Some(&self.node)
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

    /// Moves the marker from wherever it is to the end of `parent`'s
    /// children.
    fn place_last(
        &mut self,
        doc: &mut Document,
        parent: NodeId,
    ) {
        let marker = self.node;
        if let Some(old) = self.parent.and_then(|old| doc.children_mut(old)) {
            if let Some(at) = old.iter().rposition(|&child| child == marker) {
                old.remove(at);
            }
        }
        if let Some(children) = doc.children_mut(parent) {
            children.push(marker);
            self.parent = Some(parent);
        }
    }
}

/// Whether `text` is whitespace only, not empty, and holds at most one line
/// feed.
fn is_small_blank(text: &str) -> bool {
    !text.is_empty() && text.chars().all(char::is_whitespace) && text.matches('\n').count() <= 1
}
