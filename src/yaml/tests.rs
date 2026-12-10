//! Tests of the YAML loader: the plain-scalar resolver on the vectors of
//! the plan (their verdicts are `PyYAML` 6.0.3's readings compared with
//! the YAML 1.2.2 core schema), the loader rules, and `xacro.load_yaml` in
//! documents, on the files under `tests/fixtures/crate/yaml` and the
//! upstream fixtures.

use super::{MAX_YAML_DEPTH, Rejected, load, resolve};
use crate::{
    ExpandError, Expansion, Location, Warning, XacroError, XacroOptions,
    expr::{Finite, Value, repr},
    process_str,
};
use std::path::{Path, PathBuf};

/// The value of `text`, whose unit tags fail.
fn loaded(text: &str) -> Result<Value, ExpandError> {
    let mut no_units = |expr: &str| {
        Err(ExpandError::UndefinedName {
            expr: expr.into(),
            name: "unit".into(),
        })
    };
    load(text, &mut no_units).map(|(value, _)| value)
}

/// The `repr` of the value of `text`.
fn shown(text: &str) -> String {
    repr(&loaded(text).unwrap()).unwrap()
}

/// The float `x`.
fn float(x: f64) -> Value {
    Value::Float(Finite::new(x).unwrap())
}

#[test]
fn null_bool_int_float_and_string_spellings_both_versions_agree_on_are_typed() {
    let cases = [
        ("~", Value::None),
        ("null", Value::None),
        ("Null", Value::None),
        ("NULL", Value::None),
        ("", Value::None),
        ("true", Value::Bool(true)),
        ("True", Value::Bool(true)),
        ("TRUE", Value::Bool(true)),
        ("false", Value::Bool(false)),
        ("False", Value::Bool(false)),
        ("FALSE", Value::Bool(false)),
        ("0", Value::Int(0)),
        ("42", Value::Int(42)),
        ("-17", Value::Int(-17)),
        ("+5", Value::Int(5)),
        ("-0", Value::Int(0)),
        ("9223372036854775807", Value::Int(i64::MAX)),
        ("-9223372036854775808", Value::Int(i64::MIN)),
        ("0x1F", Value::Int(31)),
        ("0xff", Value::Int(255)),
        ("007", Value::Int(7)),
        ("-00", Value::Int(0)),
        ("00", Value::Int(0)),
        ("+07", Value::Int(7)),
        ("1.5", float(1.5)),
        ("-2.", float(-2.0)),
        ("+0.25", float(0.25)),
        (".5", float(0.5)),
        ("1.0e+3", float(1000.0)),
        ("1.5E-3", float(0.0015)),
        ("01.5", float(1.5)),
        ("hello", Value::Str("hello".into())),
        ("y", Value::Str("y".into())),
        ("n", Value::Str("n".into())),
        ("0X1F", Value::Str("0X1F".into())),
        ("tRue", Value::Str("tRue".into())),
        ("nULL", Value::Str("nULL".into())),
        (".", Value::Str(".".into())),
        ("0x", Value::Str("0x".into())),
        ("1:60", Value::Str("1:60".into())),
        ("+.nan", Value::Str("+.nan".into())),
    ];
    for (text, expected) in cases {
        assert_eq!(resolve(text), Ok(expected), "{text:?}");
    }
}

#[test]
fn a_negative_zero_float_keeps_its_sign() {
    let Ok(Value::Float(x)) = resolve("-0.0") else {
        panic!("-0.0 is not a float");
    };
    assert_eq!(x.get().to_bits(), (-0.0_f64).to_bits());
}

#[test]
fn scalars_the_versions_read_differently_are_ambiguous() {
    for text in [
        "yes",
        "No",
        "on",
        "OFF",
        "010",
        "09",
        "0o17",
        "0b101",
        "-0x1F",
        "0x_1F",
        "1_000",
        "1:30",
        "190:20:30.15",
        "1e5",
        "1e-5",
        "1.0e5",
        "12e03",
        "-.5",
        "+.5",
        "1._5",
    ] {
        assert_eq!(resolve(text), Err(Rejected::Ambiguous), "{text:?}");
    }
}

#[test]
fn timestamps_merge_and_value_keys_non_finite_and_huge_numbers_are_unsupported() {
    for (text, feature) in [
        ("2001-12-14", "timestamp"),
        ("2001-12-14t21:59:43.10-05:00", "timestamp"),
        ("2001-12-14 21:59:43.10 -5", "timestamp"),
        ("2001-1-4 1:59:43", "timestamp"),
        ("<<", "merge key <<"),
        ("=", "value key ="),
        (".inf", "infinite or NaN float"),
        ("-.Inf", "infinite or NaN float"),
        (".nan", "infinite or NaN float"),
        ("9223372036854775808", "integer beyond 64 bits"),
        ("-9223372036854775809", "integer beyond 64 bits"),
        ("1.0e+400", "float beyond the 64-bit range"),
    ] {
        assert_eq!(
            resolve(text),
            Err(Rejected::Unsupported(feature)),
            "{text:?}"
        );
    }
}

#[test]
fn a_document_becomes_nested_lists_and_dicts_in_order() {
    assert_eq!(
        shown("b: [1, 'x', \"y\"]\na:\n  - {c: ~, d: 1.5}\n  - true\n"),
        "{'b': [1, 'x', 'y'], 'a': [{'c': None, 'd': 1.5}, true]}"
    );
    assert_eq!(shown("---\n- 1 # first\n- a\n...\n"), "[1, 'a']");
    assert_eq!(shown("\u{feff}a: 1\n"), "{'a': 1}");
    assert_eq!(shown("a:\nb: 2\n"), "{'a': None, 'b': 2}");
}

#[test]
fn quoted_scalars_are_strings() {
    assert_eq!(
        shown("['yes', \"010\", '1e5', \"\"]"),
        "['yes', '010', '1e5', '']"
    );
}

#[test]
fn errors_carry_the_line_and_column_of_the_node() {
    assert_eq!(
        loaded("a: 1\nb: [yes]\n"),
        Err(ExpandError::YamlAmbiguousScalar {
            line: 2,
            column: 5,
            scalar: "yes".into(),
        })
    );
    assert_eq!(
        loaded("a: [1, 2\n"),
        Err(ExpandError::YamlSyntax {
            line: 1,
            column: 4,
            message: "unclosed bracket '['".into(),
        })
    );
}

#[test]
fn keys_equal_as_python_compares_them_repeat() {
    for (text, key, column) in [
        ("{a: 1, a: 2}", "'a'", 8),
        ("{1: a, 1.0: b}", "1.0", 8),
        ("{1: a, true: b}", "true", 8),
        ("{~: a, null: b}", "None", 8),
    ] {
        assert_eq!(
            loaded(text),
            Err(ExpandError::YamlDuplicateKey {
                line: 1,
                column,
                key: key.into(),
            }),
            "{text}"
        );
    }
    assert_eq!(shown("{\"1\": a, 1: b}"), "{'1': 'a', 1: 'b'}");
}

#[test]
fn an_alias_repeats_the_value_of_its_anchor() {
    assert_eq!(
        shown("a: &x [1, {b: 2}]\nc: *x\nd: &y 3\ne: *y\n"),
        "{'a': [1, {'b': 2}], 'c': [1, {'b': 2}], 'd': 3, 'e': 3}"
    );
}

#[test]
fn a_redefined_anchor_and_a_recursive_alias_are_errors() {
    assert_eq!(
        loaded("a: &x 1\nb: &x 2\n"),
        Err(ExpandError::YamlDuplicateAnchor {
            line: 2,
            column: 4,
            anchor: "x".into(),
        })
    );
    assert_eq!(
        loaded("a: &r [*r]\n"),
        Err(ExpandError::YamlRecursiveAlias {
            line: 1,
            column: 8,
            alias: "r".into(),
        })
    );
}

#[test]
fn empty_and_null_documents_are_errors() {
    for text in ["", "# only a comment\n", "~\n", "---\n", "---\n...\n"] {
        assert_eq!(loaded(text), Err(ExpandError::YamlEmpty), "{text:?}");
    }
}

#[test]
fn features_outside_the_subset_are_unsupported_where_they_occur() {
    for (text, line, column, feature) in [
        ("a: 1\n---\nb: 2\n", 2, 1, "multiple documents"),
        ("a: |\n  x\n", 2, 3, "block scalar"),
        ("a: >\n  x\n", 2, 3, "block scalar"),
        ("a: !!int 3\n", 1, 10, "tag !!int"),
        ("a: !!str x\n", 1, 10, "tag !!str"),
        ("a: ! x\n", 1, 6, "tag !"),
        ("a: !foo x\n", 1, 9, "tag !foo"),
        ("a: !foo [1]\n", 1, 9, "tag on a sequence or mapping"),
        ("a: !radians [1]\n", 1, 13, "tag on a sequence or mapping"),
        ("%TAG !e! tag:e:\n---\na: 1\n", 1, 1, "directive"),
        ("%YAML 1.1\n---\na: 1\n", 1, 1, "directive"),
        ("{[1]: 2}", 1, 2, "sequence or mapping as a key"),
        ("{{a: 1}: 2}", 1, 2, "sequence or mapping as a key"),
        ("a: 2001-12-14\n", 1, 4, "timestamp"),
        ("<<: {a: 1}\n", 1, 1, "merge key <<"),
        ("a: 99999999999999999999\n", 1, 4, "integer beyond 64 bits"),
    ] {
        assert_eq!(
            loaded(text),
            Err(ExpandError::YamlUnsupported {
                line,
                column,
                feature: feature.into(),
            }),
            "{text:?}"
        );
    }
}

#[test]
fn nesting_to_the_limit_loads_and_beyond_it_is_an_error() {
    let flow = |depth: usize| format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
    let block = |depth: usize| {
        (0..depth)
            .map(|level| format!("{}a:\n", "  ".repeat(level)))
            .chain(std::iter::once(format!("{}b: 1\n", "  ".repeat(depth))))
            .collect::<String>()
    };
    // A mapping inside each flow sequence nests two levels per pair.
    let mixed = |pairs: usize| format!("{}1{}", "[{a: ".repeat(pairs), "}]".repeat(pairs));
    assert!(loaded(&flow(MAX_YAML_DEPTH)).is_ok());
    assert!(loaded(&block(MAX_YAML_DEPTH - 1)).is_ok());
    assert!(loaded(&mixed(MAX_YAML_DEPTH / 2)).is_ok());
    for text in [
        flow(MAX_YAML_DEPTH + 1),
        block(MAX_YAML_DEPTH),
        mixed(MAX_YAML_DEPTH / 2 + 1),
        format!("{}a: 1\n", "- ".repeat(MAX_YAML_DEPTH)),
    ] {
        assert_eq!(
            loaded(&text),
            Err(ExpandError::YamlTooDeep { limit: 64 }),
            "{text}"
        );
    }
}

#[test]
fn aliases_nesting_values_beyond_the_limit_are_an_error() {
    let deep = format!("{}1{}", "[".repeat(40), "]".repeat(40));
    let text = format!("a: &d {deep}\nb: {}*d{}\n", "[".repeat(30), "]".repeat(30));
    assert_eq!(loaded(&text), Err(ExpandError::YamlTooDeep { limit: 64 }));
}

/// The directory of the YAML fixtures of this crate.
fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crate/yaml")
}

/// The expansion of `body`, inside a root element that declares the xacro
/// namespace, with `base_dir` as its directory.
fn run_in(
    base_dir: &Path,
    body: &str,
) -> Result<Expansion, XacroError> {
    let source = format!(r#"<r xmlns:xacro="http://www.ros.org/wiki/xacro">{body}</r>"#);
    process_str(&source, base_dir, &XacroOptions::without_environment())
}

/// The XML of the expansion of `body` among the crate's YAML fixtures.
fn expanded(body: &str) -> String {
    run_in(&fixtures(), body).unwrap().into_xml()
}

/// The error expanding `body` among the crate's YAML fixtures fails with.
fn fails(body: &str) -> XacroError {
    run_in(&fixtures(), body).unwrap_err()
}

/// The written document whose root `r` holds `text`.
fn root(text: &str) -> String {
    format!("<?xml version=\"1.0\" ?>\n<r>{text}</r>\n")
}

#[test]
fn unit_tags_evaluate_their_expression_and_scale_it() {
    // Python: `float(90) * (math.pi / 180.0)` and `float(25) * 0.001`, …
    assert_eq!(
        expanded("${xacro.load_yaml('units.yaml')}"),
        root(
            "{'right': 1.5707963267948966, 'half': 3.141592653589793, 'lengths': [0.025, 0.3048, 0.0254, 2.0]}"
        )
    );
}

#[test]
fn a_unit_tag_whose_value_is_not_a_number_is_an_error() {
    let err = fails("${xacro.load_yaml('bool_unit.yaml')}");
    assert_eq!(
        err.error,
        ExpandError::YamlUnitValue {
            line: 1,
            column: 13,
            tag: "!radians".into(),
        }
    );
    assert_eq!(err.location.files, [None, Some("./bool_unit.yaml".into())]);
}

#[test]
fn a_unit_tag_sees_the_globals_and_not_the_properties() {
    let body = r#"<xacro:property name="pi" value="3"/>${xacro.load_yaml('units.yaml')['half']}"#;
    assert_eq!(expanded(body), root("3.141592653589793"));
}

#[test]
fn a_unit_tag_reaches_dict_displays_with_their_duplicate_key_check() {
    assert_eq!(
        expanded("${xacro.load_yaml('display.yaml')}"),
        root("{'a': 2.0}")
    );
    assert_eq!(
        fails("${xacro.load_yaml('repeated_key.yaml')}").error,
        ExpandError::DuplicateKey {
            expr: "len({1: 'a', 1.0: 'b'})".into(),
            key: "1.0".into(),
        }
    );
}

#[test]
fn a_unit_tag_cannot_load_yaml() {
    assert_eq!(
        fails("${xacro.load_yaml('nested.yaml')}").error,
        ExpandError::UnsupportedConstruct {
            expr: "xacro.load_yaml('units.yaml')['right']".into(),
            construct: "xacro.load_yaml in a YAML unit tag".into(),
        }
    );
}

#[test]
fn a_unit_tag_reports_from_inside_the_yaml_file() {
    let expansion = run_in(&fixtures(), "${xacro.load_yaml('message.yaml')}").unwrap();
    assert_eq!(expansion.xml(), root("{'a': 1.0}"));
    let [diagnostic] = expansion.diagnostics() else {
        panic!("{:?}", expansion.diagnostics());
    };
    assert_eq!(
        diagnostic.warning,
        Warning::Message {
            text: "in ./x".into()
        }
    );
    assert_eq!(
        diagnostic.location,
        Location {
            files: vec![None, Some("./message.yaml".into())],
            macros: vec![],
        }
    );
}

#[test]
fn the_constructor_files_upstream_rejects_fail_in_the_evaluator() {
    let upstream = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ros_xacro/test");
    let load = |file: &str| {
        run_in(&upstream, &format!("${{xacro.load_yaml('{file}')}}"))
            .unwrap_err()
            .error
    };
    assert_eq!(
        load("constructors_bad1.yaml"),
        ExpandError::UndefinedName {
            expr: "os.system('clear')".into(),
            name: "os".into(),
        }
    );
    assert_eq!(
        load("constructors_bad2.yaml"),
        ExpandError::DunderName {
            expr: "__import__('os').system('clear')".into(),
            name: "__import__".into(),
        }
    );
}

#[test]
fn membership_in_a_loaded_mapping_is_written_in_lowercase() {
    // Replaces upstream's `test_yaml_support_key_in_dict`, which expects
    // `True False` (ruling R4).
    let upstream = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ros_xacro/test");
    let body = r#"<xacro:property name="settings" value="${xacro.load_yaml('settings.yaml')}"/>${'arms' in settings} ${'baz' in settings}"#;
    assert_eq!(
        run_in(&upstream, body).unwrap().into_xml(),
        root("true false")
    );
}

#[test]
fn the_bare_load_yaml_is_deprecated_but_loads() {
    let expansion = run_in(&fixtures(), "${load_yaml('display.yaml')['a']}").unwrap();
    assert_eq!(expansion.xml(), root("2.0"));
    let warnings: Vec<&Warning> = expansion
        .diagnostics()
        .iter()
        .map(|diagnostic| &diagnostic.warning)
        .collect();
    assert_eq!(
        warnings,
        [&Warning::DeprecatedCall {
            name: "load_yaml".into()
        }]
    );
}

#[test]
fn a_file_that_is_not_utf8_or_not_yaml_is_an_error_located_in_it() {
    let err = fails("${xacro.load_yaml('non_utf8.yaml')}");
    assert_eq!(
        err.error,
        ExpandError::InvalidUtf8 {
            path: fixtures().join("./non_utf8.yaml"),
        }
    );
    assert_eq!(err.location.files, [None, Some("./non_utf8.yaml".into())]);
    let err = fails("${xacro.load_yaml('malformed.yaml')}");
    assert!(
        matches!(
            err.error,
            ExpandError::YamlSyntax {
                line: 2,
                column: 4,
                ..
            }
        ),
        "{err:?}"
    );
    assert_eq!(err.location.files, [None, Some("./malformed.yaml".into())]);
}

#[test]
fn a_missing_file_or_a_wrong_argument_is_an_error() {
    assert!(matches!(
        fails("${xacro.load_yaml('missing.yaml')}").error,
        ExpandError::Io { .. }
    ));
    for call in [
        "xacro.load_yaml(1)",
        "xacro.load_yaml()",
        "xacro.load_yaml(spec='a')",
    ] {
        assert!(
            matches!(
                fails(&format!("${{{call}}}")).error,
                ExpandError::TypeMismatch { .. }
            ),
            "{call}"
        );
    }
}

#[test]
fn a_tab_separator_and_a_less_indented_flow_continuation_are_read() {
    assert_eq!(shown("a:\tx\n"), "{'a': 'x'}");
    assert_eq!(shown("key:\n  a: [1,\n 2]\n"), "{'key': {'a': [1, 2]}}");
}

#[test]
fn only_the_loaded_document_is_dotted() {
    let Ok(Value::Dict(dict, true)) = loaded("a: {b: [1]}\n") else {
        panic!("not a dotted dict");
    };
    let [(_, Value::Dict(inner, false))] = dict.entries() else {
        panic!("{dict:?}");
    };
    assert!(matches!(inner.entries(), [(_, Value::List(_, false))]));
    assert!(matches!(loaded("[1]"), Ok(Value::List(_, true))));
}

#[test]
fn loaded_keys_read_as_attributes_through_lists_and_comprehensions() {
    assert_eq!(
        expanded("${xacro.load_yaml('dotted.yaml').arms[1].name}"),
        root("right")
    );
    assert_eq!(
        expanded("${[arm.port for arm in xacro.load_yaml('dotted.yaml').arms]}"),
        root("[1, 2]")
    );
}

#[test]
fn a_loaded_key_named_like_a_dict_attribute_is_shadowed() {
    // Upstream returns the dict's `items` method here.
    assert_eq!(
        fails("${xacro.load_yaml('dotted.yaml').items}").error,
        ExpandError::ShadowedAttribute {
            expr: "xacro.load_yaml('dotted.yaml').items".into(),
            name: "items".into(),
        }
    );
    assert_eq!(
        expanded("${xacro.load_yaml('dotted.yaml')['items']}"),
        root("[1, 2]")
    );
}

#[test]
fn get_returns_a_loaded_value_without_dotted_access() {
    assert_eq!(
        fails("${xacro.load_yaml('dotted.yaml').get('arms')[0].name}").error,
        ExpandError::UnsupportedConstruct {
            expr: "xacro.load_yaml('dotted.yaml').get('arms')[0].name".into(),
            construct: "attribute .name of dict".into(),
        }
    );
}
