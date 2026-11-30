//! `xacro:element` and `xacro:attribute`: elements and attributes with
//! computed names.

use super::{Ctx, ExpandError};
use crate::{
    dom::{Node, NodeId},
    expr::{self, Env as _, Value},
    text,
};

/// The qualified name of the element that renames itself.
const ELEMENT: &str = "xacro:element";

/// The qualified name of the element that sets an attribute.
const ATTRIBUTE: &str = "xacro:attribute";

impl Ctx<'_> {
    /// Renames the element `tag` while it is a `xacro:element`, so that it
    /// is handled under its new name: a name with the `xacro:` prefix as
    /// that xacro element or macro call, any other name as an ordinary
    /// element. Any other element is left as it is.
    ///
    /// The `xacro:name` attribute is evaluated and removed; the element
    /// keeps its other attributes and its children.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] without `xacro:name`, which is
    ///   also the case when the new name is `xacro:element` again;
    /// - [`ExpandError::InvalidXmlName`] when the name is not a string, or
    ///   is not a qualified XML name (`local` or `prefix:local`) whose
    ///   prefix, if any, is bound where the element is;
    /// - the errors of evaluating `xacro:name`.
    pub(super) fn rename_element(
        &mut self,
        tag: NodeId,
    ) -> Result<(), ExpandError> {
        while let Some(Node::Element { qname, attrs, .. }) = self.doc.node_mut(tag) {
            if qname != ELEMENT {
                break;
            }
            let Some(position) = attrs.iter().position(|(name, _)| name == "xacro:name") else {
                return Err(ExpandError::MissingAttribute {
                    element: ELEMENT.into(),
                    attribute: "xacro:name".into(),
                });
            };
            let (_, raw) = attrs.remove(position);
            let name = self.computed_name(&raw)?;
            if !name.starts_with("xacro:") && !self.is_bound_name(tag, &name) {
                return Err(ExpandError::InvalidXmlName { name });
            }
            if let Some(Node::Element { qname, .. }) = self.doc.node_mut(tag) {
                *qname = name;
            }
        }
        Ok(())
    }

    /// Handles the `xacro:attribute` element `tag`, whose `name` and
    /// `value` set an attribute of `parent`, and removes it.
    ///
    /// `name` is evaluated and must be a string; `value` is evaluated as
    /// text, as every attribute value is.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] without `name` or `value`, and
    ///   [`ExpandError::UnknownAttribute`] for any other attribute, both
    ///   before anything is evaluated;
    /// - [`ExpandError::UnexpectedContent`] for element, CDATA, processing
    ///   instruction or non-whitespace text children, which upstream xacro
    ///   drops;
    /// - [`ExpandError::InvalidXmlName`] when the name is not a string, or
    ///   is not a qualified XML name whose prefix, if any, is `xml` or bound
    ///   where `parent` is (never `xacro`, whose declaration the output
    ///   drops), or is a namespace declaration (`xmlns`, `xmlns:p`), which
    ///   would rebind names already read under it;
    /// - [`ExpandError::AttributeOnWrapper`] when `parent` does not reach
    ///   the output itself, only its content does: a xacro element (a
    ///   conditional, a macro body, a property block or a macro call) or the
    ///   root of an included file;
    /// - [`ExpandError::DuplicateAttribute`] when `parent` already has the
    ///   attribute;
    /// - the errors of evaluating `name` and `value`.
    pub(super) fn attribute(
        &mut self,
        parent: NodeId,
        tag: NodeId,
    ) -> Result<(), ExpandError> {
        let attrs = match self.doc.node(tag) {
            Some(Node::Element { attrs, .. }) => attrs.clone(),
            _ => return Ok(()),
        };
        let (name, value) = check_attributes(&attrs)?;
        if self.has_content(tag) {
            return Err(ExpandError::UnexpectedContent {
                element: ATTRIBUTE.into(),
            });
        }
        let name = self.computed_name(name)?;
        let prefix_bound = match name.split_once(':') {
            Some(("xacro" | "xmlns", _)) => false,
            Some(("xml", local)) => is_ncname(local),
            _ => name != "xmlns" && self.is_bound_name(parent, &name),
        };
        if !prefix_bound {
            return Err(ExpandError::InvalidXmlName { name });
        }
        let value = text::eval_string(self, value)?;
        self.produced(value.len())?;
        let Some(Node::Element { qname, attrs, .. }) = self.doc.node_mut(parent) else {
            return Ok(());
        };
        if qname.starts_with("xacro:") || self.included_roots.contains(&parent) {
            return Err(ExpandError::AttributeOnWrapper { name });
        }
        if attrs.iter().any(|(existing, _)| *existing == name) {
            return Err(ExpandError::DuplicateAttribute {
                element: qname.clone(),
                attribute: name,
            });
        }
        attrs.push((name, value));
        Ok(())
    }

    /// The name the text `raw` evaluates to.
    ///
    /// # Errors
    ///
    /// The errors of evaluating `raw`, and [`ExpandError::InvalidXmlName`]
    /// carrying the value's text, or its type name when it has none, for a
    /// value that is not a string.
    fn computed_name(
        &mut self,
        raw: &str,
    ) -> Result<String, ExpandError> {
        match text::eval_text(self, raw)? {
            Value::Str(name) => Ok(name.to_string()),
            other => Err(ExpandError::InvalidXmlName {
                name: expr::text(&other).unwrap_or_else(|_| other.type_name().into()),
            }),
        }
    }

    /// Whether `name` is a qualified XML name whose prefix, if any, is
    /// declared on the element `at` or on an element being expanded around
    /// it.
    fn is_bound_name(
        &self,
        at: NodeId,
        name: &str,
    ) -> bool {
        match name.split_once(':') {
            Some((prefix, local)) => {
                is_ncname(prefix)
                    && is_ncname(local)
                    && self.in_scope(at, &format!("xmlns:{prefix}")).is_some()
            }
            None => is_ncname(name),
        }
    }
}

/// The `name` and `value` of the `xacro:attribute` element with the
/// attributes `attrs`, as written.
///
/// # Errors
///
/// [`ExpandError::MissingAttribute`] without `name` or `value`, and
/// [`ExpandError::UnknownAttribute`] for any other attribute.
fn check_attributes(attrs: &[(String, String)]) -> Result<(&str, &str), ExpandError> {
    let attribute = |wanted: &str| {
        attrs
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.as_str())
            .ok_or_else(|| ExpandError::MissingAttribute {
                element: ATTRIBUTE.into(),
                attribute: wanted.into(),
            })
    };
    let (name, value) = (attribute("name")?, attribute("value")?);
    if let Some((other, _)) = attrs
        .iter()
        .find(|(attribute, _)| attribute != "name" && attribute != "value")
    {
        return Err(ExpandError::UnknownAttribute {
            element: ATTRIBUTE.into(),
            attribute: other.clone(),
        });
    }
    Ok((name, value))
}

/// Whether `name` is an XML name without a colon (an `NCName` of
/// Namespaces in XML 1.0).
fn is_ncname(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(is_name_start)
        && chars.all(|c| {
            is_name_start(c)
                || matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
        })
}

/// Whether `c` may start an XML name other than with a colon (XML 1.0,
/// fifth edition, production 4).
fn is_name_start(c: char) -> bool {
    matches!(c,
        'A'..='Z'
        | '_'
        | 'a'..='z'
        | '\u{C0}'..='\u{D6}'
        | '\u{D8}'..='\u{F6}'
        | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}'
        | '\u{37F}'..='\u{1FFF}'
        | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}'
        | '\u{2C00}'..='\u{2FEF}'
        | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}'
        | '\u{FDF0}'..='\u{FFFD}'
        | '\u{10000}'..='\u{EFFFF}')
}
