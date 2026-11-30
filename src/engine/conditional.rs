//! `xacro:if` and `xacro:unless`.

use super::{Ctx, ExpandError};
use crate::{
    dom::{Node, NodeId},
    literal, text,
};

impl Ctx<'_> {
    /// Handles the conditional element `tag`, which would follow the
    /// current children of `parent` and is followed by more when
    /// `has_next`: `xacro:if` (`keep_if_true`) keeps its content when the
    /// condition is true, `xacro:unless` when it is false.
    ///
    /// The comments directly before `tag` are removed, then its `value` is
    /// evaluated once and read as a boolean. A kept `tag` has its children
    /// expanded in the current table, since a conditional opens no scope,
    /// and they take its place, the namespace declarations that macro calls
    /// inside lifted to it moving on to `parent`; a dropped `tag` is removed
    /// without anything inside it being evaluated or checked.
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
        keep_if_true: bool,
        has_next: bool,
    ) -> Result<(), ExpandError> {
        match self.condition(parent, tag, keep_if_true, has_next) {
            Ok(Some(placed)) => self.keep(parent, tag, placed),
            Ok(None) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Expands the children of the kept conditional `tag` and puts them in
    /// its place among the children of `parent`, before the marker when
    /// `placed` says it was placed for `tag`.
    ///
    /// # Errors
    ///
    /// Those of expanding the children and of [`splice`](Self::splice).
    fn keep(
        &mut self,
        parent: NodeId,
        tag: NodeId,
        placed: bool,
    ) -> Result<(), ExpandError> {
        match self.eval_children(tag) {
            Ok(()) => self.splice(parent, tag, placed),
            failed => failed,
        }
    }

    /// Checks the attributes of the conditional `tag`, removes the comments
    /// before it and evaluates its condition; whether the marker was placed
    /// when the content is kept, `None` when it is dropped.
    ///
    /// # Errors
    ///
    /// Those of [`conditional`](Self::conditional) but the children's.
    fn condition(
        &mut self,
        parent: NodeId,
        tag: NodeId,
        keep_if_true: bool,
        has_next: bool,
    ) -> Result<Option<bool>, ExpandError> {
        let (element, attrs) = match self.doc.node_mut(tag) {
            Some(Node::Element { qname, attrs, .. }) => (qname.clone(), std::mem::take(attrs)),
            _ => return Ok(None),
        };
        let condition = check_attributes(&element, &attrs)?;
        let placed = self
            .marker
            .remove_previous_comments(&mut self.doc, parent, has_next);
        let value = text::eval_text(self, condition)?;
        let truth = literal::boolean(&value).map_err(|error| (error, condition))?;
        Ok((truth == keep_if_true).then_some(placed))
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
