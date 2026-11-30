//! `xacro:arg` and reading arguments.

use super::{ArgState, Ctx, ExpandError};
use crate::{
    dom::{Node, NodeId},
    text,
};
use std::collections::BTreeMap;

/// The qualified name of the element.
const ELEMENT: &str = "xacro:arg";

impl Ctx<'_> {
    /// Handles the `xacro:arg` element `tag`, which would follow the current
    /// children of `parent` and is followed by more when `has_next`, and
    /// removes it.
    ///
    /// The comments directly before `tag` are removed, then its `name` is
    /// evaluated as text. An argument of that name, set by the caller or by
    /// an earlier `xacro:arg`, keeps its value, and `default` is not
    /// evaluated; otherwise `default` is evaluated as text and becomes the
    /// argument's value. Either way the argument counts as used.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] without `name` or `default`, and
    ///   [`ExpandError::UnknownAttribute`] for any other attribute except
    ///   namespace declarations (`xmlns:p`), both before anything is
    ///   evaluated;
    /// - [`ExpandError::UnexpectedContent`] for element, CDATA, processing
    ///   instruction or non-whitespace text children, which upstream xacro
    ///   drops;
    /// - the errors of evaluating `name` and `default`.
    pub(super) fn declare_arg(
        &mut self,
        parent: NodeId,
        tag: NodeId,
        has_next: bool,
    ) -> Result<(), ExpandError> {
        let attrs = match self.doc.node(tag) {
            Some(Node::Element { attrs, .. }) => attrs.clone(),
            _ => return Ok(()),
        };
        let (name, default) = check_attributes(&attrs)?;
        if self.has_content(tag) {
            return Err(ExpandError::UnexpectedContent {
                element: ELEMENT.into(),
            });
        }
        self.marker
            .remove_previous_comments(&mut self.doc, parent, has_next);
        let name = text::eval_string(self, name)?;
        if let Some(state) = self.args.get_mut(&name) {
            state.used = true;
            return Ok(());
        }
        let value = text::eval_string(self, default)?;
        self.args.insert(name, ArgState { value, used: true });
        Ok(())
    }
}

/// The value of the argument `name` among `args`, which marks it used.
///
/// # Errors
///
/// [`ExpandError::UndefinedArg`] when `args` holds no argument `name`.
pub(crate) fn read(
    args: &mut BTreeMap<String, ArgState>,
    name: &str,
) -> Result<String, ExpandError> {
    let state = args
        .get_mut(name)
        .ok_or_else(|| ExpandError::UndefinedArg { name: name.into() })?;
    state.used = true;
    Ok(state.value.clone())
}

/// The `name` and `default` of a `xacro:arg` with the attributes `attrs`, as
/// written.
///
/// # Errors
///
/// [`ExpandError::MissingAttribute`] without `name` or `default`, and
/// [`ExpandError::UnknownAttribute`] for any other attribute except namespace
/// declarations (`xmlns:p`), which nothing can use since the element has no
/// content.
fn check_attributes(attrs: &[(String, String)]) -> Result<(&str, &str), ExpandError> {
    let required = |attribute: &str| {
        attrs
            .iter()
            .find(|(name, _)| name == attribute)
            .map(|(_, value)| value.as_str())
            .ok_or_else(|| ExpandError::MissingAttribute {
                element: ELEMENT.into(),
                attribute: attribute.into(),
            })
    };
    let name = required("name")?;
    let default = required("default")?;
    if let Some((attribute, _)) = attrs.iter().find(|(attribute, _)| {
        attribute != "name" && attribute != "default" && !attribute.starts_with("xmlns:")
    }) {
        return Err(ExpandError::UnknownAttribute {
            element: ELEMENT.into(),
            attribute: attribute.clone(),
        });
    }
    Ok((name, default))
}
