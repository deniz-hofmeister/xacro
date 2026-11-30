//! `xacro:macro` definitions, macro calls and `xacro:call`.

use super::{Ctx, ExpandError, MacroFrame, Warning};
use crate::{
    dom::{Node, NodeId},
    expr::{self, Value},
    literal,
    params::{self, Kind, Param},
    scope::{Entry, Macro, TableId},
    text,
};
use std::rc::Rc;

/// A parameter default being evaluated, whose expressions must not name
/// another value parameter of its macro (see
/// [`Ctx::check_default`]).
#[derive(Debug)]
pub(super) struct DefaultInProgress {
    /// The macro's name as called.
    macro_name: String,
    /// The parameter whose default is evaluated.
    param: String,
    /// The macro.
    definition: Rc<Macro>,
    /// The lazy depth of the evaluation: expressions evaluated deeper
    /// belong to the properties it resolves.
    lazy_depth: usize,
}

/// The names of the xacro elements this crate or upstream xacro handles
/// itself, which a macro therefore cannot take; `call` among them.
const RESERVED: [&str; 10] = [
    "call",
    "if",
    "unless",
    "property",
    "include",
    "arg",
    "macro",
    "insert_block",
    "element",
    "attribute",
];

/// Whether `name` can name a macro: not empty, not reserved, and free of
/// `.` (which separates namespaces) and of the `xacro:` prefix.
fn is_valid_macro_name(name: &str) -> bool {
    !name.is_empty()
        && !RESERVED.contains(&name)
        && !name.contains('.')
        && !name.starts_with("xacro:")
}

/// A macro call whose arguments are bound, ready to expand the body.
#[derive(Debug)]
struct Bound {
    /// The macro's name as called.
    name: String,
    /// The macro.
    definition: Rc<Macro>,
    /// The table holding the arguments, nested in the caller's.
    table: TableId,
}

impl Ctx<'_> {
    /// Handles the `xacro:macro` element `tag`, which would follow the
    /// current children of `parent` and is followed by more when
    /// `has_next`: removes the comments directly before it and defines the
    /// macro in the current table, replacing any definition there.
    ///
    /// The `name` and `params` are read as written, never evaluated; the
    /// element is kept, unevaluated, as the macro's body.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] without `name`, and
    ///   [`ExpandError::UnknownAttribute`] for an attribute other than
    ///   `name`, `params` and prefixed namespace declarations (`xmlns:p`);
    /// - [`ExpandError::InvalidMacroName`] for an empty name, a name
    ///   containing `.`, starting with `xacro:`, or naming `call` or one of
    ///   the xacro elements (`if`, `unless`, `property`, `include`, `arg`,
    ///   `macro`, `insert_block`, `element`, `attribute`);
    /// - the errors of [`params::parse`];
    /// - [`ExpandError::NameCollision`] when the current table holds a
    ///   namespace of the name.
    pub(super) fn define_macro(
        &mut self,
        parent: NodeId,
        tag: NodeId,
        has_next: bool,
    ) -> Result<(), ExpandError> {
        const ELEMENT: &str = "xacro:macro";
        let attrs = match self.doc.node(tag) {
            Some(Node::Element { attrs, .. }) => attrs.as_slice(),
            _ => &[],
        };
        let attr = |name: &str| {
            attrs
                .iter()
                .find(|(attribute, _)| attribute == name)
                .map(|(_, value)| value.as_str())
        };
        let Some(name) = attr("name") else {
            return Err(ExpandError::MissingAttribute {
                element: ELEMENT.into(),
                attribute: "name".into(),
            });
        };
        if let Some((attribute, _)) = attrs.iter().find(|(attribute, _)| {
            attribute != "name" && attribute != "params" && !attribute.starts_with("xmlns:")
        }) {
            return Err(ExpandError::UnknownAttribute {
                element: ELEMENT.into(),
                attribute: attribute.clone(),
            });
        }
        if !is_valid_macro_name(name) {
            return Err(ExpandError::InvalidMacroName { name: name.into() });
        }
        let params = params::parse(name, attr("params").unwrap_or_default())?;
        let name = name.to_owned();
        if self.symbols.holds_namespace(self.symbols.current(), &name) {
            return Err(ExpandError::NameCollision { name });
        }
        self.marker
            .remove_previous_comments(&mut self.doc, parent, has_next);
        let definition = Macro::new(tag, params, self.files.last().cloned().flatten());
        self.symbols.define_macro(&name, definition);
        Ok(())
    }

    /// Handles the macro call `tag`, which would follow the current
    /// children of `parent` and is followed by more when `has_next`:
    /// `xacro:call` when `dynamic`, which names the macro in its `macro`
    /// attribute, else `xacro:NAME`. A dotted name `a.b.m` calls the macro
    /// `m` of the namespace `b` inside the namespace `a`, as
    /// [`Scopes::find_macro`](crate::scope::Scopes::find_macro) resolves it.
    ///
    /// The arguments are bound in a table nested in the caller's, or for a
    /// dotted name in the namespace's: each
    /// attribute, evaluated in the caller and coerced; then each block
    /// parameter, in declaration order, to the next element child, the
    /// children having been expanded in the caller; then each other
    /// parameter without an attribute, to the caller's property of its
    /// name if it forwards one and there is one, else to its default,
    /// evaluated in the caller and coerced. Binding a name of upstream
    /// xacro's globals adds [`Warning::RedefinedGlobal`]. A copy of the
    /// macro's body is then expanded in that table, with the call on the
    /// macro stack, the comments directly before `tag` are removed, and the
    /// expanded body takes `tag`'s place, the namespace declarations of the
    /// macro element and those lifted to the body moving on to `parent`.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] for `xacro:call` without a
    ///   non-empty `macro`, and [`ExpandError::InvalidMacroName`] when it
    ///   evaluates to a name of which a dot-separated part is a name no
    ///   macro can have;
    /// - [`ExpandError::UndefinedMacro`] for a name that names no macro,
    ///   including a dotted name whose namespace part names no namespace;
    /// - [`ExpandError::UnknownParameter`] for an attribute that names no
    ///   parameter other than a block parameter, a namespace declaration
    ///   included;
    /// - [`ExpandError::UnexpectedContent`] for a `xacro:property`,
    ///   `xacro:macro` or `xacro:arg` child, and for non-whitespace text,
    ///   CDATA or processing instructions among the expanded children;
    /// - [`ExpandError::NotEnoughBlocks`] and [`ExpandError::UnusedBlock`]
    ///   when the element children outnumber or fall short of the block
    ///   parameters;
    /// - [`ExpandError::ShadowedGlobal`] for forwarding one of upstream
    ///   xacro's globals that no table defines,
    ///   [`ExpandError::UndefinedForward`] for forwarding an undefined
    ///   property without a default, and [`ExpandError::SiblingDefault`]
    ///   for a default that refers to another parameter of the macro;
    /// - [`ExpandError::MissingParameters`] for the parameters left
    ///   unbound, in declaration order;
    /// - [`ExpandError::NamespaceConflict`] for a lifted namespace
    ///   declaration whose prefix is bound differently where `parent` is;
    /// - the errors of evaluating the arguments, the defaults, the children
    ///   and the body.
    pub(super) fn call(
        &mut self,
        parent: NodeId,
        tag: NodeId,
        has_next: bool,
        dynamic: bool,
    ) -> Result<(), ExpandError> {
        // Recursive macros nest this once per call, so the work around the
        // two recursions lives in functions of its own.
        // A failed step's result is passed on by `match`, since `?` would
        // hold copies of the error in these frames.
        match self.prepare_call(tag, dynamic) {
            Ok((body, caller)) => self.expand_body(parent, body, caller, has_next),
            Err(error) => Err(error),
        }
    }

    /// Expands the copied `body` in the arguments' table, which is current,
    /// then leaves it as [`leave_body`](Self::leave_body) does.
    ///
    /// # Errors
    ///
    /// Those of expanding the body and of [`leave_body`](Self::leave_body).
    fn expand_body(
        &mut self,
        parent: NodeId,
        body: NodeId,
        caller: TableId,
        has_next: bool,
    ) -> Result<(), ExpandError> {
        match self.eval_children(body) {
            Ok(()) => self.leave_body(parent, body, caller, has_next),
            failed => failed,
        }
    }

    /// Binds the arguments of the call `tag`, expanding its children in
    /// the caller, and enters the body as
    /// [`enter_body`](Self::enter_body) does.
    ///
    /// # Errors
    ///
    /// Those of [`call`](Self::call) up to the expansion of the body.
    fn prepare_call(
        &mut self,
        tag: NodeId,
        dynamic: bool,
    ) -> Result<(NodeId, TableId), ExpandError> {
        match self.bind_arguments(tag, dynamic) {
            Ok(bound) => self.expand_arguments(tag, bound),
            Err(error) => Err(error),
        }
    }

    /// Expands the children of the call `tag` in the caller, then enters
    /// the body as [`enter_body`](Self::enter_body) does.
    ///
    /// # Errors
    ///
    /// Those of expanding the children and of
    /// [`enter_body`](Self::enter_body).
    fn expand_arguments(
        &mut self,
        tag: NodeId,
        bound: Bound,
    ) -> Result<(NodeId, TableId), ExpandError> {
        match self.eval_children(tag) {
            Ok(()) => self.enter_body(tag, bound),
            Err(error) => Err(error),
        }
    }

    /// Binds the blocks and defaults of the call `tag`, whose children are
    /// expanded, copies the macro's body, pushes the call on the macro
    /// stack and makes the arguments' table current; returns the copy and
    /// the caller's table.
    ///
    /// # Errors
    ///
    /// Those of [`bind_blocks_and_defaults`](Self::bind_blocks_and_defaults)
    /// and of copying the body.
    fn enter_body(
        &mut self,
        tag: NodeId,
        mut bound: Bound,
    ) -> Result<(NodeId, TableId), ExpandError> {
        self.bind_blocks_and_defaults(tag, &mut bound)?;
        let body = self.copy(bound.definition.body)?;
        self.macro_stack.push(MacroFrame {
            name: bound.name,
            file: bound.definition.file.clone(),
        });
        Ok((body, self.symbols.set_current(bound.table)))
    }

    /// Restores the `caller`'s table, frees the arguments' table, pops the
    /// macro stack, removes the comments before the call and puts the
    /// expanded `body` in its place among the children of `parent`.
    ///
    /// # Errors
    ///
    /// [`ExpandError::NamespaceConflict`] for a lifted namespace
    /// declaration whose prefix is bound differently where `parent` is.
    fn leave_body(
        &mut self,
        parent: NodeId,
        body: NodeId,
        caller: TableId,
        has_next: bool,
    ) -> Result<(), ExpandError> {
        // The body restores the table it started in, the arguments' table;
        // nothing defined from the body refers to it once it returns.
        let arguments = self.symbols.set_current(caller);
        self.symbols.unnest(arguments);
        self.macro_stack.pop();
        let placed = self
            .marker
            .remove_previous_comments(&mut self.doc, parent, has_next);
        self.splice(parent, body, placed)
    }

    /// Resolves the macro the call `tag` names, checks its attributes and
    /// direct children, and binds the attributes as arguments.
    ///
    /// # Errors
    ///
    /// Those of [`call`](Self::call) up to the evaluation of the arguments.
    fn bind_arguments(
        &mut self,
        tag: NodeId,
        dynamic: bool,
    ) -> Result<Bound, ExpandError> {
        let (element, mut attrs) = match self.doc.node_mut(tag) {
            Some(Node::Element { qname, attrs, .. }) => (qname.clone(), std::mem::take(attrs)),
            _ => (String::new(), Vec::new()),
        };
        let name = if dynamic {
            self.dynamic_name(&element, &mut attrs)?
        } else {
            element.trim_start_matches("xacro:").to_owned()
        };
        let (definition, scope) = self
            .symbols
            .find_macro(&name)
            .ok_or_else(|| ExpandError::UndefinedMacro { name: name.clone() })?;
        let unknown = attrs
            .iter()
            .find(|(attribute, _)| !definition.takes_value(attribute));
        if let Some((attribute, _)) = unknown {
            return Err(ExpandError::UnknownParameter {
                macro_name: name,
                param: attribute.clone(),
            });
        }
        let defines = self.doc.children(tag).iter().any(|&child| {
            matches!(
                self.doc.node(child),
                Some(Node::Element { qname, .. })
                    if ["xacro:property", "xacro:macro", "xacro:arg"].contains(&qname.as_str())
            )
        });
        if defines {
            return Err(ExpandError::UnexpectedContent { element });
        }
        let table = self.symbols.nest(scope);
        for (param, raw) in attrs {
            let value = text::eval_text(self, &raw)?;
            let value = literal::coerce_value(value).map_err(|error| (error, raw.as_str()))?;
            self.bind(table, &param, value)?;
        }
        Ok(Bound {
            name,
            definition,
            table,
        })
    }

    /// The macro name the `macro` attribute of the `xacro:call` element
    /// with the attributes `attrs` evaluates to, as text; the attribute is
    /// removed from `attrs`.
    ///
    /// # Errors
    ///
    /// [`ExpandError::MissingAttribute`] for a missing or empty `macro`,
    /// the errors of evaluating it, and [`ExpandError::InvalidMacroName`]
    /// for a name of which a dot-separated part is a name no macro can
    /// have.
    fn dynamic_name(
        &mut self,
        element: &str,
        attrs: &mut Vec<(String, String)>,
    ) -> Result<String, ExpandError> {
        let position = attrs
            .iter()
            .position(|(attribute, value)| attribute == "macro" && !value.is_empty());
        let Some(position) = position else {
            return Err(ExpandError::MissingAttribute {
                element: element.into(),
                attribute: "macro".into(),
            });
        };
        let (_, raw) = attrs.remove(position);
        let name = text::eval_string(self, &raw)?;
        if name.split('.').all(is_valid_macro_name) {
            Ok(name)
        } else {
            Err(ExpandError::InvalidMacroName { name })
        }
    }

    /// Binds the block parameters of the call `tag`, whose children are
    /// expanded, and the parameters still unbound that have a default or
    /// forward a property.
    ///
    /// # Errors
    ///
    /// Those of [`call`](Self::call) from the checks of the expanded
    /// children to [`ExpandError::MissingParameters`].
    fn bind_blocks_and_defaults(
        &mut self,
        tag: NodeId,
        bound: &mut Bound,
    ) -> Result<(), ExpandError> {
        let element = match self.doc.node(tag) {
            Some(Node::Element { qname, .. }) => qname.clone(),
            _ => String::new(),
        };
        let mut blocks = Vec::new();
        for &child in self.doc.children(tag) {
            match self.doc.node(child) {
                Some(Node::Element { .. }) => blocks.push(child),
                Some(Node::Comment(_)) | None => {}
                Some(Node::Text(text)) if text.trim().is_empty() => {}
                Some(Node::Text(_) | Node::CData(_) | Node::Pi { .. }) => {
                    return Err(ExpandError::UnexpectedContent { element });
                }
            }
        }
        let definition = Rc::clone(&bound.definition);
        let mut blocks = blocks.into_iter();
        for param in definition.params.iter().filter(|param| param.is_block()) {
            let Some(block) = blocks.next() else {
                return Err(ExpandError::NotEnoughBlocks {
                    macro_name: bound.name.clone(),
                });
            };
            self.symbols
                .set(bound.table, &param.key(), Entry::Block(block));
        }
        if let Some(unused) = blocks.next() {
            let element = match self.doc.node(unused) {
                Some(Node::Element { qname, .. }) => qname.clone(),
                _ => String::new(),
            };
            return Err(ExpandError::UnusedBlock {
                macro_name: bound.name.clone(),
                element,
            });
        }
        let mut missing = Vec::new();
        for param in &definition.params {
            if param.is_block() || self.symbols.get(bound.table, &param.name).is_some() {
                continue;
            }
            match self.default_value(&bound.name, &definition, param)? {
                Some(value) => self.bind(bound.table, &param.name, value)?,
                None => missing.push(param.name.clone()),
            }
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(ExpandError::MissingParameters {
                macro_name: bound.name.clone(),
                params: missing,
            })
        }
    }

    /// The value the parameter `param` of the macro `definition`, called as
    /// `macro_name`, takes when the call does not set it, coerced; `None`
    /// when it is required.
    ///
    /// # Errors
    ///
    /// [`ExpandError::ShadowedGlobal`], [`ExpandError::UndefinedForward`]
    /// and [`ExpandError::SiblingDefault`] as [`call`](Self::call) describes
    /// them, and the errors of resolving the forwarded property or
    /// evaluating the default.
    fn default_value(
        &mut self,
        macro_name: &str,
        definition: &Rc<Macro>,
        param: &Param,
    ) -> Result<Option<Value>, ExpandError> {
        let text = match &param.kind {
            Kind::Required | Kind::Block | Kind::MultiBlock => return Ok(None),
            Kind::Default(text) => text,
            Kind::Forward(fallback) => {
                if let Some(value) =
                    self.resolve_property(self.symbols.current(), &param.name, 0)?
                {
                    return Ok(Some(literal::coerce_value(value).map_err(|error| {
                        ExpandError::from((error, param.name.as_str()))
                    })?));
                }
                if expr::is_upstream_global(&param.name) {
                    return Err(ExpandError::ShadowedGlobal {
                        name: param.name.clone(),
                    });
                }
                fallback
                    .as_ref()
                    .ok_or_else(|| ExpandError::UndefinedForward {
                        macro_name: macro_name.into(),
                        param: param.name.clone(),
                    })?
            }
        };
        self.default_in_progress = Some(DefaultInProgress {
            macro_name: macro_name.into(),
            param: param.name.clone(),
            definition: Rc::clone(definition),
            lazy_depth: self.lazy_depth,
        });
        let value = text::eval_text(self, text);
        self.default_in_progress = None;
        let value = literal::coerce_value(value?).map_err(|error| (error, text.as_str()))?;
        Ok(Some(value))
    }

    /// Checks `source`, the text of an expression (`${…}`) evaluated as
    /// text and about to be evaluated, while a parameter default is being
    /// evaluated: none of the identifiers it holds may name another value
    /// parameter of the default's macro. Attribute names after `.` count,
    /// and so do the expressions inside a `$(…)` of the default; those of
    /// the properties the default resolves do not.
    ///
    /// # Errors
    ///
    /// [`ExpandError::SiblingDefault`] for the first such identifier.
    pub(crate) fn check_default(
        &self,
        source: &str,
    ) -> Result<(), ExpandError> {
        let Some(default) = &self.default_in_progress else {
            return Ok(());
        };
        if default.lazy_depth != self.lazy_depth {
            return Ok(());
        }
        let referenced = expr::names(source)
            .into_iter()
            .find(|name| *name != default.param && default.definition.takes_value(name));
        match referenced {
            Some(referenced) => Err(ExpandError::SiblingDefault {
                macro_name: default.macro_name.clone(),
                param: default.param.clone(),
                referenced,
            }),
            None => Ok(()),
        }
    }

    /// Binds the argument `name` to `value` in `table`, warning when the
    /// name is one of upstream xacro's globals.
    ///
    /// # Errors
    ///
    /// Those of recording the warning.
    fn bind(
        &mut self,
        table: TableId,
        name: &str,
        value: Value,
    ) -> Result<(), ExpandError> {
        if expr::is_upstream_global(name) {
            self.warn(Warning::RedefinedGlobal { name: name.into() })?;
        }
        self.symbols.set(table, name, Entry::Value(value));
        Ok(())
    }
}
