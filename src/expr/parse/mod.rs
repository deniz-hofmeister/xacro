//! The precedence-climbing parser of the expression subset.

use super::{
    ExprError, MAX_EXPR_DEPTH,
    lex::{Keyword, Punct, Spanned, Token},
    value::{Arith, Order, Value},
};

/// A comparison operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Compare {
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `<`, `<=`, `>` or `>=`.
    Order(Order),
    /// `in`
    In,
    /// `not in`
    NotIn,
    /// `is`, whose right operand is `None`.
    Is,
    /// `is not`, whose right operand is `None`.
    IsNot,
}

/// A parsed expression.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Expr {
    /// A literal value.
    Literal(Value),
    /// A name to resolve.
    Name(String),
    /// `value.name`.
    Attribute {
        /// The expression before the dot.
        value: Box<Expr>,
        /// The name after the dot.
        name: String,
    },
    /// `function(args…)` with positional arguments.
    Call {
        /// The expression before the parentheses.
        function: Box<Expr>,
        /// The arguments, in order.
        args: Vec<Expr>,
    },
    /// Unary `-`.
    Negate(Box<Expr>),
    /// Unary `+`.
    Plus(Box<Expr>),
    /// `not`.
    Not(Box<Expr>),
    /// An arithmetic operation.
    Arith {
        /// The operator.
        op: Arith,
        /// The left operand.
        left: Box<Expr>,
        /// The right operand.
        right: Box<Expr>,
    },
    /// `left and right`.
    And(Box<Expr>, Box<Expr>),
    /// `left or right`.
    Or(Box<Expr>, Box<Expr>),
    /// A comparison chain `first op₁ e₁ op₂ e₂ …`.
    Compare {
        /// The leftmost operand.
        first: Box<Expr>,
        /// Each further operator with its right operand.
        rest: Vec<(Compare, Expr)>,
    },
    /// `then if condition else otherwise`.
    Ternary {
        /// The condition.
        condition: Box<Expr>,
        /// The value when the condition is true.
        then: Box<Expr>,
        /// The value when the condition is false.
        otherwise: Box<Expr>,
    },
}

/// Parses `tokens`, lexed from a source of `len` bytes, as one expression.
///
/// The grammar, from lowest to highest precedence: the ternary
/// `a if c else b`; `or`; `and`; `not`; comparison chains of `< > == >= <=
/// != in` / `not in` and `is` / `is not` (with `None` on the right); `+ -`;
/// `* / // %`; unary `+ -`; `**` (right-associative, binding tighter than a
/// unary operator on its left); attribute access `x.name` and calls
/// `f(a, b)` with positional arguments (a trailing comma allowed); and
/// atoms: names, literals and parenthesised expressions.
///
/// # Errors
///
/// - [`ExprError::Syntax`] at the first token that does not fit the grammar,
///   including an unclosed bracket (offset `len` at the end of input);
/// - [`ExprError::Unsupported`] for a complete call with a keyword, starred
///   or generator argument, a subscript, tuple, list, dict or set display,
///   generator, or `is` with a right operand other than `None`;
/// - [`ExprError::TooDeep`] when parentheses, call arguments, unary
///   operators, `not`, `**` exponents and `else` branches nest deeper than
///   [`MAX_EXPR_DEPTH`], or
///   when more than [`MAX_EXPR_DEPTH`] operations lie between the result and
///   one of its operands, so `1+1+…+1` with more than 65 terms is too deep.
pub(crate) fn parse(
    tokens: &[Spanned<'_>],
    len: usize,
) -> Result<Expr, ExprError> {
    let mut parser = Parser {
        tokens,
        pos: 0,
        depth: 0,
        len,
    };
    let parsed = parser.expr()?;
    match parser.tokens.get(parser.pos) {
        Some(extra) => Err(ExprError::Syntax {
            offset: extra.offset,
        }),
        None => Ok(parsed.expr),
    }
}

/// The parser's state.
struct Parser<'t, 'a> {
    /// All tokens.
    tokens: &'t [Spanned<'a>],
    /// Index of the next token.
    pos: usize,
    /// Current nesting of parentheses, unary operators and right-recursive
    /// operands: the parser's own recursion.
    depth: usize,
    /// Length of the source, the offset of errors at its end.
    len: usize,
}

/// A parsed expression and the height of its tree: the most operations
/// between it and one of its operands.
struct Parsed {
    /// The expression.
    expr: Expr,
    /// The height of its tree, at most [`MAX_EXPR_DEPTH`].
    height: usize,
}

impl Parsed {
    /// An expression without operands.
    fn leaf(expr: Expr) -> Self {
        Self { expr, height: 0 }
    }

    /// `expr`, an operation whose highest operand has height `operands`.
    ///
    /// # Errors
    ///
    /// [`ExprError::TooDeep`] when its height exceeds [`MAX_EXPR_DEPTH`], so
    /// no tree deeper than that is built and evaluating or dropping one
    /// recurses at most that deep.
    fn node(
        expr: Expr,
        operands: usize,
    ) -> Result<Self, ExprError> {
        if operands >= MAX_EXPR_DEPTH {
            return Err(ExprError::TooDeep);
        }
        Ok(Self {
            expr,
            height: operands + 1,
        })
    }

    /// The boxed expression, for an operand.
    fn boxed(self) -> Box<Expr> {
        Box::new(self.expr)
    }
}

/// An [`ExprError::Unsupported`] naming `construct`.
fn unsupported(construct: &str) -> ExprError {
    ExprError::Unsupported {
        construct: construct.into(),
    }
}

/// The arithmetic operation `left op right`.
fn arith(
    op: Arith,
    left: Parsed,
    right: Parsed,
) -> Result<Parsed, ExprError> {
    let operands = left.height.max(right.height);
    Parsed::node(
        Expr::Arith {
            op,
            left: left.boxed(),
            right: right.boxed(),
        },
        operands,
    )
}

impl<'a> Parser<'_, 'a> {
    /// The next token, not consumed.
    fn peek(&self) -> Option<&Token<'a>> {
        self.tokens.get(self.pos).map(|spanned| &spanned.token)
    }

    /// The offset of the next token, or the source length at the end.
    fn offset(&self) -> usize {
        self.tokens
            .get(self.pos)
            .map_or(self.len, |spanned| spanned.offset)
    }

    /// A syntax error at the next token.
    fn syntax(&self) -> ExprError {
        ExprError::Syntax {
            offset: self.offset(),
        }
    }

    /// Consumes the next token if it is `expected`.
    fn eat(
        &mut self,
        expected: &Token<'_>,
    ) -> bool {
        let found = self.peek() == Some(expected);
        if found {
            self.pos += 1;
        }
        found
    }

    /// Consumes the next token if it is the keyword `keyword`.
    fn eat_keyword(
        &mut self,
        keyword: Keyword,
    ) -> bool {
        self.eat(&Token::Keyword(keyword))
    }

    /// Consumes the next token if it is the punctuation mark `punct`.
    fn eat_punct(
        &mut self,
        punct: Punct,
    ) -> bool {
        self.eat(&Token::Punct(punct))
    }

    /// Runs `parse` one nesting level deeper.
    fn nested<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, ExprError>,
    ) -> Result<T, ExprError> {
        if self.depth >= MAX_EXPR_DEPTH {
            return Err(ExprError::TooDeep);
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }

    /// `expr := or_test ['if' or_test 'else' expr]`
    fn expr(&mut self) -> Result<Parsed, ExprError> {
        let then = self.or_test()?;
        if !self.eat_keyword(Keyword::If) {
            return Ok(then);
        }
        let condition = self.or_test()?;
        if !self.eat_keyword(Keyword::Else) {
            return Err(self.syntax());
        }
        let otherwise = self.nested(Self::expr)?;
        let operands = then.height.max(condition.height).max(otherwise.height);
        Parsed::node(
            Expr::Ternary {
                condition: condition.boxed(),
                then: then.boxed(),
                otherwise: otherwise.boxed(),
            },
            operands,
        )
    }

    /// `or_test := and_test ('or' and_test)*`
    fn or_test(&mut self) -> Result<Parsed, ExprError> {
        let mut left = self.and_test()?;
        while self.eat_keyword(Keyword::Or) {
            let right = self.and_test()?;
            let operands = left.height.max(right.height);
            left = Parsed::node(Expr::Or(left.boxed(), right.boxed()), operands)?;
        }
        Ok(left)
    }

    /// `and_test := not_test ('and' not_test)*`
    fn and_test(&mut self) -> Result<Parsed, ExprError> {
        let mut left = self.not_test()?;
        while self.eat_keyword(Keyword::And) {
            let right = self.not_test()?;
            let operands = left.height.max(right.height);
            left = Parsed::node(Expr::And(left.boxed(), right.boxed()), operands)?;
        }
        Ok(left)
    }

    /// `not_test := 'not' not_test | comparison`
    fn not_test(&mut self) -> Result<Parsed, ExprError> {
        if self.eat_keyword(Keyword::Not) {
            let operand = self.nested(Self::not_test)?;
            let operands = operand.height;
            Parsed::node(Expr::Not(operand.boxed()), operands)
        } else {
            self.comparison()
        }
    }

    /// `comparison := sum (comp_op sum)*`
    fn comparison(&mut self) -> Result<Parsed, ExprError> {
        let first = self.sum()?;
        let mut operands = first.height;
        let mut rest = Vec::new();
        while let Some(op) = self.compare_op()? {
            let operand = self.sum()?;
            if matches!(op, Compare::Is | Compare::IsNot)
                && operand.expr != Expr::Literal(Value::None)
            {
                return Err(unsupported("is with an operand other than None"));
            }
            operands = operands.max(operand.height);
            rest.push((op, operand.expr));
        }
        if rest.is_empty() {
            Ok(first)
        } else {
            Parsed::node(
                Expr::Compare {
                    first: first.boxed(),
                    rest,
                },
                operands,
            )
        }
    }

    /// Consumes a comparison operator if one follows.
    fn compare_op(&mut self) -> Result<Option<Compare>, ExprError> {
        let op = match self.peek() {
            Some(Token::Punct(Punct::Eq)) => Compare::Eq,
            Some(Token::Punct(Punct::Ne)) => Compare::Ne,
            Some(Token::Punct(Punct::Lt)) => Compare::Order(Order::Lt),
            Some(Token::Punct(Punct::Le)) => Compare::Order(Order::Le),
            Some(Token::Punct(Punct::Gt)) => Compare::Order(Order::Gt),
            Some(Token::Punct(Punct::Ge)) => Compare::Order(Order::Ge),
            Some(Token::Keyword(Keyword::In)) => Compare::In,
            Some(Token::Keyword(Keyword::Not)) => {
                self.pos += 1;
                if !self.eat_keyword(Keyword::In) {
                    return Err(self.syntax());
                }
                return Ok(Some(Compare::NotIn));
            }
            Some(Token::Keyword(Keyword::Is)) => {
                self.pos += 1;
                let negated = self.eat_keyword(Keyword::Not);
                return Ok(Some(if negated { Compare::IsNot } else { Compare::Is }));
            }
            _ => return Ok(None),
        };
        self.pos += 1;
        Ok(Some(op))
    }

    /// `sum := term (('+' | '-') term)*`
    fn sum(&mut self) -> Result<Parsed, ExprError> {
        let mut left = self.term()?;
        loop {
            let op = if self.eat_punct(Punct::Plus) {
                Arith::Add
            } else if self.eat_punct(Punct::Minus) {
                Arith::Sub
            } else {
                return Ok(left);
            };
            let right = self.term()?;
            left = arith(op, left, right)?;
        }
    }

    /// `term := factor (('*' | '/' | '//' | '%') factor)*`
    fn term(&mut self) -> Result<Parsed, ExprError> {
        let mut left = self.factor()?;
        loop {
            let op = if self.eat_punct(Punct::Star) {
                Arith::Mul
            } else if self.eat_punct(Punct::Slash) {
                Arith::Div
            } else if self.eat_punct(Punct::DoubleSlash) {
                Arith::FloorDiv
            } else if self.eat_punct(Punct::Percent) {
                Arith::Mod
            } else {
                return Ok(left);
            };
            let right = self.factor()?;
            left = arith(op, left, right)?;
        }
    }

    /// `factor := ('+' | '-') factor | power`
    fn factor(&mut self) -> Result<Parsed, ExprError> {
        let build = if self.eat_punct(Punct::Minus) {
            Expr::Negate
        } else if self.eat_punct(Punct::Plus) {
            Expr::Plus
        } else {
            return self.power();
        };
        let operand = self.nested(Self::factor)?;
        let operands = operand.height;
        Parsed::node(build(operand.boxed()), operands)
    }

    /// `power := primary ['**' factor]`
    fn power(&mut self) -> Result<Parsed, ExprError> {
        let base = self.primary()?;
        if !self.eat_punct(Punct::DoubleStar) {
            return Ok(base);
        }
        let exponent = self.nested(Self::factor)?;
        arith(Arith::Pow, base, exponent)
    }

    /// `primary := atom ('.' NAME | '(' [args] ')')*`; a subscript trailer
    /// is unsupported.
    fn primary(&mut self) -> Result<Parsed, ExprError> {
        let mut value = self.atom()?;
        loop {
            match self.peek() {
                Some(Token::Punct(Punct::Dot)) => {
                    self.pos += 1;
                    let Some(Token::Name(name)) = self.peek() else {
                        return Err(self.syntax());
                    };
                    let name = (*name).into();
                    self.pos += 1;
                    let operands = value.height;
                    value = Parsed::node(
                        Expr::Attribute {
                            value: value.boxed(),
                            name,
                        },
                        operands,
                    )?;
                }
                Some(Token::Punct(Punct::LParen)) => value = self.call(value)?,
                Some(Token::Punct(Punct::LBracket)) => return Err(self.skip_group("subscript")),
                _ => return Ok(value),
            }
        }
    }

    /// The call of `function` whose opening parenthesis is the next token:
    /// `args := expr (',' expr)* [',']`. A keyword, starred or generator
    /// argument is unsupported.
    fn call(
        &mut self,
        function: Parsed,
    ) -> Result<Parsed, ExprError> {
        let open = self.pos;
        self.pos += 1;
        let mut operands = function.height;
        let mut args = Vec::new();
        while !self.eat_punct(Punct::RParen) {
            let construct = match (self.peek(), self.tokens.get(self.pos + 1)) {
                (Some(Token::Name(_)), Some(next)) if next.token == Token::Punct(Punct::Assign) => {
                    Some("keyword argument")
                }
                (Some(Token::Punct(Punct::Star | Punct::DoubleStar)), _) => {
                    Some("starred argument")
                }
                _ => None,
            };
            if let Some(construct) = construct {
                self.pos = open;
                return Err(self.skip_group(construct));
            }
            let arg = self.nested(Self::expr)?;
            operands = operands.max(arg.height);
            args.push(arg.expr);
            match self.peek() {
                Some(Token::Punct(Punct::Comma)) => self.pos += 1,
                Some(Token::Punct(Punct::RParen)) => {}
                Some(Token::Keyword(Keyword::For)) => {
                    self.pos = open;
                    return Err(self.skip_group("generator"));
                }
                _ => return Err(self.syntax()),
            }
        }
        Parsed::node(
            Expr::Call {
                function: function.boxed(),
                args,
            },
            operands,
        )
    }

    /// `atom := NAME | literal | '(' expr ')'`; displays are unsupported.
    fn atom(&mut self) -> Result<Parsed, ExprError> {
        let Some(token) = self.peek() else {
            return Err(self.syntax());
        };
        let atom = match token {
            Token::Name(name) => Expr::Name((*name).into()),
            Token::Literal(value) => Expr::Literal(value.clone()),
            Token::Punct(Punct::LParen) => return self.parenthesised(),
            Token::Punct(Punct::LBracket) => return Err(self.skip_group("list display")),
            Token::Punct(Punct::LBrace) => return Err(self.skip_group("dict or set display")),
            Token::Keyword(_) | Token::Punct(_) => return Err(self.syntax()),
        };
        self.pos += 1;
        Ok(Parsed::leaf(atom))
    }

    /// A parenthesised expression; a tuple or generator is unsupported.
    fn parenthesised(&mut self) -> Result<Parsed, ExprError> {
        let open = self.pos;
        self.pos += 1;
        if self.peek() == Some(&Token::Punct(Punct::RParen)) {
            self.pos = open;
            return Err(self.skip_group("tuple display"));
        }
        let inner = self.nested(Self::expr)?;
        let construct = match self.peek() {
            Some(Token::Punct(Punct::RParen)) => {
                self.pos += 1;
                return Ok(inner);
            }
            Some(Token::Punct(Punct::Comma)) => "tuple display",
            Some(Token::Keyword(Keyword::For)) => "generator",
            _ => return Err(self.syntax()),
        };
        self.pos = open;
        Err(self.skip_group(construct))
    }

    /// The error for an unsupported `construct` whose opening bracket is the
    /// next token: [`ExprError::Unsupported`] if its brackets close, else
    /// [`ExprError::Syntax`] at the first bracket that does not match, or at
    /// the end.
    fn skip_group(
        &mut self,
        construct: &str,
    ) -> ExprError {
        let mut open = Vec::new();
        while let Some(token) = self.peek() {
            let closer = match token {
                Token::Punct(Punct::LParen) => Some(Punct::RParen),
                Token::Punct(Punct::LBracket) => Some(Punct::RBracket),
                Token::Punct(Punct::LBrace) => Some(Punct::RBrace),
                _ => None,
            };
            if let Some(closer) = closer {
                open.push(closer);
            } else if let Token::Punct(punct @ (Punct::RParen | Punct::RBracket | Punct::RBrace)) =
                token
            {
                if open.pop() != Some(*punct) {
                    return self.syntax();
                }
                if open.is_empty() {
                    return unsupported(construct);
                }
            }
            self.pos += 1;
        }
        self.syntax()
    }
}

#[cfg(test)]
mod tests;
