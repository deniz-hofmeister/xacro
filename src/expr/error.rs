//! Errors of expression evaluation, before the expression text is attached.

use super::{MAX_EXPR_DEPTH, MAX_SEQUENCE_LEN, MAX_STRING_BYTES};
use crate::ExpandError;

/// Why an expression could not be evaluated or written as text.
///
/// Each variant becomes the [`ExpandError`] of the same name once the
/// expression text is known, at the `${…}` boundary; [`ExprError::NotBoolean`]
/// takes that text as its condition, and [`ExprError::Resolve`] carries an
/// [`ExpandError`] already.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ExprError {
    /// The expression does not parse.
    Syntax {
        /// Byte offset of the error in the expression.
        offset: usize,
    },
    /// The expression uses a construct outside the supported subset.
    Unsupported {
        /// The construct.
        construct: String,
    },
    /// A name is neither defined nor one of upstream xacro's globals.
    UndefinedName {
        /// The name.
        name: String,
    },
    /// A name starts with `__`.
    DunderName {
        /// The name.
        name: String,
    },
    /// An attribute of a namespace is one that upstream xacro's table
    /// class defines, which hides the property of that name; or an
    /// attribute of a dotted dict that has the key of that name is one a
    /// Python dict defines, which hides the key.
    ShadowedAttribute {
        /// The attribute name.
        name: String,
    },
    /// An operation is applied to values of types it does not accept.
    TypeMismatch {
        /// The operation and the types involved.
        detail: String,
    },
    /// A division or modulo by zero, or zero raised to a negative power.
    DivisionByZero,
    /// An operation is undefined for its real operands.
    Domain {
        /// The operation.
        function: &'static str,
    },
    /// A float result is not finite, or an integer result leaves `i64`.
    Overflow,
    /// A string would grow beyond [`MAX_STRING_BYTES`].
    SizeLimit,
    /// A list, tuple or dict would hold more than [`MAX_SEQUENCE_LEN`]
    /// elements.
    SequenceLimit,
    /// The expression, or a value it builds, nests deeper than
    /// [`MAX_EXPR_DEPTH`].
    TooDeep,
    /// An index is outside the bounds of a sequence.
    IndexOutOfRange,
    /// A dict lacks a key.
    MissingKey {
        /// The text of the key.
        key: String,
    },
    /// A dict display gives a key twice.
    DuplicateKey {
        /// The text of the key.
        key: String,
    },
    /// A numeric literal is not a finite 64-bit number.
    UnrepresentableLiteral {
        /// The literal.
        value: String,
    },
    /// A value of type `type_name` has no text form.
    NotStringifiable {
        /// The value's type.
        type_name: &'static str,
    },
    /// A literal reads as a number in more than one way.
    AmbiguousLiteral {
        /// The literal.
        value: String,
    },
    /// A condition's value is not a boolean.
    NotBoolean {
        /// The value's text, or its type name when it has no text.
        value: String,
    },
    /// The document called `xacro.error`.
    UserError {
        /// The text of its arguments.
        message: String,
    },
    /// The document called `xacro.fatal`.
    Fatal {
        /// The text of its arguments.
        message: String,
    },
    /// Resolving a name failed, as when the text of a lazily evaluated
    /// property does not evaluate, or accounting for a produced string or
    /// reporting a diagnostic failed; the error is passed on unchanged.
    Resolve(Box<ExpandError>),
}

impl From<(ExprError, &str)> for ExpandError {
    /// The error `error` met while evaluating the expression `expr`.
    fn from((error, expr): (ExprError, &str)) -> Self {
        let expr = expr.into();
        match error {
            ExprError::Syntax { offset } => Self::ExpressionSyntax { expr, offset },
            ExprError::Unsupported { construct } => Self::UnsupportedConstruct { expr, construct },
            ExprError::UndefinedName { name } => Self::UndefinedName { expr, name },
            ExprError::DunderName { name } => Self::DunderName { expr, name },
            ExprError::ShadowedAttribute { name } => Self::ShadowedAttribute { expr, name },
            ExprError::TypeMismatch { detail } => Self::TypeMismatch { expr, detail },
            ExprError::DivisionByZero => Self::DivisionByZero { expr },
            ExprError::Domain { function } => Self::DomainError {
                expr,
                function: function.into(),
            },
            ExprError::Overflow => Self::Overflow { expr },
            ExprError::SizeLimit => Self::SizeLimit {
                limit: MAX_STRING_BYTES,
            },
            ExprError::SequenceLimit => Self::SizeLimit {
                limit: MAX_SEQUENCE_LEN,
            },
            ExprError::TooDeep => Self::ExpressionTooDeep {
                limit: MAX_EXPR_DEPTH,
            },
            ExprError::IndexOutOfRange => Self::IndexOutOfRange { expr },
            ExprError::MissingKey { key } => Self::MissingKey { expr, key },
            ExprError::DuplicateKey { key } => Self::DuplicateKey { expr, key },
            ExprError::UnrepresentableLiteral { value } => Self::UnrepresentableLiteral { value },
            ExprError::NotStringifiable { type_name } => Self::NotStringifiable {
                expr,
                type_name: type_name.into(),
            },
            ExprError::AmbiguousLiteral { value } => Self::AmbiguousLiteral { value },
            ExprError::NotBoolean { value } => Self::NotBoolean {
                condition: expr,
                value,
            },
            ExprError::UserError { message } => Self::UserError { message },
            ExprError::Fatal { message } => Self::Fatal { message },
            ExprError::Resolve(error) => *error,
        }
    }
}
