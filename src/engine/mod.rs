//! The single in-order pass that expands a document.

mod args;
mod blocks;
mod comments;
mod conditional;
mod diagnostic;
mod element;
mod error;
mod include;
mod macros;
mod property;
mod yaml;

pub use diagnostic::{Diagnostic, Expansion, Warning};
pub use error::{ExpandError, Location, MacroFrame, XacroError};

pub(crate) use args::read as read_arg;

use crate::{
    XacroOptions,
    dom::{
        Document, Node, NodeId,
        read::{self, Declared},
        write,
    },
    expr::{Env, Value},
    path,
    scope::{Scopes, TableId},
    text,
};
use comments::Marker;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Most levels of element content being expanded at once: the content of
/// each element, of each macro body called, of each macro call's children,
/// of each kept conditional, of each property block inserted and of each
/// included file counts one level while it expands.
///
/// It exceeds the deepest XML nesting the reader accepts
/// ([`MAX_XML_DEPTH`](crate::dom::read::MAX_XML_DEPTH)), so every document
/// that reads also expands without macros, with room for macro calls. A
/// level nests at most about 1.5 KiB of stack in a debug build on x86-64
/// (including a file; inserting a property block or expanding a call's
/// children takes about 1.4 KiB).
pub(crate) const MAX_DEPTH: usize = 512;

/// Most levels of lazy property resolution in progress at once: each
/// resolution counts one level, plus one [`OPERATIONS_PER_LEVEL`]-th of a
/// level for each operation enclosing the name it resolves in the
/// expression that reads it.
///
/// A level nests at most about 4.4 KiB of stack in a debug build on x86-64
/// (a resolution reached through `$(…)` in text joined from several
/// pieces), an operation at most about 1 KiB. The deepest content
/// ([`MAX_DEPTH`]) holding the deepest lazy resolution, which ends in the
/// deepest expression, took at most about 1.8 MiB when measured (with a YAML
/// unit tag at its bottom; about 1.65 MiB without), so it fits on a 2 MiB
/// thread (`tests/limits.rs` checks it).
pub(crate) const MAX_LAZY_DEPTH: usize = 160;

/// How many operations enclosing a resolved name count as one level of
/// [`MAX_LAZY_DEPTH`]: about as many as nest the stack of one resolution.
pub(crate) const OPERATIONS_PER_LEVEL: usize = 4;

/// Most nodes a document may hold, those read and those copied from macro
/// bodies and blocks together.
pub(crate) const MAX_NODES: usize = 4_194_304;

/// Most bytes of text one expansion may produce, counted as it is
/// produced: every evaluated attribute value and text node, every string
/// joined from several pieces or built by an expression, the element slots
/// of every list, tuple or dict an expression builds, the text of every
/// node copied from a macro body or block, every diagnostic with its
/// location, and the text of every YAML file loaded with a value slot for
/// each of its nodes. Freed text is not given back, so this also bounds
/// the text alive at once.
///
/// It also bounds the work of expressions that build nothing: each
/// iteration of a list comprehension, and each pair of elements that
/// container equality, ordering, `in` and the lookup of a tuple dict key
/// compare, counts one value slot (24 bytes on 64-bit targets), so an
/// expansion takes at most about eleven million such steps. A
/// comprehension whose filter is always false, or a comparison of two
/// equal containers that share their elements internally but not with each
/// other, ends with [`ExpandError::SizeLimit`] instead of running for
/// hours.
pub(crate) const MAX_PRODUCED_BYTES: usize = 256 << 20;

/// Expands the file at `path`; see [`process_file`](crate::process_file).
pub(crate) fn expand_file(
    path: &Path,
    options: &XacroOptions,
) -> Result<Expansion, XacroError> {
    let files = vec![Some(path.to_path_buf())];
    let bytes = fs::read(path).map_err(|error| {
        fail(
            &files,
            &[],
            ExpandError::Io {
                path: path.to_path_buf(),
                kind: error.kind(),
            },
        )
    })?;
    let doc =
        read::parse(&bytes, Declared::AnyEncoding).map_err(|error| fail(&files, &[], error))?;
    Ctx::new(options, None, files, doc).run()
}

/// Expands `source`; see [`process_str`](crate::process_str).
pub(crate) fn expand_str(
    source: &str,
    base_dir: &Path,
    options: &XacroOptions,
) -> Result<Expansion, XacroError> {
    let files = vec![None];
    if !base_dir.is_absolute() {
        let error = ExpandError::RelativeBaseDir {
            path: base_dir.to_path_buf(),
        };
        return Err(fail(&files, &[], error));
    }
    let doc = read::parse(source.as_bytes(), Declared::Utf8Only)
        .map_err(|error| fail(&files, &[], error))?;
    Ctx::new(options, Some(base_dir.to_path_buf()), files, doc).run()
}

/// `error` located in `files` and the macro calls `macros`.
fn fail(
    files: &[Option<PathBuf>],
    macros: &[MacroFrame],
    error: ExpandError,
) -> XacroError {
    XacroError {
        location: Box::new(Location {
            files: files.to_vec(),
            macros: macros.to_vec(),
        }),
        error,
    }
}

/// An argument's value and whether the document used it.
#[derive(Debug)]
pub(crate) struct ArgState {
    /// The value `$(arg)` and `xacro.arg` read.
    pub(crate) value: String,
    /// Whether a `xacro:arg` declared the argument, or `$(arg)` or
    /// `xacro.arg` read it.
    pub(crate) used: bool,
}

/// What an element child is, as the expansion handles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Child {
    /// `xacro:property`.
    Property,
    /// `xacro:if` (`true`) or `xacro:unless` (`false`).
    Conditional(bool),
    /// `xacro:macro`.
    Macro,
    /// `xacro:arg`.
    Arg,
    /// `xacro:insert_block`.
    InsertBlock,
    /// `xacro:include`.
    Include,
    /// `xacro:attribute`.
    Attribute,
    /// `xacro:call`.
    DynamicCall,
    /// Any other `xacro:` element.
    Call,
    /// An element without the `xacro:` prefix.
    Plain,
    /// A text node.
    Text,
    /// A comment.
    Comment,
    /// A CDATA section or processing instruction.
    Other,
}

/// The state of one expansion.
#[derive(Debug)]
pub(crate) struct Ctx<'o> {
    /// The caller's options.
    pub(crate) options: &'o XacroOptions,
    /// The directory `$(cwd)` names; absolute, and present only for
    /// [`process_str`](crate::process_str).
    pub(crate) base_dir: Option<PathBuf>,
    /// The document being expanded in place.
    doc: Document,
    /// The arguments `$(arg)` and `xacro.arg` can read, seeded from the
    /// options and added to by `xacro:arg`.
    pub(crate) args: BTreeMap<String, ArgState>,
    /// Files being expanded, outermost first.
    files: Vec<Option<PathBuf>>,
    /// Diagnostics in the order they occurred.
    diagnostics: Vec<Diagnostic>,
    /// The symbol tables.
    symbols: Scopes,
    /// The text node that stops comment removal.
    marker: Marker,
    /// The levels of element content being expanded, counted as
    /// [`MAX_DEPTH`] counts them.
    depth: usize,
    /// The elements whose children are being expanded, outermost first;
    /// content expanded in an element outside the document ends up below
    /// the element under it, so the namespace declarations in scope where
    /// content is placed are looked up through them.
    expanding: Vec<NodeId>,
    /// The root elements of the included files being expanded, outermost
    /// first; only their content reaches the output.
    included_roots: Vec<NodeId>,
    /// The levels of the lazy property resolutions in progress, counted as
    /// [`MAX_LAZY_DEPTH`] counts them, in [`OPERATIONS_PER_LEVEL`]-ths of a
    /// level.
    lazy_depth: usize,
    /// Macro calls in progress, outermost first. An error leaves the
    /// calls it interrupted on the stack, so that it can be located.
    macro_stack: Vec<MacroFrame>,
    /// The bytes of text produced so far, counted as
    /// [`MAX_PRODUCED_BYTES`] counts them.
    produced: usize,
    /// The parameter default being evaluated, if any.
    default_in_progress: Option<macros::DefaultInProgress>,
}

impl<'o> Ctx<'o> {
    /// A context about to expand `doc`, read from the innermost of `files`.
    fn new(
        options: &'o XacroOptions,
        base_dir: Option<PathBuf>,
        files: Vec<Option<PathBuf>>,
        mut doc: Document,
    ) -> Self {
        let args = options
            .args()
            .iter()
            .map(|(name, value)| {
                let state = ArgState {
                    value: value.clone(),
                    used: false,
                };
                (name.clone(), state)
            })
            .collect();
        let marker = Marker::new(&mut doc);
        Self {
            options,
            base_dir,
            doc,
            args,
            files,
            diagnostics: Vec::new(),
            symbols: Scopes::new(),
            marker,
            depth: 0,
            expanding: Vec::new(),
            included_roots: Vec::new(),
            lazy_depth: 0,
            macro_stack: Vec::new(),
            produced: 0,
            default_in_progress: None,
        }
    }

    /// Expands the document and writes it.
    fn run(mut self) -> Result<Expansion, XacroError> {
        match self.expand() {
            Ok(()) => Ok(Expansion::new(write::write(&self.doc), self.diagnostics)),
            Err(error) => Err(fail(&self.files, &self.macro_stack, error)),
        }
    }

    /// Expands the document in place, then reports the caller's arguments
    /// that no `xacro:arg` declared and nothing read, in name order.
    fn expand(&mut self) -> Result<(), ExpandError> {
        let root = self.doc.root();
        if let Some(Node::Element { qname, .. }) = self.doc.node(root) {
            if qname.starts_with("xacro:") {
                return Err(ExpandError::XacroRoot {
                    name: qname.clone(),
                });
            }
        }
        self.eval_all(root)?;
        let unused: Vec<String> = self
            .args
            .iter()
            .filter(|(_, state)| !state.used)
            .map(|(name, _)| name.clone())
            .collect();
        for name in unused {
            self.warn(Warning::UnusedArgument { name })?;
        }
        Ok(())
    }

    /// Records `warning` at the current location, accounting for the
    /// diagnostic as produced: its size and that of each file and macro
    /// call of its location, with their text.
    ///
    /// # Errors
    ///
    /// Those of [`produced`](Env::produced).
    fn warn(
        &mut self,
        warning: Warning,
    ) -> Result<(), ExpandError> {
        let location = self.location();
        let path = |file: &Option<PathBuf>| file.as_ref().map_or(0, |path| path.as_os_str().len());
        let files: usize = location
            .files
            .iter()
            .map(|file| size_of::<Option<PathBuf>>() + path(file))
            .sum();
        let macros: usize = location
            .macros
            .iter()
            .map(|frame| size_of::<MacroFrame>() + frame.name.len() + path(&frame.file))
            .sum();
        self.produced(size_of::<Diagnostic>() + files + macros)?;
        self.diagnostics.push(Diagnostic { location, warning });
        Ok(())
    }

    /// Where expansion currently is.
    fn location(&self) -> Location {
        Location {
            files: self.files.clone(),
            macros: self.macro_stack.clone(),
        }
    }

    /// Evaluates the element `id`: its attributes first, then its children
    /// as [`eval_children`](Self::eval_children) does.
    ///
    /// A `xacro:` attribute is an error, except `xacro:targetNamespace`,
    /// which is dropped. Every other attribute value is evaluated; then, on
    /// the root, a `xacro:targetNamespace` that is not empty as written is
    /// evaluated and becomes its default namespace (`xmlns`), and
    /// `xmlns:xacro` is removed.
    fn eval_all(
        &mut self,
        id: NodeId,
    ) -> Result<(), ExpandError> {
        match self.eval_attributes(id) {
            Ok(()) => self.eval_children(id),
            failed => failed,
        }
    }

    /// Evaluates the attributes of the element `id`, as
    /// [`eval_all`](Self::eval_all) describes.
    ///
    /// # Errors
    ///
    /// [`ExpandError::UnknownAttribute`] for a `xacro:` attribute, before
    /// anything is evaluated; the errors of evaluating the values; and those
    /// of [`target_namespace`].
    fn eval_attributes(
        &mut self,
        id: NodeId,
    ) -> Result<(), ExpandError> {
        let is_root = id == self.doc.root();
        let Some(Node::Element { qname, attrs, .. }) = self.doc.node_mut(id) else {
            return Ok(());
        };
        let element = qname.clone();
        let mut attrs = std::mem::take(attrs);
        if let Some((attribute, _)) = attrs
            .iter()
            .find(|(name, _)| name.starts_with("xacro:") && name != "xacro:targetNamespace")
        {
            return Err(ExpandError::UnknownAttribute {
                element,
                attribute: attribute.clone(),
            });
        }
        let target = attrs
            .iter()
            .position(|(name, _)| name == "xacro:targetNamespace")
            .map(|position| attrs.remove(position).1);
        for (_, value) in &mut attrs {
            *value = text::eval_string(self, value)?;
            self.produced(value.len())?;
        }
        if let Some(target) = target.filter(|target| is_root && !target.is_empty()) {
            let target = text::eval_string(self, &target)?;
            self.produced(target.len())?;
            target_namespace(&element, &mut attrs, target)?;
        }
        attrs.retain(|(name, _)| name != "xmlns:xacro");
        if let Some(Node::Element { attrs: slot, .. }) = self.doc.node_mut(id) {
            *slot = attrs;
        }
        Ok(())
    }

    /// Expands the children of the element `id` in document order, as one
    /// level of [`MAX_DEPTH`].
    ///
    /// The children are taken from `id` and handed back one by one as they
    /// are handled, so each handler sees the ones before it as `id`'s
    /// children. A `xacro:property` defines a property, `xacro:macro` a
    /// macro, `xacro:arg` an argument, and all three are dropped; `xacro:if`
    /// and `xacro:unless` are replaced by their expanded children or
    /// dropped, as their condition decides; `xacro:insert_block` is
    /// replaced by the block it names; `xacro:include` by the expanded
    /// content of the files it names; `xacro:element` is renamed and handled
    /// under its new name; `xacro:attribute` sets an attribute of `id`;
    /// `xacro:call` and any other element whose name has the `xacro:`
    /// prefix call a macro and are replaced by its expanded body; any other
    /// element is evaluated recursively, and text is evaluated. A comment
    /// containing `xacro:eval-comments` is dropped and turns the evaluation
    /// of the comments after it on (off with `xacro:eval-comments:off`),
    /// until the next element or text that is not blank; each loop over
    /// children starts with it off.
    ///
    /// # Errors
    ///
    /// [`ExpandError::RecursionLimit`] carrying [`MAX_DEPTH`] when the
    /// levels would exceed it, and the errors of handling each child.
    fn eval_children(
        &mut self,
        id: NodeId,
    ) -> Result<(), ExpandError> {
        // Content nests this, `eval_child` and a handler once per level, so
        // all three keep their frames small: a failed step's result is
        // returned as it is, since `?` would hold copies of the error in a
        // debug build.
        if let failed @ Err(_) = self.enter() {
            return failed;
        }
        self.expanding.push(id);
        let pending = self
            .doc
            .children_mut(id)
            .map(std::mem::take)
            .unwrap_or_default();
        let mut rest = pending.as_slice();
        let mut eval_comments = false;
        while let [child, after @ ..] = rest {
            if let failed @ Err(_) =
                self.eval_child(id, *child, !after.is_empty(), &mut eval_comments)
            {
                return failed;
            }
            rest = after;
        }
        self.expanding.pop();
        self.depth -= 1;
        Ok(())
    }

    /// Counts one more level of content.
    ///
    /// # Errors
    ///
    /// [`ExpandError::RecursionLimit`] carrying [`MAX_DEPTH`] when the
    /// levels would exceed it.
    fn enter(&mut self) -> Result<(), ExpandError> {
        if self.depth >= MAX_DEPTH {
            return Err(ExpandError::RecursionLimit { limit: MAX_DEPTH });
        }
        self.depth += 1;
        Ok(())
    }

    /// Handles `child`, which is to follow the children `parent` has now and
    /// is followed by more when `has_next`, as
    /// [`eval_children`](Self::eval_children) describes; `eval_comments`
    /// says whether the comments of this sibling loop are evaluated, and
    /// an element or text that is not blank turns it off.
    fn eval_child(
        &mut self,
        parent: NodeId,
        child: NodeId,
        has_next: bool,
        eval_comments: &mut bool,
    ) -> Result<(), ExpandError> {
        if let failed @ Err(_) = self.rename_element(child) {
            return failed;
        }
        let kind = self.classify(child);
        if !matches!(kind, Child::Text | Child::Comment | Child::Other) {
            *eval_comments = false;
        }
        match kind {
            Child::Property => self.property(parent, child, has_next),
            Child::Conditional(keep_if_true) => {
                self.conditional(parent, child, keep_if_true, has_next)
            }
            Child::Macro => self.define_macro(parent, child, has_next),
            Child::Arg => self.declare_arg(parent, child, has_next),
            Child::InsertBlock => self.insert_block(parent, child),
            Child::Include => self.include(parent, child, has_next),
            Child::Attribute => self.attribute(parent, child),
            Child::DynamicCall => self.call(parent, child, has_next, true),
            Child::Call => self.call(parent, child, has_next, false),
            Child::Plain => self.plain(parent, child),
            Child::Text => self.eval_text_node(parent, child, eval_comments),
            Child::Comment => self.comment(parent, child, eval_comments),
            Child::Other => {
                self.append(parent, child);
                Ok(())
            }
        }
    }

    /// Evaluates the element `child` without the `xacro:` prefix and makes
    /// it the last child of `parent`.
    fn plain(
        &mut self,
        parent: NodeId,
        child: NodeId,
    ) -> Result<(), ExpandError> {
        let evaluated = self.eval_all(child);
        if evaluated.is_ok() {
            self.append(parent, child);
        }
        evaluated
    }

    /// What the node `id` is, as [`eval_children`](Self::eval_children)
    /// handles it.
    fn classify(
        &self,
        id: NodeId,
    ) -> Child {
        match self.doc.node(id) {
            Some(Node::Element { qname, .. }) => match qname.strip_prefix("xacro:") {
                Some("property") => Child::Property,
                Some("if") => Child::Conditional(true),
                Some("unless") => Child::Conditional(false),
                Some("macro") => Child::Macro,
                Some("arg") => Child::Arg,
                Some("insert_block") => Child::InsertBlock,
                Some("include") => Child::Include,
                Some("attribute") => Child::Attribute,
                Some("call") => Child::DynamicCall,
                Some(_) => Child::Call,
                None => Child::Plain,
            },
            Some(Node::Text(_)) => Child::Text,
            Some(Node::Comment(_)) => Child::Comment,
            Some(Node::CData(_) | Node::Pi { .. }) | None => Child::Other,
        }
    }

    /// Evaluates the text node `id` in place and makes it the last child of
    /// `parent`; evaluated text that is not blank turns `eval_comments`
    /// off.
    fn eval_text_node(
        &mut self,
        parent: NodeId,
        id: NodeId,
        eval_comments: &mut bool,
    ) -> Result<(), ExpandError> {
        if let Some(Node::Text(data)) = self.doc.node_mut(id) {
            let data = std::mem::take(data);
            let evaluated = text::eval_string(self, &data)?;
            self.produced(evaluated.len())?;
            if !comments::is_blank(&evaluated) {
                *eval_comments = false;
            }
            if let Some(Node::Text(slot)) = self.doc.node_mut(id) {
                *slot = evaluated;
            }
        }
        self.append(parent, id);
        Ok(())
    }

    /// Makes `child` the last child of `parent`.
    fn append(
        &mut self,
        parent: NodeId,
        child: NodeId,
    ) {
        if let Some(children) = self.doc.children_mut(parent) {
            children.push(child);
        }
    }

    /// Moves the children of the element `source` to the end of `parent`'s,
    /// or directly before the comment marker when `marker_placed` says the
    /// marker was placed for `source` and it is still `parent`'s last child,
    /// and lifts `source`'s namespace declarations to `parent`.
    ///
    /// # Errors
    ///
    /// [`ExpandError::NamespaceConflict`] as
    /// [`lift_namespaces`](Self::lift_namespaces) reports it.
    fn splice(
        &mut self,
        parent: NodeId,
        source: NodeId,
        marker_placed: bool,
    ) -> Result<(), ExpandError> {
        self.lift_namespaces(source, parent)?;
        let before_marker = marker_placed && self.marker.is_last_of(&self.doc, parent);
        self.marker.moved(source, parent);
        let content = self
            .doc
            .children_mut(source)
            .map(std::mem::take)
            .unwrap_or_default();
        if let Some(children) = self.doc.children_mut(parent) {
            let at = if before_marker {
                children.len().saturating_sub(1)
            } else {
                children.len()
            };
            children.splice(at..at, content);
        }
        Ok(())
    }

    /// Adds the namespace declarations (`xmlns:prefix`, `xmlns:xacro`
    /// excepted) of the element `from` to the element `to`, which keeps
    /// those it has.
    ///
    /// # Errors
    ///
    /// [`ExpandError::NamespaceConflict`] when one of the prefixes is bound
    /// to a different namespace where `to` is: by `to`, or else by the
    /// nearest element being expanded that declares it, since a declaration
    /// on `to` would rebind the prefix for the content `to` already holds.
    fn lift_namespaces(
        &mut self,
        from: NodeId,
        to: NodeId,
    ) -> Result<(), ExpandError> {
        let declarations: Vec<(String, String)> = match self.doc.node(from) {
            Some(Node::Element { attrs, .. }) => attrs
                .iter()
                .filter(|(name, _)| name.starts_with("xmlns:") && name != "xmlns:xacro")
                .cloned()
                .collect(),
            _ => return Ok(()),
        };
        for (name, value) in declarations {
            let declared_on_to = self.declaration(to, &name).is_some();
            match self.in_scope(to, &name) {
                Some(existing) if existing != value => {
                    return Err(ExpandError::NamespaceConflict {
                        prefix: name.trim_start_matches("xmlns:").into(),
                        existing: existing.into(),
                        new: value,
                    });
                }
                _ if declared_on_to => {}
                _ => {
                    if let Some(Node::Element { attrs, .. }) = self.doc.node_mut(to) {
                        attrs.push((name, value));
                    }
                }
            }
        }
        Ok(())
    }

    /// The value of the attribute `name`, a namespace declaration, in scope
    /// where content placed in the element `at` ends up: on `at`, or else on
    /// the nearest element being expanded that has it.
    fn in_scope(
        &self,
        at: NodeId,
        name: &str,
    ) -> Option<&str> {
        std::iter::once(at)
            .chain(self.expanding.iter().rev().copied())
            .find_map(|element| self.declaration(element, name))
    }

    /// The value of the attribute `name` of the element `id`, if it has
    /// one.
    fn declaration(
        &self,
        id: NodeId,
        name: &str,
    ) -> Option<&str> {
        match self.doc.node(id) {
            Some(Node::Element { attrs, .. }) => attrs
                .iter()
                .find(|(existing, _)| existing == name)
                .map(|(_, value)| value.as_str()),
            _ => None,
        }
    }

    /// Adds a deep copy of the node `id` to the document, attached
    /// nowhere, and accounts for its text.
    ///
    /// # Errors
    ///
    /// [`ExpandError::SizeLimit`] carrying [`MAX_NODES`] when the document
    /// would hold more nodes, and the errors of
    /// [`produced`](Env::produced) for the copied text.
    fn copy(
        &mut self,
        id: NodeId,
    ) -> Result<NodeId, ExpandError> {
        let (copy, bytes) = self.doc.copy(id);
        if self.doc.len() > MAX_NODES {
            return Err(ExpandError::SizeLimit { limit: MAX_NODES });
        }
        self.produced(bytes)?;
        Ok(copy)
    }
}

/// Makes `target`, the root's evaluated `xacro:targetNamespace`, the default
/// namespace of the root `element` with the evaluated attributes `attrs`.
///
/// # Errors
///
/// [`ExpandError::MisboundXacroNamespace`] when `target` is the namespace
/// `xacro` is bound to, which would put every unprefixed element in it, and
/// [`ExpandError::NamespaceConflict`] when the root declares a different
/// default namespace.
fn target_namespace(
    element: &str,
    attrs: &mut Vec<(String, String)>,
    target: String,
) -> Result<(), ExpandError> {
    let declared = |wanted: &str| {
        attrs
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.as_str())
    };
    if declared("xmlns:xacro") == Some(target.as_str()) {
        return Err(ExpandError::MisboundXacroNamespace {
            name: element.into(),
        });
    }
    match declared("xmlns") {
        Some(existing) if existing != target => Err(ExpandError::NamespaceConflict {
            prefix: String::new(),
            existing: existing.into(),
            new: target,
        }),
        Some(_) => Ok(()),
        None => {
            attrs.push(("xmlns".into(), target));
            Ok(())
        }
    }
}

impl Env for Ctx<'_> {
    fn resolve(
        &mut self,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError> {
        self.resolve_property(self.symbols.current(), name, nesting)
    }

    fn resolve_in(
        &mut self,
        namespace: TableId,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError> {
        self.resolve_property(namespace, name, nesting)
    }

    /// `spec` resolved against the directory of the innermost file being
    /// expanded, as `xacro:include` resolves it, accounting for the text.
    ///
    /// # Errors
    ///
    /// [`ExpandError::NonUtf8Path`] for a relative `spec` when that file's
    /// path is not valid UTF-8, and the errors of
    /// [`produced`](Env::produced).
    fn abs_filename(
        &mut self,
        spec: &str,
    ) -> Result<String, ExpandError> {
        let resolved = path::resolve(spec, self.top_file())?;
        self.produced(resolved.len())?;
        Ok(resolved)
    }

    /// Records `warning` as [`warn`](Ctx::warn) does.
    ///
    /// # Errors
    ///
    /// Those of [`warn`](Ctx::warn).
    fn report(
        &mut self,
        warning: Warning,
    ) -> Result<(), ExpandError> {
        self.warn(warning)
    }

    /// The value of the argument `name`, which marks it used.
    ///
    /// # Errors
    ///
    /// [`ExpandError::UndefinedArg`] when no argument has the name.
    fn arg(
        &mut self,
        name: &str,
    ) -> Result<String, ExpandError> {
        read_arg(&mut self.args, name)
    }

    /// The value of the YAML file `spec` names, as
    /// [`load_yaml_file`](Ctx::load_yaml_file) loads it.
    ///
    /// # Errors
    ///
    /// Those of [`load_yaml_file`](Ctx::load_yaml_file).
    fn load_yaml(
        &mut self,
        spec: &str,
    ) -> Result<Value, ExpandError> {
        self.load_yaml_file(spec)
    }

    /// Adds `bytes` to the text produced so far.
    ///
    /// # Errors
    ///
    /// [`ExpandError::SizeLimit`] carrying [`MAX_PRODUCED_BYTES`] when the
    /// total would exceed it.
    fn produced(
        &mut self,
        bytes: usize,
    ) -> Result<(), ExpandError> {
        self.produced = self.produced.saturating_add(bytes);
        if self.produced > MAX_PRODUCED_BYTES {
            return Err(ExpandError::SizeLimit {
                limit: MAX_PRODUCED_BYTES,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
