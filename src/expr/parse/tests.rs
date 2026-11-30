//! Tests of the expression parser.

use super::{Compare, Container, Expr, Target, parse};
use crate::expr::{
    ExprError, MAX_EXPR_DEPTH,
    lex::lex,
    value::{Arith, Order, Value},
};

fn ast(source: &str) -> Result<Expr, ExprError> {
    parse(&lex(source)?, source.len())
}

fn int(n: i64) -> Expr {
    Expr::Literal(Value::Int(n))
}

fn name(name: &str) -> Expr {
    Expr::Name(name.into())
}

fn arith(
    op: Arith,
    left: Expr,
    right: Expr,
) -> Expr {
    Expr::Arith {
        op,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn unsupported(construct: &str) -> Result<Expr, ExprError> {
    Err(ExprError::Unsupported {
        construct: construct.into(),
    })
}

fn syntax(offset: usize) -> Result<Expr, ExprError> {
    Err(ExprError::Syntax { offset })
}

#[test]
fn power_binds_tighter_than_a_unary_minus_on_its_left() {
    assert_eq!(
        ast("-2**2"),
        Ok(Expr::Negate(Box::new(arith(Arith::Pow, int(2), int(2)))))
    );
    assert_eq!(
        ast("2**-1"),
        Ok(arith(Arith::Pow, int(2), Expr::Negate(Box::new(int(1)))))
    );
}

#[test]
fn power_is_right_associative() {
    assert_eq!(
        ast("2**3**2"),
        Ok(arith(Arith::Pow, int(2), arith(Arith::Pow, int(3), int(2))))
    );
}

#[test]
fn arithmetic_is_left_associative_with_products_first() {
    assert_eq!(
        ast("1 - 2 - 3 * 4 // 5"),
        Ok(arith(
            Arith::Sub,
            arith(Arith::Sub, int(1), int(2)),
            arith(Arith::FloorDiv, arith(Arith::Mul, int(3), int(4)), int(5)),
        ))
    );
    assert_eq!(
        ast("(1 + 2) % +3"),
        Ok(arith(
            Arith::Mod,
            arith(Arith::Add, int(1), int(2)),
            Expr::Plus(Box::new(int(3))),
        ))
    );
}

#[test]
fn comparisons_form_one_chain() {
    assert_eq!(
        ast("0 < 5 <= 3 != a not in b in c is None is not None == d"),
        Ok(Expr::Compare {
            first: Box::new(int(0)),
            rest: vec![
                (Compare::Order(Order::Lt), int(5)),
                (Compare::Order(Order::Le), int(3)),
                (Compare::Ne, name("a")),
                (Compare::NotIn, name("b")),
                (Compare::In, name("c")),
                (Compare::Is, Expr::Literal(Value::None)),
                (Compare::IsNot, Expr::Literal(Value::None)),
                (Compare::Eq, name("d")),
            ],
        })
    );
}

#[test]
fn boolean_operators_bind_looser_than_comparisons() {
    assert_eq!(
        ast("not a or b and c > 1"),
        Ok(Expr::Or(
            Box::new(Expr::Not(Box::new(name("a")))),
            Box::new(Expr::And(
                Box::new(name("b")),
                Box::new(Expr::Compare {
                    first: Box::new(name("c")),
                    rest: vec![(Compare::Order(Order::Gt), int(1))],
                }),
            )),
        ))
    );
}

#[test]
fn a_ternary_nests_in_its_else_branch() {
    assert_eq!(
        ast("1 if a else 2 if b else 3"),
        Ok(Expr::Ternary {
            condition: Box::new(name("a")),
            then: Box::new(int(1)),
            otherwise: Box::new(Expr::Ternary {
                condition: Box::new(name("b")),
                then: Box::new(int(2)),
                otherwise: Box::new(int(3)),
            }),
        })
    );
    assert_eq!(ast("1 if a"), syntax(6));
}

#[test]
fn attribute_access_parses() {
    assert_eq!(
        ast("a.b.c"),
        Ok(Expr::Attribute {
            value: Box::new(Expr::Attribute {
                value: Box::new(name("a")),
                name: "b".into(),
            }),
            name: "c".into(),
        })
    );
    assert_eq!(ast("a.1"), syntax(1));
}

#[test]
fn is_takes_only_none_on_its_right() {
    assert_eq!(
        ast("x is 1"),
        unsupported("is with an operand other than None")
    );
    assert_eq!(
        ast("x is not y"),
        unsupported("is with an operand other than None")
    );
}

#[test]
fn complete_constructs_outside_the_subset_are_unsupported() {
    for (source, construct) in [
        ("f(*a)", "starred argument"),
        ("f(1, **a)", "starred argument"),
        ("f(x for x in y)", "generator"),
        ("g(f(*x))", "starred argument"),
        ("a[1, 2]", "subscript with several indices"),
        ("a[1:2, 3]", "subscript with several indices"),
        ("[*a]", "starred element"),
        ("(1, *a)", "starred element"),
        ("{**a}", "starred element"),
        ("{1}", "set display"),
        ("{1, 2}", "set display"),
        ("{x for x in y}", "set comprehension"),
        ("{x: 1 for x in y}", "dict comprehension"),
        ("(x for x in y)", "generator"),
        (
            "[x for x in y for z in w]",
            "comprehension with several clauses",
        ),
        (
            "[x for x in y if a if b]",
            "comprehension with several clauses",
        ),
        ("[x for a.b in y]", "comprehension target"),
        ("[x for a[0] in y]", "comprehension target"),
        ("[x for [a, b] in y]", "comprehension target"),
        ("[x for *a in y]", "comprehension target"),
        ("1 + [(1), {2: (3)}, {4}]", "set display"),
    ] {
        assert_eq!(ast(source), unsupported(construct), "{source}");
    }
}

fn call(
    function: Expr,
    args: Vec<Expr>,
) -> Expr {
    Expr::Call {
        function: Box::new(function),
        args,
        keywords: Vec::new(),
    }
}

#[test]
fn calls_take_keyword_arguments_after_positional_ones() {
    assert_eq!(
        ast("f(1, a=2, b=x,)"),
        Ok(Expr::Call {
            function: Box::new(name("f")),
            args: vec![int(1)],
            keywords: vec![("a".into(), int(2)), ("b".into(), name("x"))],
        })
    );
    assert_eq!(ast("f(a=1, 2)"), syntax(7));
    assert_eq!(ast("f(a=1, a=2)"), syntax(7));
}

#[test]
fn subscripts_and_slices_parse_with_optional_bounds() {
    assert_eq!(
        ast("a[-1]"),
        Ok(Expr::Container(Container::Subscript {
            value: Box::new(name("a")),
            index: Box::new(Expr::Negate(Box::new(int(1)))),
        }))
    );
    let slice = |lower, upper, step| {
        Ok(Expr::Container(Container::Slice {
            value: Box::new(name("a")),
            lower,
            upper,
            step,
        }))
    };
    assert_eq!(ast("a[:]"), slice(None, None, None));
    assert_eq!(ast("a[::]"), slice(None, None, None));
    assert_eq!(ast("a[1:]"), slice(Some(Box::new(int(1))), None, None));
    assert_eq!(ast("a[:2]"), slice(None, Some(Box::new(int(2))), None));
    assert_eq!(ast("a[::3]"), slice(None, None, Some(Box::new(int(3)))));
    assert_eq!(
        ast("a[1:2:3]"),
        slice(
            Some(Box::new(int(1))),
            Some(Box::new(int(2))),
            Some(Box::new(int(3)))
        )
    );
    assert_eq!(
        ast("a[0][1]"),
        Ok(Expr::Container(Container::Subscript {
            value: Box::new(Expr::Container(Container::Subscript {
                value: Box::new(name("a")),
                index: Box::new(int(0)),
            })),
            index: Box::new(int(1)),
        }))
    );
}

#[test]
fn displays_parse_with_optional_trailing_commas() {
    assert_eq!(ast("[]"), Ok(Expr::Container(Container::List(vec![]))));
    assert_eq!(
        ast("[1, x,]"),
        Ok(Expr::Container(Container::List(vec![int(1), name("x")])))
    );
    assert_eq!(ast("()"), Ok(Expr::Container(Container::Tuple(vec![]))));
    assert_eq!(
        ast("(1,)"),
        Ok(Expr::Container(Container::Tuple(vec![int(1)])))
    );
    assert_eq!(
        ast("(1, 2)"),
        Ok(Expr::Container(Container::Tuple(vec![int(1), int(2)])))
    );
    assert_eq!(ast("(1)"), Ok(int(1)));
    assert_eq!(ast("{}"), Ok(Expr::Container(Container::Dict(vec![]))));
    assert_eq!(
        ast("{1: x, 'a': 2,}"),
        Ok(Expr::Container(Container::Dict(vec![
            (int(1), name("x")),
            (Expr::Literal(Value::Str("a".into())), int(2)),
        ])))
    );
}

#[test]
fn comprehensions_bind_a_name_or_unpack_several() {
    let comprehension = |target, condition| {
        Ok(Expr::Container(Container::Comprehension {
            element: Box::new(name("x")),
            target,
            iterable: Box::new(name("y")),
            condition,
        }))
    };
    assert_eq!(
        ast("[x for x in y]"),
        comprehension(Target::Name("x".into()), None)
    );
    assert_eq!(
        ast("[x for (x) in y if x]"),
        comprehension(Target::Name("x".into()), Some(Box::new(name("x"))))
    );
    let pair = || Target::Unpack(vec!["x".into(), "z".into()]);
    assert_eq!(ast("[x for x, z in y]"), comprehension(pair(), None));
    assert_eq!(ast("[x for (x, z,) in y]"), comprehension(pair(), None));
    assert_eq!(
        ast("[x for x, in y]"),
        comprehension(Target::Unpack(vec!["x".into()]), None)
    );
}

#[test]
fn displays_and_trailers_nest_up_to_the_limit() {
    let lists = |depth: usize| format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
    assert!(ast(&lists(MAX_EXPR_DEPTH - 1)).is_ok());
    assert_eq!(ast(&lists(MAX_EXPR_DEPTH + 1)), Err(ExprError::TooDeep));
    let subscripts = |count: usize| format!("x{}", "[0]".repeat(count));
    assert!(ast(&subscripts(MAX_EXPR_DEPTH)).is_ok());
    assert_eq!(
        ast(&subscripts(MAX_EXPR_DEPTH + 1)),
        Err(ExprError::TooDeep)
    );
}

#[test]
fn calls_take_positional_arguments() {
    assert_eq!(ast("f()"), Ok(call(name("f"), vec![])));
    assert_eq!(ast("f(1,)"), Ok(call(name("f"), vec![int(1)])));
    assert_eq!(
        ast("f(1, a + 2)"),
        Ok(call(
            name("f"),
            vec![int(1), arith(Arith::Add, name("a"), int(2))]
        ))
    );
    let member = Expr::Attribute {
        value: Box::new(name("xacro")),
        name: "arg".into(),
    };
    assert_eq!(
        ast("xacro.arg('a')"),
        Ok(call(member, vec![Expr::Literal(Value::Str("a".into()))]))
    );
}

#[test]
fn calls_chain_and_bind_tighter_than_operators() {
    assert_eq!(
        ast("f(1)(2)"),
        Ok(call(call(name("f"), vec![int(1)]), vec![int(2)]))
    );
    assert_eq!(
        ast("-f(1)**2"),
        Ok(Expr::Negate(Box::new(arith(
            Arith::Pow,
            call(name("f"), vec![int(1)]),
            int(2)
        ))))
    );
}

#[test]
fn call_arguments_nest_up_to_the_limit() {
    let nested = |depth: usize| format!("{}1{}", "f(".repeat(depth), ")".repeat(depth));
    assert!(ast(&nested(MAX_EXPR_DEPTH)).is_ok());
    assert_eq!(ast(&nested(MAX_EXPR_DEPTH + 1)), Err(ExprError::TooDeep));
    let chained = |count: usize| format!("f{}", "()".repeat(count));
    assert!(ast(&chained(MAX_EXPR_DEPTH)).is_ok());
    assert_eq!(ast(&chained(MAX_EXPR_DEPTH + 1)), Err(ExprError::TooDeep));
}

#[test]
fn an_unclosed_or_mismatched_bracket_is_a_syntax_error() {
    for (source, offset) in [
        ("{", 1),
        ("f(1", 3),
        ("f(1,", 4),
        ("f(x=1", 5),
        ("f(1 2)", 4),
        ("f(,)", 2),
        ("f(1,,)", 4),
        ("[1, 2", 5),
        ("(1, 2", 5),
        ("a[0)", 3),
        ("(1 2)", 3),
        ("(1", 2),
        ("{1:", 3),
        ("[x for x in", 11),
        ("a[1:", 4),
    ] {
        assert_eq!(ast(source), syntax(offset), "{source}");
    }
}

#[test]
fn tokens_that_do_not_fit_the_grammar_are_syntax_errors() {
    for (source, offset) in [
        ("", 0),
        ("1 2", 2),
        ("1 +", 3),
        ("a = 1", 2),
        ("not", 3),
        ("a not b", 6),
        ("a[]", 2),
        ("a[1:2:3:4]", 7),
        ("{1: 2, 3}", 8),
        ("[x for 1 in y]", 7),
        ("[x for x y]", 9),
        ("[x for x in y if a else b]", 19),
        ("1, 2", 1),
    ] {
        assert_eq!(ast(source), syntax(offset), "{source}");
    }
}

#[test]
fn parentheses_nest_up_to_the_limit() {
    let nested = |depth: usize| format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(ast(&nested(MAX_EXPR_DEPTH)), Ok(int(1)));
    assert_eq!(ast(&nested(MAX_EXPR_DEPTH + 1)), Err(ExprError::TooDeep));
}

#[test]
fn unary_operators_nest_up_to_the_limit() {
    let negated = |depth: usize| format!("{}1", "-".repeat(depth));
    assert!(ast(&negated(MAX_EXPR_DEPTH)).is_ok());
    assert_eq!(ast(&negated(MAX_EXPR_DEPTH + 1)), Err(ExprError::TooDeep));
    let nots = |depth: usize| format!("{}1", "not ".repeat(depth));
    assert!(ast(&nots(MAX_EXPR_DEPTH)).is_ok());
    assert_eq!(ast(&nots(MAX_EXPR_DEPTH + 1)), Err(ExprError::TooDeep));
}

#[test]
fn operator_chains_count_one_level_per_operator() {
    let sum = |terms: usize| vec!["1"; terms].join("+");
    assert!(ast(&sum(MAX_EXPR_DEPTH + 1)).is_ok());
    assert_eq!(ast(&sum(MAX_EXPR_DEPTH + 2)), Err(ExprError::TooDeep));
    assert_eq!(ast(&sum(100_000)), Err(ExprError::TooDeep));
    let and = |terms: usize| vec!["1"; terms].join(" and ");
    assert!(ast(&and(MAX_EXPR_DEPTH + 1)).is_ok());
    assert_eq!(ast(&and(MAX_EXPR_DEPTH + 2)), Err(ExprError::TooDeep));
    let attributes = |count: usize| format!("x{}", ".a".repeat(count));
    assert!(ast(&attributes(MAX_EXPR_DEPTH)).is_ok());
    assert_eq!(
        ast(&attributes(MAX_EXPR_DEPTH + 1)),
        Err(ExprError::TooDeep)
    );
}

#[test]
fn a_chain_counts_the_operations_inside_its_first_operand() {
    // `(1+…+1)+1+…+1`: the parenthesised chain sits as deep as the operators
    // after it, so 33 + 33 operations exceed the limit, 32 + 32 do not.
    let chain = |terms: usize| vec!["1"; terms].join("+");
    let buried = |inner: usize, outer: usize| format!("({})+{}", chain(inner), chain(outer));
    assert!(ast(&buried(33, 32)).is_ok());
    assert_eq!(ast(&buried(34, 33)), Err(ExprError::TooDeep));
}
