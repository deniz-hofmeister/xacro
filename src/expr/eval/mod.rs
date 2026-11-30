//! The tree-walking evaluator of parsed expressions.

use super::{
    ExprError, Resolve, builtins,
    parse::{Compare, Expr},
    value::{self, Value},
};

/// Evaluates `expr`, which `nesting` operations enclose, with Python's
/// semantics, looking each name up with `resolve` first and among the global
/// names when it finds none.
///
/// `resolve` is given the name and the number of operations enclosing it.
/// `and` and `or` return one of their operands and evaluate the right one
/// only when it decides the result; `not` returns a bool; a comparison chain
/// evaluates each operand at most once and stops at the first false link;
/// a ternary evaluates only the selected branch. The parser bounds the
/// height of `expr`, and with it this recursion, by
/// [`MAX_EXPR_DEPTH`](super::MAX_EXPR_DEPTH).
///
/// # Errors
///
/// The errors of the [`value`] operations and of global name lookup, and
/// those of `resolve` as [`ExprError::Resolve`]. Evaluating
/// attribute access is [`ExprError::Unsupported`].
pub(crate) fn eval(
    expr: &Expr,
    nesting: usize,
    resolve: &mut Resolve<'_>,
) -> Result<Value, ExprError> {
    let inner = nesting + 1;
    match expr {
        Expr::Literal(value) => Ok(value.clone()),
        Expr::Name(name) => match resolve(name, nesting) {
            Ok(Some(value)) => Ok(value),
            Ok(None) => builtins::lookup(name),
            Err(error) => Err(ExprError::Resolve(Box::new(error))),
        },
        Expr::Attribute { value, name } => {
            eval(value, inner, resolve)?;
            Err(ExprError::Unsupported {
                construct: format!("attribute .{name}"),
            })
        }
        Expr::Negate(operand) => value::negate(&eval(operand, inner, resolve)?),
        Expr::Plus(operand) => value::plus(&eval(operand, inner, resolve)?),
        Expr::Not(operand) => Ok(Value::Bool(!eval(operand, inner, resolve)?.is_true())),
        Expr::Arith { op, left, right } => value::arith(
            *op,
            &eval(left, inner, resolve)?,
            &eval(right, inner, resolve)?,
        ),
        Expr::And(left, right) => {
            let left = eval(left, inner, resolve)?;
            if left.is_true() {
                eval(right, inner, resolve)
            } else {
                Ok(left)
            }
        }
        Expr::Or(left, right) => {
            let left = eval(left, inner, resolve)?;
            if left.is_true() {
                Ok(left)
            } else {
                eval(right, inner, resolve)
            }
        }
        Expr::Compare { first, rest } => {
            let mut left = eval(first, inner, resolve)?;
            for (op, right) in rest {
                let right = eval(right, inner, resolve)?;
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
            if eval(condition, inner, resolve)?.is_true() {
                eval(then, inner, resolve)
            } else {
                eval(otherwise, inner, resolve)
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
