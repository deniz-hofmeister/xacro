//! Symbol tables: the properties, blocks and macros each scope defines.

use crate::{dom::NodeId, expr::Value, params::Param};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    rc::Rc,
};

/// Handle of a table in its [`Scopes`] arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TableId(usize);

/// What a table holds for a property or block name.
///
/// Blocks are keyed `*name` (inserted as an element) or `**name` (its
/// children inserted), so they never collide with property names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Entry {
    /// Text to evaluate at first use, in the table that holds it.
    Lazy(Rc<str>),
    /// Lazy text whose evaluation is in progress; meeting it again is a
    /// cycle.
    Resolving,
    /// An evaluated value.
    Value(Value),
    /// An element a macro call passed as a block, already expanded in the
    /// caller, so inserted as it is.
    Block(NodeId),
    /// A `xacro:property` element without a value, whose children are
    /// expanded at each insertion, in the inserting scope.
    PropertyBlock(NodeId),
    /// The namespace table a `xacro:include` with `ns` created.
    Namespace(TableId),
}

/// What a table is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The document's top-level table, or a macro call's.
    Local,
    /// The table of a `xacro:include` with `ns`: its properties fall back
    /// to the include's table, its macros to none.
    Namespace,
}

/// A macro definition.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Macro {
    /// The `xacro:macro` element: its children are the body, its
    /// namespace declarations are lifted to each call's parent.
    pub(crate) body: NodeId,
    /// The declared parameters, in declaration order.
    pub(crate) params: Vec<Param>,
    /// The file that defines the macro; `None` for string input.
    pub(crate) file: Option<PathBuf>,
    /// The names of the parameters that are not blocks.
    values: BTreeSet<String>,
}

impl Macro {
    /// The macro with the element `body`, the parameters `params` and the
    /// defining `file`.
    #[must_use]
    pub(crate) fn new(
        body: NodeId,
        params: Vec<Param>,
        file: Option<PathBuf>,
    ) -> Self {
        let values = params
            .iter()
            .filter(|param| !param.is_block())
            .map(|param| param.name.clone())
            .collect();
        Self {
            body,
            params,
            file,
            values,
        }
    }

    /// Whether `name` names a parameter that is not a block.
    #[must_use]
    pub(crate) fn takes_value(
        &self,
        name: &str,
    ) -> bool {
        self.values.contains(name)
    }
}

/// What a macro lookup finds under a name.
#[derive(Debug)]
enum Found {
    /// A macro.
    Macro(Rc<Macro>),
    /// A namespace.
    Namespace(TableId),
}

/// One scope's definitions and the scope it is nested in.
#[derive(Debug)]
struct Table {
    /// What the table is for.
    kind: Kind,
    /// The enclosing table; `None` for the document's top-level table.
    parent: Option<TableId>,
    /// The properties, blocks and namespaces by name.
    entries: BTreeMap<String, Entry>,
    /// The macros by name.
    macros: BTreeMap<String, Rc<Macro>>,
}

impl Table {
    /// An empty table of `kind` nested in `parent`.
    fn new(
        kind: Kind,
        parent: Option<TableId>,
    ) -> Self {
        Self {
            kind,
            parent,
            entries: BTreeMap::new(),
            macros: BTreeMap::new(),
        }
    }

    /// The table macro lookup continues in when this one lacks a name:
    /// the enclosing table, except for a namespace, whose macros fall back
    /// to none.
    fn macro_parent(&self) -> Option<TableId> {
        match self.kind {
            Kind::Local => self.parent,
            Kind::Namespace => None,
        }
    }
}

/// Every symbol table of one expansion, and the one expansion is in.
///
/// Tables form a stack: [`unnest`](Self::unnest) frees the newest ones
/// unless a namespace is among them, and a [`TableId`] stays valid until
/// then.
#[derive(Debug)]
pub(crate) struct Scopes {
    /// The tables; the first is the document's top-level table.
    tables: Vec<Table>,
    /// The table names are defined in and looked up from.
    current: TableId,
}

impl Scopes {
    /// The scopes of a new expansion: one empty top-level table, which is
    /// current.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            tables: vec![Table::new(Kind::Local, None)],
            current: TableId(0),
        }
    }

    /// Adds an empty table nested in `parent` and returns it.
    pub(crate) fn nest(
        &mut self,
        parent: TableId,
    ) -> TableId {
        self.tables.push(Table::new(Kind::Local, Some(parent)));
        TableId(self.tables.len() - 1)
    }

    /// Adds an empty namespace table nested in `parent`, defines it as
    /// `name` in `parent`, replacing any namespace of that name there, and
    /// returns it.
    ///
    /// Properties the namespace lacks are looked up from `parent`
    /// outwards; macros it lacks are not looked up anywhere else.
    pub(crate) fn add_namespace(
        &mut self,
        parent: TableId,
        name: &str,
    ) -> TableId {
        self.tables.push(Table::new(Kind::Namespace, Some(parent)));
        let namespace = TableId(self.tables.len() - 1);
        self.set(parent, name, Entry::Namespace(namespace));
        namespace
    }

    /// Frees `table` and every table added after it, unless one of them is
    /// a namespace, which a value can refer to after the scope that created
    /// it ends; the top-level table is never freed.
    pub(crate) fn unnest(
        &mut self,
        table: TableId,
    ) {
        let from = table.0.max(1);
        let namespaced = self
            .tables
            .get(from..)
            .is_some_and(|freed| freed.iter().any(|table| table.kind == Kind::Namespace));
        if !namespaced {
            self.tables.truncate(from);
        }
    }

    /// Whether `table` is a namespace.
    pub(crate) fn is_namespace(
        &self,
        table: TableId,
    ) -> bool {
        self.tables
            .get(table.0)
            .is_some_and(|table| table.kind == Kind::Namespace)
    }

    /// The table names are defined in and looked up from.
    pub(crate) fn current(&self) -> TableId {
        self.current
    }

    /// Makes `table` current and returns the table that was.
    pub(crate) fn set_current(
        &mut self,
        table: TableId,
    ) -> TableId {
        std::mem::replace(&mut self.current, table)
    }

    /// The table `table` is nested in; `None` for the top-level table.
    pub(crate) fn parent(
        &self,
        table: TableId,
    ) -> Option<TableId> {
        self.tables.get(table.0).and_then(|table| table.parent)
    }

    /// The outermost table enclosing `table`, or `table` itself at the top
    /// level.
    pub(crate) fn top(
        &self,
        mut table: TableId,
    ) -> TableId {
        while let Some(parent) = self.parent(table) {
            table = parent;
        }
        table
    }

    /// The innermost table, from the current one outwards, that defines
    /// `name`.
    pub(crate) fn owner(
        &self,
        name: &str,
    ) -> Option<TableId> {
        self.owner_from(self.current, name)
    }

    /// The innermost table, from `start` outwards, that defines `name`.
    pub(crate) fn owner_from(
        &self,
        start: TableId,
        name: &str,
    ) -> Option<TableId> {
        let mut table = Some(start);
        while let Some(id) = table {
            let held = self.tables.get(id.0)?;
            if held.entries.contains_key(name) {
                return Some(id);
            }
            table = held.parent;
        }
        None
    }

    /// The entry `table` holds for `name`.
    pub(crate) fn get(
        &self,
        table: TableId,
        name: &str,
    ) -> Option<&Entry> {
        self.tables.get(table.0)?.entries.get(name)
    }

    /// The entry the innermost table defining `name`, from the current one
    /// outwards, holds for it.
    pub(crate) fn lookup(
        &self,
        name: &str,
    ) -> Option<&Entry> {
        self.get(self.owner(name)?, name)
    }

    /// Sets the entry `table` holds for `name`, replacing any earlier one.
    pub(crate) fn set(
        &mut self,
        table: TableId,
        name: &str,
        entry: Entry,
    ) {
        if let Some(table) = self.tables.get_mut(table.0) {
            table.entries.insert(name.into(), entry);
        }
    }

    /// Removes `name` from the current table only, and returns whether it
    /// was there.
    pub(crate) fn remove(
        &mut self,
        name: &str,
    ) -> bool {
        self.tables
            .get_mut(self.current.0)
            .is_some_and(|table| table.entries.remove(name).is_some())
    }

    /// The macro `name` names, with the table its body's table nests in:
    /// the current one for a plain name; for a dotted name `a.b.m`, the
    /// namespace `a.b`, whose macro `m` is.
    ///
    /// A plain name is looked up from the current table outwards, through
    /// the macro tables only: a namespace's macros fall back to no other
    /// table. In a dotted name, the first namespace is looked up the same
    /// way, each later one and the macro only in the namespace before it.
    /// `None` when a segment names nothing, or names a macro where a
    /// namespace is expected, or a namespace where a macro is.
    pub(crate) fn find_macro(
        &self,
        name: &str,
    ) -> Option<(Rc<Macro>, TableId)> {
        let Some((path, last)) = name.rsplit_once('.') else {
            let Found::Macro(found) = self.find(self.current, name, true)? else {
                return None;
            };
            return Some((found, self.current));
        };
        let mut segments = path.split('.');
        let first = segments.next()?;
        let Found::Namespace(mut namespace) = self.find(self.current, first, true)? else {
            return None;
        };
        for segment in segments {
            let Found::Namespace(inner) = self.find(namespace, segment, false)? else {
                return None;
            };
            namespace = inner;
        }
        match self.find(namespace, last, false)? {
            Found::Macro(found) => Some((found, namespace)),
            Found::Namespace(_) => None,
        }
    }

    /// The macro or namespace `name` as the innermost table defining it,
    /// from `start` outwards through the macro tables when `outwards`,
    /// holds it, else as `start` alone holds it.
    fn find(
        &self,
        start: TableId,
        name: &str,
        outwards: bool,
    ) -> Option<Found> {
        let mut table = Some(start);
        while let Some(id) = table {
            let held = self.tables.get(id.0)?;
            if let Some(found) = held.macros.get(name) {
                return Some(Found::Macro(Rc::clone(found)));
            }
            if let Some(Entry::Namespace(namespace)) = held.entries.get(name) {
                return Some(Found::Namespace(*namespace));
            }
            table = held.macro_parent().filter(|_| outwards);
        }
        None
    }

    /// Whether `table` itself holds the namespace `name`.
    pub(crate) fn holds_namespace(
        &self,
        table: TableId,
        name: &str,
    ) -> bool {
        matches!(self.get(table, name), Some(Entry::Namespace(_)))
    }

    /// Whether `table` itself defines `name` as a property or a macro.
    pub(crate) fn holds_property_or_macro(
        &self,
        table: TableId,
        name: &str,
    ) -> bool {
        self.tables.get(table.0).is_some_and(|held| {
            held.macros.contains_key(name)
                || held
                    .entries
                    .get(name)
                    .is_some_and(|entry| !matches!(entry, Entry::Namespace(_)))
        })
    }

    /// Defines the macro `name` in the current table, replacing any earlier
    /// definition there.
    pub(crate) fn define_macro(
        &mut self,
        name: &str,
        definition: Macro,
    ) {
        if let Some(table) = self.tables.get_mut(self.current.0) {
            table.macros.insert(name.into(), Rc::new(definition));
        }
    }
}

/// Whether `name` can name a property: an ASCII Python identifier (a letter
/// or `_`, then letters, digits and `_`) that is not a Python keyword.
///
/// Python also accepts identifiers with non-ASCII letters, normalised by
/// Unicode rules this crate does not reproduce; they are rejected.
pub(crate) fn is_valid_name(name: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
        "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
        "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return",
        "try", "while", "with", "yield",
    ];
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !KEYWORDS.contains(&name)
}

#[cfg(test)]
mod tests;
