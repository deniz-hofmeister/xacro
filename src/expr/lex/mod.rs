//! The tokenizer of the expression subset.

use super::{
    ExprError,
    value::{Finite, Value},
};
use std::{iter::Peekable, str::CharIndices};

/// A keyword of the subset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keyword {
    /// `and`
    And,
    /// `or`
    Or,
    /// `not`
    Not,
    /// `in`
    In,
    /// `is`
    Is,
    /// `if`
    If,
    /// `else`
    Else,
    /// `for`
    For,
}

/// An operator or punctuation mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Punct {
    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `/`
    Slash,
    /// `//`
    DoubleSlash,
    /// `%`
    Percent,
    /// `**`
    DoubleStar,
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `,`
    Comma,
    /// `:`
    Colon,
    /// `.`
    Dot,
    /// `=`, which only keyword arguments use.
    Assign,
}

/// One token.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token<'a> {
    /// An identifier that is not a keyword.
    Name(&'a str),
    /// A keyword.
    Keyword(Keyword),
    /// A number, string, `None`, `True` or `False`.
    Literal(Value),
    /// An operator or punctuation mark.
    Punct(Punct),
}

/// A token and the byte offset where it starts.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Spanned<'a> {
    /// The token.
    pub(crate) token: Token<'a>,
    /// Byte offset of its first character in the source.
    pub(crate) offset: usize,
}

/// Python keywords outside the subset.
const UNSUPPORTED_KEYWORDS: &[&str] = &[
    "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "except",
    "finally", "from", "global", "import", "lambda", "nonlocal", "pass", "raise", "return", "try",
    "while", "with", "yield",
];

/// Splits `source` into tokens, skipping spaces, tabs, form feeds, line
/// breaks inside brackets and backslash-newline continuations. The source
/// is one line: a line break outside brackets is a syntax error, as in
/// Python's `eval`.
///
/// The subset's tokens are: ASCII identifiers and the keywords `and or not
/// in is if else for None True False`; decimal integers without leading
/// zeros; floats such as `1.`, `.5`, `1e5` and `1.5E-3`; strings in single or
/// double quotes with an optional `u` prefix and the escapes `\\ \' \" \n \r
/// \t \xNN \uNNNN \UNNNNNNNN` and backslash-newline; and the operators and
/// punctuation `+ - * / // % ** == != < <= > >= ( ) [ ] { } , : . =`.
///
/// # Errors
///
/// - [`ExprError::DunderName`] for an identifier starting with `__`;
/// - [`ExprError::Unsupported`] for a Python token outside the subset: other
///   keywords, hexadecimal, octal and binary numbers, `_` in numbers,
///   imaginary numbers, integers with leading zeros, string prefixes other
///   than `u`, triple quotes, adjacent string literals, other escapes,
///   comments, bitwise operators, `@`, `:=`, `;`, `->` and non-ASCII
///   characters outside strings;
/// - [`ExprError::UnrepresentableLiteral`] for an integer beyond `i64` or a
///   float literal that is not finite;
/// - [`ExprError::Syntax`] for anything Python does not read as a token,
///   such as an unterminated string.
///
/// Tokenizing stops at a syntax error or a reserved name and continues past
/// the other errors, so a reserved name anywhere before the first syntax
/// error is reported ahead of them all; otherwise the first error is.
pub(crate) fn lex(source: &str) -> Result<Vec<Spanned<'_>>, ExprError> {
    let mut lexer = Lexer {
        source,
        chars: source.char_indices().peekable(),
        depth: 0,
        tokens: Vec::new(),
        deferred: None,
    };
    let result = lexer.run();
    match (result, lexer.deferred) {
        (Err(dunder @ ExprError::DunderName { .. }), _) => Err(dunder),
        (_, Some(first)) => Err(first),
        (Err(error), None) => Err(error),
        (Ok(()), None) => Ok(lexer.tokens),
    }
}

/// The tokenizer's state.
struct Lexer<'a> {
    /// The whole source.
    source: &'a str,
    /// The characters not yet consumed.
    chars: Peekable<CharIndices<'a>>,
    /// How many brackets are open; line breaks inside brackets are spaces.
    depth: usize,
    /// The tokens so far.
    tokens: Vec<Spanned<'a>>,
    /// The first error tokenizing continued past; once set, the tokens are
    /// never parsed.
    deferred: Option<ExprError>,
}

/// An [`ExprError::Unsupported`] naming `construct`.
fn unsupported(construct: impl Into<String>) -> ExprError {
    ExprError::Unsupported {
        construct: construct.into(),
    }
}

impl<'a> Lexer<'a> {
    /// Tokenizes the whole source, stopping at the first error that ends
    /// tokenizing.
    fn run(&mut self) -> Result<(), ExprError> {
        while let Some((offset, c)) = self.chars.next() {
            let token = match c {
                ' ' | '\t' | '\x0c' => continue,
                '\n' | '\r' if self.depth > 0 => continue,
                '\n' | '\r' => return Err(ExprError::Syntax { offset }),
                '\\' => {
                    self.line_continuation(offset)?;
                    continue;
                }
                '#' => {
                    self.eat_while(|c| c != '\n' && c != '\r');
                    self.defer(unsupported("comment"));
                    None
                }
                'A'..='Z' | 'a'..='z' | '_' => self.word(offset)?,
                '0'..='9' => self.number(offset)?,
                '.' if self.peek().is_some_and(|c| c.is_ascii_digit()) => self.number(offset)?,
                '\'' | '"' => self.string(offset, c)?,
                _ => match self.punct(offset, c) {
                    Ok(punct) => Some(Token::Punct(punct)),
                    Err(error @ ExprError::Unsupported { .. }) => {
                        self.defer(error);
                        None
                    }
                    Err(error) => return Err(error),
                },
            };
            if let Some(token) = token {
                self.tokens.push(Spanned { token, offset });
            }
        }
        Ok(())
    }

    /// Records `error` unless an earlier one is recorded; tokenizing continues
    /// after the construct `error` names.
    fn defer(
        &mut self,
        error: ExprError,
    ) {
        self.deferred.get_or_insert(error);
    }

    /// The next character, not consumed.
    fn peek(&mut self) -> Option<char> {
        self.chars.peek().map(|&(_, c)| c)
    }

    /// Consumes the next character if it is `expected`.
    fn eat(
        &mut self,
        expected: char,
    ) -> bool {
        self.chars.next_if(|&(_, c)| c == expected).is_some()
    }

    /// Consumes characters while `accept` holds for them, and returns the
    /// offset after the last one consumed.
    fn eat_while(
        &mut self,
        accept: impl Fn(char) -> bool,
    ) -> usize {
        while self.chars.next_if(|&(_, c)| accept(c)).is_some() {}
        self.position()
    }

    /// The offset of the next character, or the source length at the end.
    fn position(&mut self) -> usize {
        self.chars
            .peek()
            .map_or(self.source.len(), |&(offset, _)| offset)
    }

    /// The source from `start` to `end`.
    fn slice(
        &self,
        start: usize,
        end: usize,
    ) -> &'a str {
        self.source.get(start..end).unwrap_or_default()
    }

    /// A backslash outside a string: only a line continuation is valid.
    fn line_continuation(
        &mut self,
        offset: usize,
    ) -> Result<(), ExprError> {
        if self.eat('\r') {
            self.eat('\n');
            Ok(())
        } else if self.eat('\n') {
            Ok(())
        } else {
            Err(ExprError::Syntax { offset })
        }
    }

    /// An identifier, keyword or literal keyword starting at `start`, or a
    /// string literal if the word is a prefix followed by a quote.
    fn word(
        &mut self,
        start: usize,
    ) -> Result<Option<Token<'a>>, ExprError> {
        let end = self.eat_while(|c| c.is_ascii_alphanumeric() || c == '_');
        let word = self.slice(start, end);
        if word.starts_with("__") {
            return Err(ExprError::DunderName { name: word.into() });
        }
        if let Some(quote) = self.peek().filter(|&c| c == '\'' || c == '"') {
            match word.to_ascii_lowercase().as_str() {
                "u" => {
                    self.chars.next();
                    return self.string(start, quote);
                }
                "r" | "b" | "f" | "rb" | "br" | "fr" | "rf" => {
                    self.chars.next();
                    self.skip_string(start, quote)?;
                    self.defer(unsupported(format!("string prefix {word}")));
                    return Ok(None);
                }
                _ => {}
            }
        }
        Ok(Some(match word {
            "and" => Token::Keyword(Keyword::And),
            "or" => Token::Keyword(Keyword::Or),
            "not" => Token::Keyword(Keyword::Not),
            "in" => Token::Keyword(Keyword::In),
            "is" => Token::Keyword(Keyword::Is),
            "if" => Token::Keyword(Keyword::If),
            "else" => Token::Keyword(Keyword::Else),
            "for" => Token::Keyword(Keyword::For),
            "None" => Token::Literal(Value::None),
            "True" => Token::Literal(Value::Bool(true)),
            "False" => Token::Literal(Value::Bool(false)),
            _ if UNSUPPORTED_KEYWORDS.contains(&word) => {
                self.defer(unsupported(format!("keyword {word}")));
                return Ok(None);
            }
            _ => Token::Name(word),
        }))
    }

    /// A number starting at `start`, whose first character is consumed.
    fn number(
        &mut self,
        start: usize,
    ) -> Result<Option<Token<'a>>, ExprError> {
        let digit = |c: char| c.is_ascii_digit();
        let mut end = self.eat_while(digit);
        let mut is_float = self.slice(start, end).starts_with('.');
        if !is_float && self.eat('.') {
            is_float = true;
            end = self.eat_while(digit);
        }
        if let Some(exponent_end) = self.exponent() {
            is_float = true;
            end = exponent_end;
        }
        let text = self.slice(start, end);
        let construct = match self.peek() {
            Some('j' | 'J') => Some("imaginary number"),
            Some('_') => Some("underscore in a number"),
            Some('x' | 'X' | 'o' | 'O' | 'b' | 'B') if text == "0" => Some("non-decimal integer"),
            Some(c) if c.is_ascii_alphanumeric() => {
                return Err(ExprError::Syntax { offset: end });
            }
            _ if !is_float && text.len() > 1 && text.starts_with('0') => {
                Some("integer with a leading zero")
            }
            _ => None,
        };
        if let Some(construct) = construct {
            // The rest of the number, so tokenizing continues after it.
            self.eat_while(|c| c.is_ascii_alphanumeric() || c == '_');
            self.defer(unsupported(construct));
            return Ok(None);
        }
        let unrepresentable = || ExprError::UnrepresentableLiteral { value: text.into() };
        let value = if is_float {
            let value: f64 = text
                .parse()
                .map_err(|_| ExprError::Syntax { offset: start })?;
            Finite::new(value).map(Value::Float)
        } else {
            text.parse().ok().map(Value::Int)
        };
        let Some(value) = value else {
            self.defer(unrepresentable());
            return Ok(None);
        };
        Ok(Some(Token::Literal(value)))
    }

    /// Consumes an exponent `[eE][+-]?digits` if one follows, and returns the
    /// offset after it.
    fn exponent(&mut self) -> Option<usize> {
        let mut ahead = self.chars.clone();
        ahead.next_if(|&(_, c)| c == 'e' || c == 'E')?;
        ahead.next_if(|&(_, c)| c == '+' || c == '-');
        ahead.next_if(|&(_, c)| c.is_ascii_digit())?;
        self.chars = ahead;
        Some(self.eat_while(|c| c.is_ascii_digit()))
    }

    /// A string literal whose opening `quote` is consumed; `start` is the
    /// offset of the literal including any prefix.
    fn string(
        &mut self,
        start: usize,
        quote: char,
    ) -> Result<Option<Token<'a>>, ExprError> {
        if self.at_triple_quote(quote) {
            self.skip_string(start, quote)?;
            self.defer(unsupported("triple-quoted string"));
            return Ok(None);
        }
        if self
            .tokens
            .last()
            .is_some_and(|last| matches!(last.token, Token::Literal(Value::Str(_))))
        {
            self.defer(unsupported("adjacent string literals"));
        }
        let mut text = String::new();
        loop {
            let Some((offset, c)) = self.chars.next() else {
                return Err(ExprError::Syntax { offset: start });
            };
            match c {
                '\n' | '\r' => return Err(ExprError::Syntax { offset: start }),
                '\\' => self.escape(offset, &mut text)?,
                _ if c == quote => break,
                _ => text.push(c),
            }
        }
        Ok(Some(Token::Literal(Value::Str(text.into()))))
    }

    /// Whether the opening `quote` just consumed starts a triple quote.
    fn at_triple_quote(
        &self,
        quote: char,
    ) -> bool {
        let mut ahead = self.chars.clone();
        ahead.next_if(|&(_, c)| c == quote).is_some()
            && ahead.next_if(|&(_, c)| c == quote).is_some()
    }

    /// Consumes the rest of a string literal outside the subset, whose
    /// opening `quote` is consumed: a single- or triple-quoted string in which
    /// a backslash keeps the next character from closing it.
    fn skip_string(
        &mut self,
        start: usize,
        quote: char,
    ) -> Result<(), ExprError> {
        let triple = self.at_triple_quote(quote);
        if triple {
            self.chars.nth(1);
        }
        loop {
            match self.chars.next() {
                None => return Err(ExprError::Syntax { offset: start }),
                Some((_, '\\')) => {
                    self.chars.next();
                }
                Some((_, '\n' | '\r')) if !triple => {
                    return Err(ExprError::Syntax { offset: start });
                }
                Some((_, c)) if c == quote && (!triple || self.at_triple_quote(quote)) => {
                    if triple {
                        self.chars.nth(1);
                    }
                    return Ok(());
                }
                Some(_) => {}
            }
        }
    }

    /// The escape sequence after the backslash at `offset`, appended to
    /// `text`.
    fn escape(
        &mut self,
        offset: usize,
        text: &mut String,
    ) -> Result<(), ExprError> {
        let Some((_, c)) = self.chars.next() else {
            return Err(ExprError::Syntax { offset });
        };
        let digits = match c {
            '\\' | '\'' | '"' => {
                text.push(c);
                return Ok(());
            }
            'n' => {
                text.push('\n');
                return Ok(());
            }
            'r' => {
                text.push('\r');
                return Ok(());
            }
            't' => {
                text.push('\t');
                return Ok(());
            }
            '\n' => return Ok(()),
            '\r' => {
                self.eat('\n');
                return Ok(());
            }
            'x' => 2,
            'u' => 4,
            'U' => 8,
            _ => {
                self.defer(unsupported(format!("escape \\{c}")));
                return Ok(());
            }
        };
        let mut code = 0_u32;
        for _ in 0..digits {
            let digit = self
                .chars
                .next_if(|&(_, c)| c.is_ascii_hexdigit())
                .and_then(|(_, c)| c.to_digit(16))
                .ok_or(ExprError::Syntax { offset })?;
            code = code * 16 + digit;
        }
        match char::from_u32(code) {
            Some(decoded) => text.push(decoded),
            None if (0xD800..0xE000).contains(&code) => self.defer(unsupported("surrogate escape")),
            None => return Err(ExprError::Syntax { offset }),
        }
        Ok(())
    }

    /// The operator or punctuation mark starting with `c` at `offset`.
    ///
    /// An [`ExprError::Unsupported`] operator or character is consumed whole.
    fn punct(
        &mut self,
        offset: usize,
        c: char,
    ) -> Result<Punct, ExprError> {
        Ok(match c {
            '+' => Punct::Plus,
            '-' if self.eat('>') => return Err(unsupported("operator ->")),
            '-' => Punct::Minus,
            '*' if self.eat('*') => Punct::DoubleStar,
            '*' => Punct::Star,
            '/' if self.eat('/') => Punct::DoubleSlash,
            '/' => Punct::Slash,
            '%' => Punct::Percent,
            '=' if self.eat('=') => Punct::Eq,
            '=' => Punct::Assign,
            '!' if self.eat('=') => Punct::Ne,
            '<' if self.eat('=') => Punct::Le,
            '<' if self.eat('<') => return Err(unsupported("operator <<")),
            '<' => Punct::Lt,
            '>' if self.eat('=') => Punct::Ge,
            '>' if self.eat('>') => return Err(unsupported("operator >>")),
            '>' => Punct::Gt,
            '(' | '[' | '{' => {
                self.depth += 1;
                match c {
                    '(' => Punct::LParen,
                    '[' => Punct::LBracket,
                    _ => Punct::LBrace,
                }
            }
            ')' | ']' | '}' => {
                self.depth = self.depth.saturating_sub(1);
                match c {
                    ')' => Punct::RParen,
                    ']' => Punct::RBracket,
                    _ => Punct::RBrace,
                }
            }
            ',' => Punct::Comma,
            ':' if self.eat('=') => return Err(unsupported("operator :=")),
            ':' => Punct::Colon,
            '.' => Punct::Dot,
            '|' | '&' | '^' | '~' | '@' | ';' => return Err(unsupported(format!("operator {c}"))),
            _ if !c.is_ascii() => return Err(unsupported("non-ASCII character")),
            _ => return Err(ExprError::Syntax { offset }),
        })
    }
}

#[cfg(test)]
mod tests;
