# Milestone 02 — gate-ci

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
Bring the verification gate and CI to transforms parity (D-B), so every later milestone is checked under the final rules: the gate itself denies rustc warnings, CI stops blanking the toolchain action's `-D warnings`, actions are SHA-pinned with version comments, and the MSRV is verified.

## Read
PLAN-v3 §2.2 (MSRV), §7 items 43–44. Reference files (read, do not modify): `TF/tests/test_all.sh:20-23`, `TF/.github/workflows/tests.yml` (jobs `gate`, `msrv`; the `uses:` lines with `# vX.Y.Z` comments).

## Files
Modify only:
- `tests/test_all.sh`: after the nightly check, add the transforms comment block and `export CARGO_BUILD_WARNINGS=deny` (as `TF/tests/test_all.sh:20-23`). No other step changes (the examples step lands in 17).
- `.github/workflows/tests.yml`:
  - every `actions/checkout@v7` → `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1`;
  - every `actions-rust-lang/setup-rust-toolchain@a188e68d0fd2bd36ad51dccb2b07ba6e75105f30` gets ` # v2.0.1`; the rustfmt action SHA gets ` # v1.1.2` (copy the exact lines from `TF/.github/workflows/tests.yml`);
  - delete the `rustflags: ""` line and its two comment lines in the `gate` job;
  - add a job `msrv` (name `msrv`, `runs-on: ubuntu-latest`, checkout + toolchain `"1.85"`, step `cargo check --all-targets`), copied from TF without the serde step.
- `AGENTS.md` "Definition of done": if it mentions the workflow's blank `rustflags`, align the sentence with the new behaviour (the script exports `CARGO_BUILD_WARNINGS=deny`); add "CI additionally checks the MSRV (`cargo check --all-targets` on 1.85)" to the list of CI-only checks.

## Behaviour
None (tooling only). The full gate still fails at `cargo test` because ported tests are red by design (R12); verify the other steps individually.

## Tests
No new tests. The green set is unchanged.

## Non-goals
No source changes, no examples job (17), no dependabot changes.

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Deny warnings in the gate and verify the MSRV in CI`
Body: "Milestone commits of the rewrite must build warning-free (ruling R12). Transforms sets CARGO_BUILD_WARNINGS=deny in its gate script and lets the toolchain action's -D warnings stand in CI; this repository blanked rustflags instead, so the script was not the single place the strictness lived. Actions are pinned by SHA with version comments, and a msrv job checks the declared rust-version 1.85 (edition 2024 floor; planned dependencies need at most 1.81)."

## Upstream tests

Turning green in this milestone (0):

- none

Must be green at the end of this milestone — cumulative, at least this set (17; write it to `target/expected-green.txt`):

```
args::test_default_arg_missing
args::test_substitution_args_arg
document::test_enforce_xacro_ns
document::test_unicode_literal_parsing
expressions::test_escaping_dollar_braces
expressions::test_just_a_dollar_sign
includes::test_include_deprecated
includes::test_substitution_args_find
macros::test_macro_undefined
match_xml::test_empty_node_vs_whitespace
match_xml::test_ignore_comments
match_xml::test_match_similar_numbers
match_xml::test_mismatch_different_numbers
match_xml::test_normalize_whitespace_nested
match_xml::test_normalize_whitespace_text
match_xml::test_normalize_whitespace_trim
match_xml::test_whitespace_vs_empty_node
```

Not green at the end of this milestone (118; 59 of them are created in 03), each turning green in the milestone given:

- `match_xml::test_match_unordered_dicts` → 03
- `match_xml::test_mismatch_different_dicts` → 03
- `document::test_target_namespace_only_from_root` → 03
- `expressions::test_math_ignores_spaces` → 04
- `expressions::test_restricted_builtins` → 04
- `expressions::test_safe_eval` → 04
- `expressions::test_invalid_syntax` → 04
- `expressions::test_extension_in_expression` → 04
- `expressions::test_expression_in_extension` → 04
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
