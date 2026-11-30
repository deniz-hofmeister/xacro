//! The closed subset of Python expressions that `${…}` evaluates.

mod builtins;
mod error;
mod eval;
mod format;
mod lex;
mod parse;
mod value;

pub(crate) use builtins::is_upstream_global;
pub(crate) use error::ExprError;
pub(crate) use format::text;
pub(crate) use value::{Finite, Value};

use crate::ExpandError;

/// Deepest nesting of an expression: of parentheses, unary operators, `not`,
/// `**` exponents and `else` branches, and of operations, counted from the
/// result down to each operand. A chain of one left-associative operator
/// nests one level per operator, so `1+1+…+1` takes at most 65 terms.
pub(crate) const MAX_EXPR_DEPTH: usize = 64;

/// Largest string, in bytes, an expression may produce.
pub(crate) const MAX_STRING_BYTES: usize = 16 << 20;

/// Looks up a name an expression reads among the document's properties,
/// given the name and the number of operations enclosing it in the
/// expression: `Ok(None)` when no property has the name, which leaves it to
/// the global names.
pub(crate) type Resolve<'a> = dyn FnMut(&str, usize) -> Result<Option<Value>, ExpandError> + 'a;

/// Evaluates the expression `source`, ignoring surrounding whitespace, with
/// `resolve` looking up each name it reads before the global names.
///
/// # Errors
///
/// While reading it, [`ExpandError::ExpressionSyntax`],
/// [`ExpandError::UnsupportedConstruct`], [`ExpandError::DunderName`],
/// [`ExpandError::UnrepresentableLiteral`] carrying the literal, and
/// [`ExpandError::ExpressionTooDeep`] carrying [`MAX_EXPR_DEPTH`] for nesting
/// beyond it; while evaluating it, the errors of `resolve` unchanged,
/// [`ExpandError::UndefinedName`], [`ExpandError::TypeMismatch`],
/// [`ExpandError::DivisionByZero`], [`ExpandError::DomainError`],
/// [`ExpandError::Overflow`] and [`ExpandError::SizeLimit`] carrying
/// [`MAX_STRING_BYTES`]. The variants with an `expr` field name the
/// expression without its surrounding whitespace.
pub(crate) fn evaluate(
    source: &str,
    resolve: &mut Resolve<'_>,
) -> Result<Value, ExpandError> {
    let source = source.trim();
    let tokens = lex::lex(source).map_err(|error| (error, source))?;
    let expr = parse::parse(&tokens, source.len()).map_err(|error| (error, source))?;
    eval::eval(&expr, 0, resolve).map_err(|error| ExpandError::from((error, source)))
}
