//! Size and nesting limits, on a thread with a 2 MiB stack, the smallest
//! common default, so a limit that is too high for the stack shows up as an
//! overflow here. Each nesting limit is reached exactly and exceeded; the
//! node and produced-text budgets are approached and exceeded.

use std::{
    path::{Path, PathBuf},
    thread,
};
use xacro::{ExpandError, Expansion, XacroError, XacroOptions, process_file, process_str};

/// Expands `source` on a thread with a 2 MiB stack.
fn expand_small_stack(source: String) -> Result<Expansion, XacroError> {
    expand_small_stack_with(source, XacroOptions::without_environment())
}

/// Expands `source` with `options` on a thread with a 2 MiB stack.
fn expand_small_stack_with(
    source: String,
    options: XacroOptions,
) -> Result<Expansion, XacroError> {
    thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || process_str(&source, "/", &options))
        .unwrap()
        .join()
        .unwrap()
}

/// Elements nested `depth` deep.
fn nested(depth: usize) -> String {
    format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth))
}

/// A root element declaring `count` namespace prefixes.
fn namespaces(count: usize) -> String {
    let declarations: String = (0..count)
        .map(|i| format!(" xmlns:p{i}=\"urn:{i}\""))
        .collect();
    format!("<a{declarations}><b/></a>")
}

#[test]
fn xml_nesting_at_the_limit_expands() {
    let expansion = expand_small_stack(nested(256)).unwrap();
    assert_eq!(expansion.xml().matches("<a>").count(), 255);
}

#[test]
fn xml_nesting_beyond_the_limit_is_an_error() {
    for depth in [257, 100_000] {
        let err = expand_small_stack(nested(depth)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::XmlTooDeep { limit: 256, .. }),
            "{depth}: {err:?}"
        );
    }
}

#[test]
fn namespace_bindings_at_the_limit_expand() {
    let expansion = expand_small_stack(namespaces(256)).unwrap();
    assert_eq!(expansion.xml().matches(" xmlns:p").count(), 256);
}

#[test]
fn namespace_bindings_beyond_the_limit_are_an_error() {
    for count in [257, 300] {
        let err = expand_small_stack(namespaces(count)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::XmlNamespaceLimit { limit: 256, .. }),
            "{count}: {err:?}"
        );
    }
}

/// An attribute holding the expression `source`.
fn expression(source: &str) -> String {
    format!("<a b=\"${{{source}}}\"/>")
}

/// `1` inside `depth` pairs of parentheses.
fn parenthesised(depth: usize) -> String {
    format!("{}1{}", "(".repeat(depth), ")".repeat(depth))
}

#[test]
fn expression_nesting_at_the_limit_evaluates() {
    let expansion = expand_small_stack(expression(&parenthesised(64))).unwrap();
    assert!(expansion.xml().contains("<a b=\"1\"/>"));
}

#[test]
fn expression_nesting_beyond_the_limit_is_an_error() {
    for depth in [65, 10_000] {
        let err = expand_small_stack(expression(&parenthesised(depth))).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::ExpressionTooDeep { limit: 64, .. }),
            "{depth}: {err:?}"
        );
    }
}

#[test]
fn a_string_at_the_size_limit_is_produced() {
    let expansion = expand_small_stack(expression("'a' * 16777216")).unwrap();
    assert!(expansion.xml().contains(&"a".repeat(16 << 20)));
}

#[test]
fn a_string_beyond_the_size_limit_is_an_error() {
    for count in ["16777217", "100000000"] {
        let err = expand_small_stack(expression(&format!("'a' * {count}"))).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 16 << 20),
            "{count}: {err:?}"
        );
    }
}

#[test]
fn a_string_lowercased_beyond_the_size_limit_is_an_error() {
    // `İ` (2 bytes) lowercases to `i` and a combining dot (3 bytes).
    let err = expand_small_stack(expression("('\u{130}' * 8388608).lower()")).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 16 << 20),
        "{err:?}"
    );
}

#[test]
fn a_sequence_at_the_length_limit_is_built() {
    let expansion = expand_small_stack(expression("len([0] * 1048576)")).unwrap();
    assert!(expansion.xml().contains("<a b=\"1048576\"/>"));
}

#[test]
fn a_sequence_beyond_the_length_limit_is_an_error() {
    for source in [
        "[0] * 1048577",
        "[0] * 10000000",
        "[0] * 1048576 + [0]",
        "[c for c in 'a' * 1048577]",
    ] {
        let err = expand_small_stack(expression(source)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 1 << 20),
            "{source}: {err:?}"
        );
    }
}

/// A property `l` holding a list nested `depth` deep, written as text.
fn nested_list(depth: usize) -> String {
    let first = r#"<xacro:property name="l" value="${[]}" lazy_eval="false"/>"#;
    let again = r#"<xacro:property name="l" value="${[l]}" lazy_eval="false"/>"#;
    xacro(&format!("{first}{}${{l}}", again.repeat(depth - 1)))
}

#[test]
fn containers_nested_to_the_limit_are_written_and_beyond_it_are_an_error() {
    let expansion = expand_small_stack(nested_list(64)).unwrap();
    let written = format!("{}{}", "[".repeat(64), "]".repeat(64));
    assert!(expansion.xml().contains(&written), "{}", expansion.xml());
    let err = expand_small_stack(nested_list(65)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::ExpressionTooDeep { limit: 64, .. }),
        "{err:?}"
    );
}

/// `count` list comprehensions, each the element of the next.
fn nested_comprehensions(count: usize) -> String {
    (0..count).fold("x".to_owned(), |inner, _| format!("[{inner} for x in 'a']"))
}

#[test]
fn comprehensions_nested_to_the_limit_evaluate() {
    let expansion = expand_small_stack(expression(&nested_comprehensions(64))).unwrap();
    let written = format!("{}'a'{}", "[".repeat(64), "]".repeat(64));
    assert!(expansion.xml().contains(&written), "{}", expansion.xml());
    let err = expand_small_stack(expression(&nested_comprehensions(65))).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::ExpressionTooDeep { limit: 64, .. }),
        "{err:?}"
    );
}

#[test]
fn containers_count_against_the_produced_budget() {
    // Each element slot counts its size (24 bytes on 64-bit targets), so
    // eleven lists of 2²⁰ elements exceed 256 MiB, which their values
    // alone, shared, would not.
    let err = expand_small_stack(expression("[[0] * 1048576 for i in [0] * 12]")).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 256 << 20),
        "{err:?}"
    );
}

#[test]
fn a_container_shared_at_every_level_compares_with_itself_at_once() {
    // `l` and `t` nest 63 containers, each holding the one below twice:
    // walked element by element, each comparison would take 2⁶³ steps.
    let doubled = |name: &str, first: &str, again: &str| {
        let first =
            format!(r#"<xacro:property name="{name}" value="${{{first}}}" lazy_eval="false"/>"#);
        let again =
            format!(r#"<xacro:property name="{name}" value="${{{again}}}" lazy_eval="false"/>"#);
        format!("{first}{}", again.repeat(62))
    };
    let body = format!(
        "{}{}<b c=\"${{l == l}} ${{l in [l]}} ${{[l] &lt;= [l]}} ${{dict(k=l) == dict(k=l)}} ${{t in dict(a=1)}}\"/>",
        doubled("l", "[0]", "[l, l]"),
        doubled("t", "(0,)", "(t, t)"),
    );
    let expansion = expand_small_stack(xacro(&body)).unwrap();
    assert!(
        expansion
            .xml()
            .contains("<b c=\"true true true true false\"/>"),
        "{}",
        expansion.xml()
    );
}

#[test]
fn dicts_and_string_indices_take_linear_time() {
    let keywords: Vec<String> = (0..100_000).map(|i| format!("a{i}=0")).collect();
    let source = format!("len(dict({}))", keywords.join(", "));
    let expansion = expand_small_stack(expression(&source)).unwrap();
    assert!(expansion.xml().contains("<a b=\"100000\"/>"));
    let source = "len([s[-1] + s[0] for s in ['ab' * 524288] * 1048576])";
    let expansion = expand_small_stack(expression(source)).unwrap();
    assert!(expansion.xml().contains("<a b=\"1048576\"/>"));
}

#[test]
fn reading_a_dict_value_does_not_count_against_the_produced_budget() {
    // Each list counts 24 MiB once, when it is built; twelve reads of it
    // would exceed 256 MiB if each counted it again.
    let property = r#"<xacro:property name="d" value="${dict(k=[0] * 1048576)}"/>"#;
    let reads = "${len(d.get('k'))}".repeat(12);
    let expansion = expand_small_stack(xacro(&format!("{property}<b c=\"{reads}\"/>"))).unwrap();
    let expected = format!("<b c=\"{}\"/>", "1048576".repeat(12));
    assert!(expansion.xml().contains(&expected), "{}", expansion.xml());
}

#[test]
fn an_operator_chain_at_the_limit_evaluates_and_beyond_it_is_an_error() {
    let sum = |terms: usize| expression(&vec!["1"; terms].join("+"));
    let expansion = expand_small_stack(sum(65)).unwrap();
    assert!(expansion.xml().contains("<a b=\"65\"/>"));
    let err = expand_small_stack(sum(66)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::ExpressionTooDeep { limit: 64, .. }),
        "{err:?}"
    );
}

#[test]
fn long_operator_and_attribute_chains_are_an_error() {
    let sum = vec!["1"; 100_000].join("+");
    let attributes = format!("x{}", ".a".repeat(100_000));
    for source in [sum, attributes] {
        let err = expand_small_stack(expression(&source)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::ExpressionTooDeep { limit: 64, .. }),
            "{err:?}"
        );
    }
}

/// `body` inside a root element that declares the xacro namespace.
fn xacro(body: &str) -> String {
    format!("<a xmlns:xacro=\"urn:x\">{body}</a>")
}

/// `${name}`.
fn plain(name: &str) -> String {
    format!("${{{name}}}")
}

/// `${+…+name}`: `name` under 63 unary operators, one fewer than an
/// expression may nest, so that resolving it counts 67 quarters of the 160
/// levels lazy resolutions may take.
fn under_operators(name: &str) -> String {
    format!("${{{}{name}}}", "+".repeat(63))
}

/// `$(arg ${name})`, which evaluates `name` inside a substitution.
fn through_arg(name: &str) -> String {
    format!("$(arg ${{{name}}})")
}

/// `${name + 1}`, which resolves `name` under one operation.
fn plus_one(name: &str) -> String {
    format!("${{{name} + 1}}")
}

/// Properties `p0` to `p{length}`, the first holding `innermost` and each
/// other one `link` of the one before it. Each lazy resolution counts one
/// level plus one per operator `link` puts around the name.
fn lazy_properties(
    length: usize,
    link: fn(&str) -> String,
    innermost: &str,
) -> String {
    let properties: String = (1..=length)
        .map(|i| {
            let value = link(&format!("p{}", i - 1));
            format!("<xacro:property name=\"p{i}\" value=\"{value}\"/>")
        })
        .collect();
    format!("<xacro:property name=\"p0\" value=\"{innermost}\"/>{properties}")
}

/// [`lazy_properties`] and `link` of `p{length}` inside `nesting`
/// elements.
fn lazy_chain(
    length: usize,
    link: fn(&str) -> String,
    innermost: &str,
    nesting: usize,
) -> String {
    xacro(&format!(
        "{}{}{}{}",
        lazy_properties(length, link, innermost),
        "<b>".repeat(nesting),
        link(&format!("p{length}")),
        "</b>".repeat(nesting)
    ))
}

#[test]
fn a_lazy_chain_at_the_limit_resolves_even_in_the_deepest_element() {
    let expansion = expand_small_stack(lazy_chain(160, plain, "7", 0)).unwrap();
    assert!(expansion.xml().contains("<a>7</a>"));
    let expansion = expand_small_stack(lazy_chain(160, plain, "7", 255)).unwrap();
    assert!(expansion.xml().contains(">7</b>"));
}

#[test]
fn lazy_resolutions_count_the_operators_enclosing_them() {
    let expansion = expand_small_stack(lazy_chain(9, under_operators, "7", 255)).unwrap();
    assert!(expansion.xml().contains(">7</b>"));
    let err = expand_small_stack(lazy_chain(10, under_operators, "7", 0)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::RecursionLimit { limit: 160, .. }),
        "{err:?}"
    );
}

#[test]
fn a_chain_of_links_with_one_operation_each_resolves_to_the_limit() {
    // Each link counts a level and a quarter: 128 of them take 160 levels.
    let expansion = expand_small_stack(lazy_chain(128, plus_one, "0", 255)).unwrap();
    assert!(expansion.xml().contains(">129</b>"));
    let err = expand_small_stack(lazy_chain(129, plus_one, "0", 0)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::RecursionLimit { limit: 160, .. }),
        "{err:?}"
    );
}

#[test]
fn a_lazy_chain_beyond_the_limit_is_an_error() {
    for length in [161, 10_000] {
        let err = expand_small_stack(lazy_chain(length, plain, "7", 0)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::RecursionLimit { limit: 160, .. }),
            "{length}: {err:?}"
        );
    }
}

/// Property blocks `b0` to `b{count - 1}`, each inserting the next, the
/// last holding `content`, and the insertion of `b0`: `count` levels of
/// content below the root's.
fn nested_blocks(
    count: usize,
    content: &str,
) -> String {
    (0..count)
        .map(|i| {
            let inner = if i + 1 == count {
                content.to_owned()
            } else {
                format!("<xacro:insert_block name=\"b{}\"/>", i + 1)
            };
            format!("<xacro:property name=\"b{i}\">{inner}</xacro:property>")
        })
        .chain(std::iter::once("<xacro:insert_block name=\"b0\"/>".into()))
        .collect()
}

#[test]
fn the_costliest_lazy_chain_at_the_limit_resolves_in_the_deepest_content() {
    // 160 resolutions, each through a substitution in joined text, the
    // innermost ending in the deepest expression, at the deepest content.
    let mut options = XacroOptions::without_environment();
    options.insert_arg("7", "7");
    let properties = lazy_properties(159, through_arg, &under_operators("7"));
    let source = xacro(&format!(
        "{properties}{}",
        nested_blocks(511, "a$(arg ${p159})")
    ));
    let expansion = expand_small_stack_with(source, options).unwrap();
    assert!(expansion.xml().contains("<a>a7</a>"));
}

/// Macros `m0` to `m{count - 1}`, each calling the next, the last holding
/// the text `b`, and a call of `m0`: `count` levels of content below the
/// root's.
fn macro_chain(count: usize) -> String {
    let macros: String = (0..count)
        .map(|i| {
            let body = if i + 1 == count {
                "b".to_owned()
            } else {
                format!("<xacro:m{}/>", i + 1)
            };
            format!("<xacro:macro name=\"m{i}\">{body}</xacro:macro>")
        })
        .collect();
    xacro(&format!("{macros}<xacro:m0/>"))
}

#[test]
fn macro_calls_nested_to_the_limit_expand() {
    let expansion = expand_small_stack(macro_chain(511)).unwrap();
    assert!(expansion.xml().contains("<a>b</a>"));
}

#[test]
fn macro_calls_nested_beyond_the_limit_are_an_error() {
    let err = expand_small_stack(macro_chain(512)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::RecursionLimit { limit: 512, .. }),
        "{err:?}"
    );
    assert_eq!(err.location.macros.len(), 511);
}

#[test]
fn a_self_recursive_macro_or_block_is_an_error() {
    for body in [
        r#"<xacro:macro name="m"><b><xacro:m/></b></xacro:macro><xacro:m/>"#,
        r#"<xacro:macro name="m" params="n"><xacro:if value="${n > 0}"><xacro:m n="${n - 1}"/></xacro:if></xacro:macro><xacro:m n="1000"/>"#,
        r#"<xacro:property name="b"><xacro:insert_block name="b"/></xacro:property><xacro:insert_block name="b"/>"#,
    ] {
        let err = expand_small_stack(xacro(body)).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::RecursionLimit { limit: 512, .. }),
            "{body}: {err:?}"
        );
    }
}

#[test]
fn a_recursive_macro_counts_its_conditionals_and_elements() {
    // Each recursion takes three levels: the body, the kept conditional and
    // the element; 170 of them, the root's and the last body's take 512.
    let body = |n: usize| {
        xacro(&format!(
            r#"<xacro:macro name="m" params="n"><xacro:if value="${{n > 0}}"><l><xacro:m n="${{n - 1}}"/></l></xacro:if></xacro:macro><xacro:m n="{n}"/>"#
        ))
    };
    let expansion = expand_small_stack(body(170)).unwrap();
    assert_eq!(expansion.xml().matches("<l").count(), 170);
    let err = expand_small_stack(body(171)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::RecursionLimit { limit: 512, .. }),
        "{err:?}"
    );
}

#[test]
fn an_exponential_macro_fan_out_is_an_error() {
    let macros: String = (0..25)
        .map(|i| {
            format!(
                "<xacro:macro name=\"m{i}\"><xacro:m{next}/><xacro:m{next}/></xacro:macro>",
                next = i + 1
            )
        })
        .collect();
    let source = xacro(&format!(
        "{macros}<xacro:macro name=\"m25\"><b/></xacro:macro><xacro:m0/>"
    ));
    let err = expand_small_stack(source).unwrap_err();
    assert!(
        matches!(
            err.error,
            ExpandError::SizeLimit {
                limit: 4_194_304,
                ..
            }
        ),
        "{err:?}"
    );
}

/// `count` evaluations of a string 16 bytes short of 16 MiB, each
/// replacing the last: 16 of them and the root's namespace declaration
/// produce 251 bytes less than the 256 MiB budget.
fn produced_strings(count: usize) -> String {
    let first = r#"<xacro:property name="s" value="${'a' * 16777200}" lazy_eval="false"/>"#;
    let again = r#"<xacro:property name="s" value="${s * 1}" lazy_eval="false"/>"#;
    xacro(&format!("{first}{}", again.repeat(count - 1)))
}

#[test]
fn text_produced_up_to_the_budget_expands() {
    expand_small_stack(produced_strings(16)).unwrap();
}

#[test]
fn text_produced_beyond_the_budget_is_an_error() {
    let err = expand_small_stack(produced_strings(17)).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 256 << 20),
        "{err:?}"
    );
}

#[test]
fn many_sibling_properties_and_conditionals_expand() {
    // A smoke test, not a proof of linear cost: comment removal looks only
    // at the siblings it removes or steps over, so this takes well under a
    // second, where rescanning the siblings for each tag took minutes in a
    // debug build. A time bound would make the test depend on the machine.
    let body: String = (0..100_000)
        .map(|i| {
            format!(
                "<!-- {i} -->\n<xacro:property name=\"p\" value=\"{i}\"/><!-- c -->\n<xacro:if value=\"1\"><c/></xacro:if>"
            )
        })
        .collect();
    let expansion = expand_small_stack(xacro(&format!("{body}${{p}}"))).unwrap();
    assert_eq!(expansion.xml().matches("<c/>").count(), 100_000);
    assert!(expansion.xml().contains("99999"));
}

#[test]
fn diagnostics_count_against_the_text_budget() {
    // `w` warns for each of its 32 parameters, which are named like upstream
    // globals, at each of its 512 calls, 490 calls deep: each warning's
    // location holds the 490 calls, about 400 MiB in all.
    let params = "gamma gcd hypot inf isclose isfinite isinf isnan isqrt lcm ldexp lgamma log log10 log1p log2 modf nan nextafter perm pi pow prod radians remainder sin sinh sqrt sumprod tan tanh tau"
        .split(' ')
        .map(|name| format!("{name}:=1"))
        .collect::<Vec<_>>()
        .join(" ");
    let macros: String = (0..490)
        .map(|i| {
            let call = if i + 1 == 490 {
                "<xacro:w/>".to_owned()
            } else {
                format!("<xacro:m{}/>", i + 1)
            };
            let calls = if i >= 481 { call.repeat(2) } else { call };
            format!("<xacro:macro name=\"m{i}\">{calls}</xacro:macro>")
        })
        .collect();
    let source = xacro(&format!(
        "<xacro:macro name=\"w\" params=\"{params}\"/>{macros}<xacro:m0/>"
    ));
    let err = expand_small_stack(source).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 256 << 20),
        "{err:?}"
    );
}

/// The crate's include fixtures.
fn include_fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crate/include")
}

#[test]
fn a_self_including_file_is_an_error() {
    let path = include_fixtures().join("self.xacro");
    let err = thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || process_file(path, &XacroOptions::without_environment()))
        .unwrap()
        .join()
        .unwrap()
        .unwrap_err();
    assert!(
        matches!(err.error, ExpandError::RecursionLimit { limit: 512, .. }),
        "{err:?}"
    );
    assert_eq!(err.location.files.len(), 513);
}

/// The costliest lazy chain at its limit, read in the element `e` of
/// `end.xacro`, which `chain.xacro` includes after including itself
/// `includes - 1` times: `includes + 2` levels of content below the
/// root's.
fn lazy_chain_below_includes(includes: usize) -> Result<Expansion, XacroError> {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("7", "7");
    let properties = lazy_properties(159, through_arg, &under_operators("7"));
    let chain = include_fixtures().join("chain.xacro");
    let source = xacro(&format!(
        r#"{properties}<xacro:property name="n" value="0"/><xacro:property name="limit" value="{includes}"/><xacro:include filename="{}"/>"#,
        chain.display()
    ));
    expand_small_stack_with(source, options)
}

#[test]
fn the_costliest_lazy_chain_at_the_limit_resolves_below_the_deepest_include() {
    let expansion = lazy_chain_below_includes(509).unwrap();
    assert!(expansion.xml().contains("<e>a7</e>"));
}

#[test]
fn includes_nested_beyond_the_limit_are_an_error() {
    let err = lazy_chain_below_includes(510).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::RecursionLimit { limit: 512, .. }),
        "{err:?}"
    );
}

/// [`the_costliest_lazy_chain_at_the_limit_resolves_in_the_deepest_content`]
/// with `innermost` as the expression at the bottom of the chain, whose
/// text names an argument defined as 7.
fn costliest_chain_ending_in(innermost: &str) -> Result<Expansion, XacroError> {
    let mut options = XacroOptions::without_environment();
    options.insert_arg("7", "7");
    options.insert_arg(format!("{}'a'{}", "[".repeat(64), "]".repeat(64)), "7");
    let properties = lazy_properties(159, through_arg, &format!("${{{innermost}}}"));
    let source = xacro(&format!(
        "{properties}{}",
        nested_blocks(511, "a$(arg ${p159})")
    ));
    expand_small_stack_with(source, options)
}

#[test]
fn the_deepest_brackets_at_the_bottom_of_the_costliest_chain_fit_the_stack() {
    // Nested parentheses, calls, comprehensions (as the element and as the
    // iterable) and subscripts, each the deepest an expression may nest, at
    // the bottom of the costliest lazy chain in the deepest content: at most
    // about 1.64 MiB of stack in a debug build, for the comprehensions
    // nested as the iterable.
    for innermost in [
        format!("{}7{}", "(".repeat(64), ")".repeat(64)),
        format!("{}7{}", "int(".repeat(64), ")".repeat(64)),
        nested_comprehensions(64).replace('x', "c"),
        format!("{}'7'{}[0]", "[c for c in ".repeat(63), "]".repeat(63)),
        format!("[7][{}0{}]", "[0][".repeat(62), "]".repeat(62)),
        format!("{}7{}", "0+(".repeat(63), ")".repeat(63)),
    ] {
        let expansion = costliest_chain_ending_in(&innermost).unwrap();
        assert!(expansion.xml().contains("<a>a7</a>"), "{innermost}");
    }
}

/// Properties `l` and `m`, each a list nested 63 deep whose every level
/// holds the one below twice, built separately so that they are equal but
/// share no element: walked element by element, comparing them takes 2⁶³
/// steps.
fn doubled_lists() -> String {
    ["l", "m"]
        .map(|name| {
            let first =
                format!(r#"<xacro:property name="{name}" value="${{[0]}}" lazy_eval="false"/>"#);
            let again = format!(
                r#"<xacro:property name="{name}" value="${{[{name}, {name}]}}" lazy_eval="false"/>"#
            );
            format!("{first}{}", again.repeat(62))
        })
        .concat()
}

#[test]
fn comparing_containers_counts_against_the_produced_budget() {
    // Each pair of elements compared counts one value slot of the 256 MiB
    // budget, so each of these ends after about eleven million pairs.
    for comparison in ["l == m", "[l] &lt;= [m]", "m in [0, l]"] {
        let source = xacro(&format!("{}<b c=\"${{{comparison}}}\"/>", doubled_lists()));
        let err = expand_small_stack(source).unwrap_err();
        assert!(
            matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 256 << 20),
            "{comparison}: {err:?}"
        );
    }
}

#[test]
fn comprehension_iterations_count_against_the_produced_budget() {
    // Nothing is built while the filters are false; each iteration counts
    // one value slot, so this ends after about eleven million of the 10¹⁰.
    let source = "[0 for a in s if [0 for b in s if 0]]";
    let property = r#"<xacro:property name="s" value="${[0] * 100000}"/>"#;
    let err =
        expand_small_stack(xacro(&format!("{property}<b c=\"${{{source}}}\"/>"))).unwrap_err();
    assert!(
        matches!(err.error, ExpandError::SizeLimit { limit, .. } if limit == 256 << 20),
        "{err:?}"
    );
}

/// Writes `text` to the file `name` in this test binary's temporary
/// directory, below the target directory, gives its path to `run`, and
/// removes the file again before returning what `run` returns.
fn with_yaml_file<T>(
    name: &str,
    text: &str,
    run: impl FnOnce(&Path) -> T,
) -> T {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, text).unwrap();
    let result = run(&path);
    std::fs::remove_file(&path).unwrap();
    result
}

/// A document reading `expression` of the YAML file `path`, loaded.
fn loading(
    path: &Path,
    expression: &str,
) -> String {
    format!(
        "<a b=\"${{{}}}\"/>",
        expression.replace("{}", &format!("xacro.load_yaml('{}')", path.display()))
    )
}

/// The expansion, on a small stack, of a document reading `expression` of
/// the YAML file `name` holding `text`.
fn expand_yaml(
    name: &str,
    text: &str,
    expression: &str,
) -> Result<Expansion, XacroError> {
    with_yaml_file(name, text, |path| {
        expand_small_stack(loading(path, expression))
    })
}

#[test]
fn yaml_nesting_beyond_the_limit_is_an_error_without_overflow() {
    for (name, text) in [
        ("flow.yaml", "[".repeat(100_000)),
        ("block.yaml", "- ".repeat(100_000)),
        ("mixed.yaml", "[{a: ".repeat(50_000)),
    ] {
        let err = expand_yaml(name, &text, "{}").unwrap_err();
        assert!(
            matches!(err.error, ExpandError::YamlTooDeep { limit: 64, .. }),
            "{name}: {err:?}"
        );
    }
}

#[test]
fn yaml_aliases_beyond_the_node_limit_are_an_error() {
    // Each level repeats the one before ten times: 10⁹ nodes at the last.
    let levels: String = (1..=9)
        .map(|i| {
            format!(
                "l{i}: &l{i} [{}]\n",
                vec![format!("*l{}", i - 1); 10].join(", ")
            )
        })
        .collect();
    let err = expand_yaml("laughs.yaml", &format!("l0: &l0 lol\n{levels}"), "len({})").unwrap_err();
    assert!(
        matches!(err.error, ExpandError::SizeLimit { limit: 100_000, .. }),
        "{err:?}"
    );
}

#[test]
fn a_yaml_mapping_at_the_node_limit_loads_and_one_more_key_is_a_size_limit() {
    // The mapping and its 49999 keys and values are 99999 nodes. That its
    // keys are found without pairwise comparison is checked by counting
    // steps, in the unit tests of values.
    let mapping = |keys: usize| {
        let entries: Vec<String> = (0..keys).map(|i| format!("{i}: {i}.5")).collect();
        format!("{{{}}}", entries.join(", "))
    };
    let expansion = expand_yaml("wide.yaml", &mapping(49_999), "len({})").unwrap();
    assert!(expansion.xml().contains("<a b=\"49999\"/>"));
    let err = expand_yaml("wider.yaml", &mapping(50_000), "len({})").unwrap_err();
    assert!(
        matches!(err.error, ExpandError::SizeLimit { limit: 100_000, .. }),
        "{err:?}"
    );
}

#[test]
fn the_deepest_unit_tag_at_the_bottom_of_the_costliest_chain_fits_the_stack() {
    // The costliest lazy chain ends in a call nested as deep as an
    // expression may nest, which loads a file whose unit tag holds the
    // costliest expression found above.
    let unit = format!("{}[7]{}[0]", "[c for c in ".repeat(62), "]".repeat(62));
    let expansion = with_yaml_file(
        "deepest.yaml",
        &format!("a: !radians \"{unit}\"\n"),
        |path| {
            let innermost = format!(
                "{}xacro.load_yaml('{}')['a']{}",
                "int(".repeat(61),
                path.display(),
                ")".repeat(61)
            );
            costliest_chain_ending_in(&innermost)
        },
    )
    .unwrap();
    assert!(expansion.xml().contains("<a>a7</a>"));
}
