//! The closed subset of Python expressions that `${…}` evaluates.

mod builtins;
mod error;
mod eval;
mod format;
mod lex;
mod parse;
mod value;

pub(crate) use error::ExprError;
pub(crate) use format::text;
pub(crate) use value::Value;

use crate::ExpandError;

/// Deepest nesting of an expression: of parentheses, unary operators, `not`,
/// `**` exponents and `else` branches, and of operations, counted from the
/// result down to each operand. A chain of one left-associative operator
/// nests one level per operator, so `1+1+…+1` takes at most 65 terms.
pub(crate) const MAX_EXPR_DEPTH: usize = 64;

/// Largest string, in bytes, an expression may produce.
pub(crate) const MAX_STRING_BYTES: usize = 16 << 20;

/// Evaluates the expression `source`, ignoring surrounding whitespace.
///
/// # Errors
///
/// While reading it, [`ExpandError::ExpressionSyntax`],
/// [`ExpandError::UnsupportedConstruct`], [`ExpandError::DunderName`],
/// [`ExpandError::UnrepresentableLiteral`] carrying the literal, and
/// [`ExpandError::ExpressionTooDeep`] carrying [`MAX_EXPR_DEPTH`] for nesting
/// beyond it; while evaluating it, [`ExpandError::UndefinedName`],
/// [`ExpandError::TypeMismatch`], [`ExpandError::DivisionByZero`],
/// [`ExpandError::DomainError`], [`ExpandError::Overflow`] and
/// [`ExpandError::SizeLimit`] carrying [`MAX_STRING_BYTES`]. The variants
/// with an `expr` field name the expression without its surrounding
/// whitespace.
pub(crate) fn evaluate(source: &str) -> Result<Value, ExpandError> {
    let source = source.trim();
    let tokens = lex::lex(source).map_err(|error| (error, source))?;
    let expr = parse::parse(&tokens, source.len()).map_err(|error| (error, source))?;
    eval::eval(&expr).map_err(|error| ExpandError::from((error, source)))
}
