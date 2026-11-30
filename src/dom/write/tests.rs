//! Tests of the pretty-print layout, rule by rule.

use super::write;
use crate::dom::read::{Declared, parse};

const DECLARATION: &str = "<?xml version=\"1.0\" ?>\n";

/// Parses `source` and writes it back, without the declaration line.
fn rewrite(source: &str) -> String {
    let out = write(&parse(source.as_bytes(), Declared::Utf8Only).unwrap());
    out.strip_prefix(DECLARATION).unwrap().to_owned()
}

#[test]
fn output_starts_with_the_declaration_and_ends_with_a_newline() {
    let out = write(&parse(b"<a/>", Declared::Utf8Only).unwrap());
    assert_eq!(out, "<?xml version=\"1.0\" ?>\n<a/>\n");
}

#[test]
fn an_element_without_children_is_self_closing() {
    assert_eq!(rewrite("<a></a>"), "<a/>\n");
}

#[test]
fn a_single_text_child_is_written_inline_unstripped() {
    assert_eq!(rewrite("<a> x y </a>"), "<a> x y </a>\n");
}

#[test]
fn a_single_whitespace_only_text_child_is_still_written_inline() {
    assert_eq!(rewrite("<root>\n</root>"), "<root>\n</root>\n");
}

#[test]
fn several_children_go_on_indented_lines_without_whitespace_only_text() {
    assert_eq!(
        rewrite("<a>\n  <b><c/></b>\n  text\n<d>t</d></a>"),
        "<a>\n  <b>\n    <c/>\n  </b>\n  \n  text\n\n  <d>t</d>\n</a>\n"
    );
}

#[test]
fn attributes_are_sorted_by_qualified_name() {
    assert_eq!(
        rewrite(r#"<a z="1" b:c="2" xmlns:b="u" a="3" B="4"/>"#),
        "<a B=\"4\" a=\"3\" b:c=\"2\" xmlns:b=\"u\" z=\"1\"/>\n"
    );
}

#[test]
fn attribute_values_escape_markup_and_line_breaks() {
    assert_eq!(
        rewrite("<a v=\"&lt;&amp;&gt;&quot;'&#10;&#13;&#9;\"/>"),
        "<a v=\"&lt;&amp;&gt;&quot;'&#10;&#13;&#9;\"/>\n"
    );
}

#[test]
fn text_escapes_markup_but_not_line_breaks() {
    assert_eq!(
        rewrite("<a>&lt;&amp;&gt;\"'\t&#13;</a>"),
        "<a>&lt;&amp;&gt;&quot;'\t\r</a>\n"
    );
}

#[test]
fn cdata_is_written_raw_without_indent_or_newline() {
    assert_eq!(
        rewrite("<a><b/><![CDATA[x<&y]]></a>"),
        "<a>\n  <b/>\n<![CDATA[x<&y]]></a>\n"
    );
    assert_eq!(rewrite("<a><![CDATA[x]]></a>"), "<a>\n<![CDATA[x]]></a>\n");
}

#[test]
fn comments_and_processing_instructions_get_their_own_lines() {
    assert_eq!(
        rewrite("<!--c--><?p d?><a><!--x--><?q?></a><!--e-->"),
        "<!--c-->\n<?p d?>\n<a>\n  <!--x-->\n  <?q ?>\n</a>\n<!--e-->\n"
    );
}
