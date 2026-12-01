//! The parameter list of a macro definition (`params="a b:=1 *c"`).

use crate::{ExpandError, scope::is_valid_name};
use std::collections::BTreeSet;

/// One declared macro parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Param {
    /// The parameter name, without the `*` or `**` of a block parameter.
    pub(crate) name: String,
    /// How a call binds the parameter.
    pub(crate) kind: Kind,
}

/// How a call binds a parameter that its attributes do not set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The call must set it.
    Required,
    /// The text to evaluate in the caller's scope.
    Default(String),
    /// The caller's property of the same name (`^`); else the text to
    /// evaluate in the caller's scope (`^|text`), if any.
    Forward(Option<String>),
    /// The next element child of the call, inserted as an element (`*name`).
    Block,
    /// The next element child of the call, whose children are inserted
    /// (`**name`).
    MultiBlock,
}

impl Param {
    /// The key the parameter is bound under in the macro's table: the name,
    /// prefixed with `*` or `**` for a block parameter.
    #[must_use]
    pub(crate) fn key(&self) -> String {
        match self.kind {
            Kind::Block => format!("*{}", self.name),
            Kind::MultiBlock => format!("**{}", self.name),
            Kind::Required | Kind::Default(_) | Kind::Forward(_) => self.name.clone(),
        }
    }

    /// Whether the parameter takes an element child of the call.
    #[must_use]
    pub(crate) fn is_block(&self) -> bool {
        matches!(self.kind, Kind::Block | Kind::MultiBlock)
    }
}

/// Whether `c` is XML whitespace.
fn is_xml_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Parses the `params` attribute `text` of the macro `macro_name`.
///
/// Parameters are separated by XML whitespace (space, tab, line feed,
/// carriage return) outside a quoted default, a `${…}` and a `$(…)`; empty
/// or whitespace-only text declares none. Each one is `name` (required),
/// `name:=default` or `name=default`, `name:=^` (forward the caller's
/// property), `name:=^|default` or `name:=^default` (forward, else the
/// default; an empty default forwards only), `*name` (block) or `**name`
/// (block whose children are inserted). A default concatenates pieces up to
/// the next whitespace outside them: `'…'` and `"…"` with their quotes kept,
/// `${…}` up to the first `}`, `$(…)` up to the first `)`, and any other
/// character. A quoted piece ends at its first matching quote, so a default
/// cannot contain its own quote character: `'''` and `'it's'` leave a quote
/// open.
///
/// # Errors
///
/// - [`ExpandError::InvalidParameterName`] for a name that is not an ASCII
///   Python identifier or is a keyword, and for a default with an
///   unterminated quote, `${` or `$(`, carrying the whole specification;
/// - [`ExpandError::BlockParameterDefault`] for a block parameter with a
///   default;
/// - [`ExpandError::EmptyDefault`] for `name:=` or `name=` with nothing
///   after it;
/// - [`ExpandError::DuplicateParameter`] for a name declared twice, a block
///   parameter declared as both `*name` and `**name` included.
pub(crate) fn parse(
    macro_name: &str,
    text: &str,
) -> Result<Vec<Param>, ExpandError> {
    let mut params = Vec::new();
    let mut declared = BTreeSet::new();
    let mut rest = text.trim_start_matches(is_xml_space);
    while !rest.is_empty() {
        let (param, after) = parse_one(macro_name, rest)?;
        if !declared.insert((param.is_block(), param.name.clone())) {
            return Err(ExpandError::DuplicateParameter {
                macro_name: macro_name.into(),
                param: param.name,
            });
        }
        params.push(param);
        rest = after.trim_start_matches(is_xml_space);
    }
    Ok(params)
}

/// Parses the parameter at the start of `text`, which starts with no
/// whitespace, and returns it with the text after it.
fn parse_one<'a>(
    macro_name: &str,
    text: &'a str,
) -> Result<(Param, &'a str), ExpandError> {
    let invalid = |spec: &str| ExpandError::InvalidParameterName {
        macro_name: macro_name.into(),
        param: spec.into(),
    };
    let head_end = text
        .find(|c: char| c == '=' || is_xml_space(c))
        .unwrap_or(text.len());
    let (head, tail) = text.split_at(head_end);
    let (name, default) = match tail.strip_prefix('=') {
        Some(value) => {
            let name = head.strip_suffix(':').unwrap_or(head);
            let len = default_len(value).ok_or_else(|| invalid(text))?;
            let (default, after) = value.split_at(len);
            (name, Some((default, after)))
        }
        None => (head, None),
    };
    let after = default.map_or(tail, |(_, after)| after);
    let spec = text.get(..text.len() - after.len()).unwrap_or(text);
    let (bare, block) = if let Some(bare) = name.strip_prefix("**") {
        (bare, Some(Kind::MultiBlock))
    } else if let Some(bare) = name.strip_prefix('*') {
        (bare, Some(Kind::Block))
    } else {
        (name, None)
    };
    if !is_valid_name(bare) {
        return Err(invalid(spec));
    }
    let kind = match (block, default) {
        (Some(_), Some(_)) => {
            return Err(ExpandError::BlockParameterDefault {
                macro_name: macro_name.into(),
                param: bare.into(),
            });
        }
        (Some(kind), None) => kind,
        (None, None) => Kind::Required,
        (None, Some((default, _))) => match default.strip_prefix('^') {
            Some(fallback) => {
                let fallback = fallback.strip_prefix('|').unwrap_or(fallback);
                Kind::Forward((!fallback.is_empty()).then(|| fallback.into()))
            }
            None if default.is_empty() => {
                return Err(ExpandError::EmptyDefault {
                    macro_name: macro_name.into(),
                    param: bare.into(),
                });
            }
            None => Kind::Default(default.into()),
        },
    };
    let param = Param {
        name: bare.into(),
        kind,
    };
    Ok((param, after))
}

/// The length of the default at the start of `text`: up to the first
/// whitespace outside a quoted piece, a `${…}` and a `$(…)`; `None` when one
/// of those is unterminated.
fn default_len(text: &str) -> Option<usize> {
    let mut at = 0;
    while let Some(rest) = text.get(at..) {
        let piece = if rest.starts_with(['\'', '"']) {
            let quote = rest.get(..1)?;
            1 + rest.get(1..)?.find(quote)? + 1
        } else if rest.starts_with("${") {
            rest.find('}')? + 1
        } else if rest.starts_with("$(") {
            rest.find(')')? + 1
        } else {
            match rest.chars().next() {
                Some(c) if !is_xml_space(c) => c.len_utf8(),
                _ => break,
            }
        };
        at += piece;
    }
    Some(at)
}

#[cfg(test)]
mod tests;
