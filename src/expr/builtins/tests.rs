//! Tests of global name lookup.

use super::{Builtin, Module, UPSTREAM_GLOBALS, is_space, lookup};
use crate::expr::{ExprError, Value};

#[test]
fn xacro_is_the_xacro_module_with_its_arg_function() {
    assert_eq!(lookup("xacro"), Ok(Value::Module(Module::Xacro)));
    assert_eq!(
        Module::Xacro.member("arg"),
        Ok(Value::Builtin(Builtin::Arg))
    );
}

#[test]
fn another_upstream_global_is_unsupported() {
    for name in ["max", "math", "pi", "sin", "load_yaml", "inf", "ulp"] {
        assert_eq!(
            lookup(name),
            Err(ExprError::Unsupported {
                construct: format!("name {name}")
            }),
            "{name}"
        );
    }
}

#[test]
fn any_other_name_is_undefined() {
    for name in ["foo", "M_PI", "Max", "fma", "eval"] {
        assert_eq!(
            lookup(name),
            Err(ExprError::UndefinedName { name: name.into() }),
            "{name}"
        );
    }
}

#[test]
fn the_upstream_globals_are_listed_once_each() {
    let mut names = UPSTREAM_GLOBALS.to_vec();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), UPSTREAM_GLOBALS.len());
    // 21 direct and deprecated globals and modules, 61 `math` members.
    assert_eq!(UPSTREAM_GLOBALS.len(), 21 + 61);
}

#[test]
fn len_and_dict_are_functions() {
    assert_eq!(lookup("len"), Ok(Value::Builtin(Builtin::Len)));
    assert_eq!(lookup("dict"), Ok(Value::Builtin(Builtin::Dict)));
    for name in ["list", "bool", "map", "min", "max", "sorted", "range"] {
        assert_eq!(
            lookup(name),
            Err(ExprError::Unsupported {
                construct: format!("name {name}")
            }),
            "{name}"
        );
    }
}

#[test]
fn python_whitespace_includes_the_information_separators() {
    for c in [
        ' ', '\t', '\n', '\x0b', '\x0c', '\r', '\x1c', '\x1f', '\u{85}', '\u{a0}', '\u{3000}',
    ] {
        assert!(is_space(c), "{c:?}");
    }
    for c in ['a', '\x00', '\x1b', '\u{200b}', '\u{180e}'] {
        assert!(!is_space(c), "{c:?}");
    }
}
