# Milestone 17 — docs-release

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
User-facing documentation, the asserting example, package metadata and version 0.2.0, so that `tests/test_all.sh` prints `GATE PASSED` and the branch is ready for maintainer review (R12). Run only after the differential check (PLAN §5.9) and its fix milestone, if any.

## Read
PLAN-v3 §0, §1 (all classes for the relationship table), §2.2 (final manifest), §3, §6, §7 items 49–51. References: `TF/README.md` (structure, "Relationship" table at `:133-160`, "Display text is not a contract" at `:127-128`), `TF/src/lib.rs:1-125` (crate docs, README doctest at `:122-125`), `TF/CHANGELOG.md` (Keep a Changelog with **Breaking:**/**Silent** markers), `TF/examples/` and `TF/tests/test_all.sh` examples loop, `TF/.github/workflows/tests.yml` `examples` job.

## Files
- `README.md`: rewrite: what it is, install (`xacro = "0.2"`), MSRV 1.85, quick start (compiled as a doctest), supported feature list, "Relationship with ROS 2 xacro" table (every REDESIGN row and the R9/R4/R5/R3 deviations, apt 2.1.1 vs da4b384 differences: whitespace `$()` splitting `38726b3`, dynamic arg names `5dccc59`), Non-Goals (verbatim as reworded in 01), "error variants and payloads are stable; Display/Debug text is not", AI-assisted development, contributing, license (BSD-3 test fixtures and ports under `tests/` are not shipped).
- `src/lib.rs`: crate docs `# Features`, `# Reliability` (limits, no panics on reachable paths, allocation failure follows the global allocator, libm determinism), `# Non-Goals` (verbatim README copy), `# Examples` (last); `#[cfg(doctest)] #[doc = include_str!("../README.md")] mod readme {}`.
- `CHANGELOG.md`: finalise `[0.2.0]` (date set by the maintainer at release; keep `[Unreleased]` heading until then if AG "Releasing" says so), **Breaking:** and **Silent** markers, a "Migrating from 0.1" section.
- `examples/expand.rs`: expands a small inline document with a property, a macro, an `if` and an arg via `process_str` (absolute `base_dir` from `env!("CARGO_MANIFEST_DIR")`) and asserts the exact output and empty diagnostics; `tests/test_all.sh` runs every example (TF loop); `.github/workflows/tests.yml` gains an `examples` job (TF).
- `Cargo.toml`: final manifest of PLAN §2.2 (`version = "0.2.0"`, metadata, docs.rs table, a comment per dependency). `Cargo.lock` regenerated.
- `AGENTS.md`: delete the "Current state" section's remaining bullets (and the section if empty); confirm the dependency sentence lists `xml`, `thiserror`, `libm`, `granit-parser`.
- `analysis/core-rewrite/DESIGN.md`: PLAN-v3 §0.1, §1 and §7, without scratch paths (Markdown only; excluded by the include whitelist), and delete `analysis/core-rewrite/PLAN.md` and `analysis/core-rewrite/briefs/` in the same commit (the distilled DESIGN.md replaces the working plan).
- `CONTRIBUTING.md`: align with the gate if it describes steps.

## Verification additions
`rustup run nightly tests/test_all.sh` (or the script directly on a nightly PATH) prints `GATE PASSED`. `cargo package --list --allow-dirty` lists no path under `tests/`, `analysis/` or `examples/`. Do not run `cargo publish` or `cargo semver-checks` against crates.io as a gate; release is the maintainer's (AG "Releasing").

## Non-goals
No behaviour changes; no tag; no push.

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Document the 0.2.0 rewrite and prepare the release metadata`
Body: "The rewrite changes the API (ruling R8) and, for some documents, the output (rulings R3, R4, R5, R9 and the strict rows of the design record). The README's relationship table and the changelog's migration section state every difference from ROS 2 xacro da4b384 so migrators can predict them; the crate docs carry the same Non-Goals as the README (D-B). An asserting example runs in the gate. Version 0.2.0 per AGENTS API stability."

## Upstream tests

Turning green in this milestone (0):

- none

Must be green at the end of this milestone — cumulative, at least this set (135; write it to `target/expected-green.txt`):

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
bazel::sample2_test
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
document::test_target_namespace
document::test_target_namespace_only_from_root
document::test_unicode_literal_parsing
element::test_xacro_attribute
element::test_xacro_element
expressions::test_escaping_dollar_braces
expressions::test_expression_in_extension
expressions::test_extension_in_expression
expressions::test_invalid_syntax
expressions::test_just_a_dollar_sign
expressions::test_math_expressions
expressions::test_math_ignores_spaces
expressions::test_restricted_builtins
expressions::test_restricted_builtins_nested
expressions::test_safe_eval
functions::test_is_valid_name
functions::test_tokenize
functions::test_tokenize_keep_empty
includes::test_broken_include_error_reporting
includes::test_include
includes::test_include_deprecated
includes::test_include_from_macro
includes::test_include_from_variable
includes::test_include_glob
includes::test_include_lazy
includes::test_include_nonexistent
includes::test_include_recursive
includes::test_include_with_namespace
includes::test_issue_63_fixed_with_inorder_processing
includes::test_namespace_propagation
includes::test_property_resolution_with_namespaced_include
includes::test_property_scope_parent_namespaced
includes::test_substitution_args_find
includes::test_xacro_exist_optional
includes::test_xacro_exist_required
includes::test_xml_namespace_lifting
macros::test_default_param
macros::test_default_param_override
macros::test_dynamic_macro_name_clash
macros::test_dynamic_macro_names
macros::test_dynamic_macro_undefined
macros::test_evaluate_macro_params_before_body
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
messages::test_error_reporting
messages::test_message_functions
messages::test_print_location
pr2::test_pr2
pr2::test_pr2_comments_compared
properties::test_double_underscore_property_name_raises
properties::test_from_issue
properties::test_greedy_property_evaluation
properties::test_inorder_processing
properties::test_insert_block_property
properties::test_invalid_property_definitions
properties::test_invalid_property_name
properties::test_iterable_literals_eval
properties::test_iterable_literals_plain
properties::test_literals_eval
properties::test_multiple_definition_and_evaluation
properties::test_multiple_recursive_evaluation
properties::test_multi_tree_evaluation
properties::test_no_evaluation
properties::test_overwrite_globals
properties::test_property_in_comprehension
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
yaml::test_dotify
yaml::test_yaml_custom_constructors
yaml::test_yaml_custom_constructors_illegal_expr
yaml::test_yaml_hasattr_support
yaml::test_yaml_support
yaml::test_yaml_support_dotted
yaml::test_yaml_support_dotted_arith
yaml::test_yaml_support_dotted_key_error
yaml::test_yaml_support_dotted_list_iterator
yaml::test_yaml_support_list_of_x
```

Expected to remain red (0), each turning green in the milestone given:

- none (all 135 ported tests are green)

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
