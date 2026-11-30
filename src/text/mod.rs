//! The `$` lexer and the evaluation of text containing `${…}` and `$(…)`.

use crate::{
    ExpandError,
    engine::Ctx,
    expr::{self, Env, MAX_STRING_BYTES, Value},
    subst,
};

/// One piece of text as the lexer splits it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    /// Literal text.
    Text(&'a str),
    /// The source between `${` and `}`.
    Expr(&'a str),
    /// The text between `$(` and `)`.
    Extension(&'a str),
    /// Two or more `$` followed by `{` or `(`, with one `$` dropped.
    Escaped(&'a str),
}

/// Splits `text` into tokens.
///
/// At each position the first rule that applies wins:
/// - two or more `$` followed by `{` or `(` are an escape that drops one `$`
///   (`$${` is literal `${`, `$$${` is literal `$${`);
/// - `${` up to the first `}` is an expression;
/// - `$(` up to the first `)` is a substitution;
/// - a run of characters other than `$`, a `$` followed by a run of
///   characters other than `{`, `(` and `$`, or a `$` that ends the text is
///   literal text.
///
/// # Errors
///
/// [`ExpandError::InvalidExpression`] when no rule applies, as for `a$$b`,
/// a trailing `$$`, `a${` or `$(b`.
pub(crate) fn lex(text: &str) -> Result<Vec<Token<'_>>, ExpandError> {
    let invalid = || ExpandError::InvalidExpression { text: text.into() };
    let mut tokens = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let dollars = rest.len() - rest.trim_start_matches('$').len();
        let after = rest.get(dollars..).unwrap_or_default();
        let (token, len) = if dollars >= 2 && after.starts_with(['{', '(']) {
            (
                Token::Escaped(rest.get(1..=dollars).unwrap_or_default()),
                dollars + 1,
            )
        } else if let Some(body) = rest.strip_prefix("${") {
            let end = body.find('}').ok_or_else(invalid)?;
            (Token::Expr(body.get(..end).unwrap_or_default()), end + 3)
        } else if let Some(body) = rest.strip_prefix("$(") {
            let end = body.find(')').ok_or_else(invalid)?;
            (
                Token::Extension(body.get(..end).unwrap_or_default()),
                end + 3,
            )
        } else if dollars == 0 {
            let end = rest.find('$').unwrap_or(rest.len());
            (Token::Text(rest.get(..end).unwrap_or_default()), end)
        } else if dollars == 1 {
            let end = after.find(['{', '(', '$']).unwrap_or(after.len());
            (Token::Text(rest.get(..=end).unwrap_or_default()), end + 1)
        } else {
            return Err(invalid());
        };
        tokens.push(token);
        rest = rest.get(len..).unwrap_or_default();
    }
    Ok(tokens)
}

/// Evaluates `text`: literal text and escapes are kept, each `${…}` is
/// evaluated after its own source has been evaluated as text (so a `$(…)`
/// inside splices into the source), and each `$(…)` is substituted after
/// its own text has been evaluated.
///
/// Text that is a single token evaluates to that token's value, typed;
/// several tokens are joined as text.
///
/// # Errors
///
/// Lexing errors (see [`lex`]), substitution and expression errors, those
/// of [`eval_string`] for the source of each `${…}` and `$(…)`, and, when
/// tokens are joined, [`ExpandError::NotStringifiable`] for a value without
/// text, naming `text` as the expression, and [`ExpandError::SizeLimit`]
/// for text beyond [`MAX_STRING_BYTES`] or beyond what the expansion may
/// still produce.
pub(crate) fn eval_text(
    ctx: &mut Ctx<'_>,
    text: &str,
) -> Result<Value, ExpandError> {
    // This and the functions it recurses through keep their frames small:
    // a lazy property resolution nests them once per level.
    match lex(text) {
        Ok(tokens) => match tokens.as_slice() {
            [token] => eval_token(ctx, *token),
            tokens => join(ctx, text, tokens),
        },
        Err(error) => Err(error),
    }
}

/// The text of the values of `tokens`, the tokens of `text`, joined.
///
/// # Errors
///
/// Those of [`eval_text`] when tokens are joined.
fn join(
    ctx: &mut Ctx<'_>,
    text: &str,
    tokens: &[Token<'_>],
) -> Result<Value, ExpandError> {
    let mut out = String::new();
    let mut done = Ok(());
    for token in tokens {
        done = join_one(ctx, &mut out, *token, text);
        if done.is_err() {
            break;
        }
    }
    match done {
        Ok(()) => joined(ctx, out),
        Err(error) => Err(error),
    }
}

/// Appends the text of the value of `token`, one of `text`, to `out`.
///
/// # Errors
///
/// Those of [`eval_token`] and [`append`].
fn join_one(
    ctx: &mut Ctx<'_>,
    out: &mut String,
    token: Token<'_>,
    text: &str,
) -> Result<(), ExpandError> {
    match eval_token(ctx, token) {
        Ok(value) => append(out, &value, text),
        Err(error) => Err(error),
    }
}

/// The text `out` joined from tokens, accounted for as produced.
///
/// # Errors
///
/// [`ExpandError::SizeLimit`] beyond what the expansion may still produce.
fn joined(
    ctx: &mut Ctx<'_>,
    out: String,
) -> Result<Value, ExpandError> {
    ctx.produced(out.len())?;
    Ok(Value::Str(out.into()))
}

/// Appends the text of `value`, a token's value in `text`, to `out`.
///
/// # Errors
///
/// [`ExpandError::NotStringifiable`] naming `text` for a value without
/// text, and [`ExpandError::SizeLimit`] when `out` would exceed
/// [`MAX_STRING_BYTES`].
fn append(
    out: &mut String,
    value: &Value,
    text: &str,
) -> Result<(), ExpandError> {
    out.push_str(&expr::text(value).map_err(|error| (error, text))?);
    if out.len() > MAX_STRING_BYTES {
        return Err(ExpandError::SizeLimit {
            limit: MAX_STRING_BYTES,
        });
    }
    Ok(())
}

/// Evaluates `text` as [`eval_text`] does and returns the text of the value.
///
/// # Errors
///
/// Those of [`eval_text`], and [`ExpandError::NotStringifiable`] naming
/// `text` for a value without text.
pub(crate) fn eval_string(
    ctx: &mut Ctx<'_>,
    text: &str,
) -> Result<String, ExpandError> {
    match eval_text(ctx, text) {
        Ok(value) => to_text(&value, text),
        Err(error) => Err(error),
    }
}

/// The text of `value`, the value of `text`.
///
/// # Errors
///
/// [`ExpandError::NotStringifiable`] naming `text` for a value without
/// text.
fn to_text(
    value: &Value,
    text: &str,
) -> Result<String, ExpandError> {
    Ok(expr::text(value).map_err(|error| (error, text))?)
}

/// The value of one token.
fn eval_token(
    ctx: &mut Ctx<'_>,
    token: Token<'_>,
) -> Result<Value, ExpandError> {
    match token {
        Token::Text(piece) | Token::Escaped(piece) => Ok(Value::Str(piece.into())),
        Token::Expr(source) => expression(ctx, source),
        Token::Extension(body) => extension(ctx, body),
    }
}

/// The value of `${source}`: `source` is evaluated as text, checked as
/// [`Ctx::check_default`] does, then evaluated as an expression.
fn expression(
    ctx: &mut Ctx<'_>,
    source: &str,
) -> Result<Value, ExpandError> {
    match eval_string(ctx, source) {
        Ok(source) => match ctx.check_default(&source) {
            Ok(()) => expr::evaluate(&source, ctx),
            Err(error) => Err(error),
        },
        Err(error) => Err(error),
    }
}

/// The value of `$(body)`: `body` is evaluated as text, then substituted.
fn extension(
    ctx: &mut Ctx<'_>,
    body: &str,
) -> Result<Value, ExpandError> {
    match eval_string(ctx, body) {
        Ok(body) => substitute(ctx, &body),
        Err(error) => Err(error),
    }
}

/// The value of `$(body)` once `body` is evaluated.
///
/// # Errors
///
/// Those of [`subst::substitute`].
fn substitute(
    ctx: &mut Ctx<'_>,
    body: &str,
) -> Result<Value, ExpandError> {
    let value = subst::substitute(body, &mut ctx.args, ctx.options, ctx.base_dir.as_deref())?;
    Ok(Value::Str(value.into()))
}

#[cfg(test)]
mod tests;
