//! The `$` lexer and the evaluation of text containing `${…}` and `$(…)`.

use crate::{
    ExpandError,
    engine::Ctx,
    expr::{self, MAX_STRING_BYTES, Value},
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
/// for text beyond [`MAX_STRING_BYTES`].
pub(crate) fn eval_text(
    ctx: &mut Ctx<'_>,
    text: &str,
) -> Result<Value, ExpandError> {
    let tokens = lex(text)?;
    if let [token] = tokens.as_slice() {
        return eval_token(ctx, *token);
    }
    let mut out = String::new();
    for token in tokens {
        let value = eval_token(ctx, token)?;
        out.push_str(&expr::text(&value).map_err(|error| (error, text))?);
        if out.len() > MAX_STRING_BYTES {
            return Err(ExpandError::SizeLimit {
                limit: MAX_STRING_BYTES,
            });
        }
    }
    Ok(Value::Str(out.into()))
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
    let value = eval_text(ctx, text)?;
    Ok(expr::text(&value).map_err(|error| (error, text))?)
}

/// The value of one token.
fn eval_token(
    ctx: &mut Ctx<'_>,
    token: Token<'_>,
) -> Result<Value, ExpandError> {
    match token {
        Token::Text(piece) | Token::Escaped(piece) => Ok(Value::Str(piece.into())),
        Token::Expr(source) => {
            let source = eval_string(ctx, source)?;
            expr::evaluate(&source, &mut |name, nesting| ctx.resolve(name, nesting))
        }
        Token::Extension(body) => {
            let body = eval_string(ctx, body)?;
            let value =
                subst::substitute(&body, &mut ctx.args, ctx.options, ctx.base_dir.as_deref())?;
            Ok(Value::Str(value.into()))
        }
    }
}

#[cfg(test)]
mod tests;
