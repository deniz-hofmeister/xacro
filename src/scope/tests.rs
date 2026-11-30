//! Tests of the symbol tables and of property name validation.

use super::{Entry, Macro, Scopes, is_valid_name};
use crate::{
    dom::read::{Declared, parse},
    expr::Value,
};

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
    let middle = scopes.nest(top);
    let inner = scopes.nest(middle);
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
    let middle = scopes.nest(top);
    let inner = scopes.nest(middle);
    assert_eq!(scopes.parent(inner), Some(middle));
    assert_eq!(scopes.parent(middle), Some(top));
    assert_eq!(scopes.top(inner), top);
}

#[test]
fn setting_replaces_the_entry_in_that_table_only() {
    let mut scopes = Scopes::new();
    let top = scopes.current();
    let inner = scopes.nest(top);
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
    let inner = scopes.nest(top);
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

#[test]
fn nested_tables_start_empty_and_see_their_parents() {
    let mut scopes = Scopes::new();
    let top = scopes.current();
    scopes.set(top, "a", int(1));
    let inner = scopes.nest(top);
    assert_eq!(scopes.get(inner, "a"), None);
    scopes.set_current(inner);
    assert_eq!(scopes.lookup("a"), Some(&int(1)));
    assert_eq!(scopes.lookup("b"), None);
}

#[test]
fn macros_are_found_from_the_current_table_outwards_and_replaced_per_table() {
    let doc = parse(b"<a><b/><c/></a>", Declared::Utf8Only).unwrap();
    let [b, c] = doc.children(doc.root()).try_into().unwrap();
    let definition = |body| Macro::new(body, Vec::new(), None);
    let mut scopes = Scopes::new();
    let top = scopes.current();
    scopes.define_macro("m", definition(b));
    let inner = scopes.nest(top);
    scopes.set_current(inner);
    assert_eq!(scopes.find_macro("m").map(|(found, _)| found.body), Some(b));
    scopes.define_macro("m", definition(c));
    assert_eq!(scopes.find_macro("m").map(|(found, _)| found.body), Some(c));
    assert!(scopes.find_macro("n").is_none());
    scopes.set_current(top);
    assert_eq!(scopes.find_macro("m").map(|(found, _)| found.body), Some(b));
}

#[test]
fn unnesting_frees_the_table_and_those_added_after_it() {
    let mut scopes = Scopes::new();
    let top = scopes.current();
    let middle = scopes.nest(top);
    let inner = scopes.nest(middle);
    scopes.set(middle, "a", int(1));
    scopes.set(inner, "b", int(2));
    scopes.unnest(middle);
    assert_eq!(scopes.get(middle, "a"), None);
    assert_eq!(scopes.get(inner, "b"), None);
    assert_eq!(scopes.nest(top), middle);
    scopes.unnest(top);
    scopes.set(top, "c", int(3));
    assert_eq!(scopes.get(top, "c"), Some(&int(3)));
}

#[test]
fn a_macro_takes_values_for_its_parameters_other_than_blocks() {
    let doc = parse(b"<a/>", Declared::Utf8Only).unwrap();
    let params = crate::params::parse("m", "a b:=1 *c **d").unwrap();
    let definition = Macro::new(doc.root(), params, None);
    for name in ["a", "b"] {
        assert!(definition.takes_value(name), "{name}");
    }
    for name in ["c", "d", "e"] {
        assert!(!definition.takes_value(name), "{name}");
    }
}

#[test]
fn a_namespace_falls_back_to_its_parent_for_properties_only() {
    let doc = parse(b"<a><b/></a>", Declared::Utf8Only).unwrap();
    let [b] = doc.children(doc.root()).try_into().unwrap();
    let mut scopes = Scopes::new();
    let top = scopes.current();
    scopes.set(top, "p", int(1));
    scopes.define_macro("m", Macro::new(b, Vec::new(), None));
    let namespace = scopes.add_namespace(top, "n");
    assert!(scopes.is_namespace(namespace));
    assert!(!scopes.is_namespace(top));
    assert_eq!(scopes.get(top, "n"), Some(&Entry::Namespace(namespace)));
    assert_eq!(scopes.owner_from(namespace, "p"), Some(top));
    scopes.set_current(namespace);
    assert!(scopes.find_macro("m").is_none());
    scopes.define_macro("inner", Macro::new(b, Vec::new(), None));
    scopes.set_current(top);
    assert_eq!(
        scopes
            .find_macro("n.inner")
            .map(|(found, table)| (found.body, table)),
        Some((b, namespace))
    );
    assert!(scopes.find_macro("n.m").is_none());
    assert!(scopes.find_macro("n").is_none());
    assert!(scopes.find_macro("m.x").is_none());
    assert!(scopes.holds_namespace(top, "n"));
    assert!(!scopes.holds_property_or_macro(top, "n"));
    assert!(scopes.holds_property_or_macro(top, "p"));
    assert!(scopes.holds_property_or_macro(top, "m"));
}

#[test]
fn unnesting_keeps_tables_when_a_namespace_is_among_them() {
    let mut scopes = Scopes::new();
    let top = scopes.current();
    let call = scopes.nest(top);
    let namespace = scopes.add_namespace(call, "n");
    scopes.set(namespace, "a", int(1));
    scopes.unnest(call);
    assert_eq!(scopes.get(namespace, "a"), Some(&int(1)));
    assert_eq!(scopes.parent(namespace), Some(call));
}
