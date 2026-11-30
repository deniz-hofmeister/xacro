//! Tests of the expression tokenizer.

use super::{Keyword, Punct, Spanned, Token, lex};
use crate::expr::{
    ExprError,
    value::{Finite, Value},
};

/// The tokens of `source`, without offsets.
fn tokens(source: &str) -> Vec<Token<'_>> {
    lex(source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"))
        .into_iter()
        .map(|spanned| spanned.token)
        .collect()
}

/// The single literal `source` lexes to.
fn literal(source: &str) -> Value {
    match tokens(source).as_slice() {
        [Token::Literal(value)] => value.clone(),
        other => panic!("{source}: {other:?}"),
    }
}

fn float(value: f64) -> Value {
    Value::Float(Finite::new(value).unwrap())
}

fn string(value: &str) -> Value {
    Value::Str(value.into())
}

fn unsupported(source: &str) -> String {
    match lex(source) {
        Err(ExprError::Unsupported { construct }) => construct,
        other => panic!("{source}: {other:?}"),
    }
}

fn syntax(source: &str) -> usize {
    match lex(source) {
        Err(ExprError::Syntax { offset }) => offset,
        other => panic!("{source}: {other:?}"),
    }
}

#[test]
fn tokens_carry_their_byte_offsets() {
    assert_eq!(
        lex("a  // 'é'+1").unwrap(),
        vec![
            Spanned {
                token: Token::Name("a"),
                offset: 0,
            },
            Spanned {
                token: Token::Punct(Punct::DoubleSlash),
                offset: 3,
            },
            Spanned {
                token: Token::Literal(string("é")),
                offset: 6,
            },
            Spanned {
                token: Token::Punct(Punct::Plus),
                offset: 10,
            },
            Spanned {
                token: Token::Literal(Value::Int(1)),
                offset: 11,
            },
        ]
    );
}

#[test]
fn keywords_and_literal_keywords_are_recognised() {
    assert_eq!(
        tokens("not x in y is None and True or False if z else w for"),
        vec![
            Token::Keyword(Keyword::Not),
            Token::Name("x"),
            Token::Keyword(Keyword::In),
            Token::Name("y"),
            Token::Keyword(Keyword::Is),
            Token::Literal(Value::None),
            Token::Keyword(Keyword::And),
            Token::Literal(Value::Bool(true)),
            Token::Keyword(Keyword::Or),
            Token::Literal(Value::Bool(false)),
            Token::Keyword(Keyword::If),
            Token::Name("z"),
            Token::Keyword(Keyword::Else),
            Token::Name("w"),
            Token::Keyword(Keyword::For),
        ]
    );
}

#[test]
fn every_operator_of_the_subset_is_a_token() {
    let expected = [
        Punct::Plus,
        Punct::Minus,
        Punct::Star,
        Punct::Slash,
        Punct::DoubleSlash,
        Punct::Percent,
        Punct::DoubleStar,
        Punct::Eq,
        Punct::Ne,
        Punct::Lt,
        Punct::Le,
        Punct::Gt,
        Punct::Ge,
        Punct::LParen,
        Punct::RParen,
        Punct::LBracket,
        Punct::RBracket,
        Punct::LBrace,
        Punct::RBrace,
        Punct::Comma,
        Punct::Colon,
        Punct::Dot,
        Punct::Assign,
    ];
    assert_eq!(
        tokens("+ - * / // % ** == != < <= > >= ( ) [ ] { } , : . ="),
        expected.map(Token::Punct)
    );
}

#[test]
fn decimal_integers_are_ints() {
    assert_eq!(literal("0"), Value::Int(0));
    assert_eq!(literal("42"), Value::Int(42));
    assert_eq!(literal("9223372036854775807"), Value::Int(i64::MAX));
}

#[test]
fn every_float_spelling_is_a_float() {
    for (source, value) in [
        ("1.", 1.0),
        (".5", 0.5),
        ("1.5", 1.5),
        ("1e5", 1e5),
        ("1.5e-3", 1.5e-3),
        ("1E+3", 1e3),
        ("1.e2", 100.0),
        ("007.5", 7.5),
        ("00e0", 0.0),
        ("1e-400", 0.0),
    ] {
        assert_eq!(literal(source), float(value), "{source}");
    }
}

#[test]
fn numbers_beyond_64_bits_are_unrepresentable() {
    for source in ["9223372036854775808", "1e400", "1.8e308"] {
        assert_eq!(
            lex(source),
            Err(ExprError::UnrepresentableLiteral {
                value: source.into()
            }),
            "{source}"
        );
    }
}

#[test]
fn numbers_outside_the_subset_are_unsupported() {
    for (source, construct) in [
        ("0x10", "non-decimal integer"),
        ("0o7", "non-decimal integer"),
        ("0b1", "non-decimal integer"),
        ("1_000", "underscore in a number"),
        ("1j", "imaginary number"),
        ("1.5J", "imaginary number"),
        ("007", "integer with a leading zero"),
        ("00", "integer with a leading zero"),
    ] {
        assert_eq!(unsupported(source), construct, "{source}");
    }
}

#[test]
fn a_number_running_into_a_name_is_a_syntax_error() {
    assert_eq!(syntax("1abc"), 1);
    assert_eq!(syntax("1e"), 1);
}

#[test]
fn strings_decode_the_supported_escapes() {
    assert_eq!(
        literal(r#"'a\\b\'c\"d\ne\rf\tg\x41é\U0001F354'"#),
        string("a\\b'c\"d\ne\rf\tg\u{41}\u{e9}\u{1F354}")
    );
    assert_eq!(literal("\"it's\""), string("it's"));
    assert_eq!(literal("'a\\\nb'"), string("ab"));
    assert_eq!(literal("u'x'"), string("x"));
    assert_eq!(literal("U\"x\""), string("x"));
    assert_eq!(literal("''"), string(""));
}

#[test]
fn string_forms_outside_the_subset_are_unsupported() {
    for (source, construct) in [
        ("r'x'", "string prefix r"),
        ("B'x'", "string prefix B"),
        ("f'x'", "string prefix f"),
        ("rb'x'", "string prefix rb"),
        ("'''x'''", "triple-quoted string"),
        ("'a' 'b'", "adjacent string literals"),
        (r"'\a'", "escape \\a"),
        (r"'\0'", "escape \\0"),
        (r"'\N{DASH}'", "escape \\N"),
        (r"'\ud800'", "surrogate escape"),
    ] {
        assert_eq!(unsupported(source), construct, "{source}");
    }
}

#[test]
fn malformed_strings_are_syntax_errors() {
    assert_eq!(syntax("1 + 'abc"), 4);
    assert_eq!(syntax("'a\nb'"), 0);
    assert_eq!(syntax(r"'\x4'"), 1);
    assert_eq!(syntax(r"'\U00110000'"), 1);
}

#[test]
fn a_name_starting_with_two_underscores_is_reserved_wherever_it_appears() {
    for (source, name) in [
        ("__import__('math')", "__import__"),
        ("''.__class__", "__class__"),
        ("[x.__len__ for x in y]", "__len__"),
        ("__", "__"),
    ] {
        assert_eq!(
            lex(source),
            Err(ExprError::DunderName { name: name.into() }),
            "{source}"
        );
    }
    assert_eq!(tokens("_x"), vec![Token::Name("_x")]);
}

#[test]
fn a_reserved_name_is_reported_ahead_of_tokens_outside_the_subset() {
    for source in [
        "1 | x.__class__",
        "lambda: __class__",
        "0x1 + __class__",
        "1_000 + __class__",
        "1e400 + __class__",
        r"r'\d' + __class__",
        "'''a'b''' + __class__",
        r"'\a' + __class__",
        "'a' 'b' + __class__",
        "π + __class__",
    ] {
        assert_eq!(
            lex(source),
            Err(ExprError::DunderName {
                name: "__class__".into()
            }),
            "{source}"
        );
    }
}

#[test]
fn names_in_comments_and_strings_outside_the_subset_are_not_reserved() {
    for (source, construct) in [
        ("1 # __class__", "comment"),
        ("r'__class__'", "string prefix r"),
        ("'''__class__'''", "triple-quoted string"),
        ("1 | 2 & 3", "operator |"),
    ] {
        assert_eq!(unsupported(source), construct, "{source}");
    }
    assert_eq!(syntax("1 $ __class__"), 2);
}

#[test]
fn python_tokens_outside_the_subset_are_unsupported() {
    for (source, construct) in [
        ("lambda: 1", "keyword lambda"),
        ("yield", "keyword yield"),
        ("1 | 2", "operator |"),
        ("1 & 2", "operator &"),
        ("1 ^ 2", "operator ^"),
        ("~1", "operator ~"),
        ("a @ b", "operator @"),
        ("a; b", "operator ;"),
        ("1 << 2", "operator <<"),
        ("1 >> 2", "operator >>"),
        ("(x := 1)", "operator :="),
        ("a -> b", "operator ->"),
        ("1 # note", "comment"),
        ("π", "non-ASCII character"),
        ("a\u{a0}b", "non-ASCII character"),
    ] {
        assert_eq!(unsupported(source), construct, "{source}");
    }
}

#[test]
fn characters_python_does_not_tokenize_are_syntax_errors() {
    assert_eq!(syntax("1 $ 2"), 2);
    assert_eq!(syntax("!x"), 0);
    assert_eq!(syntax("a \\ b"), 2);
}

#[test]
fn a_line_break_ends_the_expression_outside_brackets() {
    assert_eq!(syntax("1 +\n2"), 3);
    assert_eq!(tokens("(1 +\r\n2)").len(), 5);
    assert_eq!(tokens("1 + \\\n2").len(), 3);
}
