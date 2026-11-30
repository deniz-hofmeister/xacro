# Milestone 04 — expr-scalar

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
Evaluate `${…}` expressions over scalar values (None, Bool, Int, Float, Str) with Python semantics, and write their text with CPython's float repr and lowercase bools (R4). Names cannot resolve yet (no properties until 05): an unknown name is `UndefinedName`, an upstream global outside the current subset is `UnsupportedConstruct`.

## Read
PLAN-v3 §1.11 (XL1, XL6, XL8), §1.12 XC9, §1.14 (XS1–XS4, XS6), §1.15 (XA1–XA5, XA7, XA12–XA14), §1.17 (XG5, XG6), §2.6, §2.9.1–§2.9.3, §2.9.6, §2.12 (Float, Bool, Int, Str, None), §2.16 (`MAX_EXPR_DEPTH`, `MAX_STRING_BYTES`), §2.17 (`ExprError` conversion), §5.3, §5.6. Upstream for behaviour: `I:236-245` (safe_eval), `I:700-731`; `scratchpad/scan/upstream-eval.md` §4 (Python semantics notes). Float repr evidence: `scratchpad/depprobe-misc/reprprobe/src/bin/fixed2.rs` (read for the tie-fix procedure; write your own code).

## Files
Create `src/expr/mod.rs`, `src/expr/error.rs`, `src/expr/{lex,parse,eval,value,format,builtins}/{mod,tests}.rs`. Modify `src/text/mod.rs` (expression tokens now evaluate: the inner source is eval_text'd first — XL6 — then parsed and evaluated), `src/engine/mod.rs` (attribute/text results stringified via `format`), `Cargo.toml` (add `libm = { version = "0.2.16", default-features = false }` with a comment), `AGENTS.md` line 53 (runtime deps now `xml`, `thiserror`, `libm`), `CHANGELOG.md` (`${}` expressions; **Silent:** bools print lowercase; float repr).

## Behaviour
- Tokenizer and grammar: PLAN §2.9.1–§2.9.2 for this milestone's subset (no calls, subscripts, displays, comprehensions: those are `UnsupportedConstruct` at parse time; attribute access parses, evaluating it is `UnsupportedConstruct`). `DunderName` is checked on tokens before parsing. `ExpressionSyntax { expr, offset }` for syntax errors (`${{}}`). A display or trailer whose closing bracket is missing is `ExpressionSyntax`; a syntactically complete one is `UnsupportedConstruct`. Evaluating attribute access is `UnsupportedConstruct { construct: "attribute .NAME" }`, so the AST `name` field has a reader.
- Values: None/Bool/Int(i64)/Float(finite f64)/Str. A non-finite float can never be constructed (V19).
- Operators: PLAN §2.9.3 for scalar operands incl. `str + str`, `str * int` (size budget), `in`/`not in` on str, `is None`, chains, `and`/`or`/`not`, ternary; float `**` via `libm::pow`; bool arithmetic/ordering → `TypeMismatch`.
- Text: PLAN §2.12. `None` reaching output → `NotStringifiable`.
- Names: resolution goes through a scope-lookup function that, in this milestone, consults only the globals table (empty of names) and `UPSTREAM_GLOBALS` (the full constant list of §2.9.6 lands here).
- Limits: `MAX_EXPR_DEPTH = 64`, `MAX_STRING_BYTES = 16 MiB`.
- `ExprError` holds only the variants this milestone produces (PLAN §2.17).

## Tests to add (crate)
Exact-text tests of PLAN §5.3 that need no builtin (repr thresholds, ties, `-0.0`, `0.30000000000000004`, `str` of bools via `${1 == 1}` → `true`, `-7 // 2`, `-7 % 2`, `-7.0 % 2.0`, `-2**2`, chained `0 < 5 < 3`, `108/255`); float repr sweep (§5.6); operator negative space (XA3 complex → `DomainError`, XA4, XA5 overflow, XA13 `1e308 * 10` → `Overflow`, XA14, `1e400` literal → `UnrepresentableLiteral`, hex literal → `UnsupportedConstruct`, `lambda` → `UnsupportedConstruct`, `x is 1` → `UnsupportedConstruct`, `max` → `UnsupportedConstruct`, `foo` → `UndefinedName`); `tests/limits.rs`: 10k nested parentheses → `ExpressionTooDeep`, `'a' * 100000000` → `SizeLimit`.

## Non-goals
No properties, function calls, containers, math functions, `str()`/`int()`/`float()` builtins (14). Do not implement Python truthiness for objects.

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Evaluate scalar expressions with Python semantics`
Body: "xacro expressions are Python; ruling R1 puts a closed subset evaluated in Rust in scope. This milestone lands the tokenizer, parser and evaluator for scalar values with Python's true division, floor division and modulo, right-associative power, chained comparisons and operand-returning and/or, all on checked i64 and always-finite f64 so an inexact or overflowing value is an error instead of a plausible number. Floats print as CPython's repr (shortest round-trip digits, ties to even, CPython's exponent thresholds); bools print lowercase (ruling R4). Float `**` uses libm for host-independent results (ruling R7)."

## Upstream tests

Turning green in this milestone (6):

- `expressions::test_math_ignores_spaces` (T:565-568)
- `expressions::test_restricted_builtins` (T:824-826)
- `expressions::test_safe_eval` (T:838-840)
- `expressions::test_invalid_syntax` (T:1690-1695)
- `expressions::test_extension_in_expression` (T:1312-1315)
- `expressions::test_expression_in_extension` (T:1317-1320)

Must be green at the end of this milestone — cumulative, at least this set (26; write it to `target/expected-green.txt`):

```
args::test_default_arg_missing
args::test_substitution_args_arg
document::test_enforce_xacro_ns
document::test_target_namespace_only_from_root
document::test_unicode_literal_parsing
expressions::test_escaping_dollar_braces
expressions::test_expression_in_extension
expressions::test_extension_in_expression
expressions::test_invalid_syntax
expressions::test_just_a_dollar_sign
expressions::test_math_ignores_spaces
expressions::test_restricted_builtins
expressions::test_safe_eval
includes::test_include_deprecated
includes::test_substitution_args_find
macros::test_macro_undefined
match_xml::test_empty_node_vs_whitespace
match_xml::test_ignore_comments
match_xml::test_match_similar_numbers
match_xml::test_match_unordered_dicts
match_xml::test_mismatch_different_dicts
match_xml::test_mismatch_different_numbers
match_xml::test_normalize_whitespace_nested
match_xml::test_normalize_whitespace_text
match_xml::test_normalize_whitespace_trim
match_xml::test_whitespace_vs_empty_node
```

Expected to remain red (109), each turning green in the milestone given:

- `functions::test_is_valid_name` → 05
- `document::test_process_return_value` → 05
- `document::test_process_file_types` → 05
- `properties::test_invalid_property_name` → 05
- `properties::test_double_underscore_property_name_raises` → 05
- `properties::test_property_replacement` → 05
- `properties::test_no_evaluation` → 05
- `properties::test_recursive_evaluation` → 05
- `properties::test_recursive_evaluation_wrong_order` → 05
- `properties::test_recursive_definition` → 05
- `properties::test_multiple_recursive_evaluation` → 05
- `properties::test_multiple_definition_and_evaluation` → 05
- `properties::test_transitive_evaluation` → 05
- `properties::test_multi_tree_evaluation` → 05
- `properties::test_from_issue` → 05
- `properties::test_recursive_bad_math` → 05
- `properties::test_iterable_literals_plain` → 05
- `properties::test_literals_eval` → 05
- `properties::test_unicode_property` → 05
- `properties::test_unicode_property_attribute` → 05
- `properties::test_overwrite_globals` → 05
- `properties::test_redefine_global_symbol` → 05
- `properties::test_invalid_property_definitions` → 05
- `properties::test_remove_property` → 05
- `bazel::sample1_test` → 05
- `conditionals::test_boolean_if_statement` → 06
- `conditionals::test_invalid_if_statement` → 06
- `conditionals::test_integer_if_statement` → 06
- `conditionals::test_property_if_statement` → 06
- `conditionals::test_consecutive_if` → 06
- `conditionals::test_equality_expression_in_if_statement` → 06
- `conditionals::test_consider_non_elements_if` → 06
- `conditionals::test_default_property` → 06
- `conditionals::test_unicode_conditional` → 06
- `includes::test_include_lazy` → 06
- `macros::test_dynamic_macro_names` → 07
- `macros::test_dynamic_macro_name_clash` → 07
- `macros::test_dynamic_macro_undefined` → 07
- `macros::test_should_replace_before_macroexpand` → 07
- `macros::test_macro_params_escaped_string` → 07
- `macros::test_multiple_insert_blocks` → 07
- `macros::test_multiple_blocks` → 07
- `macros::test_integer_stays_integer` → 07
- `macros::test_macro_has_new_scope` → 07
- `macros::test_default_param` → 07
- `macros::test_default_param_override` → 07
- `macros::test_param_missing` → 07
- `macros::test_property_forwarding` → 07
- `macros::test_macro_default_param_evaluation_order` → 07
- `macros::test_unicode_macro` → 07
- `expressions::test_restricted_builtins_nested` → 07
- `properties::test_inorder_processing` → 07
- `properties::test_insert_block_property` → 07
- `properties::test_unicode_property_block` → 07
- `properties::test_property_scope_parent` → 07
- `properties::test_property_scope_global` → 07
- `document::test_ignore_xacro_comments` → 07
- `document::test_comments` → 08
- `args::test_default_arg` → 09
- `args::test_default_arg_override` → 09
- `args::test_default_arg_empty` → 09
- `args::test_arg_function` → 09
- `args::test_dynamic_arg_default` → 09
- `args::test_dynamic_arg_specified` → 09
- `args::test_issue_68_numeric_arg` → 09
- `args::test_transitive_arg_evaluation` → 09
- `includes::test_issue_63_fixed_with_inorder_processing` → 09
- `bazel::conditional_default_test` → 09
- `bazel::conditional_false_test` → 09
- `includes::test_include` → 10
- `includes::test_include_glob` → 10
- `includes::test_include_nonexistent` → 10
- `includes::test_include_from_variable` → 10
- `includes::test_include_recursive` → 10
- `includes::test_include_with_namespace` → 10
- `includes::test_broken_include_error_reporting` → 10
- `includes::test_property_resolution_with_namespaced_include` → 10
- `includes::test_include_from_macro` → 10
- `includes::test_property_scope_parent_namespaced` → 10
- `includes::test_xacro_exist_required` → 10
- `includes::test_xacro_exist_optional` → 10
- `includes::test_xml_namespace_lifting` → 10
- `pr2::test_pr2` → 10
- `pr2::test_pr2_comments_compared` → 10
- `bazel::sample2_test` → 10
- `element::test_xacro_element` → 11
- `element::test_xacro_attribute` → 11
- `document::test_target_namespace` → 11
- `includes::test_namespace_propagation` → 11
- `messages::test_message_functions` → 12
- `messages::test_error_reporting` → 10
- `messages::test_print_location` → 12
- `macros::test_evaluate_macro_params_before_body` → 13
- `properties::test_property_in_comprehension` → 13
- `properties::test_greedy_property_evaluation` → 13
- `properties::test_iterable_literals_eval` → 13
- `expressions::test_math_expressions` → 14
- `functions::test_tokenize` → 14
- `functions::test_tokenize_keep_empty` → 14
- `yaml::test_yaml_support` → 15
- `yaml::test_yaml_custom_constructors_illegal_expr` → 15
- `yaml::test_yaml_support_dotted` → 16
- `yaml::test_yaml_support_dotted_key_error` → 16
- `yaml::test_yaml_support_dotted_arith` → 16
- `yaml::test_yaml_support_list_of_x` → 16
- `yaml::test_yaml_support_dotted_list_iterator` → 16
- `yaml::test_yaml_custom_constructors` → 16
- `yaml::test_yaml_hasattr_support` → 16
- `yaml::test_dotify` → 16

## Verification

Toolchain: nightly. If `rustc --version` on PATH does not contain `nightly`, prefix every `cargo` command with `rustup run nightly`.

```sh
cd /home/deniz/repos/other/xacro
git branch --show-current            # must print feature/core-rewrite
export CARGO_BUILD_WARNINGS=deny
cargo build --all-targets
rustup run 1.85 cargo check --all-targets   # MSRV (rust-version)
rustup run stable cargo clippy --all-targets -- -D warnings   # stable clippy is the arbiter (AGENTS.md)
cargo test --no-fail-fast 2>&1 | tee target/test.log
cargo clippy --all-targets -- -D warnings
cargo fmt --check
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
RUSTDOCFLAGS="-D warnings --cfg docsrs" cargo doc --no-deps --all-features
grep -rn 'allow(' src tests examples 2>/dev/null   # must print nothing
grep -rn '#\[ignore' tests src                       # must print nothing
```

Every test outside the `upstream` binary must pass (unit tests, `tests/tests.rs`, `tests/limits.rs`, `tests/determinism.rs`, doctests). For the `upstream` binary, every test in the list below must pass; any other passing test is listed in the commit body:

```sh
cargo test --no-fail-fast --test upstream 2>&1 | sed -n 's/^test \(.*\) \.\.\. ok$/\1/p' | sort > target/green.txt
sort target/expected-green.txt | comm -23 - target/green.txt | grep . && echo MISSING || echo GREEN-SET-OK; sort target/expected-green.txt | comm -13 - target/green.txt
```

where `target/expected-green.txt` holds the "Must be green" list above, one name per line. A test that passes earlier than planned is reported in the commit body (do not break it on purpose); a planned test that is not green blocks the commit.

## Commit

For the orchestrator, who verifies and commits; the implementer does not run these commands.

Once per clone: `git config core.hooksPath .githooks`. Stage only the files this milestone touches. Commit with `-m` arguments so the guard sees the trailer; append your own trailer with the exact model ID you run as (never `Signed-off-by:`):

```sh
git commit -m "<summary>" -m "<body>" -m "Assisted-by: <AgentName>:<exact-model-id>"
```

The body lists, besides the text given above: the scope-table rows implemented with the test that covers each (PLAN §5.4), any upstream test that turned green earlier than planned, and the measured limit values if this milestone introduced a limit. Do not push.
