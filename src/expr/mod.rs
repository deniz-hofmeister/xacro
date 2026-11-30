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

use crate::{ExpandError, Warning, scope::TableId};

/// Deepest nesting of an expression: of parentheses, unary operators, `not`,
/// `**` exponents and `else` branches, and of operations, counted from the
/// result down to each operand. A chain of one left-associative operator
/// nests one level per operator, so `1+1+…+1` takes at most 65 terms.
pub(crate) const MAX_EXPR_DEPTH: usize = 64;

/// Largest string, in bytes, an expression may produce.
pub(crate) const MAX_STRING_BYTES: usize = 16 << 20;

/// What an expression sees of the expansion evaluating it.
pub(crate) trait Env {
    /// Looks up a name the expression reads among the document's
    /// properties, given the name and the number of operations enclosing it
    /// in the expression: `Ok(None)` when no property has the name, which
    /// leaves it to the global names.
    ///
    /// # Errors
    ///
    /// Any error resolving the property meets; the evaluation passes it on
    /// unchanged.
    fn resolve(
        &mut self,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError>;

    /// Looks up the attribute `name` of the namespace `namespace` among the
    /// document's properties, from that namespace's table outwards, given
    /// the number of operations enclosing it: `Ok(None)` when no table
    /// there has the name, which leaves it to the global names.
    ///
    /// # Errors
    ///
    /// As [`resolve`](Self::resolve).
    fn resolve_in(
        &mut self,
        namespace: TableId,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError>;

    /// The path text `xacro.abs_filename(spec)` returns: `spec` resolved
    /// against the directory of the file being expanded.
    ///
    /// # Errors
    ///
    /// Any error resolving the path meets; the evaluation passes it on
    /// unchanged.
    fn abs_filename(
        &mut self,
        spec: &str,
    ) -> Result<String, ExpandError>;

    /// Accounts for a string of `bytes` bytes the expression has just
    /// produced.
    ///
    /// # Errors
    ///
    /// Any error the accounting reports, such as a budget being exhausted;
    /// the evaluation stops and passes it on unchanged.
    fn produced(
        &mut self,
        bytes: usize,
    ) -> Result<(), ExpandError>;

    /// Records `warning`, which the document raised, at the current
    /// location.
    ///
    /// # Errors
    ///
    /// Any error recording it meets, such as a budget being exhausted; the
    /// evaluation stops and passes it on unchanged.
    fn report(
        &mut self,
        warning: Warning,
    ) -> Result<(), ExpandError>;

    /// The value of the argument `name`, for `xacro.arg(name)`; reading it
    /// marks the argument used.
    ///
    /// # Errors
    ///
    /// Any error reading the argument meets, such as it being undefined;
    /// the evaluation passes it on unchanged.
    fn arg(
        &mut self,
        name: &str,
    ) -> Result<String, ExpandError>;
}

/// Evaluates the expression `source`, ignoring surrounding whitespace, with
/// `env` looking up each name it reads before the global names and
/// accounting for each string it produces.
///
/// # Errors
///
/// While reading it, [`ExpandError::ExpressionSyntax`],
/// [`ExpandError::UnsupportedConstruct`], [`ExpandError::DunderName`],
/// [`ExpandError::UnrepresentableLiteral`] carrying the literal, and
/// [`ExpandError::ExpressionTooDeep`] carrying [`MAX_EXPR_DEPTH`] for nesting
/// beyond it; while evaluating it, the errors of `env` unchanged,
/// [`ExpandError::UndefinedName`], [`ExpandError::ShadowedAttribute`],
/// [`ExpandError::TypeMismatch`],
/// [`ExpandError::DivisionByZero`], [`ExpandError::DomainError`],
/// [`ExpandError::Overflow`] and [`ExpandError::SizeLimit`] carrying
/// [`MAX_STRING_BYTES`]. The variants with an `expr` field name the
/// expression without its surrounding whitespace.
pub(crate) fn evaluate(
    source: &str,
    env: &mut dyn Env,
) -> Result<Value, ExpandError> {
    let source = source.trim();
    match read(source) {
        Ok(expr) => eval::eval(&expr, 0, env).map_err(|error| ExpandError::from((error, source))),
        Err(error) => Err(error),
    }
}

/// The expression `source` parsed; apart from [`evaluate`] to keep the
/// tokens off the stack while it evaluates.
///
/// # Errors
///
/// The reading errors of [`evaluate`].
fn read(source: &str) -> Result<parse::Expr, ExpandError> {
    let tokens = lex::lex(source).map_err(|error| (error, source))?;
    Ok(parse::parse(&tokens, source.len()).map_err(|error| (error, source))?)
}

/// The identifiers the expression `source` reads, in order, attribute
/// names after `.` included; empty when `source` does not lex.
pub(crate) fn names(source: &str) -> Vec<String> {
    lex::lex(source.trim())
        .map(|tokens| {
            tokens
                .into_iter()
                .filter_map(|spanned| match spanned.token {
                    lex::Token::Name(name) => Some(name.to_owned()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}
