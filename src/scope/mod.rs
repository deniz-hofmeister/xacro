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

/// One scope's definitions and the scope it is nested in.
#[derive(Debug)]
struct Table {
    /// The enclosing table; `None` for the document's top-level table.
    parent: Option<TableId>,
    /// The properties and blocks by name.
    entries: BTreeMap<String, Entry>,
    /// The macros by name.
    macros: BTreeMap<String, Rc<Macro>>,
}

impl Table {
    /// An empty table nested in `parent`.
    fn new(parent: Option<TableId>) -> Self {
        Self {
            parent,
            entries: BTreeMap::new(),
            macros: BTreeMap::new(),
        }
    }
}

/// Every symbol table of one expansion, and the one expansion is in.
///
/// Tables form a stack: [`unnest`](Self::unnest) frees the newest ones, and
/// a [`TableId`] stays valid until then.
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
            tables: vec![Table::new(None)],
            current: TableId(0),
        }
    }

    /// Adds an empty table nested in `parent` and returns it.
    pub(crate) fn nest(
        &mut self,
        parent: TableId,
    ) -> TableId {
        self.tables.push(Table::new(Some(parent)));
        TableId(self.tables.len() - 1)
    }

    /// Frees `table` and every table added after it; the top-level table is
    /// never freed.
    pub(crate) fn unnest(
        &mut self,
        table: TableId,
    ) {
        self.tables.truncate(table.0.max(1));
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
        let mut table = Some(self.current);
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

    /// The macro `name` as the innermost table defining it, from the
    /// current one outwards, holds it.
    pub(crate) fn find_macro(
        &self,
        name: &str,
    ) -> Option<Rc<Macro>> {
        let mut table = Some(self.current);
        while let Some(id) = table {
            let held = self.tables.get(id.0)?;
            if let Some(found) = held.macros.get(name) {
                return Some(Rc::clone(found));
            }
            table = held.parent;
        }
        None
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
