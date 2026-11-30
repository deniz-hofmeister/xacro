//! Tests of the symbol tables and of property name validation.

use super::{Entry, Scopes, Table, TableId, is_valid_name};
use crate::expr::Value;
use std::collections::BTreeMap;

/// Adds a table nested in `parent` and returns it.
fn nest(
    scopes: &mut Scopes,
    parent: TableId,
) -> TableId {
    scopes.tables.push(Table {
        parent: Some(parent),
        entries: BTreeMap::new(),
    });
    TableId(scopes.tables.len() - 1)
}

fn int(n: i64) -> Entry {
    Entry::Value(Value::Int(n))
}

#[test]
fn a_new_expansion_has_one_current_top_level_table() {
    let scopes = Scopes::new();
    let top = scopes.current();
    assert_eq!(scopes.parent(top), None);
    assert_eq!(scopes.top(top), top);
    assert_eq!(scopes.owner("a"), None);
}

#[test]
fn lookup_finds_the_innermost_definition_from_the_current_table() {
    let mut scopes = Scopes::new();
    let top = scopes.current();
    let middle = nest(&mut scopes, top);
    let inner = nest(&mut scopes, middle);
    scopes.set(top, "a", int(1));
    scopes.set(middle, "a", int(2));
    scopes.set(top, "b", int(3));
    assert_eq!(scopes.set_current(inner), top);
    assert_eq!(scopes.owner("a"), Some(middle));
    assert_eq!(scopes.owner("b"), Some(top));
    assert_eq!(scopes.owner("c"), None);
    assert_eq!(scopes.get(middle, "a"), Some(&int(2)));
    assert_eq!(scopes.get(inner, "a"), None);
    scopes.set_current(top);
    assert_eq!(scopes.owner("a"), Some(top));
}

#[test]
fn parent_and_top_follow_the_nesting() {
    let mut scopes = Scopes::new();
    let top = scopes.current();
    let middle = nest(&mut scopes, top);
    let inner = nest(&mut scopes, middle);
    assert_eq!(scopes.parent(inner), Some(middle));
    assert_eq!(scopes.parent(middle), Some(top));
    assert_eq!(scopes.top(inner), top);
}

#[test]
fn setting_replaces_the_entry_in_that_table_only() {
    let mut scopes = Scopes::new();
    let top = scopes.current();
    let inner = nest(&mut scopes, top);
    scopes.set(top, "a", Entry::Lazy("${b}".into()));
    scopes.set(inner, "a", int(1));
    scopes.set(top, "a", int(2));
    assert_eq!(scopes.get(top, "a"), Some(&int(2)));
    assert_eq!(scopes.get(inner, "a"), Some(&int(1)));
}

#[test]
fn removal_affects_only_the_current_table() {
    let mut scopes = Scopes::new();
    let top = scopes.current();
    let inner = nest(&mut scopes, top);
    scopes.set(top, "a", int(1));
    scopes.set_current(inner);
    assert!(!scopes.remove("a"));
    assert_eq!(scopes.owner("a"), Some(top));
    scopes.set(inner, "a", int(2));
    assert!(scopes.remove("a"));
    assert_eq!(scopes.owner("a"), Some(top));
}

#[test]
fn valid_names_are_ascii_identifiers_that_are_not_keywords() {
    for name in [
        "a",
        "_",
        "_valid_name_123",
        "A1",
        "match",
        "case",
        "type",
        "print",
        "none",
    ] {
        assert!(is_valid_name(name), "{name}");
    }
    for name in [
        "", "1a", "a-b", "a.b", "a b", " a", "a ", "π", "naïve", "ａ", "None", "True", "False",
        "pass", "lambda", "async", "await", "nonlocal", "yield",
    ] {
        assert!(!is_valid_name(name), "{name:?}");
    }
}
