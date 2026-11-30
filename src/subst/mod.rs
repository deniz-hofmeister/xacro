//! The `$(…)` substitution commands.

use crate::{ExpandError, XacroOptions, engine::ArgState, path};
use std::{collections::BTreeMap, path::Path};

/// Substitutes the body of one `$(…)`, already evaluated.
///
/// `cwd` alone (no surrounding whitespace) is `base_dir`, lexically
/// normalised. Otherwise the body splits at whitespace into a command and
/// its arguments: `arg NAME` is the argument's value and marks it used,
/// `find PKG` is the package directory's text, and `env` / `optenv` read the
/// environment, which the options do not provide.
///
/// # Errors
///
/// - [`ExpandError::InvalidSubstitution`] for an empty or whitespace-only
///   body, a body containing `$`, `(` or `)`, a substituted value containing
///   `$(`, and a wrong number of arguments;
/// - [`ExpandError::CwdUnavailable`] for `cwd` without `base_dir`, and
///   [`ExpandError::NonUtf8Path`] when `base_dir` is not valid UTF-8;
/// - [`ExpandError::UndefinedArg`], [`ExpandError::UndefinedPackage`] for a
///   name with no value;
/// - [`ExpandError::EnvironmentNotProvided`] for `env` and `optenv`;
/// - [`ExpandError::UnsupportedSubstitution`] for `dirname` and `eval`, and
///   [`ExpandError::UnknownSubstitution`] for any other command.
pub(crate) fn substitute(
    body: &str,
    args: &mut BTreeMap<String, ArgState>,
    options: &XacroOptions,
    base_dir: Option<&Path>,
) -> Result<String, ExpandError> {
    let invalid = || ExpandError::InvalidSubstitution { text: body.into() };
    if body.contains(['$', '(', ')']) {
        return Err(invalid());
    }
    if body == "cwd" {
        let base_dir = base_dir.ok_or(ExpandError::CwdUnavailable)?;
        let normalised = path::normalise(base_dir);
        return match normalised.to_str() {
            Some(text) => Ok(text.into()),
            None => Err(ExpandError::NonUtf8Path { path: normalised }),
        };
    }
    let mut words = body.split_whitespace();
    let command = words.next().ok_or_else(invalid)?;
    let arguments: Vec<&str> = words.collect();
    let value = match (command, arguments.as_slice()) {
        ("arg", [name]) => {
            let state = args
                .get_mut(*name)
                .ok_or_else(|| ExpandError::UndefinedArg {
                    name: (*name).into(),
                })?;
            state.used = true;
            state.value.clone()
        }
        ("find", [name]) => options
            .package(name)
            .ok_or_else(|| ExpandError::UndefinedPackage {
                name: (*name).into(),
            })?
            .into(),
        ("env", [_]) | ("optenv", [_, ..]) => return Err(ExpandError::EnvironmentNotProvided),
        ("arg" | "find" | "env" | "optenv", _) => return Err(invalid()),
        ("dirname" | "eval", _) => {
            return Err(ExpandError::UnsupportedSubstitution {
                command: command.into(),
            });
        }
        _ => {
            return Err(ExpandError::UnknownSubstitution {
                command: command.into(),
            });
        }
    };
    if value.contains("$(") {
        return Err(invalid());
    }
    Ok(value)
}

#[cfg(test)]
mod tests;
