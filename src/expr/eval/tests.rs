//! Tests of the evaluator: Python's semantics, observed through the text
//! of each result. Expected texts follow Python's documented rules.

use super::eval;
use crate::{
    ExpandError, Warning,
    expr::{
        Env, ExprError, MAX_EXPR_DEPTH, MAX_SEQUENCE_LEN, MAX_STRING_BYTES, Value, lex::lex,
        parse::parse, text, value::Seq,
    },
    scope::TableId,
};
use std::rc::Rc;

/// An environment that resolves every name to `value`, recording each
/// name and its nesting, and records the size of each produced string.
#[derive(Default)]
struct Recorder {
    /// What every name resolves to.
    value: Option<Value>,
    /// The names resolved, with their nesting.
    resolved: Vec<(String, usize)>,
    /// The sizes of the strings produced.
    produced: Vec<usize>,
    /// The arguments read.
    args: Vec<String>,
    /// The warnings reported.
    reported: Vec<Warning>,
}

impl Env for Recorder {
    fn resolve(
        &mut self,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError> {
        self.resolved.push((name.into(), nesting));
        Ok(self.value.clone())
    }

    /// As [`resolve`](Self::resolve): no expression here reaches a
    /// namespace.
    fn resolve_in(
        &mut self,
        _: TableId,
        name: &str,
        nesting: usize,
    ) -> Result<Option<Value>, ExpandError> {
        self.resolve(name, nesting)
    }

    /// `spec` after `abs:`.
    fn abs_filename(
        &mut self,
        spec: &str,
    ) -> Result<String, ExpandError> {
        Ok(format!("abs:{spec}"))
    }

    fn produced(
        &mut self,
        bytes: usize,
    ) -> Result<(), ExpandError> {
        self.produced.push(bytes);
        Ok(())
    }

    fn report(
        &mut self,
        warning: Warning,
    ) -> Result<(), ExpandError> {
        self.reported.push(warning);
        Ok(())
    }

    /// The argument `name` is `value of NAME`, except that `missing` is
    /// undefined.
    fn arg(
        &mut self,
        name: &str,
    ) -> Result<String, ExpandError> {
        self.args.push(name.into());
        if name == "missing" {
            return Err(ExpandError::UndefinedArg { name: name.into() });
        }
        Ok(format!("value of {name}"))
    }

    /// The string `spec` after `yaml:`.
    fn load_yaml(
        &mut self,
        spec: &str,
    ) -> Result<Value, ExpandError> {
        Ok(Value::Str(format!("yaml:{spec}").into()))
    }
}

/// The value of `source`.
fn value(source: &str) -> Result<Value, ExprError> {
    eval(
        &parse(&lex(source)?, source.len())?,
        0,
        &mut Recorder::default(),
    )
}

/// The text of the value of `source`.
fn show(source: &str) -> String {
    value(source)
        .and_then(|value| text(&value))
        .unwrap_or_else(|error| panic!("{source}: {error:?}"))
}

/// Asserts that each source shows as its expected text.
fn assert_shows(cases: &[(&str, &str)]) {
    for (source, expected) in cases {
        assert_eq!(show(source), *expected, "{source}");
    }
}

/// Asserts that each source fails with `error`.
fn assert_fails(
    sources: &[&str],
    error: &ExprError,
) {
    for source in sources {
        assert_eq!(value(source).as_ref(), Err(error), "{source}");
    }
}

fn mismatch(source: &str) -> bool {
    matches!(value(source), Err(ExprError::TypeMismatch { .. }))
}

#[test]
fn division_is_true_division() {
    assert_shows(&[
        ("42/2", "21.0"),
        ("7/2", "3.5"),
        ("108/255", "0.4235294117647059"),
        ("624/35*54/16", "60.17142857142857"),
        ("-1/3", "-0.3333333333333333"),
    ]);
}

#[test]
fn floor_division_and_modulo_round_toward_negative_infinity() {
    assert_shows(&[
        ("-7 // 2", "-4"),
        ("7 // -2", "-4"),
        ("7 // 2", "3"),
        ("-7 % 2", "1"),
        ("7 % -2", "-1"),
        ("-8 % 2", "0"),
        ("-7.0 % 2.0", "1.0"),
        ("7.0 % -2.0", "-1.0"),
        ("-7.0 // 2.0", "-4.0"),
        ("-1.0 // 1.0", "-1.0"),
        ("0.0 // -1.0", "-0.0"),
        ("-0.5 // 1", "-1.0"),
        ("0.5 // 1", "0.0"),
        ("-1 % 3.0", "2.0"),
        ("4.0 % -2.0", "-0.0"),
        ("-4.0 % 2.0", "0.0"),
        ("5 % 3.5", "1.5"),
        // The quotient of `a - fmod(a, b)` by `b` is rounded to an integer,
        // an exact half downward; a large quotient shows the difference.
        ("373.0 // 1e-13", "3729999999999998.0"),
        ("6.8e10 // -6e-6", "-1.1333333333333336e+16"),
    ]);
}

#[test]
fn integer_division_edges_stay_exact() {
    let min = "(-9223372036854775807 - 1)";
    assert_shows(&[
        (&format!("{min} % -1"), "0"),
        (&format!("{min} // 1"), "-9223372036854775808"),
    ]);
    assert_eq!(value(&format!("{min} // -1")), Err(ExprError::Overflow));
}

#[test]
fn power_follows_python() {
    assert_shows(&[
        ("-2**2", "-4"),
        ("2**3**2", "512"),
        ("2**10", "1024"),
        ("0**0", "1"),
        ("2**-1", "0.5"),
        ("(-2)**-1", "-0.5"),
        ("(-2.0)**2", "4.0"),
        ("4**0.5", "2.0"),
        ("1**9999999999", "1"),
        ("(-1)**9999999999", "-1"),
        ("0**9999999999", "0"),
    ]);
}

#[test]
fn float_power_uses_libm() {
    // libm 0.2.16 `pow`: the correctly rounded √2.
    let root = value("2.0 ** 0.5").unwrap();
    assert_eq!(text(&root).unwrap(), "1.4142135623730951");
    assert_eq!(show("1.1 ** 2"), "1.2100000000000002");
}

#[test]
fn float_results_print_as_python_repr() {
    assert_shows(&[
        ("0.1 + 0.2", "0.30000000000000004"),
        ("0.9 / 2 - 0.2", "0.25"),
        ("-0.0", "-0.0"),
        ("0.0 * -1", "-0.0"),
        ("1e16", "1e+16"),
        ("1e15", "1000000000000000.0"),
        ("1e-5", "1e-05"),
        ("1e-4", "0.0001"),
    ]);
}

#[test]
fn and_or_return_an_operand_and_not_returns_a_bool() {
    assert_shows(&[
        ("0 or 5", "5"),
        ("1 and 'x'", "x"),
        ("'' or 'y'", "y"),
        ("0.0 and 1", "0.0"),
        ("None or 0", "0"),
        ("not 0", "true"),
        ("not 'a'", "false"),
        ("not None", "true"),
    ]);
}

#[test]
fn short_circuits_skip_the_unevaluated_operand() {
    assert_shows(&[
        ("0 and undefined", "0"),
        ("1 or undefined", "1"),
        ("1 if 1 else undefined", "1"),
        ("undefined if 0 else 2", "2"),
        ("0 > 1 < undefined", "false"),
    ]);
}

#[test]
fn comparisons_chain() {
    assert_shows(&[
        ("0 < 5 < 3", "false"),
        ("0 < 5 > 3", "true"),
        ("1 <= 1.0 >= 1", "true"),
        ("'a' < 'b' < 'ba'", "true"),
        ("'é' > 'z'", "true"),
    ]);
}

#[test]
fn equality_compares_numbers_by_value_and_other_kinds_as_unequal() {
    assert_shows(&[
        ("True == 1", "true"),
        ("True == 1.0", "true"),
        ("False == 0", "true"),
        ("1 == 1.0", "true"),
        ("0.0 == -0.0", "true"),
        ("'1' == 1", "false"),
        ("None == 0", "false"),
        ("None == None", "true"),
        ("'a' != 'a'", "false"),
        ("True != False", "true"),
    ]);
}

#[test]
fn equality_between_large_ints_and_floats_is_exact() {
    assert_shows(&[
        ("2 ** 60 == 1.0", "false"),
        ("2 ** 60 != 1.5", "true"),
        ("2 ** 60 == 2.0 ** 60", "true"),
        ("2 ** 60 + 1 == 2.0 ** 60", "false"),
        ("2.0 ** 60 == 2 ** 60 + 1", "false"),
        ("9007199254740992 == 2.0 ** 53", "true"),
        ("9007199254740993 == 2.0 ** 53", "false"),
        ("-9007199254740993 == -9007199254740992.0", "false"),
        ("-9223372036854775807 - 1 == -(2.0 ** 63)", "true"),
        ("9223372036854775807 == 2.0 ** 63", "false"),
        ("9223372036854775807 == 1e300", "false"),
        ("9223372036854775807 == 0.5", "false"),
    ]);
}

#[test]
fn membership_and_identity_with_none() {
    assert_shows(&[
        ("'ab' in 'cabd'", "true"),
        ("'' in 'x'", "true"),
        ("'x' not in 'abc'", "true"),
        ("None is None", "true"),
        ("1 is None", "false"),
        ("1 is not None", "true"),
        ("None is not None", "false"),
    ]);
}

#[test]
fn strings_concatenate_and_repeat() {
    assert_shows(&[
        ("'a' + 'b'", "ab"),
        ("2 * '*'", "**"),
        ("'ab' * 3", "ababab"),
        ("'ab' * -1", ""),
        ("'🍔' * 2", "🍔🍔"),
    ]);
}

#[test]
fn strings_beyond_the_size_limit_are_an_error() {
    let error = ExprError::SizeLimit;
    assert_fails(&["'a' * 100000000", "'ab' * 9223372036854775807"], &error);
    let at_limit = value("'a' * 16777216").unwrap();
    assert_eq!(text(&at_limit).unwrap().len(), MAX_STRING_BYTES);
    assert_eq!(value("'a' * 16777217"), Err(error));
}

#[test]
fn division_by_zero_is_an_error() {
    assert_fails(
        &[
            "1/0",
            "1//0",
            "1%0",
            "1.0/0.0",
            "1 % -0.0",
            "1.5 // 0",
            "0 ** -1",
            "0.0 ** -1.5",
        ],
        &ExprError::DivisionByZero,
    );
}

#[test]
fn a_negative_base_with_a_fractional_exponent_is_a_domain_error() {
    assert_fails(
        &["(-8) ** (1/3)", "(-2.0) ** 0.5"],
        &ExprError::Domain { function: "**" },
    );
}

#[test]
fn results_beyond_i64_or_finite_floats_overflow() {
    assert_fails(
        &[
            "9223372036854775807 + 1",
            "-9223372036854775807 - 2",
            "4294967296 * 4294967296",
            "-(-9223372036854775807 - 1)",
            "2 ** 63",
            "2 ** 9999999999",
            "1e308 * 10",
            "1e308 + 1e308",
            "-1e308 - 1e308",
            "1e308 / 1e-308",
            "1e308 // 1e-308",
            "10.0 ** 400",
            "9007199254740993 / 1",
            "9007199254740993 + 0.5",
            "9007199254740993 < 1.0",
        ],
        &ExprError::Overflow,
    );
    assert_shows(&[("9007199254740992 / 1", "9007199254740992.0")]);
}

#[test]
fn bools_do_not_take_part_in_arithmetic_or_ordering() {
    for source in [
        "True + 1",
        "1 * False",
        "-True",
        "+False",
        "True ** 2",
        "True < 2",
        "False >= 0.5",
        "True < False",
        "True * 'a'",
    ] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn other_operand_kinds_are_type_mismatches() {
    for source in [
        "'a' + 1",
        "1 + 'a'",
        "'a' * 1.5",
        "'a' * 'b'",
        "'a' - 'b'",
        "None + 1",
        "-'a'",
        "-None",
        "'a' < 1",
        "None < None",
        "1 in 2",
        "'a' in 1",
        "1 not in 'a'",
    ] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn a_name_is_resolved_with_the_number_of_operations_enclosing_it() {
    let source = "a + -(b * (c if d else e))";
    let mut env = Recorder {
        value: Some(Value::Int(1)),
        ..Recorder::default()
    };
    let result = eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut env,
    );
    assert_eq!(result.map(|value| text(&value)), Ok(Ok("0".into())));
    let expected = [("a", 1), ("b", 3), ("d", 4), ("c", 4)];
    assert_eq!(
        env.resolved,
        expected.map(|(name, nesting)| (name.to_string(), nesting))
    );
}

#[test]
fn names_resolve_to_nothing_yet() {
    assert_eq!(
        value("foo"),
        Err(ExprError::UndefinedName { name: "foo".into() })
    );
    assert_eq!(
        value("max"),
        Err(ExprError::Unsupported {
            construct: "name max".into()
        })
    );
}

#[test]
fn attribute_access_is_unsupported_after_its_value_evaluates() {
    assert_eq!(
        value("(1).real"),
        Err(ExprError::Unsupported {
            construct: "attribute .real".into()
        })
    );
    assert_eq!(
        value("foo.bar"),
        Err(ExprError::UndefinedName { name: "foo".into() })
    );
}

#[test]
fn xacro_arg_reads_the_raw_text_of_the_argument() {
    let source = "xacro.arg('a' + 'b') + xacro.arg('c')";
    let mut env = Recorder::default();
    let result = eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut env,
    );
    assert_eq!(result, Ok(Value::Str("value of abvalue of c".into())));
    assert_eq!(env.args, ["ab", "c"]);
    // The text stays a string: no coercion to a number.
    assert_eq!(
        value("xacro.arg('x') - 1"),
        Err(ExprError::TypeMismatch {
            detail: "- on str and int".into()
        })
    );
}

#[test]
fn xacro_arg_passes_on_the_error_of_reading_the_argument() {
    assert_eq!(
        value("xacro.arg('missing')"),
        Err(ExprError::Resolve(Box::new(ExpandError::UndefinedArg {
            name: "missing".into()
        })))
    );
}

#[test]
fn xacro_arg_takes_exactly_one_string() {
    for (source, detail) in [
        ("xacro.arg()", "xacro.arg with 0 arguments, expected 1"),
        (
            "xacro.arg('a', 'b',)",
            "xacro.arg with 2 arguments, expected 1",
        ),
        ("xacro.arg(1)", "xacro.arg on int"),
        ("xacro.arg(None)", "xacro.arg on NoneType"),
    ] {
        assert_eq!(
            value(source),
            Err(ExprError::TypeMismatch {
                detail: detail.into()
            }),
            "{source}"
        );
    }
}

#[test]
fn calling_anything_but_a_function_is_a_type_mismatch() {
    for (source, type_name) in [
        ("1()", "int"),
        ("'f'('x')", "str"),
        ("None()", "NoneType"),
        ("xacro()", "module"),
        ("xacro.arg('a')('b')", "str"),
    ] {
        assert_eq!(
            value(source),
            Err(ExprError::TypeMismatch {
                detail: format!("call on {type_name}")
            }),
            "{source}"
        );
    }
}

#[test]
fn a_call_evaluates_the_function_then_its_arguments_in_order() {
    // The callee fails first, before any argument is read.
    let source = "nope(xacro.arg('a'))";
    let mut env = Recorder::default();
    let result = eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut env,
    );
    assert_eq!(
        result,
        Err(ExprError::UndefinedName {
            name: "nope".into()
        })
    );
    assert_eq!(env.args, Vec::<String>::new());
    // Arguments are read left to right; the call fails after them.
    let source = "1(xacro.arg('a'), xacro.arg('b'))";
    let mut env = Recorder::default();
    eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut env,
    )
    .unwrap_err();
    assert_eq!(env.args, ["a", "b"]);
}

/// The value of `source` and the warnings it reported.
fn reported(source: &str) -> (Result<Value, ExprError>, Vec<Warning>) {
    let mut env = Recorder::default();
    let result = eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut env,
    );
    (result, env.reported)
}

#[test]
fn xacro_message_reports_the_joined_text_of_its_arguments() {
    assert_eq!(
        reported("xacro.message('a', 2, 3.0, True, 'b c')"),
        (
            Ok(Value::Str("".into())),
            vec![Warning::Message {
                text: "a 2 3.0 true b c".into()
            }]
        )
    );
}

#[test]
fn xacro_warning_reports_its_text_then_the_location() {
    assert_eq!(
        reported("xacro.warning('w', 1)"),
        (
            Ok(Value::Str("".into())),
            vec![
                Warning::UserWarning { text: "w 1".into() },
                Warning::PrintLocation
            ]
        )
    );
}

#[test]
fn xacro_print_location_reports_the_location() {
    assert_eq!(
        reported("xacro.print_location()"),
        (Ok(Value::Str("".into())), vec![Warning::PrintLocation])
    );
}

#[test]
fn xacro_error_and_fatal_stop_with_their_text() {
    assert_eq!(
        reported("xacro.error('bad', 1)"),
        (
            Err(ExprError::UserError {
                message: "bad 1".into()
            }),
            Vec::new()
        )
    );
    assert_eq!(
        reported("xacro.fatal('worse', 2.5)"),
        (
            Err(ExprError::Fatal {
                message: "worse 2.5".into()
            }),
            Vec::new()
        )
    );
    assert_eq!(
        value("xacro.fatal()"),
        Err(ExprError::Fatal {
            message: String::new()
        })
    );
}

#[test]
fn message_functions_check_their_argument_count() {
    for (source, detail) in [
        (
            "xacro.message()",
            "xacro.message with 0 arguments, expected at least 1",
        ),
        (
            "xacro.warning()",
            "xacro.warning with 0 arguments, expected at least 1",
        ),
        (
            "xacro.error()",
            "xacro.error with 0 arguments, expected at least 1",
        ),
        (
            "xacro.print_location('x')",
            "xacro.print_location with 1 arguments, expected 0",
        ),
    ] {
        assert_eq!(
            reported(source),
            (
                Err(ExprError::TypeMismatch {
                    detail: detail.into()
                }),
                Vec::new()
            ),
            "{source}"
        );
    }
}

#[test]
fn a_message_argument_without_text_is_an_error() {
    assert_eq!(
        reported("xacro.message('a', None)"),
        (
            Err(ExprError::NotStringifiable {
                type_name: "NoneType"
            }),
            Vec::new()
        )
    );
}

#[test]
fn every_other_member_of_xacro_is_unsupported() {
    assert_eq!(
        value("xacro.nonexistent('x')"),
        Err(ExprError::Unsupported {
            construct: "name xacro.nonexistent".into()
        })
    );
}

#[test]
fn modules_and_functions_have_no_truth_value_and_no_text() {
    for source in [
        "not xacro",
        "xacro and 1",
        "xacro.arg or 1",
        "1 if xacro else 2",
    ] {
        assert!(
            matches!(value(source), Err(ExprError::TypeMismatch { .. })),
            "{source}"
        );
    }
    for source in ["xacro", "xacro.arg"] {
        let result = value(source).and_then(|value| text(&value));
        assert!(
            matches!(result, Err(ExprError::NotStringifiable { .. })),
            "{source}"
        );
    }
}

#[test]
fn modules_and_functions_equal_only_themselves() {
    assert_eq!(show("xacro == xacro"), "true");
    assert_eq!(show("xacro.arg == xacro.arg"), "true");
    assert_eq!(show("xacro == xacro.arg"), "false");
    assert_eq!(show("xacro != 1"), "true");
}

#[test]
fn operator_chains_nest_up_to_the_limit() {
    let sum = |terms: usize| vec!["1"; terms].join("+");
    assert_eq!(show(&sum(MAX_EXPR_DEPTH + 1)), "65");
    assert_eq!(value(&sum(MAX_EXPR_DEPTH + 2)), Err(ExprError::TooDeep));
}

#[test]
fn each_produced_string_is_reported() {
    let source = "'ab' + 'c' * 3 + str_not_counted";
    let mut env = Recorder {
        value: Some(Value::Str("x".into())),
        ..Recorder::default()
    };
    let result = eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut env,
    );
    assert_eq!(result.map(|value| text(&value)), Ok(Ok("abcccx".into())));
    assert_eq!(env.produced, [3, 5, 6]);
}

#[test]
fn a_failed_report_stops_the_evaluation() {
    struct Exhausted;
    impl Env for Exhausted {
        fn resolve(
            &mut self,
            _: &str,
            _: usize,
        ) -> Result<Option<Value>, ExpandError> {
            Ok(None)
        }

        fn resolve_in(
            &mut self,
            _: TableId,
            _: &str,
            _: usize,
        ) -> Result<Option<Value>, ExpandError> {
            Ok(None)
        }

        fn abs_filename(
            &mut self,
            spec: &str,
        ) -> Result<String, ExpandError> {
            Ok(spec.into())
        }

        fn produced(
            &mut self,
            _: usize,
        ) -> Result<(), ExpandError> {
            Err(ExpandError::SizeLimit { limit: 1 })
        }

        fn report(
            &mut self,
            _: Warning,
        ) -> Result<(), ExpandError> {
            Err(ExpandError::SizeLimit { limit: 1 })
        }

        fn arg(
            &mut self,
            name: &str,
        ) -> Result<String, ExpandError> {
            Err(ExpandError::UndefinedArg { name: name.into() })
        }

        fn load_yaml(
            &mut self,
            _: &str,
        ) -> Result<Value, ExpandError> {
            Err(ExpandError::YamlEmpty)
        }
    }
    let source = "'a' * 2";
    let result = eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut Exhausted,
    );
    assert_eq!(
        result,
        Err(ExprError::Resolve(Box::new(ExpandError::SizeLimit {
            limit: 1
        })))
    );
}

#[test]
fn displays_evaluate_to_containers() {
    assert_shows(&[
        ("[0, 1+1, 2]", "[0, 2, 2]"),
        ("(0,1+1,2)", "(0, 2, 2)"),
        ("(1,)", "(1,)"),
        ("()", "()"),
        ("[]", "[]"),
        ("{}", "{}"),
        ("{'a': 1}", "{'a': 1}"),
        ("{'b': 1, 'a': [True, None]}", "{'b': 1, 'a': [true, None]}"),
        ("[(1, 'x'), {(1, 2): 3}]", "[(1, 'x'), {(1, 2): 3}]"),
    ]);
}

#[test]
fn a_dict_display_with_a_repeated_key_is_an_error() {
    for (source, key) in [
        ("{'a': 1, 'a': 2}", "'a'"),
        ("{1: 0, 1.0: 1}", "1.0"),
        ("{1: 0, True: 1}", "true"),
        ("{(1, 2): 0, (1.0, 2): 1}", "(1.0, 2)"),
        ("{0: 0, -0.0: 1}", "-0.0"),
        ("{None: 0, 2.5: 1, None: 2}", "None"),
    ] {
        assert_eq!(
            value(source),
            Err(ExprError::DuplicateKey { key: key.into() }),
            "{source}"
        );
    }
}

#[test]
fn unhashable_keys_are_type_mismatches() {
    for source in [
        "{[1]: 2}",
        "{(1, [2]): 3}",
        "{{}: 1}",
        "{1: 2}[[1]]",
        "[1] in {1: 2}",
        "{1: 2}.get([1])",
    ] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn subscripts_index_from_either_end() {
    assert_shows(&[
        ("[1, 2, 3][0]", "1"),
        ("[1, 2, 3][-1]", "3"),
        ("(1, 2, 3)[-3]", "1"),
        ("'héllo'[1]", "é"),
        ("'abc'[-1]", "c"),
        ("{'a': 1, 2: 'b'}['a']", "1"),
        ("{'a': 1, 2: 'b'}[2.0]", "b"),
        ("{(1, 2): 'c'}[(1, 2)]", "c"),
        ("[[1, 2], [3]][0][1]", "2"),
    ]);
}

#[test]
fn an_index_outside_the_sequence_is_an_error() {
    assert_fails(
        &[
            "[1][1]",
            "[1][-2]",
            "()[0]",
            "''[0]",
            "'ab'[2]",
            "[1][-9223372036854775807 - 1]",
        ],
        &ExprError::IndexOutOfRange,
    );
}

#[test]
fn a_missing_key_is_an_error_naming_it() {
    assert_eq!(
        value("{'a': 1}['b']"),
        Err(ExprError::MissingKey { key: "'b'".into() })
    );
    assert_eq!(
        value("{}[(1, True)]"),
        Err(ExprError::MissingKey {
            key: "(1, true)".into()
        })
    );
}

#[test]
fn subscripts_take_ints_only() {
    for source in [
        "[1]['0']",
        "[1][True]",
        "[1][0.0]",
        "'a'[None]",
        "1[0]",
        "None[0]",
    ] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn slices_follow_python() {
    assert_shows(&[
        ("[0, 1, 2, 3, 4][1:3]", "[1, 2]"),
        ("[0, 1, 2, 3, 4][:2]", "[0, 1]"),
        ("[0, 1, 2, 3, 4][-2:]", "[3, 4]"),
        ("[0, 1, 2, 3, 4][:-2]", "[0, 1, 2]"),
        ("[0, 1, 2, 3, 4][::2]", "[0, 2, 4]"),
        ("[0, 1, 2, 3, 4][1::2]", "[1, 3]"),
        ("[0, 1, 2, 3, 4][::-1]", "[4, 3, 2, 1, 0]"),
        ("[0, 1, 2, 3, 4][3:0:-1]", "[3, 2, 1]"),
        ("[0, 1, 2, 3, 4][10:0:-3]", "[4, 1]"),
        ("[0, 1, 2, 3, 4][-100:100]", "[0, 1, 2, 3, 4]"),
        ("[0, 1, 2, 3, 4][100:]", "[]"),
        ("[0, 1, 2, 3, 4][3:1]", "[]"),
        ("[0, 1, 2, 3, 4][:-1:-1]", "[]"),
        ("[0, 1, 2, 3, 4][-1:-6:-1]", "[4, 3, 2, 1, 0]"),
        ("[0, 1, 2, 3, 4][None:None:None]", "[0, 1, 2, 3, 4]"),
        ("[0, 1, 2][::9223372036854775807]", "[0]"),
        ("[0, 1, 2][::-9223372036854775807 - 1]", "[2]"),
        ("[][::-1]", "[]"),
        ("(1, 2, 3)[1:]", "(2, 3)"),
        ("(1, 2, 3)[5:]", "()"),
        ("'héllo'[1:3]", "él"),
        ("'abc'[::-1]", "cba"),
    ]);
}

#[test]
fn a_zero_step_or_a_bound_other_than_an_int_is_an_error() {
    assert_fails(
        &["[1][::0]", "'a'[1:2:0]"],
        &ExprError::Domain { function: "slice" },
    );
    for source in [
        "[1][1.0:]",
        "[1][:'a']",
        "[1][::True]",
        "{1: 2}[1:]",
        "1[:]",
    ] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn comprehensions_build_a_list() {
    assert_shows(&[
        ("[i * i for i in [1, 2, 3]]", "[1, 4, 9]"),
        ("[i for i in (1, 2, 3) if i != 2]", "[1, 3]"),
        ("[c + c for c in 'ab']", "['aa', 'bb']"),
        ("[k for k in {'a': 1, 'b': 2}]", "['a', 'b']"),
        (
            "[a + b for a, b in [(1, 2), [3, 4], 'xy' and (5, 6)]]",
            "[3, 7, 11]",
        ),
        ("[a for (a, b) in [(1, 2)]]", "[1]"),
        ("[a for a, in [(1,), [2], 'c']]", "[1, 2, 'c']"),
        ("[x for x in []]", "[]"),
        ("[[y for y in [x]] for x in [1, 2]]", "[[1], [2]]"),
        ("[len for len in [1]]", "[1]"),
    ]);
}

/// The value of `source` in an environment whose names all resolve to
/// `seven`, and the names it asked the environment for.
fn resolved_with_seven(source: &str) -> (Result<Value, ExprError>, Vec<String>) {
    let mut env = Recorder {
        value: Some(Value::Int(7)),
        ..Recorder::default()
    };
    let result = eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut env,
    );
    let names = env.resolved.into_iter().map(|(name, _)| name).collect();
    (result, names)
}

#[test]
fn comprehension_names_are_bound_in_a_scope_of_their_own() {
    // `x` hides the property `x` inside the comprehension, and the
    // property is back after it: the names do not leak.
    let (result, names) = resolved_with_seven("[x + y for x in [1, 2] if x] + [x]");
    assert_eq!(
        result.and_then(|value| text(&value)),
        Ok("[8, 9, 7]".into())
    );
    assert_eq!(names, ["y", "y", "x"]);
    // The iterable is evaluated outside the scope.
    let (result, names) = resolved_with_seven("[x for x in [x]]");
    assert_eq!(result.and_then(|value| text(&value)), Ok("[7]".into()));
    assert_eq!(names, ["x"]);
}

#[test]
fn a_value_the_target_cannot_unpack_is_a_type_mismatch() {
    for source in [
        "[a for a, b in [(1,)]]",
        "[a for a, b in [(1, 2, 3)]]",
        "[a for a, b in [1]]",
        "[a for a in 1]",
        "[a for a in None]",
    ] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn str_methods_follow_python() {
    assert_shows(&[
        ("'AbCd'.lower()", "abcd"),
        ("'ÀΣ'.lower()", "àς"),
        ("'a b'.split()", "['a', 'b']"),
        ("' \\t a  b\\n\\x1c'.split()", "['a', 'b']"),
        ("'x,y'.split(',')", "['x', 'y']"),
        ("',x,,y,'.split(',')", "['', 'x', '', 'y', '']"),
        ("'a::b::c'.split('::', 1)", "['a', 'b::c']"),
        ("'a,b,c'.split(sep=',', maxsplit=-1)", "['a', 'b', 'c']"),
        ("'a,b'.split(',', maxsplit=0)", "['a,b']"),
        ("'  a  b  c  '.split(None, 1)", "['a', 'b  c  ']"),
        ("'  a b '.split(maxsplit=0)", "['a b ']"),
        ("''.split()", "[]"),
        ("'   '.split()", "[]"),
        ("''.split(',')", "['']"),
        ("'abc'.startswith('ab')", "true"),
        ("'abc'.startswith('')", "true"),
        ("'abc'.startswith('b')", "false"),
        ("'abc'.startswith(('x', 'a'))", "true"),
        ("'abc'.startswith(())", "false"),
        ("'1.500'.rstrip('0')", "1.5"),
        ("'base_link'.rstrip('_link')", "base"),
        ("'x \\t\\n'.rstrip()", "x"),
        ("'x  '.rstrip(None)", "x"),
        ("'xyy'.rstrip('')", "xyy"),
    ]);
}

#[test]
fn dict_get_returns_the_value_or_the_default() {
    assert_shows(&[
        ("{'a': 1}.get('a')", "1"),
        ("{'a': 1}.get('b') is None", "true"),
        ("{'a': 1}.get('b', 0.0)", "0.0"),
        ("{'a': [1]}.get('a', 0)[0]", "1"),
        ("{1: 'x'}.get(True)", "x"),
    ]);
}

#[test]
fn method_arguments_are_checked() {
    for source in [
        "'a'.lower(1)",
        "'a'.split(1)",
        "'a'.split(',', '1')",
        "'a'.split(',', True)",
        "'a'.split(',', 1, 2)",
        "'a'.split(',', sep=',')",
        "'a'.split(seq=',')",
        "'a'.startswith()",
        "'a'.startswith(1)",
        "'a'.startswith((1, 'a'))",
        "'a'.startswith(prefix='a')",
        "'a'.rstrip(1)",
        "'a'.rstrip('a', 'b')",
        "'a'.rstrip(chars='a')",
        "{}.get()",
        "{}.get(1, 2, 3)",
        "{}.get(key=1)",
    ] {
        assert!(mismatch(source), "{source}");
    }
    assert_eq!(
        value("'a'.split('')"),
        Err(ExprError::Domain {
            function: "str.split"
        })
    );
    assert_eq!(
        value("'a'.startswith('a', 1)"),
        Err(ExprError::Unsupported {
            construct: "start and end arguments of str.startswith".into()
        })
    );
}

#[test]
fn other_attributes_of_strings_and_containers_are_unsupported() {
    for (source, construct) in [
        ("'a'.upper()", "attribute .upper of str"),
        ("'a'.format", "attribute .format of str"),
        ("[1].append", "attribute .append of list"),
        ("(1,).count", "attribute .count of tuple"),
        ("{}.keys()", "attribute .keys of dict"),
        ("{}.lower", "attribute .lower of dict"),
        ("[].get", "attribute .get of list"),
    ] {
        assert_eq!(
            value(source),
            Err(ExprError::Unsupported {
                construct: construct.into()
            }),
            "{source}"
        );
    }
}

#[test]
fn methods_have_no_truth_value_text_or_equality() {
    for source in [
        "not 'a'.lower",
        "'a'.lower == 'a'.lower",
        "[{}.get] == [1]",
        "1 in ['a'.lower]",
    ] {
        assert!(mismatch(source), "{source}");
    }
    let result = value("'a'.lower").and_then(|value| text(&value));
    assert_eq!(
        result,
        Err(ExprError::NotStringifiable {
            type_name: "builtin_function_or_method"
        })
    );
}

#[test]
fn len_counts_characters_and_elements() {
    assert_shows(&[
        ("len('héllo')", "5"),
        ("len('')", "0"),
        ("len([1, [2, 3]])", "2"),
        ("len(())", "0"),
        ("len({'a': 1})", "1"),
    ]);
    for source in [
        "len(1)",
        "len(None)",
        "len()",
        "len('a', 'b')",
        "len(x='a')",
    ] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn dict_takes_keyword_arguments_only() {
    assert_shows(&[
        ("dict(a=0, b=1+1, c=2)", "{'a': 0, 'b': 2, 'c': 2}"),
        ("dict()", "{}"),
        ("dict(b=1, a=2)['a']", "2"),
    ]);
    assert_eq!(
        value("dict([('a', 1)])"),
        Err(ExprError::Unsupported {
            construct: "positional argument of dict".into()
        })
    );
}

#[test]
fn keyword_arguments_are_only_accepted_where_declared() {
    for source in [
        "xacro.arg(name='x')",
        "xacro.abs_filename(spec='x')",
        "xacro.fatal('a', print_location=True)",
        "xacro.message('a', foo=1)",
        "xacro.message('a', print_location=xacro)",
    ] {
        assert!(mismatch(source), "{source}");
    }
    for keyword in ["file", "alt_text", "color"] {
        assert_eq!(
            value(&format!("xacro.warning('a', {keyword}=1)")),
            Err(ExprError::Unsupported {
                construct: format!("keyword argument {keyword} of xacro.warning")
            })
        );
    }
}

#[test]
fn print_location_keyword_adds_or_drops_the_location() {
    let message = || Warning::Message { text: "a".into() };
    let warning = || Warning::UserWarning { text: "a".into() };
    let empty = || Ok(Value::Str("".into()));
    assert_eq!(
        reported("xacro.message('a', print_location=True)"),
        (empty(), vec![message(), Warning::PrintLocation])
    );
    assert_eq!(
        reported("xacro.message('a', print_location=0)"),
        (empty(), vec![message()])
    );
    assert_eq!(
        reported("xacro.warning('a', print_location=False)"),
        (empty(), vec![warning()])
    );
    assert_eq!(
        reported("xacro.print_location(print_location=1)"),
        (
            empty(),
            vec![Warning::PrintLocation, Warning::PrintLocation]
        )
    );
    assert_eq!(
        reported("xacro.error('a', print_location=False)"),
        (
            Err(ExprError::UserError {
                message: "a".into()
            }),
            vec![]
        )
    );
    assert_eq!(
        reported("xacro.message([1, 'b'], ('c',))"),
        (
            empty(),
            vec![Warning::Message {
                text: "[1, 'b'] ('c',)".into()
            }]
        )
    );
}

#[test]
fn membership_looks_at_elements_keys_and_substrings() {
    assert_shows(&[
        ("'arms' in {'arms': 1}", "true"),
        ("'baz' in {'arms': 1}", "false"),
        ("2 in [1, 2.0]", "true"),
        ("3 not in (1, 2)", "true"),
        ("[1] in [[1], 2]", "true"),
        ("'b' in 'abc'", "true"),
    ]);
    for source in ["1 in 'a'", "1 in 1", "None in None"] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn containers_compare_as_in_python() {
    assert_shows(&[
        ("[1, 2] == [1, 2.0]", "true"),
        ("[1] == (1,)", "false"),
        ("[1] != [1, 1]", "true"),
        ("{'a': 1, 'b': 2} == {'b': 2, 'a': 1}", "true"),
        ("{'a': 1} == {'a': 2}", "false"),
        ("{'a': 1} == {'b': 1}", "false"),
        ("(1, [2]) == (1, [2])", "true"),
        ("[xacro.arg] == [xacro.arg]", "true"),
        ("[1, 2] < [1, 3]", "true"),
        ("[1, 2] < [1, 2, 0]", "true"),
        ("[1, 2] <= [1, 2]", "true"),
        ("(2,) > (1, 5)", "true"),
        ("('b',) >= ('a', 'z')", "true"),
        ("[] < [0]", "true"),
    ]);
    for source in ["[1] < (1,)", "[1, 'a'] < [1, 2]", "{} < {}", "[True] < [2]"] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn lists_and_tuples_concatenate_and_repeat() {
    assert_shows(&[
        ("[1] + [2]", "[1, 2]"),
        ("(1,) + (2, 3)", "(1, 2, 3)"),
        ("[0] * 3", "[0, 0, 0]"),
        ("2 * (1, 'a')", "(1, 'a', 1, 'a')"),
        ("[1] * -1", "[]"),
        ("[1] * 0", "[]"),
    ]);
    for source in [
        "[1] + (2,)",
        "[1] * True",
        "[1] * 1.0",
        "[1] - [1]",
        "{} + {}",
        "-[1]",
    ] {
        assert!(mismatch(source), "{source}");
    }
}

#[test]
fn containers_are_true_unless_empty() {
    assert_shows(&[
        ("not []", "true"),
        ("not ()", "true"),
        ("not {}", "true"),
        ("[0] and 1", "1"),
        ("{} or 2", "2"),
        ("1 if (0,) else 2", "1"),
    ]);
}

#[test]
fn sequences_beyond_the_length_limit_are_an_error() {
    assert_eq!(
        show(&format!("len([0] * {MAX_SEQUENCE_LEN})")),
        MAX_SEQUENCE_LEN.to_string()
    );
    assert_fails(
        &[
            &format!("[0] * {}", MAX_SEQUENCE_LEN + 1),
            "(0, 0) * 524289",
            "[0] * 4611686018427387904",
            &format!("[0] * {MAX_SEQUENCE_LEN} + [1]"),
            &format!("[c for c in 'a' * {}]", MAX_SEQUENCE_LEN + 1),
            &format!("('a' * {MAX_SEQUENCE_LEN}).split('a')"),
            &format!("('a ' * {}).split()", MAX_SEQUENCE_LEN + 1),
        ],
        &ExprError::SequenceLimit,
    );
}

/// A list nesting `depth` lists, the innermost empty.
fn nested_lists(depth: usize) -> Value {
    let mut value = Value::List(Rc::new(Seq::new(vec![]).unwrap()), false);
    for _ in 1..depth {
        value = Value::List(Rc::new(Seq::new(vec![value]).unwrap()), false);
    }
    value
}

#[test]
fn containers_nest_up_to_the_limit() {
    let in_list = |depth: usize| {
        let source = "[x]";
        let mut env = Recorder {
            value: Some(nested_lists(depth)),
            ..Recorder::default()
        };
        eval(
            &parse(&lex(source).unwrap(), source.len()).unwrap(),
            0,
            &mut env,
        )
    };
    assert!(in_list(MAX_EXPR_DEPTH - 1).is_ok());
    assert_eq!(in_list(MAX_EXPR_DEPTH), Err(ExprError::TooDeep));
    assert_eq!(
        Seq::new(vec![nested_lists(MAX_EXPR_DEPTH)]),
        Err(ExprError::TooDeep)
    );
}

#[test]
fn each_built_container_is_reported() {
    let slot = size_of::<Value>();
    let source = "[1, 2] * 2 + [len('ab'.split('b'))]";
    let mut env = Recorder::default();
    let result = eval(
        &parse(&lex(source).unwrap(), source.len()).unwrap(),
        0,
        &mut env,
    );
    assert_eq!(
        result.and_then(|value| text(&value)),
        Ok("[1, 2, 1, 2, 2]".into())
    );
    // `[1, 2]`, `* 2`, the split's text and pieces, `[len(…)]`, `+`.
    assert_eq!(
        env.produced,
        [2 * slot, 4 * slot, 2, 2 * slot, slot, 5 * slot]
    );
}

#[test]
fn each_iteration_and_compared_pair_is_reported_as_a_value_slot() {
    let slot = size_of::<Value>();
    let produced = |source: &str| {
        let mut env = Recorder::default();
        let result = eval(
            &parse(&lex(source).unwrap(), source.len()).unwrap(),
            0,
            &mut env,
        );
        (result.and_then(|value| text(&value)), env.produced)
    };
    // The display, two iterations, the list of one element.
    assert_eq!(
        produced("[x for x in [1, 2] if x > 1]"),
        (Ok("[2]".into()), vec![2 * slot, slot, slot, slot])
    );
    // Two displays, then the pairs compared up to the first that differs.
    assert_eq!(
        produced("[1, 2, 3] == [1, 4, 3]"),
        (Ok("false".into()), vec![3 * slot, 3 * slot, slot, slot])
    );
    assert_eq!(
        produced("[[1]] < [[1], 0]"),
        (
            Ok("true".into()),
            vec![slot, slot, slot, 2 * slot, slot, slot]
        )
    );
    assert_eq!(
        produced("3 in (1, 2, 3)"),
        (Ok("true".into()), vec![3 * slot, slot, slot, slot])
    );
}

#[test]
fn xacro_load_yaml_loads_and_the_bare_name_reports_its_deprecation() {
    assert_eq!(
        reported("xacro.load_yaml('a.yaml')"),
        (Ok(Value::Str("yaml:a.yaml".into())), Vec::new())
    );
    assert_eq!(
        reported("load_yaml('a.yaml')"),
        (
            Ok(Value::Str("yaml:a.yaml".into())),
            vec![Warning::DeprecatedCall {
                name: "load_yaml".into()
            }]
        )
    );
}

#[test]
fn numeric_keys_are_found_by_value_as_python_compares_them() {
    // 2⁵³ + 1 has no float, so its neighbour 2⁵³ is a different key; 2⁶³
    // is a float beyond every int.
    assert_shows(&[
        ("{1: 'a'}[True]", "a"),
        ("{True: 'a'}[1.0]", "a"),
        ("{-0.0: 'a'}[0]", "a"),
        ("{1.5: 'a', None: 'b'}[None]", "b"),
        ("len({9007199254740993: 0, 9007199254740992.0: 1})", "2"),
        ("{9007199254740992: 'a'}[9007199254740992.0]", "a"),
        (
            "len({9223372036854775807: 0, 9223372036854775808.0: 1})",
            "2",
        ),
        ("{(1, 2): 'a', (1.0, 3): 'b'}[(1, 3)]", "b"),
        ("1.0 in {1: 0} and 2 not in {1: 0}", "true"),
    ]);
}

#[test]
fn a_dotted_dict_reads_its_string_keys_as_attributes() {
    assert_shows(&[
        ("xacro.dotify(dict(a=1, b=2)).b", "2"),
        ("xacro.dotify({'a': {'b': 1}}).a.b", "1"),
        ("xacro.dotify({'a': {'b': 1}})['a'].b", "1"),
        ("xacro.dotify(xacro.dotify(dict(a=1))).a", "1"),
    ]);
    assert_fails(
        &["xacro.dotify(dict(a=1)).c", "xacro.dotify({1: 2}).c"],
        &ExprError::MissingKey { key: "'c'".into() },
    );
}

#[test]
fn a_dotted_key_named_like_a_dict_attribute_is_shadowed() {
    assert_fails(
        &[
            "xacro.dotify(dict(items=1)).items",
            "xacro.dotify({'a': {'items': 1}}).a.items",
        ],
        &ExprError::ShadowedAttribute {
            name: "items".into(),
        },
    );
    // Without the key the attribute is the dict's own; a subscript reads it.
    assert_shows(&[
        ("xacro.dotify(dict(a=1)).get('a')", "1"),
        ("xacro.dotify(dict(items=1))['items']", "1"),
    ]);
    assert_fails(
        &["xacro.dotify(dict(a=1)).keys"],
        &ExprError::Unsupported {
            construct: "attribute .keys of dict".into(),
        },
    );
}

#[test]
fn values_reached_through_a_dotted_container_are_dotted() {
    assert_shows(&[
        ("xacro.dotify({'l': [{'a': 1}, [{'b': 2}]]}).l[0].a", "1"),
        ("xacro.dotify({'l': [{'a': 1}, [{'b': 2}]]}).l[1][0].b", "2"),
        ("xacro.dotify({'l': [{'a': 1}, {'a': 2}]}).l[-1:][0].a", "2"),
        (
            "[d.a for d in xacro.dotify({'l': [{'a': 1}, {'a': 2}]}).l]",
            "[1, 2]",
        ),
        (
            "[p.a for p, q in xacro.dotify({'l': [[{'a': 1}, 0]]}).l]",
            "[1]",
        ),
        ("[xacro.dotify(dict(a=dict(b=3)))][0].a.b", "3"),
    ]);
}

#[test]
fn the_dotted_mark_changes_nothing_but_attribute_access() {
    assert_shows(&[
        ("xacro.dotify({'a': [1]})", "{'a': [1]}"),
        ("xacro.dotify(dict(a=1)) == dict(a=1)", "true"),
        ("len(xacro.dotify(dict(a=1, b=2)))", "2"),
        ("'a' in xacro.dotify(dict(a=1))", "true"),
        ("[k for k in xacro.dotify(dict(a=1, b=2))]", "['a', 'b']"),
    ]);
    // `get` returns the value unmarked, and a new container is plain.
    assert_fails(
        &[
            "xacro.dotify({'a': {'b': 1}}).get('a').b",
            "(xacro.dotify({'l': [{'b': 1}]}).l + [])[0].b",
            "dict(b=1).b",
        ],
        &ExprError::Unsupported {
            construct: "attribute .b of dict".into(),
        },
    );
}

#[test]
fn dotify_takes_one_dict() {
    for source in [
        "xacro.dotify([1])",
        "xacro.dotify('a')",
        "xacro.dotify(None)",
        "xacro.dotify()",
        "xacro.dotify(dict(), dict())",
        "xacro.dotify(a=1)",
    ] {
        assert!(mismatch(source), "{source}");
    }
    assert_fails(
        &["dotify(dict(a=1))"],
        &ExprError::Unsupported {
            construct: "name dotify".into(),
        },
    );
}
