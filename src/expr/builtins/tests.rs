//! Tests of global name lookup.

use super::{Builtin, Module, UPSTREAM_GLOBALS, is_space, lookup};
use crate::expr::{ExprError, Finite, Value, math::Function};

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
    for name in [
        "max",
        "load_yaml",
        "inf",
        "nan",
        "list",
        "bool",
        "map",
        "min",
        "sorted",
        "range",
    ] {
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
fn every_math_member_but_inf_and_nan_resolves_as_a_bare_name_and_in_math() {
    let members = &UPSTREAM_GLOBALS[21..];
    for name in members {
        let bare = lookup(name);
        let qualified = Module::Math.member(name);
        if matches!(*name, "inf" | "nan") {
            assert!(bare.is_err() && qualified.is_err(), "{name}");
        } else {
            assert!(bare.is_ok(), "{name}: {bare:?}");
            assert_eq!(bare, qualified, "{name}");
        }
    }
    assert_eq!(
        Module::Math.member("fma"),
        Err(ExprError::Unsupported {
            construct: "name math.fma".into()
        })
    );
}

#[test]
fn the_math_constants_are_the_std_constants() {
    let float = |x: f64| Ok(Value::Float(Finite::new(x).unwrap()));
    assert_eq!(lookup("pi"), float(std::f64::consts::PI));
    assert_eq!(lookup("e"), float(std::f64::consts::E));
    assert_eq!(Module::Math.member("tau"), float(std::f64::consts::TAU));
    assert_eq!(
        lookup("sin"),
        Ok(Value::Builtin(Builtin::Math(Function::Sin)))
    );
}

#[test]
fn the_conversion_functions_are_global_and_partly_in_python() {
    assert_eq!(lookup("len"), Ok(Value::Builtin(Builtin::Len)));
    assert_eq!(lookup("dict"), Ok(Value::Builtin(Builtin::Dict)));
    assert_eq!(lookup("str"), Ok(Value::Builtin(Builtin::Str)));
    assert_eq!(lookup("int"), Ok(Value::Builtin(Builtin::Int)));
    assert_eq!(lookup("float"), Ok(Value::Builtin(Builtin::Float)));
    assert_eq!(lookup("round"), Ok(Value::Builtin(Builtin::Round)));
    assert_eq!(lookup("python"), Ok(Value::Module(Module::Python)));
    assert_eq!(
        Module::Python.member("str"),
        Ok(Value::Builtin(Builtin::Str))
    );
    assert_eq!(
        Module::Python.member("int"),
        Ok(Value::Builtin(Builtin::Int))
    );
    assert_eq!(
        Module::Python.member("ord"),
        Ok(Value::Builtin(Builtin::Ord))
    );
    for name in ["float", "len", "zip", "sum", "abs", "nonexistent"] {
        assert_eq!(
            Module::Python.member(name),
            Err(ExprError::Unsupported {
                construct: format!("name python.{name}")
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
