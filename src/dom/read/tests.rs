//! Tests of the reader configuration and the checks the crate adds.

use super::{Declared, parse};
use crate::{
    ExpandError,
    dom::{Document, Node, NodeId},
};

fn read(source: &str) -> Document {
    parse(source.as_bytes(), Declared::Utf8Only).unwrap()
}

fn node(
    doc: &Document,
    id: NodeId,
) -> &Node {
    doc.node(id).unwrap()
}

/// The root's attributes and child nodes.
fn root(doc: &Document) -> (&[(String, String)], Vec<&Node>) {
    match node(doc, doc.root()) {
        Node::Element {
            attrs, children, ..
        } => (attrs, children.iter().map(|&id| node(doc, id)).collect()),
        other => panic!("root is not an element: {other:?}"),
    }
}

fn attrs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|&(name, value)| (name.into(), value.into()))
        .collect()
}

#[test]
fn cdata_stays_a_separate_node_and_text_keeps_whitespace() {
    let doc = read("<a> x <![CDATA[<y>]]>\n</a>");
    assert_eq!(
        root(&doc).1,
        [
            &Node::Text(" x ".into()),
            &Node::CData("<y>".into()),
            &Node::Text("\n".into()),
        ]
    );
}

#[test]
fn references_in_text_are_resolved() {
    let doc = read("<a>&lt;&amp;&gt;&quot;&#65;</a>");
    assert_eq!(root(&doc).1, [&Node::Text("<&>\"A".into())]);
}

#[test]
fn comment_line_ends_are_normalised() {
    let doc = read("<a><!-- x\r\ny\rz --></a>");
    assert_eq!(root(&doc).1, [&Node::Comment(" x\ny\nz ".into())]);
}

#[test]
fn attribute_values_are_normalised_but_character_references_kept() {
    let doc = read("<a b=\"1\t2\n3\r\n4&#9;5&#10;6\"/>");
    assert_eq!(root(&doc).0, attrs(&[("b", "1 2 3 4\t5\n6")]));
}

#[test]
fn prolog_and_epilog_keep_comments_and_processing_instructions() {
    let doc = read("<?xml version=\"1.0\"?>\n<!--a--><?p d?>\n<r/>\n<?q?><!--b-->");
    let prolog: Vec<&Node> = doc.prolog.iter().map(|&id| node(&doc, id)).collect();
    let epilog: Vec<&Node> = doc.epilog.iter().map(|&id| node(&doc, id)).collect();
    assert_eq!(
        prolog,
        [
            &Node::Comment("a".into()),
            &Node::Pi {
                target: "p".into(),
                data: "d".into()
            },
        ]
    );
    assert_eq!(
        epilog,
        [
            &Node::Pi {
                target: "q".into(),
                data: String::new()
            },
            &Node::Comment("b".into()),
        ]
    );
}

#[test]
fn qualified_names_are_kept() {
    let doc = read(r#"<p:a xmlns:p="u" p:b="1"><p:c/></p:a>"#);
    let Node::Element {
        qname,
        attrs: root_attrs,
        children,
    } = node(&doc, doc.root())
    else {
        panic!("root is not an element");
    };
    assert_eq!(qname, "p:a");
    assert_eq!(root_attrs, &attrs(&[("xmlns:p", "u"), ("p:b", "1")]));
    assert!(matches!(node(&doc, children[0]), Node::Element { qname, .. } if qname == "p:c"));
}

#[test]
fn namespace_declarations_are_rebuilt_where_bindings_change() {
    let doc = read(
        r#"<a xmlns="u" xmlns:p="q"><b xmlns="" xmlns:p="q" xmlns:r="s"><c xmlns:p="t"/></b></a>"#,
    );
    let (root_attrs, children) = root(&doc);
    assert_eq!(root_attrs, attrs(&[("xmlns", "u"), ("xmlns:p", "q")]));
    let Node::Element {
        attrs: b_attrs,
        children: b_children,
        ..
    } = children[0]
    else {
        panic!("b is not an element");
    };
    assert_eq!(b_attrs, &attrs(&[("xmlns", ""), ("xmlns:r", "s")]));
    assert!(matches!(
        node(&doc, b_children[0]),
        Node::Element { attrs: c_attrs, .. } if c_attrs == &attrs(&[("xmlns:p", "t")])
    ));
}

#[test]
fn an_undeclared_prefix_is_a_syntax_error() {
    let error = parse(b"<a><x:b/></a>", Declared::Utf8Only).unwrap_err();
    assert!(matches!(
        error,
        ExpandError::XmlSyntax {
            line: 1,
            column: 8,
            ..
        }
    ));
}

#[test]
fn doctype_is_rejected() {
    assert_eq!(
        parse(b"<!DOCTYPE a><a/>", Declared::AnyEncoding).unwrap_err(),
        ExpandError::DoctypeNotSupported
    );
}

#[test]
fn several_root_elements_are_a_syntax_error_with_one_based_position() {
    let error = parse(b"<a/>\n  <b/>", Declared::Utf8Only).unwrap_err();
    assert!(matches!(
        error,
        ExpandError::XmlSyntax {
            line: 2,
            column: 3,
            ..
        }
    ));
}

#[test]
fn text_outside_the_root_is_a_syntax_error() {
    let error = parse(b"<a/>text", Declared::Utf8Only).unwrap_err();
    assert!(matches!(
        error,
        ExpandError::XmlSyntax {
            line: 1,
            column: 5,
            ..
        }
    ));
}

#[test]
fn syntax_error_message_omits_the_position() {
    let error = parse(b"<a>", Declared::Utf8Only).unwrap_err();
    assert!(
        matches!(&error, ExpandError::XmlSyntax { message, .. } if !message.starts_with("1:")),
        "{error:?}"
    );
}

#[test]
fn utf8_byte_order_mark_is_accepted() {
    let doc = read("\u{feff}<a>x</a>");
    assert_eq!(root(&doc).1, [&Node::Text("x".into())]);
}

#[test]
fn string_input_accepts_a_utf8_declaration_in_any_case() {
    for declaration in [
        "",
        r#"<?xml version="1.0"?>"#,
        r#"<?xml version="1.0" encoding="utf-8"?>"#,
    ] {
        read(&format!("{declaration}<a/>"));
    }
    read(r#"<?xml version="1.0" encoding="UTF-8"?><a/>"#);
}

#[test]
fn string_input_rejects_another_declared_encoding() {
    let source = r#"<?xml version="1.0" encoding="ISO-8859-1"?><a>é</a>"#;
    assert_eq!(
        parse(source.as_bytes(), Declared::Utf8Only).unwrap_err(),
        ExpandError::UnsupportedEncoding {
            encoding: "ISO-8859-1".into()
        }
    );
}

#[test]
fn file_input_is_decoded_per_its_declaration() {
    let mut bytes = br#"<?xml version="1.0" encoding="ISO-8859-1"?><a>"#.to_vec();
    bytes.extend([0xE9]);
    bytes.extend(b"</a>");
    let doc = parse(&bytes, Declared::AnyEncoding).unwrap();
    assert_eq!(root(&doc).1, [&Node::Text("\u{e9}".into())]);
}

#[test]
fn processing_instruction_data_starts_after_the_whole_separator() {
    let doc = read("<r><?t  d ?><?u\n\nd?><?v   ?></r>");
    assert_eq!(
        root(&doc).1,
        [
            &Node::Pi {
                target: "t".into(),
                data: "d ".into()
            },
            &Node::Pi {
                target: "u".into(),
                data: "d".into()
            },
            &Node::Pi {
                target: "v".into(),
                data: String::new()
            },
        ]
    );
}

#[test]
fn string_input_rejects_utf16_and_unknown_declared_encodings() {
    for encoding in ["UTF-16", "foo"] {
        let source = format!(r#"<?xml version="1.0" encoding="{encoding}"?><a/>"#);
        assert_eq!(
            parse(source.as_bytes(), Declared::Utf8Only).unwrap_err(),
            ExpandError::UnsupportedEncoding {
                encoding: encoding.into()
            }
        );
    }
}
