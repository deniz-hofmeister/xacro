# Milestone 09 — args-env

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
`xacro:arg`, the environment-carrying options constructor and `$(env)`/`$(optenv)`, the `xacro` module object with `xacro.arg`, and positional function calls.

## Read
PLAN-v3 §1.6 (A1–A6), §1.16 (XD3, XD4), §1.17 XG7, §2.6 (`Module`, `Builtin`), §2.9.2 (09 grammar), §2.9.4 (calls), §2.9.5 (`xacro.arg`), §2.13, §3 (`with_environment`). Upstream for behaviour: `I:953-960`, `S:57-110`, `S:166-182`, `I:217`; tests `T:1066-1125`, `T:1245-1271`, `T:1414-1422`, bazel `conditional.xml.xacro`.

## Files
Create `src/engine/args.rs`, `src/engine/tests/args.rs`. Modify `src/options/mod.rs` (add `environment: Option<BTreeMap<String, String>>`, `with_environment`), `src/subst/mod.rs` (env/optenv), `src/expr/{parse,eval,value,builtins}` (call trailer with positional arguments; `Value::Module`, `Value::Builtin`; the `xacro` module with member `arg`; all other `xacro.*` names → `UnsupportedConstruct`), `src/engine/mod.rs` (dispatch; `ArgState.caller` so declared caller args are not reported unused), `tests/determinism.rs` (environment insertion order), `tests/tests.rs` (`with_environment`, `EnvironmentNotProvided`), `CHANGELOG.md`.

## Behaviour
- `xacro:arg`: `name` and `default` required (`MissingAttribute`), others `UnknownAttribute`; comment removal (K1); name `str(eval_text)`; when the name is unset, the default is `str(eval_text(default))` and stored; first definition wins silently.
- `UnusedArgument`: a caller arg is used if declared by `xacro:arg` or read by `$(arg)`/`xacro.arg`.
- `$(env V)`, `$(optenv V default…)` from `with_environment` vars; `without_environment` → `EnvironmentNotProvided`; missing `env` var → `UndefinedEnv`.
- `xacro.arg(name)`: raw `str` value, marks used, undefined → `UndefinedArg`. Calling a non-callable → `TypeMismatch`.

## Tests to add (crate)
Every XD3/XD4 case incl. optenv default joining, `env` arity errors, `UndefinedEnv`; dynamic arg names; first-definition-wins; `UnusedArgument` not raised for declared args.

## Non-goals
No other `xacro.*` functions; no keyword arguments (13).

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Implement xacro:arg, environment substitution and xacro.arg`
Body: "Arguments select robot variants from the caller. xacro:arg declares defaults (first definition wins, as upstream), $(env) and $(optenv) read only the variables the caller passed to XacroOptions::with_environment, never the process environment, so output depends only on the document and the options (AGENTS determinism). Caller arguments nothing declares or reads are reported as diagnostics."

## Upstream tests

Turning green in this milestone (11):

- `args::test_default_arg` (T:1066-1079)
- `args::test_default_arg_override` (T:1081-1094)
- `args::test_default_arg_empty` (T:1103-1106)
- `args::test_arg_function` (T:1108-1111)
- `args::test_dynamic_arg_default` (T:1113-1118)
- `args::test_dynamic_arg_specified` (T:1120-1125)
- `args::test_issue_68_numeric_arg` (T:1245-1258)
- `args::test_transitive_arg_evaluation` (T:1260-1271)
- `includes::test_issue_63_fixed_with_inorder_processing` (T:1414-1422)
- `bazel::conditional_default_test` (BZ:BUILD.bazel:28-32,59-63)
- `bazel::conditional_false_test` (BZ:BUILD.bazel:34-39,65-69)

Must be green at the end of this milestone — cumulative, at least this set (95; write it to `target/expected-green.txt`):

```
args::test_arg_function
args::test_default_arg
args::test_default_arg_empty
args::test_default_arg_missing
args::test_default_arg_override
args::test_dynamic_arg_default
args::test_dynamic_arg_specified
args::test_issue_68_numeric_arg
args::test_substitution_args_arg
args::test_transitive_arg_evaluation
bazel::conditional_default_test
bazel::conditional_false_test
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
document::test_comments
document::test_enforce_xacro_ns
document::test_ignore_xacro_comments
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
expressions::test_restricted_builtins_nested
expressions::test_safe_eval
functions::test_is_valid_name
includes::test_include_deprecated
includes::test_include_lazy
includes::test_issue_63_fixed_with_inorder_processing
includes::test_substitution_args_find
macros::test_default_param
macros::test_default_param_override
macros::test_dynamic_macro_name_clash
macros::test_dynamic_macro_names
macros::test_dynamic_macro_undefined
macros::test_integer_stays_integer
macros::test_macro_default_param_evaluation_order
macros::test_macro_has_new_scope
macros::test_macro_params_escaped_string
macros::test_macro_undefined
macros::test_multiple_blocks
macros::test_multiple_insert_blocks
macros::test_param_missing
macros::test_property_forwarding
macros::test_should_replace_before_macroexpand
macros::test_unicode_macro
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
properties::test_inorder_processing
properties::test_insert_block_property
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
properties::test_property_scope_global
properties::test_property_scope_parent
properties::test_recursive_bad_math
properties::test_recursive_definition
properties::test_recursive_evaluation
properties::test_recursive_evaluation_wrong_order
properties::test_redefine_global_symbol
properties::test_remove_property
properties::test_transitive_evaluation
properties::test_unicode_property
properties::test_unicode_property_attribute
properties::test_unicode_property_block
```

Expected to remain red (40), each turning green in the milestone given:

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
