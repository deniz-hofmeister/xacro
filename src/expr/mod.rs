//! The closed subset of Python expressions that `${…}` evaluates.

mod builtins;
mod error;
mod eval;
mod format;
mod lex;
mod math;
mod parse;
mod value;

pub(crate) use builtins::{is_space, is_upstream_global};
pub(crate) use error::ExprError;
pub(crate) use format::{repr, text};
pub(crate) use value::{Dict, Finite, Keys, Seq, Value, exact_f64};

use crate::{ExpandError, Warning, scope::TableId};

/// Deepest nesting of an expression: of parentheses, brackets, unary
/// operators, `not`, `**` exponents and `else` branches, and of operations,
/// counted from the result down to each operand. A chain of one
/// left-associative operator nests one level per operator, so `1+1+…+1`
/// takes at most 65 terms. It also bounds how many containers a value
/// nests, a list in a list counting two.
pub(crate) const MAX_EXPR_DEPTH: usize = 64;

/// Largest string, in bytes, an expression may produce.
pub(crate) const MAX_STRING_BYTES: usize = 16 << 20;

/// Most elements a list, tuple or dict may hold.
pub(crate) const MAX_SEQUENCE_LEN: usize = 1 << 20;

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

    /// Accounts for `bytes` bytes the expression has just produced: the
    /// length of a string, the element slots of a container, or one value
    /// slot for a step of work that builds nothing (see [`step`]).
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

    /// The value of the YAML file `spec` names, resolved as
    /// [`abs_filename`](Self::abs_filename) resolves it, for
    /// `xacro.load_yaml(spec)`.
    ///
    /// # Errors
    ///
    /// Any error reading or loading the file meets; the evaluation passes
    /// it on unchanged.
    fn load_yaml(
        &mut self,
        spec: &str,
    ) -> Result<Value, ExpandError>;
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
/// [`ExpandError::Overflow`], [`ExpandError::IndexOutOfRange`],
/// [`ExpandError::MissingKey`], [`ExpandError::DuplicateKey`],
/// [`ExpandError::UnrepresentableLiteral`] for text that `float()` reads as
/// a value that is not finite,
/// [`ExpandError::ExpressionTooDeep`] for a value nesting more than
/// [`MAX_EXPR_DEPTH`] containers, and [`ExpandError::SizeLimit`] carrying
/// [`MAX_STRING_BYTES`] for a string or [`MAX_SEQUENCE_LEN`] for a list,
/// tuple or dict. The variants with an `expr` field name the expression
/// without its surrounding whitespace.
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

/// `value`, which an operation has just built, after accounting for its
/// [`footprint`](Value::footprint) with [`Env::produced`].
///
/// # Errors
///
/// The error of [`Env::produced`] as [`ExprError::Resolve`].
fn account(
    env: &mut dyn Env,
    value: Value,
) -> Result<Value, ExprError> {
    match env.produced(value.footprint()) {
        Ok(()) => Ok(value),
        Err(error) => Err(ExprError::Resolve(Box::new(error))),
    }
}

/// Accounts for one step of work that builds nothing, an iteration of a
/// comprehension or a pair of elements a comparison of containers
/// compares, as one value slot (`size_of::<Value>()` bytes) with
/// [`Env::produced`], so that the budget bounding what an expansion
/// produces also bounds this work.
///
/// # Errors
///
/// The error of [`Env::produced`] as [`ExprError::Resolve`].
fn step(env: &mut dyn Env) -> Result<(), ExprError> {
    match env.produced(size_of::<Value>()) {
        Ok(()) => Ok(()),
        Err(error) => Err(ExprError::Resolve(Box::new(error))),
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
/// names after `.` and comprehension targets included, keyword argument
/// names (`k` in `dict(k=1)`) not; empty when `source` does not lex.
pub(crate) fn names(source: &str) -> Vec<String> {
    let Ok(tokens) = lex::lex(source.trim()) else {
        return Vec::new();
    };
    let keyword = lex::Token::Punct(lex::Punct::Assign);
    let followers = tokens.iter().skip(1).map(Some).chain([None]);
    tokens
        .iter()
        .zip(followers)
        .filter_map(|(spanned, next)| match spanned.token {
            lex::Token::Name(name) if next.is_none_or(|next| next.token != keyword) => {
                Some(name.to_owned())
            }
            _ => None,
        })
        .collect()
}
