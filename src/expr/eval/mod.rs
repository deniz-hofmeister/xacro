//! The tree-walking evaluator of parsed expressions.

use super::{
    ExprError, builtins,
    parse::{Compare, Expr},
    value::{self, Value},
};

/// Evaluates `expr` with Python's semantics.
///
/// `and` and `or` return one of their operands and evaluate the right one
/// only when it decides the result; `not` returns a bool; a comparison chain
/// evaluates each operand at most once and stops at the first false link;
/// a ternary evaluates only the selected branch. The parser bounds the
/// height of `expr`, and with it this recursion, by
/// [`MAX_EXPR_DEPTH`](super::MAX_EXPR_DEPTH).
///
/// # Errors
///
/// The errors of the [`value`] operations and of name lookup. Evaluating
/// attribute access is [`ExprError::Unsupported`].
pub(crate) fn eval(expr: &Expr) -> Result<Value, ExprError> {
    match expr {
        Expr::Literal(value) => Ok(value.clone()),
        Expr::Name(name) => builtins::lookup(name),
        Expr::Attribute { value, name } => {
            eval(value)?;
            Err(ExprError::Unsupported {
                construct: format!("attribute .{name}"),
            })
        }
        Expr::Negate(operand) => value::negate(&eval(operand)?),
        Expr::Plus(operand) => value::plus(&eval(operand)?),
        Expr::Not(operand) => Ok(Value::Bool(!eval(operand)?.is_true())),
        Expr::Arith { op, left, right } => value::arith(*op, &eval(left)?, &eval(right)?),
        Expr::And(left, right) => {
            let left = eval(left)?;
            if left.is_true() {
                eval(right)
            } else {
                Ok(left)
            }
        }
        Expr::Or(left, right) => {
            let left = eval(left)?;
            if left.is_true() {
                Ok(left)
            } else {
                eval(right)
            }
        }
        Expr::Compare { first, rest } => {
            let mut left = eval(first)?;
            for (op, right) in rest {
                let right = eval(right)?;
                if !compare(*op, &left, &right)? {
                    return Ok(Value::Bool(false));
                }
                left = right;
            }
            Ok(Value::Bool(true))
        }
        Expr::Ternary {
            condition,
            then,
            otherwise,
        } => {
            if eval(condition)?.is_true() {
                eval(then)
            } else {
                eval(otherwise)
            }
        }
    }
}

/// `left op right` for one link of a comparison chain.
fn compare(
    op: Compare,
    left: &Value,
    right: &Value,
) -> Result<bool, ExprError> {
    match op {
        Compare::Eq => Ok(value::equals(left, right)),
        Compare::Ne => Ok(!value::equals(left, right)),
        Compare::Order(order) => value::order(order, left, right),
        Compare::In => value::contains(left, right),
        Compare::NotIn => value::contains(left, right).map(|found| !found),
        // The parser admits only `None` as the right operand, and `None` is
        // a single object, so identity is being `None` too.
        Compare::Is => Ok(*left == Value::None),
        Compare::IsNot => Ok(*left != Value::None),
    }
}

#[cfg(test)]
mod tests;
