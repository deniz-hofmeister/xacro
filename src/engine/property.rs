//! `xacro:property`, and the lazy evaluation of the properties it defines.

use super::{Ctx, ExpandError, MAX_DEPTH, Warning};
use crate::{
    dom::{Node, NodeId},
    expr::{self, Value},
    literal,
    scope::{Entry, is_valid_name},
    text,
};

/// The element name the handler reports in errors.
const ELEMENT: &str = "xacro:property";

/// The attributes `xacro:property` accepts besides namespace declarations.
const ATTRIBUTES: [&str; 6] = ["name", "value", "default", "remove", "scope", "lazy_eval"];

/// What a property element does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action<'a> {
    /// Remove the property from the current table.
    Remove,
    /// Define the property with this text.
    Value(&'a str),
    /// Define the property with this text unless it is defined.
    Default(&'a str),
}

/// Where a property is defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// The current table.
    Local,
    /// The table enclosing the current one.
    Parent,
    /// The outermost table.
    Global,
}

impl Ctx<'_> {
    /// Handles the `xacro:property` element `tag`, a child of `parent`, and
    /// removes it together with the comments directly before it.
    ///
    /// The `name` is evaluated; `remove` and `lazy_eval` are evaluated and
    /// read as booleans, an empty one counting as absent; `scope` is
    /// literal. A true `remove` deletes the property from the current
    /// table. A `default` applies only when no table from the current one
    /// outwards defines the name. A `value` (or applied `default`) is
    /// stored, coerced, in the target table of the scope: lazily, to be
    /// evaluated at first use, unless `lazy_eval` is false or the scope is
    /// `parent` or `global`, in which case it is evaluated now in the
    /// current table. Storing a name of upstream xacro's globals adds
    /// [`Warning::RedefinedGlobal`].
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] without `name`, or without
    ///   `value` and `default` when `remove` is not true;
    ///   [`ExpandError::UnknownAttribute`] for an attribute other than these,
    ///   `scope`, `lazy_eval` and namespace declarations;
    ///   [`ExpandError::InvalidScope`] for a `scope` other than `local`,
    ///   `parent` and `global`;
    /// - [`ExpandError::InvalidPropertyName`] for a name that is not a
    ///   string, not an ASCII Python identifier, a Python keyword, or starts
    ///   with `__`;
    /// - [`ExpandError::ConflictingPropertyAttributes`] for more than one of
    ///   `value`, `default` and a true `remove`, for `default` with `scope`,
    ///   for a true `remove` with `scope` or a non-empty `lazy_eval`, and for
    ///   a true `lazy_eval` with a `parent` or `global` scope;
    /// - [`ExpandError::UnexpectedContent`] for element, CDATA, processing
    ///   instruction or non-whitespace text children;
    /// - [`ExpandError::CannotRemove`] for removing a name the current
    ///   table does not define;
    /// - [`ExpandError::ShadowedGlobal`] for a `default` of one of
    ///   upstream xacro's globals;
    /// - [`ExpandError::NoParentScope`] for the `parent` scope at the top
    ///   level;
    /// - [`ExpandError::NotBoolean`] for `remove` or `lazy_eval`, and the
    ///   errors of evaluating and coercing the attributes.
    pub(super) fn property(
        &mut self,
        parent: NodeId,
        tag: NodeId,
    ) -> Result<(), ExpandError> {
        let attrs = match self.doc.node(tag) {
            Some(Node::Element { attrs, .. }) => attrs.clone(),
            _ => Vec::new(),
        };
        let (raw_name, scope) = check_attributes(&attrs)?;
        let attr = |name: &str| attribute(&attrs, name);
        let name = self.property_name(raw_name)?;
        let remove = self.flag(attr("remove"), false)?;
        let value = attr("value");
        let default = attr("default");
        let conflict = |first: &str, second: &str| ExpandError::ConflictingPropertyAttributes {
            name: name.clone(),
            first: first.into(),
            second: second.into(),
        };
        let action = match (value, default, remove) {
            (None, None, false) => {
                return Err(ExpandError::MissingAttribute {
                    element: ELEMENT.into(),
                    attribute: "value".into(),
                });
            }
            (Some(_), Some(_), _) => return Err(conflict("value", "default")),
            (Some(_), None, true) => return Err(conflict("value", "remove")),
            (None, Some(_), true) => return Err(conflict("default", "remove")),
            (None, None, true) => Action::Remove,
            (Some(text), None, false) => Action::Value(text),
            (None, Some(text), false) => Action::Default(text),
        };
        if default.is_some() && attr("scope").is_some() {
            return Err(conflict("default", "scope"));
        }
        if action == Action::Remove {
            if attr("scope").is_some() {
                return Err(conflict("remove", "scope"));
            }
            if attr("lazy_eval").is_some_and(|text| !text.is_empty()) {
                return Err(conflict("remove", "lazy_eval"));
            }
        }
        if self.has_content(tag) {
            return Err(ExpandError::UnexpectedContent {
                element: ELEMENT.into(),
            });
        }
        let lazy = self.flag(attr("lazy_eval"), true)?;
        if lazy && attr("lazy_eval").is_some_and(|text| !text.is_empty()) && scope != Scope::Local {
            return Err(conflict("lazy_eval", "scope"));
        }

        self.marker
            .remove_previous_comments(&mut self.doc, parent, tag);
        if let Some(children) = self.doc.children_mut(parent) {
            children.retain(|&child| child != tag);
        }

        let text = match action {
            Action::Remove => {
                return if self.symbols.remove(&name) {
                    Ok(())
                } else {
                    Err(ExpandError::CannotRemove { name })
                };
            }
            Action::Value(text) => text,
            Action::Default(text) => {
                if expr::is_upstream_global(&name) {
                    return Err(ExpandError::ShadowedGlobal { name });
                }
                if self.symbols.owner(&name).is_some() {
                    return Ok(());
                }
                text
            }
        };
        self.define(&name, text, scope, lazy)
    }

    /// Stores `text` as the property `name` in the table `scope` names:
    /// coerced and lazily when `lazy` and the scope is local, else evaluated
    /// now in the current table and coerced.
    ///
    /// # Errors
    ///
    /// [`ExpandError::NoParentScope`] for the parent scope of the top-level
    /// table, and the errors of evaluating and coercing `text`.
    fn define(
        &mut self,
        name: &str,
        text: &str,
        scope: Scope,
        lazy: bool,
    ) -> Result<(), ExpandError> {
        let current = self.symbols.current();
        let target = match scope {
            Scope::Local => current,
            Scope::Parent => self
                .symbols
                .parent(current)
                .ok_or_else(|| ExpandError::NoParentScope { name: name.into() })?,
            Scope::Global => self.symbols.top(current),
        };
        let entry = if lazy && scope == Scope::Local {
            match literal::coerce(text).map_err(|error| (error, text))? {
                Value::Str(text) => Entry::Lazy(text),
                value => Entry::Value(value),
            }
        } else {
            let value = text::eval_text(self, text)?;
            Entry::Value(literal::coerce_value(value).map_err(|error| (error, text))?)
        };
        if expr::is_upstream_global(name) {
            self.warn(Warning::RedefinedGlobal { name: name.into() });
        }
        self.symbols.set(target, name, entry);
        Ok(())
    }

    /// The property name `raw` evaluates to.
    ///
    /// # Errors
    ///
    /// The errors of evaluating `raw`, and
    /// [`ExpandError::InvalidPropertyName`] unless it evaluates to a string
    /// that is a valid name not starting with `__`.
    fn property_name(
        &mut self,
        raw: &str,
    ) -> Result<String, ExpandError> {
        match text::eval_text(self, raw)? {
            Value::Str(name) if is_valid_name(&name) && !name.starts_with("__") => {
                Ok(name.to_string())
            }
            Value::Str(name) => Err(ExpandError::InvalidPropertyName {
                name: name.to_string(),
            }),
            other => Err(ExpandError::InvalidPropertyName {
                name: expr::text(&other).unwrap_or_else(|_| raw.into()),
            }),
        }
    }

    /// The truth value of the flag attribute `raw` once evaluated;
    /// `absent` when it is missing or empty.
    ///
    /// # Errors
    ///
    /// The errors of evaluating `raw`, and [`ExpandError::NotBoolean`]
    /// naming `raw` for a value that is not a boolean.
    fn flag(
        &mut self,
        raw: Option<&str>,
        absent: bool,
    ) -> Result<bool, ExpandError> {
        match raw {
            None | Some("") => Ok(absent),
            Some(raw) => {
                let value = text::eval_text(self, raw)?;
                Ok(literal::boolean(&value).map_err(|error| (error, raw))?)
            }
        }
    }

    /// Whether `tag` has children other than comments and whitespace-only
    /// text.
    fn has_content(
        &self,
        tag: NodeId,
    ) -> bool {
        self.doc
            .children(tag)
            .iter()
            .any(|&child| match self.doc.node(child) {
                Some(Node::Text(text)) => !text.trim().is_empty(),
                Some(Node::Comment(_)) | None => false,
                Some(Node::Element { .. } | Node::CData(_) | Node::Pi { .. }) => true,
            })
    }

    /// The value of the property `name` as an expression reads it, from the
    /// innermost table that defines it; `None` when no table does.
    ///
    /// Lazy text is evaluated in the table that holds it, a string result
    /// is coerced, and the value replaces the text there. The evaluation
    /// counts one level against [`MAX_DEPTH`] plus `nesting`, the number of
    /// operations enclosing `name` in the expression that reads it, for as
    /// long as it runs.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::CircularProperty`] when the evaluation needs the
    ///   property itself, its chain naming the properties being resolved,
    ///   outermost first, and the repeated name last;
    /// - [`ExpandError::RecursionLimit`] carrying [`MAX_DEPTH`] when the
    ///   levels of the evaluations in progress would exceed it;
    /// - the errors of evaluating and coercing the text.
    pub(crate) fn resolve(
        &mut self,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError> {
        let Some(owner) = self.symbols.owner(name) else {
            return Ok(None);
        };
        let text = match self.symbols.get(owner, name) {
            Some(Entry::Value(value)) => return Ok(Some(value.clone())),
            Some(Entry::Resolving) => {
                return Err(ExpandError::CircularProperty {
                    chain: vec![name.into()],
                });
            }
            Some(Entry::Lazy(text)) => text.clone(),
            None => return Ok(None),
        };
        let levels = nesting + 1;
        if self.depth + levels > MAX_DEPTH {
            return Err(ExpandError::RecursionLimit { limit: MAX_DEPTH });
        }
        self.symbols.set(owner, name, Entry::Resolving);
        self.depth += levels;
        let caller = self.symbols.set_current(owner);
        let result = text::eval_text(self, &text).and_then(|value| {
            literal::coerce_value(value).map_err(|error| ExpandError::from((error, &*text)))
        });
        self.symbols.set_current(caller);
        self.depth -= levels;
        match result {
            Ok(value) => {
                self.symbols.set(owner, name, Entry::Value(value.clone()));
                Ok(Some(value))
            }
            Err(mut error) => {
                self.symbols.set(owner, name, Entry::Lazy(text));
                if let ExpandError::CircularProperty { chain } = &mut error {
                    chain.insert(0, name.into());
                }
                Err(error)
            }
        }
    }
}

/// The `name` of a `xacro:property` element with the attributes `attrs`,
/// as written, and the scope they name, checked before anything is
/// evaluated.
///
/// # Errors
///
/// [`ExpandError::MissingAttribute`] without `name`,
/// [`ExpandError::UnknownAttribute`] for an attribute other than those of
/// [`ATTRIBUTES`] and namespace declarations, and
/// [`ExpandError::InvalidScope`] for a `scope` other than `local`, `parent`
/// and `global`.
fn check_attributes(attrs: &[(String, String)]) -> Result<(&str, Scope), ExpandError> {
    let attr = |name: &str| attribute(attrs, name);
    let Some(name) = attr("name") else {
        return Err(ExpandError::MissingAttribute {
            element: ELEMENT.into(),
            attribute: "name".into(),
        });
    };
    if let Some((attribute, _)) = attrs.iter().find(|(attribute, _)| {
        !ATTRIBUTES.contains(&attribute.as_str()) && !attribute.starts_with("xmlns:")
    }) {
        return Err(ExpandError::UnknownAttribute {
            element: ELEMENT.into(),
            attribute: attribute.clone(),
        });
    }
    let scope = match attr("scope") {
        None | Some("local") => Scope::Local,
        Some("parent") => Scope::Parent,
        Some("global") => Scope::Global,
        Some(value) => {
            return Err(ExpandError::InvalidScope {
                value: value.into(),
            });
        }
    };
    Ok((name, scope))
}

/// The value of the attribute `name` among `attrs`.
fn attribute<'a>(
    attrs: &'a [(String, String)],
    name: &str,
) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(attribute, _)| attribute == name)
        .map(|(_, value)| value.as_str())
}
