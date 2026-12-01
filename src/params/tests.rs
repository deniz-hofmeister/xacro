//! Tests of the macro parameter grammar.

use super::{Kind, Param, parse};
use crate::ExpandError;

fn param(
    name: &str,
    kind: Kind,
) -> Param {
    Param {
        name: name.into(),
        kind,
    }
}

fn default(text: &str) -> Kind {
    Kind::Default(text.into())
}

fn parsed(text: &str) -> Vec<Param> {
    parse("m", text).unwrap_or_else(|error| panic!("{text:?}: {error:?}"))
}

#[test]
fn names_defaults_and_blocks_are_read_in_order() {
    assert_eq!(
        parsed("a b:=1 c=2 *d **e"),
        [
            param("a", Kind::Required),
            param("b", default("1")),
            param("c", default("2")),
            param("d", Kind::Block),
            param("e", Kind::MultiBlock),
        ]
    );
}

#[test]
fn block_parameters_are_keyed_with_their_stars() {
    let keys: Vec<String> = parsed("a *b **c").iter().map(Param::key).collect();
    assert_eq!(keys, ["a", "*b", "**c"]);
}

#[test]
fn forwarding_takes_an_optional_default() {
    assert_eq!(
        parsed("a:=^ b:=^| c:=^|6 d=^|${x}"),
        [
            param("a", Kind::Forward(None)),
            param("b", Kind::Forward(None)),
            param("c", Kind::Forward(Some("6".into()))),
            param("d", Kind::Forward(Some("${x}".into()))),
        ]
    );
}

#[test]
fn a_caret_without_a_bar_forwards_with_the_rest_as_default() {
    assert_eq!(
        parsed("a:=^6 b:=^'x y' c:=^^"),
        [
            param("a", Kind::Forward(Some("6".into()))),
            param("b", Kind::Forward(Some("'x y'".into()))),
            param("c", Kind::Forward(Some("^".into()))),
        ]
    );
}

#[test]
fn quoted_defaults_keep_their_quotes_and_spaces() {
    assert_eq!(
        parsed(r#"a='1 -2' c=3 d="x y"z e=a'b c'd"#),
        [
            param("a", default("'1 -2'")),
            param("c", default("3")),
            param("d", default("\"x y\"z")),
            param("e", default("a'b c'd")),
        ]
    );
}

#[test]
fn expression_and_substitution_defaults_may_contain_spaces() {
    assert_eq!(
        parsed("a:=${1 + 2} b:=$(arg x) c:=p${ q }s d:=$${a}"),
        [
            param("a", default("${1 + 2}")),
            param("b", default("$(arg x)")),
            param("c", default("p${ q }s")),
            param("d", default("$${a}")),
        ]
    );
}

#[test]
fn any_xml_whitespace_separates_parameters() {
    assert_eq!(
        parsed("\n a:=1\nb\t\r\nc:=2 \n"),
        [
            param("a", default("1")),
            param("b", Kind::Required),
            param("c", default("2")),
        ]
    );
}

#[test]
fn empty_or_whitespace_only_text_declares_nothing() {
    for text in ["", " ", "\n\t \r"] {
        assert_eq!(parsed(text), [], "{text:?}");
    }
}

#[test]
fn an_empty_default_is_an_error() {
    for text in ["a:=", "a= b", "b a:=\n"] {
        assert_eq!(
            parse("m", text),
            Err(ExpandError::EmptyDefault {
                macro_name: "m".into(),
                param: "a".into(),
            }),
            "{text:?}"
        );
    }
}

#[test]
fn a_block_parameter_with_a_default_is_an_error() {
    for text in ["*a:=1", "**a=x", "*a:=^"] {
        assert_eq!(
            parse("m", text),
            Err(ExpandError::BlockParameterDefault {
                macro_name: "m".into(),
                param: "a".into(),
            }),
            "{text:?}"
        );
    }
}

#[test]
fn invalid_names_and_unterminated_defaults_are_errors() {
    for (text, spec) in [
        ("1a", "1a"),
        ("a-b:=1", "a-b:=1"),
        ("x a.b", "a.b"),
        ("if", "if"),
        ("***a", "***a"),
        ("*", "*"),
        (":=1", ":=1"),
        ("a:b=1", "a:b=1"),
        ("a::=1", "a::=1"),
        ("a:='1", "a:='1"),
        // A quoted piece ends at its first matching quote, so these leave a
        // quote open. Upstream reads the first as the text `'` and the second
        // as `it's`.
        ("a:='''", "a:='''"),
        ("a:='it's'", "a:='it's'"),
        ("a:=${b", "a:=${b"),
        ("a:=$(arg b", "a:=$(arg b"),
        ("π", "π"),
    ] {
        assert_eq!(
            parse("m", text),
            Err(ExpandError::InvalidParameterName {
                macro_name: "m".into(),
                param: spec.into(),
            }),
            "{text:?}"
        );
    }
}

#[test]
fn a_name_declared_twice_is_an_error() {
    for (text, name) in [
        ("a a", "a"),
        ("a:=1 a", "a"),
        ("a b a", "a"),
        ("a b b:=^", "b"),
        ("*b *b", "b"),
        ("*b **b", "b"),
    ] {
        assert_eq!(
            parse("m", text),
            Err(ExpandError::DuplicateParameter {
                macro_name: "m".into(),
                param: name.into(),
            }),
            "{text:?}"
        );
    }
}

#[test]
fn a_block_and_a_value_parameter_may_share_a_name() {
    assert_eq!(
        parsed("a *a"),
        [param("a", Kind::Required), param("a", Kind::Block)]
    );
}
