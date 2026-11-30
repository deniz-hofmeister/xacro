//! Tests of the substitution commands, one group per scope-table row.

use super::substitute;
use crate::{ExpandError, XacroOptions, engine::ArgState};
use std::{collections::BTreeMap, path::Path};

fn args(pairs: &[(&str, &str)]) -> BTreeMap<String, ArgState> {
    pairs
        .iter()
        .map(|&(name, value)| {
            let state = ArgState {
                value: value.into(),
                used: false,
            };
            (name.into(), state)
        })
        .collect()
}

fn options() -> XacroOptions {
    let mut options = XacroOptions::without_environment();
    options.insert_package("pkg", "/opt/pkg").unwrap();
    options.insert_package("loop", "/opt/$(find pkg)").unwrap();
    options
}

/// Substitutes `body` with the args `a` (`1`), `paren` (`x)`) and `nested`
/// (`$(arg a)`), the packages of [`options`], and the base directory `/base`.
fn subst(body: &str) -> Result<String, ExpandError> {
    let mut args = args(&[("a", "1"), ("paren", "x)"), ("nested", "$(arg a)")]);
    substitute(body, &mut args, &options(), Some(Path::new("/base")))
}

fn invalid(text: &str) -> Result<String, ExpandError> {
    Err(ExpandError::InvalidSubstitution { text: text.into() })
}

#[test]
fn arg_yields_the_value_and_marks_it_used() {
    let mut args = args(&[("a", "1"), ("b", "2")]);
    let value = substitute("arg a", &mut args, &options(), None);
    assert_eq!(value, Ok("1".into()));
    assert!(args["a"].used);
    assert!(!args["b"].used);
}

#[test]
fn arg_splits_on_any_whitespace() {
    assert_eq!(subst(" arg\t\na \u{a0}"), Ok("1".into()));
}

#[test]
fn arg_takes_exactly_one_argument() {
    assert_eq!(subst("arg"), invalid("arg"));
    assert_eq!(subst("arg a a"), invalid("arg a a"));
}

#[test]
fn an_undefined_arg_is_an_error() {
    assert_eq!(
        subst("arg b"),
        Err(ExpandError::UndefinedArg { name: "b".into() })
    );
}

#[test]
fn find_yields_the_package_directory_text() {
    assert_eq!(subst("find pkg"), Ok("/opt/pkg".into()));
}

#[test]
fn find_of_an_unknown_package_is_an_error() {
    assert_eq!(
        subst("find nope"),
        Err(ExpandError::UndefinedPackage {
            name: "nope".into()
        })
    );
}

#[test]
fn find_takes_exactly_one_argument() {
    assert_eq!(subst("find"), invalid("find"));
    assert_eq!(subst("find pkg pkg"), invalid("find pkg pkg"));
}

#[test]
fn env_and_optenv_need_an_environment() {
    for body in ["env HOME", "optenv HOME", "optenv HOME default words"] {
        assert_eq!(
            subst(body),
            Err(ExpandError::EnvironmentNotProvided),
            "{body}"
        );
    }
}

#[test]
fn env_and_optenv_check_their_arity() {
    for body in ["env", "env A B", "optenv"] {
        assert_eq!(subst(body), invalid(body));
    }
}

/// Substitutes `body` with the environment `HOME` (`/home/r`), `EMPTY`
/// (empty) and `LOOP` (`$(env HOME)`).
fn subst_env(body: &str) -> Result<String, ExpandError> {
    let options = XacroOptions::with_environment([
        ("HOME", "/home/r"),
        ("EMPTY", ""),
        ("LOOP", "$(env HOME)"),
    ]);
    substitute(body, &mut args(&[]), &options, None)
}

#[test]
fn env_yields_the_value_of_the_provided_variable() {
    assert_eq!(subst_env("env HOME"), Ok("/home/r".into()));
    assert_eq!(subst_env(" env\tEMPTY "), Ok(String::new()));
}

#[test]
fn env_of_a_variable_the_environment_lacks_is_an_error() {
    assert_eq!(
        subst_env("env PATH"),
        Err(ExpandError::UndefinedEnv {
            name: "PATH".into()
        })
    );
    // Names are case-sensitive.
    assert_eq!(
        subst_env("env home"),
        Err(ExpandError::UndefinedEnv {
            name: "home".into()
        })
    );
}

#[test]
fn optenv_yields_the_variable_when_provided() {
    assert_eq!(subst_env("optenv HOME"), Ok("/home/r".into()));
    assert_eq!(subst_env("optenv HOME fallback"), Ok("/home/r".into()));
    assert_eq!(subst_env("optenv EMPTY fallback"), Ok(String::new()));
}

#[test]
fn optenv_joins_its_default_words_with_single_spaces() {
    assert_eq!(subst_env("optenv PATH"), Ok(String::new()));
    assert_eq!(subst_env("optenv PATH a"), Ok("a".into()));
    assert_eq!(subst_env("optenv PATH  a\t b\n\nc "), Ok("a b c".into()));
}

#[test]
fn env_and_optenv_check_their_arity_with_an_environment() {
    for body in ["env", "env HOME HOME", "optenv"] {
        assert_eq!(subst_env(body), invalid(body));
    }
}

#[test]
fn an_environment_value_containing_a_substitution_is_an_error() {
    for body in ["env LOOP", "optenv LOOP"] {
        assert_eq!(subst_env(body), invalid(body), "{body}");
    }
}

#[test]
fn env_and_optenv_do_not_read_arguments_or_packages() {
    assert_eq!(subst("optenv a"), Err(ExpandError::EnvironmentNotProvided));
    assert_eq!(
        subst_env("env pkg"),
        Err(ExpandError::UndefinedEnv { name: "pkg".into() })
    );
}

#[test]
fn cwd_is_the_normalised_base_directory() {
    let mut args = args(&[]);
    let base = Path::new("/a/./b//c/../d/");
    assert_eq!(
        substitute("cwd", &mut args, &options(), Some(base)),
        Ok("/a/b/d".into())
    );
}

#[test]
fn cwd_with_surrounding_whitespace_is_an_unknown_command() {
    assert_eq!(
        subst(" cwd"),
        Err(ExpandError::UnknownSubstitution {
            command: "cwd".into()
        })
    );
}

#[test]
fn cwd_without_a_base_directory_is_unavailable() {
    let mut args = args(&[]);
    assert_eq!(
        substitute("cwd", &mut args, &options(), None),
        Err(ExpandError::CwdUnavailable)
    );
}

#[cfg(unix)]
#[test]
fn cwd_of_a_non_utf8_base_directory_is_an_error() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let base = Path::new(OsStr::from_bytes(b"/a/\xff"));
    let mut args = args(&[]);
    assert_eq!(
        substitute("cwd", &mut args, &options(), Some(base)),
        Err(ExpandError::NonUtf8Path { path: base.into() })
    );
}

#[test]
fn dirname_and_eval_are_unsupported() {
    for (body, command) in [("dirname", "dirname"), ("eval 1 + 2", "eval")] {
        assert_eq!(
            subst(body),
            Err(ExpandError::UnsupportedSubstitution {
                command: command.into()
            })
        );
    }
}

#[test]
fn other_commands_are_unknown() {
    for (body, command) in [("anon x", "anon"), ("Arg a", "Arg"), ("foo", "foo")] {
        assert_eq!(
            subst(body),
            Err(ExpandError::UnknownSubstitution {
                command: command.into()
            })
        );
    }
}

#[test]
fn an_empty_body_is_invalid() {
    assert_eq!(subst(""), invalid(""));
    assert_eq!(subst(" \t"), invalid(" \t"));
}

#[test]
fn a_body_containing_substitution_syntax_is_invalid() {
    for body in ["arg $(a", "arg a)", "arg $a", "arg (a"] {
        assert_eq!(subst(body), invalid(body));
    }
}

#[test]
fn a_substituted_value_containing_a_substitution_is_invalid() {
    assert_eq!(subst("arg nested"), invalid("arg nested"));
    assert_eq!(subst("find loop"), invalid("find loop"));
}

#[test]
fn a_closing_parenthesis_in_a_substituted_value_stays() {
    assert_eq!(subst("arg paren"), Ok("x)".into()));
}
