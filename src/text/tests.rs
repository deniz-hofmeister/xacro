//! Tests of the `$` lexer and of text evaluation.

use super::{Token, lex};
use crate::{ExpandError, XacroOptions, process_str};

fn invalid(text: &str) {
    assert_eq!(
        lex(text),
        Err(ExpandError::InvalidExpression { text: text.into() }),
        "{text}"
    );
}

/// The root element's text after expanding `<a>{text}</a>`.
fn eval(text: &str) -> Result<String, ExpandError> {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("x", "1");
    let source = format!("<a>{text}</a>");
    let expansion = process_str(&source, "/base", &options).map_err(|e| e.error)?;
    let xml = expansion.into_xml();
    let inner = xml
        .strip_prefix("<?xml version=\"1.0\" ?>\n<a>")
        .and_then(|rest| rest.strip_suffix("</a>\n"))
        .unwrap_or_else(|| panic!("unexpected layout: {xml}"));
    Ok(inner.to_owned())
}

#[test]
fn empty_text_has_no_tokens() {
    assert_eq!(lex(""), Ok(vec![]));
}

#[test]
fn an_expression_runs_to_the_first_closing_brace() {
    assert_eq!(
        lex("a${b}c${{}}"),
        Ok(vec![
            Token::Text("a"),
            Token::Expr("b"),
            Token::Text("c"),
            Token::Expr("{"),
            Token::Text("}"),
        ])
    );
}

#[test]
fn an_extension_runs_to_the_first_closing_parenthesis() {
    assert_eq!(
        lex("$(arg (x))"),
        Ok(vec![Token::Extension("arg (x"), Token::Text(")")])
    );
}

#[test]
fn two_or_more_dollars_before_a_bracket_drop_one_dollar() {
    assert_eq!(
        lex("$${a}$$(b)$$${c}"),
        Ok(vec![
            Token::Escaped("${"),
            Token::Text("a}"),
            Token::Escaped("$("),
            Token::Text("b)"),
            Token::Escaped("$${"),
            Token::Text("c}"),
        ])
    );
}

#[test]
fn a_lone_dollar_is_text() {
    assert_eq!(lex("$"), Ok(vec![Token::Text("$")]));
    assert_eq!(
        lex("text $ text"),
        Ok(vec![Token::Text("text "), Token::Text("$ text")])
    );
    assert_eq!(lex("$a$"), Ok(vec![Token::Text("$a"), Token::Text("$")]));
}

#[test]
fn unmatched_or_doubled_dollars_are_invalid() {
    for text in ["a$$b", "a$$", "$$", "a${", "${b", "$(b", "a$(", "$ ${"] {
        invalid(text);
    }
}

#[test]
fn text_and_escapes_join_into_one_string() {
    assert_eq!(eval("$${x} $$(x) $").unwrap(), "${x} $(x) $");
}

#[test]
fn expressions_join_with_the_surrounding_text() {
    assert_eq!(eval("a ${1 + 2} b${'c'}").unwrap(), "a 3 bc");
}

#[test]
fn surrounding_whitespace_of_an_expression_is_ignored() {
    assert_eq!(eval("${\n  1 + 1 \t\n}").unwrap(), "2");
}

#[test]
fn a_bool_is_written_in_lowercase() {
    assert_eq!(eval("${1 == 1} ${1 == 2}").unwrap(), "true false");
    assert_eq!(eval("${1 == 1}").unwrap(), "true");
}

#[test]
fn true_division_of_ints_is_written_as_a_float_repr() {
    assert_eq!(eval("${108/255}").unwrap(), "0.4235294117647059");
    assert_eq!(eval("${42/2}").unwrap(), "21.0");
}

#[test]
fn none_cannot_become_text() {
    let not_stringifiable = |expr: &str| ExpandError::NotStringifiable {
        expr: expr.into(),
        type_name: "NoneType".into(),
    };
    assert_eq!(eval("${None}"), Err(not_stringifiable("${None}")));
    assert_eq!(eval("a ${None}"), Err(not_stringifiable("a ${None}")));
}

#[test]
fn an_expression_error_names_the_trimmed_expression() {
    assert_eq!(
        eval("${ foo }"),
        Err(ExpandError::UndefinedName {
            expr: "foo".into(),
            name: "foo".into(),
        })
    );
}

#[test]
fn the_source_of_an_expression_is_evaluated_first() {
    assert_eq!(eval("${$(arg x) + 1}").unwrap(), "2");
    assert_eq!(eval("${'$(arg x)' * 3}").unwrap(), "111");
}

#[test]
fn joined_text_beyond_the_size_limit_is_an_error() {
    assert_eq!(
        eval("${'a' * 16777216}${'a'}"),
        Err(ExpandError::SizeLimit { limit: 16 << 20 })
    );
}

#[test]
fn substitutions_join_with_the_surrounding_text() {
    assert_eq!(eval("[$(arg x)$(arg x)]").unwrap(), "[11]");
}

#[test]
fn the_text_inside_a_substitution_is_evaluated_first() {
    assert_eq!(eval("$(arg ${'x'})").unwrap(), "1");
}

#[test]
fn an_escape_inside_a_substitution_is_rejected_after_evaluation() {
    assert_eq!(eval("$(arg $${x})").unwrap_err(), invalid_subst("arg ${x}"));
}

fn invalid_subst(text: &str) -> ExpandError {
    ExpandError::InvalidSubstitution { text: text.into() }
}
