//! The precedence-climbing parser of the expression subset.

use super::{
    ExprError, MAX_EXPR_DEPTH,
    lex::{Keyword, Punct, Spanned, Token},
    value::{Arith, Order, Value},
};
use std::collections::BTreeSet;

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

/// What a comprehension binds each value of its iterable to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// `for x in …`: the value itself.
    Name(String),
    /// `for x, y in …` or `for (x, y) in …`: each element of the value, which
    /// must have one per name.
    Unpack(Vec<String>),
}

/// A subscript, slice, display or comprehension: the expressions that build
/// or take apart a container.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Container {
    /// `value[index]`.
    Subscript {
        /// The expression before the brackets.
        value: Box<Expr>,
        /// The index or key.
        index: Box<Expr>,
    },
    /// `value[lower:upper:step]`, each bound optional.
    Slice {
        /// The expression before the brackets.
        value: Box<Expr>,
        /// The first position, if given.
        lower: Option<Box<Expr>>,
        /// The position the slice stops before, if given.
        upper: Option<Box<Expr>>,
        /// The step, if given.
        step: Option<Box<Expr>>,
    },
    /// A list display `[a, b]`.
    List(Vec<Expr>),
    /// A tuple display `(a, b)`, `(a,)` or `()`.
    Tuple(Vec<Expr>),
    /// A dict display `{k: v}`, each key with its value.
    Dict(Vec<(Expr, Expr)>),
    /// A list comprehension `[element for target in iterable if condition]`.
    Comprehension {
        /// The expression giving each element.
        element: Box<Expr>,
        /// The names each value of the iterable is bound to.
        target: Target,
        /// The expression giving the values to iterate.
        iterable: Box<Expr>,
        /// The condition a value must meet to give an element, if any.
        condition: Option<Box<Expr>>,
    },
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
    /// `function(args…, name=value…)`.
    Call {
        /// The expression before the parentheses.
        function: Box<Expr>,
        /// The positional arguments, in order.
        args: Vec<Expr>,
        /// The keyword arguments, each a distinct name and its value, in
        /// order.
        keywords: Vec<(String, Expr)>,
    },
    /// A subscript, slice, display or comprehension.
    Container(Container),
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
/// unary operator on its left); attribute access `x.name`, calls
/// `f(a, b, k=c)` with positional arguments before distinct keyword
/// arguments, subscripts `x[i]` and slices `x[a:b:c]` with each bound
/// optional; and atoms: names, literals, parenthesised expressions, tuple
/// displays `()`, `(a,)`, `(a, b)`, list displays `[a, b]`, dict displays
/// `{k: v}` and list comprehensions `[e for t in it]` with an optional
/// `if` condition, whose target `t` is a name or several names separated
/// by commas, optionally in parentheses. A trailing comma is allowed in
/// every list.
///
/// # Errors
///
/// - [`ExprError::Syntax`] at the first token that does not fit the grammar,
///   including an unclosed bracket (offset `len` at the end of input), a
///   positional argument after a keyword argument and a repeated keyword
///   argument;
/// - [`ExprError::Unsupported`] for a complete call with a starred or
///   generator argument, a subscript with several indices, a starred
///   display element, a set display, a generator, a dict or set
///   comprehension, a comprehension with several `for` or `if` clauses or a
///   target other than names, or `is` with a right operand other than
///   `None`;
/// - [`ExprError::TooDeep`] when parentheses, brackets, call arguments,
///   unary operators, `not`, `**` exponents and `else` branches nest deeper
///   than [`MAX_EXPR_DEPTH`], or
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
        None => Ok(*parsed.expr),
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
/// between it and one of its operands. The expression is boxed, so the
/// parser's frames, which hold several of these at each level of its
/// recursion, stay small.
struct Parsed {
    /// The expression.
    expr: Box<Expr>,
    /// The height of its tree, at most [`MAX_EXPR_DEPTH`].
    height: usize,
}

impl Parsed {
    /// An expression without operands.
    fn leaf(expr: Expr) -> Self {
        Self {
            expr: Box::new(expr),
            height: 0,
        }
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
            expr: Box::new(expr),
            height: operands + 1,
        })
    }

    /// The boxed expression, for an operand.
    fn boxed(self) -> Box<Expr> {
        self.expr
    }
}

/// The arguments of a call, as [`Parser::argument`] collects them.
struct Arguments<'a> {
    /// The index of the call's opening parenthesis.
    open: usize,
    /// The height of the highest argument, or of the function.
    operands: usize,
    /// The positional arguments, in order.
    positional: Vec<Expr>,
    /// The keyword arguments, each a name and its value, in order.
    keywords: Vec<(String, Expr)>,
    /// The keyword names given so far.
    seen: BTreeSet<&'a str>,
}

/// The binary operator levels of [`Parser::binary`], loosest first. A
/// prefix `not` binds as tightly as a comparison: its operand and that of
/// `and` are parsed from [`Level::Comparison`] on, where a `not` may start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    /// `or`
    Or,
    /// `and`
    And,
    /// The comparison operators, and a prefix `not`.
    Comparison,
    /// `+` and `-`
    Sum,
    /// `*`, `/`, `//` and `%`
    Term,
}

/// A grammar rule [`Parser::nested`] parses one nesting level deeper.
#[derive(Debug, Clone, Copy)]
enum Rule {
    /// `expr`, the whole grammar.
    Expr,
    /// The binary operators binding at least as tightly as the level.
    Binary(Level),
    /// `factor`: a unary operator's operand or a `**` exponent.
    Factor,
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

/// The operation of `level` on `left` and `right`: the arithmetic `op`,
/// or `or` or `and` when there is none.
fn operation_node(
    left: Parsed,
    op: Option<Arith>,
    level: Level,
    right: Parsed,
) -> Result<Parsed, ExprError> {
    if let Some(op) = op {
        return arith(op, left, right);
    }
    let operands = left.height.max(right.height);
    let expr = if level == Level::Or {
        Expr::Or(left.boxed(), right.boxed())
    } else {
        Expr::And(left.boxed(), right.boxed())
    };
    Parsed::node(expr, operands)
}

/// The call of `function` with the arguments `args`.
fn call_node(
    function: Parsed,
    args: Arguments<'_>,
) -> Result<Parsed, ExprError> {
    Parsed::node(
        Expr::Call {
            function: function.boxed(),
            args: args.positional,
            keywords: args.keywords,
        },
        args.operands,
    )
}

// The functions below that parse an operand of an enclosing construct stay
// on the stack while the operand is parsed, once per bracket of a nested
// expression; they keep their own locals few and leave the rest of their
// construct to a helper called after the operand, so that the deepest
// expression takes little stack in a debug build: about 0.9 KiB per
// parenthesis, measured on x86-64 with the nightly of 2026-11-28.
impl<'a> Parser<'_, 'a> {
    /// The next token, not consumed.
    fn peek(&self) -> Option<&Token<'a>> {
        self.tokens.get(self.pos).map(|spanned| &spanned.token)
    }

    /// Whether the next token is the punctuation mark `punct`.
    fn at_punct(
        &self,
        punct: Punct,
    ) -> bool {
        matches!(self.peek(), Some(Token::Punct(next)) if *next == punct)
    }

    /// Whether the next token is the keyword `keyword`.
    fn at_keyword(
        &self,
        keyword: Keyword,
    ) -> bool {
        matches!(self.peek(), Some(Token::Keyword(next)) if *next == keyword)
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

    /// Consumes the next token if it is the keyword `keyword`.
    fn eat_keyword(
        &mut self,
        keyword: Keyword,
    ) -> bool {
        let found = self.at_keyword(keyword);
        if found {
            self.pos += 1;
        }
        found
    }

    /// Consumes the next token if it is the punctuation mark `punct`.
    fn eat_punct(
        &mut self,
        punct: Punct,
    ) -> bool {
        let found = self.at_punct(punct);
        if found {
            self.pos += 1;
        }
        found
    }

    /// Parses `rule` one nesting level deeper.
    fn nested(
        &mut self,
        rule: Rule,
    ) -> Result<Parsed, ExprError> {
        if self.depth >= MAX_EXPR_DEPTH {
            return Err(ExprError::TooDeep);
        }
        self.depth += 1;
        let result = match rule {
            Rule::Expr => self.expr(),
            Rule::Binary(level) => self.binary(level),
            Rule::Factor => self.factor(),
        };
        self.depth -= 1;
        result
    }

    /// `expr := or_test ['if' or_test 'else' expr]`
    fn expr(&mut self) -> Result<Parsed, ExprError> {
        match self.binary(Level::Or) {
            Ok(then) if self.at_keyword(Keyword::If) => self.ternary(then),
            result => result,
        }
    }

    /// The ternary whose `then` value is parsed and whose `if` is the next
    /// token.
    fn ternary(
        &mut self,
        then: Parsed,
    ) -> Result<Parsed, ExprError> {
        self.pos += 1;
        let condition = self.binary(Level::Or)?;
        if !self.eat_keyword(Keyword::Else) {
            return Err(self.syntax());
        }
        let otherwise = self.nested(Rule::Expr)?;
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

    /// The operators from `or` to `* / // %` that bind at least as tightly
    /// as `min`, by precedence climbing:
    ///
    /// ```text
    /// or_test    := and_test ('or' and_test)*
    /// and_test   := not_test ('and' not_test)*
    /// not_test   := 'not' not_test | comparison
    /// comparison := sum (comp_op sum)*
    /// sum        := term (('+' | '-') term)*
    /// term       := factor (('*' | '/' | '//' | '%') factor)*
    /// ```
    fn binary(
        &mut self,
        min: Level,
    ) -> Result<Parsed, ExprError> {
        let first = if min <= Level::Comparison && self.at_keyword(Keyword::Not) {
            self.not()
        } else {
            self.factor()
        };
        match first {
            Ok(left) => self.operators(left, min),
            Err(error) => Err(error),
        }
    }

    /// `'not' not_test`, the `not` being the next token.
    fn not(&mut self) -> Result<Parsed, ExprError> {
        self.pos += 1;
        let operand = self.nested(Rule::Binary(Level::Comparison))?;
        let operands = operand.height;
        Parsed::node(Expr::Not(operand.boxed()), operands)
    }

    /// The operators binding at least as tightly as `min` that follow the
    /// parsed operand `left`, each applied to the operation before it.
    fn operators(
        &mut self,
        mut left: Parsed,
        min: Level,
    ) -> Result<Parsed, ExprError> {
        while let Some(level) = self.level().filter(|&level| level >= min) {
            let result = if level == Level::Comparison {
                self.comparison(left)
            } else {
                self.operation(left, level)
            };
            left = result?;
        }
        Ok(left)
    }

    /// The level of the binary operator the next token starts, if any; a
    /// `not` there starts `not in`.
    fn level(&self) -> Option<Level> {
        Some(match self.peek()? {
            Token::Keyword(Keyword::Or) => Level::Or,
            Token::Keyword(Keyword::And) => Level::And,
            Token::Keyword(Keyword::In | Keyword::Not | Keyword::Is)
            | Token::Punct(Punct::Eq | Punct::Ne | Punct::Lt | Punct::Le | Punct::Gt | Punct::Ge) => {
                Level::Comparison
            }
            Token::Punct(Punct::Plus | Punct::Minus) => Level::Sum,
            Token::Punct(Punct::Star | Punct::Slash | Punct::DoubleSlash | Punct::Percent) => {
                Level::Term
            }
            _ => return None,
        })
    }

    /// The boolean or arithmetic operation of `level`, not
    /// [`Level::Comparison`], whose left operand is the parsed `left` and
    /// whose operator is the next token; its right operand binds tighter.
    fn operation(
        &mut self,
        left: Parsed,
        level: Level,
    ) -> Result<Parsed, ExprError> {
        let op = match self.peek() {
            Some(Token::Keyword(_)) => None,
            Some(Token::Punct(Punct::Plus)) => Some(Arith::Add),
            Some(Token::Punct(Punct::Minus)) => Some(Arith::Sub),
            Some(Token::Punct(Punct::Star)) => Some(Arith::Mul),
            Some(Token::Punct(Punct::Slash)) => Some(Arith::Div),
            Some(Token::Punct(Punct::DoubleSlash)) => Some(Arith::FloorDiv),
            _ => Some(Arith::Mod),
        };
        self.pos += 1;
        let right = match level {
            Level::Or => self.binary(Level::And),
            Level::And => self.binary(Level::Comparison),
            Level::Sum | Level::Comparison => self.binary(Level::Term),
            Level::Term => self.factor(),
        };
        match right {
            Ok(right) => operation_node(left, op, level, right),
            Err(error) => Err(error),
        }
    }

    /// The comparison chain whose first operand is the parsed `first` and
    /// whose first operator is the next token: `comparison := sum (comp_op
    /// sum)*`.
    fn comparison(
        &mut self,
        first: Parsed,
    ) -> Result<Parsed, ExprError> {
        let mut operands = first.height;
        let mut rest = Vec::new();
        while let Some(op) = self.compare_op()? {
            let operand = self.binary(Level::Sum)?;
            if matches!(op, Compare::Is | Compare::IsNot)
                && *operand.expr != Expr::Literal(Value::None)
            {
                return Err(unsupported("is with an operand other than None"));
            }
            operands = operands.max(operand.height);
            rest.push((op, *operand.expr));
        }
        Parsed::node(
            Expr::Compare {
                first: first.boxed(),
                rest,
            },
            operands,
        )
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

    /// `factor := ('+' | '-') factor | power`, with `power := primary ['**'
    /// factor]` and `primary := atom ('.' NAME | '(' [args] ')' | '['
    /// subscript ']')*`.
    fn factor(&mut self) -> Result<Parsed, ExprError> {
        if matches!(self.peek(), Some(Token::Punct(Punct::Minus | Punct::Plus))) {
            return self.unary();
        }
        match self.atom() {
            Ok(atom) => self.trailers(atom),
            Err(error) => Err(error),
        }
    }

    /// A unary `+` or `-`, the next token, and its operand.
    fn unary(&mut self) -> Result<Parsed, ExprError> {
        let build = if self.eat_punct(Punct::Minus) {
            Expr::Negate
        } else {
            self.pos += 1;
            Expr::Plus
        };
        let operand = self.nested(Rule::Factor)?;
        let operands = operand.height;
        Parsed::node(build(operand.boxed()), operands)
    }

    /// The attribute accesses, calls and subscripts that follow the parsed
    /// `value`, then a `**` and its exponent if one follows.
    fn trailers(
        &mut self,
        mut value: Parsed,
    ) -> Result<Parsed, ExprError> {
        loop {
            let result = match self.peek() {
                Some(Token::Punct(Punct::Dot)) => self.attribute(value),
                Some(Token::Punct(Punct::LParen)) => self.call(value),
                Some(Token::Punct(Punct::LBracket)) => self.subscript(value),
                Some(Token::Punct(Punct::DoubleStar)) => return self.power(value),
                _ => return Ok(value),
            };
            value = result?;
        }
    }

    /// `value ** factor`, the `**` being the next token.
    fn power(
        &mut self,
        value: Parsed,
    ) -> Result<Parsed, ExprError> {
        self.pos += 1;
        let exponent = self.nested(Rule::Factor)?;
        arith(Arith::Pow, value, exponent)
    }

    /// `value.NAME`, the `.` being the next token.
    fn attribute(
        &mut self,
        value: Parsed,
    ) -> Result<Parsed, ExprError> {
        self.pos += 1;
        let Some(Token::Name(name)) = self.peek() else {
            return Err(self.syntax());
        };
        let name = (*name).into();
        self.pos += 1;
        let operands = value.height;
        Parsed::node(
            Expr::Attribute {
                value: value.boxed(),
                name,
            },
            operands,
        )
    }

    /// The subscript of `value` whose opening bracket is the next token:
    /// `subscript := expr | [expr] ':' [expr] [':' [expr]]`. Several
    /// indices separated by commas are unsupported.
    fn subscript(
        &mut self,
        value: Parsed,
    ) -> Result<Parsed, ExprError> {
        let open = self.pos;
        self.pos += 1;
        let mut operands = value.height;
        let lower = self.slice_bound(&mut operands)?;
        let expr = if self.at_punct(Punct::Colon) {
            self.slice(value, lower, &mut operands)?
        } else if let Some(index) = lower {
            Container::Subscript {
                value: value.boxed(),
                index,
            }
        } else {
            return Err(self.syntax());
        };
        match self.peek() {
            Some(Token::Punct(Punct::RBracket)) => self.pos += 1,
            Some(Token::Punct(Punct::Comma)) => {
                self.pos = open;
                return Err(self.skip_group("subscript with several indices"));
            }
            _ => return Err(self.syntax()),
        }
        Parsed::node(Expr::Container(expr), operands)
    }

    /// The slice of `value` from the parsed `lower` bound, the `:` after it
    /// being the next token; `operands` grows to the height of each bound.
    fn slice(
        &mut self,
        value: Parsed,
        lower: Option<Box<Expr>>,
        operands: &mut usize,
    ) -> Result<Container, ExprError> {
        self.pos += 1;
        let upper = self.slice_bound(operands)?;
        let step = if self.eat_punct(Punct::Colon) {
            self.slice_bound(operands)?
        } else {
            None
        };
        Ok(Container::Slice {
            value: value.boxed(),
            lower,
            upper,
            step,
        })
    }

    /// A slice bound or index, absent when a `:` or `]` follows; `operands`
    /// grows to its height.
    fn slice_bound(
        &mut self,
        operands: &mut usize,
    ) -> Result<Option<Box<Expr>>, ExprError> {
        if matches!(
            self.peek(),
            Some(Token::Punct(Punct::Colon | Punct::RBracket))
        ) {
            return Ok(None);
        }
        match self.nested(Rule::Expr) {
            Ok(bound) => {
                *operands = (*operands).max(bound.height);
                Ok(Some(bound.boxed()))
            }
            Err(error) => Err(error),
        }
    }

    /// The call of `function` whose opening parenthesis is the next token:
    /// `args := arg (',' arg)* [',']` with `arg := expr | NAME '=' expr`,
    /// keyword arguments after positional ones and each keyword once. A
    /// starred or generator argument is unsupported.
    fn call(
        &mut self,
        function: Parsed,
    ) -> Result<Parsed, ExprError> {
        let mut args = Arguments {
            open: self.pos,
            operands: function.height,
            positional: Vec::new(),
            keywords: Vec::new(),
            seen: BTreeSet::new(),
        };
        self.pos += 1;
        while !self.eat_punct(Punct::RParen) {
            self.argument(&mut args)?;
        }
        call_node(function, args)
    }

    /// One argument of the call whose arguments `args` collects, and the
    /// comma after it.
    fn argument(
        &mut self,
        args: &mut Arguments<'a>,
    ) -> Result<(), ExprError> {
        let keyword = self.keyword(args)?;
        match self.nested(Rule::Expr) {
            Ok(arg) => self.argument_end(args, keyword, arg),
            Err(error) => Err(error),
        }
    }

    /// The name of the keyword argument starting at the next token, which
    /// is consumed with its `=`, or `None` for a positional argument.
    fn keyword(
        &mut self,
        args: &mut Arguments<'a>,
    ) -> Result<Option<&'a str>, ExprError> {
        if matches!(
            self.peek(),
            Some(Token::Punct(Punct::Star | Punct::DoubleStar))
        ) {
            self.pos = args.open;
            return Err(self.skip_group("starred argument"));
        }
        let keyword = match (self.peek(), self.tokens.get(self.pos + 1)) {
            (Some(Token::Name(name)), Some(next)) if next.token == Token::Punct(Punct::Assign) => {
                Some(*name)
            }
            _ => None,
        };
        if let Some(keyword) = keyword {
            if !args.seen.insert(keyword) {
                return Err(self.syntax());
            }
            self.pos += 2;
        } else if !args.keywords.is_empty() {
            return Err(self.syntax());
        }
        Ok(keyword)
    }

    /// Adds the parsed `arg`, named `keyword` if it is a keyword argument,
    /// to `args`, and consumes the comma after it.
    fn argument_end(
        &mut self,
        args: &mut Arguments<'a>,
        keyword: Option<&'a str>,
        arg: Parsed,
    ) -> Result<(), ExprError> {
        args.operands = args.operands.max(arg.height);
        match keyword {
            Some(keyword) => args.keywords.push((keyword.to_owned(), *arg.expr)),
            None => args.positional.push(*arg.expr),
        }
        match self.peek() {
            Some(Token::Punct(Punct::Comma)) => self.pos += 1,
            Some(Token::Punct(Punct::RParen)) => {}
            Some(Token::Keyword(Keyword::For)) => {
                self.pos = args.open;
                return Err(self.skip_group("generator"));
            }
            _ => return Err(self.syntax()),
        }
        Ok(())
    }

    /// `atom := NAME | literal | '(' … ')' | '[' … ']' | '{' … '}'`
    fn atom(&mut self) -> Result<Parsed, ExprError> {
        match self.peek() {
            Some(Token::Punct(Punct::LParen)) => self.parenthesised(),
            Some(Token::Punct(Punct::LBracket)) => self.list(),
            Some(Token::Punct(Punct::LBrace)) => self.dict(),
            _ => self.leaf(),
        }
    }

    /// A name or a literal.
    fn leaf(&mut self) -> Result<Parsed, ExprError> {
        let leaf = match self.peek() {
            Some(Token::Name(name)) => Expr::Name((*name).into()),
            Some(Token::Literal(value)) => Expr::Literal(value.clone()),
            _ => return Err(self.syntax()),
        };
        self.pos += 1;
        Ok(Parsed::leaf(leaf))
    }

    /// A parenthesised expression or a tuple display; a generator is
    /// unsupported.
    fn parenthesised(&mut self) -> Result<Parsed, ExprError> {
        let open = self.pos;
        self.pos += 1;
        if self.eat_punct(Punct::RParen) {
            return Ok(Parsed::leaf(Expr::Container(Container::Tuple(Vec::new()))));
        }
        match self.element(open) {
            Ok(first) => self.parenthesised_rest(open, first),
            Err(error) => Err(error),
        }
    }

    /// The rest of a parenthesised expression or tuple display whose
    /// opening parenthesis is at `open`, after its parsed `first` element.
    fn parenthesised_rest(
        &mut self,
        open: usize,
        first: Parsed,
    ) -> Result<Parsed, ExprError> {
        match self.peek() {
            Some(Token::Punct(Punct::RParen)) => {
                self.pos += 1;
                Ok(first)
            }
            Some(Token::Punct(Punct::Comma)) => {
                let (items, operands) = self.elements(open, first, Punct::RParen)?;
                Parsed::node(Expr::Container(Container::Tuple(items)), operands)
            }
            Some(Token::Keyword(Keyword::For)) => {
                self.pos = open;
                Err(self.skip_group("generator"))
            }
            _ => Err(self.syntax()),
        }
    }

    /// A list display or comprehension.
    fn list(&mut self) -> Result<Parsed, ExprError> {
        let open = self.pos;
        self.pos += 1;
        if self.eat_punct(Punct::RBracket) {
            return Ok(Parsed::leaf(Expr::Container(Container::List(Vec::new()))));
        }
        match self.element(open) {
            Ok(first) => self.list_rest(open, first),
            Err(error) => Err(error),
        }
    }

    /// The rest of a list display or comprehension whose opening bracket
    /// is at `open`, after its parsed `first` element.
    fn list_rest(
        &mut self,
        open: usize,
        first: Parsed,
    ) -> Result<Parsed, ExprError> {
        if self.eat_keyword(Keyword::For) {
            return self.comprehension(open, first);
        }
        let (items, operands) = self.elements(open, first, Punct::RBracket)?;
        Parsed::node(Expr::Container(Container::List(items)), operands)
    }

    /// An element of a display whose opening bracket is at `open`; a
    /// starred element is unsupported.
    fn element(
        &mut self,
        open: usize,
    ) -> Result<Parsed, ExprError> {
        if matches!(
            self.peek(),
            Some(Token::Punct(Punct::Star | Punct::DoubleStar))
        ) {
            self.pos = open;
            return Err(self.skip_group("starred element"));
        }
        self.nested(Rule::Expr)
    }

    /// The elements of a display whose opening bracket is at `open`, from
    /// the parsed `first` to the closing `close`, separated by commas with
    /// an optional trailing one; and the height of the highest.
    fn elements(
        &mut self,
        open: usize,
        first: Parsed,
        close: Punct,
    ) -> Result<(Vec<Expr>, usize), ExprError> {
        let mut operands = first.height;
        let mut items = vec![*first.expr];
        loop {
            if self.eat_punct(close) {
                return Ok((items, operands));
            }
            if !self.eat_punct(Punct::Comma) {
                return Err(self.syntax());
            }
            if self.eat_punct(close) {
                return Ok((items, operands));
            }
            let item = self.element(open)?;
            operands = operands.max(item.height);
            items.push(*item.expr);
        }
    }

    /// The rest of a list comprehension whose opening bracket is at `open`,
    /// after its `element` and `for`: `target 'in' or_test ['if' or_test]
    /// ']'`. Further `for` or `if` clauses are unsupported.
    fn comprehension(
        &mut self,
        open: usize,
        element: Parsed,
    ) -> Result<Parsed, ExprError> {
        let target = self.target(open)?;
        if !self.eat_keyword(Keyword::In) {
            return Err(self.syntax());
        }
        let iterable = self.nested(Rule::Binary(Level::Or))?;
        let mut operands = element.height.max(iterable.height);
        let condition = if self.eat_keyword(Keyword::If) {
            let condition = self.nested(Rule::Binary(Level::Or))?;
            operands = operands.max(condition.height);
            Some(condition.boxed())
        } else {
            None
        };
        match self.peek() {
            Some(Token::Punct(Punct::RBracket)) => self.pos += 1,
            Some(Token::Keyword(Keyword::For | Keyword::If)) => {
                self.pos = open;
                return Err(self.skip_group("comprehension with several clauses"));
            }
            _ => return Err(self.syntax()),
        }
        Parsed::node(
            Expr::Container(Container::Comprehension {
                element: element.boxed(),
                target,
                iterable: iterable.boxed(),
                condition,
            }),
            operands,
        )
    }

    /// The target of a comprehension whose opening bracket is at `open`:
    /// `NAME (',' NAME)* [',']`, optionally in parentheses; one name without
    /// a comma is the value itself. Any other target is unsupported.
    fn target(
        &mut self,
        open: usize,
    ) -> Result<Target, ExprError> {
        let parenthesised = self.eat_punct(Punct::LParen);
        let mut names = Vec::new();
        let mut comma = false;
        loop {
            match self.peek() {
                Some(Token::Name(name)) => {
                    names.push((*name).to_owned());
                    self.pos += 1;
                }
                Some(Token::Punct(Punct::LParen | Punct::LBracket | Punct::Star)) => {
                    self.pos = open;
                    return Err(self.skip_group("comprehension target"));
                }
                _ => return Err(self.syntax()),
            }
            match self.peek() {
                Some(Token::Punct(Punct::Comma)) => {
                    self.pos += 1;
                    comma = true;
                }
                Some(Token::Punct(Punct::Dot | Punct::LBracket)) => {
                    self.pos = open;
                    return Err(self.skip_group("comprehension target"));
                }
                _ => break,
            }
            let end = if parenthesised {
                Token::Punct(Punct::RParen)
            } else {
                Token::Keyword(Keyword::In)
            };
            if self.peek() == Some(&end) {
                break;
            }
        }
        if parenthesised && !self.eat_punct(Punct::RParen) {
            return Err(self.syntax());
        }
        Ok(match names.pop() {
            Some(name) if !comma => Target::Name(name),
            Some(name) => {
                names.push(name);
                Target::Unpack(names)
            }
            None => return Err(self.syntax()),
        })
    }

    /// A dict display; a set display or a dict or set comprehension is
    /// unsupported.
    fn dict(&mut self) -> Result<Parsed, ExprError> {
        let open = self.pos;
        self.pos += 1;
        let mut operands = 0;
        let mut entries = Vec::new();
        loop {
            if self.eat_punct(Punct::RBrace) {
                break;
            }
            let key = self.element(open)?;
            match self.peek() {
                Some(Token::Punct(Punct::Colon)) => self.pos += 1,
                Some(Token::Punct(Punct::Comma | Punct::RBrace)) if entries.is_empty() => {
                    self.pos = open;
                    return Err(self.skip_group("set display"));
                }
                Some(Token::Keyword(Keyword::For)) if entries.is_empty() => {
                    self.pos = open;
                    return Err(self.skip_group("set comprehension"));
                }
                _ => return Err(self.syntax()),
            }
            let value = self.nested(Rule::Expr)?;
            if entries.is_empty() && self.peek() == Some(&Token::Keyword(Keyword::For)) {
                self.pos = open;
                return Err(self.skip_group("dict comprehension"));
            }
            operands = operands.max(key.height).max(value.height);
            entries.push((*key.expr, *value.expr));
            if !self.eat_punct(Punct::Comma) {
                if self.eat_punct(Punct::RBrace) {
                    break;
                }
                return Err(self.syntax());
            }
        }
        if entries.is_empty() {
            return Ok(Parsed::leaf(Expr::Container(Container::Dict(entries))));
        }
        Parsed::node(Expr::Container(Container::Dict(entries)), operands)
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
