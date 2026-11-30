//! Symbol tables: the properties each scope defines, evaluated lazily.

use crate::expr::Value;
use std::{collections::BTreeMap, rc::Rc};

/// Handle of a table in its [`Scopes`] arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TableId(usize);

/// What a table holds for a property name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Entry {
    /// Text to evaluate at first use, in the table that holds it.
    Lazy(Rc<str>),
    /// Lazy text whose evaluation is in progress; meeting it again is a
    /// cycle.
    Resolving,
    /// An evaluated value.
    Value(Value),
}

/// One scope's properties and the scope it is nested in.
#[derive(Debug)]
struct Table {
    /// The enclosing table; `None` for the document's top-level table.
    parent: Option<TableId>,
    /// The properties by name.
    entries: BTreeMap<String, Entry>,
}

/// Every symbol table of one expansion, and the one expansion is in.
///
/// Tables are never freed during an expansion, so a [`TableId`] stays
/// valid.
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
            tables: vec![Table {
                parent: None,
                entries: BTreeMap::new(),
            }],
            current: TableId(0),
        }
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
