# Milestone 06 — conditionals

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
`xacro:if` and `xacro:unless`.

## Read
PLAN-v3 §1.7 (CD1–CD4), §1.13 XB2, §1.2 S18, §1.9 K1, §2.11 (`get_boolean_value`). Upstream for behaviour: `I:978-990`, `I:851-875`; tests `T:719-802`, `T:842-847`, `T:1409-1412`, `T:1608-1624`, `T:1653-1661`.

## Files
Create `src/engine/conditional.rs`, `src/engine/tests/conditional.rs`. Modify `src/engine/mod.rs` (dispatch), `CHANGELOG.md`.

## Behaviour
- `value` required (`MissingAttribute`); other attributes → `UnknownAttribute`.
- Comment removal before the tag (K1), then evaluate `value` once, `get_boolean_value`; `unless` negates.
- Kept: expand the children in the current table (no new scope, S18) and replace the element by them; dropped: remove the element without evaluating anything inside (CD3).
- Float conditions (finite or not), None, containers → `NotBoolean` (R9 for floats).

## Tests to add (crate)
`float_condition_is_an_error` (replacement for the dropped `test_float_if_statement`, T:759-771: `${3*0.1}` → `NotBoolean`), `${0.0}` → `NotBoolean`, `"1.0"` → `NotBoolean`, `""` → `NotBoolean`, `"01"` → `AmbiguousLiteral` (§2.11 rule 4), `" 1 "` → true, `${None}` → `NotBoolean`, a false branch containing `${undefined}` and an unknown `xacro:foo` expands without error, missing `value` → `MissingAttribute`, an extra attribute → `UnknownAttribute`, comments before the tag removed (K1).

## Non-goals
No macros or includes.

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Implement xacro:if and xacro:unless`
Body: "Conditionals select robot variants. Upstream accepts any truthy Python value, so a float condition such as ${x-0.3} flips on rounding noise; ruling R9 makes a float condition an error, while ints, bools and the four boolean words keep upstream's meaning. The condition is evaluated once and the discarded branch is never evaluated, so an include inside a false branch is never opened."

## Upstream tests

Turning green in this milestone (10):

- `conditionals::test_boolean_if_statement` (T:719-731)
- `conditionals::test_invalid_if_statement` (T:733-737)
- `conditionals::test_integer_if_statement` (T:739-757)
- `conditionals::test_property_if_statement` (T:773-784)
- `conditionals::test_consecutive_if` (T:786-790)
- `conditionals::test_equality_expression_in_if_statement` (T:792-802)
- `conditionals::test_consider_non_elements_if` (T:842-847)
- `conditionals::test_default_property` (T:1608-1624)
- `conditionals::test_unicode_conditional` (T:1653-1661)
- `includes::test_include_lazy` (T:1409-1412)

Must be green at the end of this milestone — cumulative, at least this set (61; write it to `target/expected-green.txt`):

```
args::test_default_arg_missing
args::test_substitution_args_arg
bazel::sample1_test
conditionals::test_boolean_if_statement
conditionals::test_consecutive_if
conditionals::test_consider_non_elements_if
conditionals::test_default_property
conditionals::test_equality_expression_in_if_statement
conditionals::test_integer_if_statement
conditionals::test_invalid_if_statement
conditionals::test_property_if_statement
conditionals::test_unicode_conditional
document::test_enforce_xacro_ns
document::test_process_file_types
document::test_process_return_value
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
functions::test_is_valid_name
includes::test_include_deprecated
includes::test_include_lazy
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
properties::test_double_underscore_property_name_raises
properties::test_from_issue
properties::test_invalid_property_definitions
properties::test_invalid_property_name
properties::test_iterable_literals_plain
properties::test_literals_eval
properties::test_multiple_definition_and_evaluation
properties::test_multiple_recursive_evaluation
properties::test_multi_tree_evaluation
properties::test_no_evaluation
properties::test_overwrite_globals
properties::test_property_replacement
properties::test_recursive_bad_math
properties::test_recursive_definition
properties::test_recursive_evaluation
properties::test_recursive_evaluation_wrong_order
properties::test_redefine_global_symbol
properties::test_remove_property
properties::test_transitive_evaluation
properties::test_unicode_property
properties::test_unicode_property_attribute
```

Expected to remain red (74), each turning green in the milestone given:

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
