//! `xacro:if` and `xacro:unless`.

use super::{Ctx, ExpandError};
use crate::{
    dom::{Node, NodeId},
    literal, text,
};

impl Ctx<'_> {
    /// Handles the conditional element `tag`, a child of `parent`, whose
    /// qualified name is `element`: `xacro:if` keeps its content when the
    /// condition is true, `xacro:unless` when it is false.
    ///
    /// The comments directly before `tag` are removed, then its `value` is
    /// evaluated once and read as a boolean. A kept `tag` has its children
    /// expanded in the current table, since a conditional opens no scope,
    /// and is replaced by them; a dropped `tag` is removed without anything
    /// inside it being evaluated or checked.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] without `value`, and
    ///   [`ExpandError::UnknownAttribute`] for any other attribute, both
    ///   before anything is evaluated;
    /// - [`ExpandError::NotBoolean`] for a condition that is not a bool, an
    ///   int, one of the words `true`, `True`, `false` and `False` or the
    ///   text of an int, so also for every float;
    /// - [`ExpandError::AmbiguousLiteral`] for the text of an int with a
    ///   leading zero (`01`), and [`ExpandError::UnrepresentableLiteral`]
    ///   for the text of an int beyond `i64`;
    /// - the errors of evaluating the condition and, when kept, the
    ///   children.
    pub(super) fn conditional(
        &mut self,
        parent: NodeId,
        tag: NodeId,
        element: &str,
    ) -> Result<(), ExpandError> {
        let attrs = match self.doc.node_mut(tag) {
            Some(Node::Element { attrs, .. }) => std::mem::take(attrs),
            _ => Vec::new(),
        };
        let condition = check_attributes(element, &attrs)?;

        self.marker
            .remove_previous_comments(&mut self.doc, parent, tag);
        let value = text::eval_text(self, condition)?;
        let truth = literal::boolean(&value).map_err(|error| (error, condition))?;

        let content = if truth == (element == "xacro:if") {
            self.eval_all(tag)?;
            self.marker.moved(tag, parent);
            self.doc
                .children_mut(tag)
                .map(std::mem::take)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if let Some(children) = self.doc.children_mut(parent) {
            if let Some(index) = children.iter().position(|&child| child == tag) {
                children.splice(index..=index, content);
            }
        }
        Ok(())
    }
}

/// The `value` of the conditional `element` with the attributes `attrs`, as
/// written.
///
/// # Errors
///
/// [`ExpandError::MissingAttribute`] without `value`, and
/// [`ExpandError::UnknownAttribute`] for any other attribute.
fn check_attributes<'a>(
    element: &str,
    attrs: &'a [(String, String)],
) -> Result<&'a str, ExpandError> {
    let Some((_, condition)) = attrs.iter().find(|(attribute, _)| attribute == "value") else {
        return Err(ExpandError::MissingAttribute {
            element: element.into(),
            attribute: "value".into(),
        });
    };
    if let Some((attribute, _)) = attrs.iter().find(|(attribute, _)| attribute != "value") {
        return Err(ExpandError::UnknownAttribute {
            element: element.into(),
            attribute: attribute.clone(),
        });
    }
    Ok(condition)
}
