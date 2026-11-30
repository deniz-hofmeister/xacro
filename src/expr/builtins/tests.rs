//! Tests of global name lookup.

use super::{UPSTREAM_GLOBALS, lookup};
use crate::expr::ExprError;

#[test]
fn an_upstream_global_is_unsupported() {
    for name in [
        "max",
        "math",
        "xacro",
        "pi",
        "sin",
        "load_yaml",
        "inf",
        "ulp",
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
