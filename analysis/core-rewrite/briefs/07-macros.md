# Milestone 07 — macros

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
Macro definitions and calls, the parameter grammar, defaults, forwarding, block parameters, `xacro:insert_block`, `xacro:call`, xmlns lifting from bodies, and the expansion depth and node budgets.

## Read
PLAN-v3 §1.3 (M1–M20, M23–M27), §1.4 (B1–B5), §1.2 S15/S20, §1.5 I12 (for body lifting), §2.7 (macro tables), §2.8.1, §2.8.3, §2.8.4, §2.8.5, §2.16 (`MAX_DEPTH`, `MAX_NODES`), §2.17. Upstream for behaviour: `I:572-629` (parameter grammar, grab_macro), `I:733-845` (defaults, xacro:call, macro call), `I:925-941` (insert_block), `I:494-505` (namespace import); tests `T:438-465`, `T:487-529`, `T:538-555`, `T:587-644`, `T:698-717`, `T:828-836`, `T:869-884`, `T:1002-1064`, `T:1301-1310`, `T:1593-1606`, `T:1644-1651`, `T:1663-1671`.

## Files
Create `src/params/{mod,tests}.rs`, `src/engine/macros.rs`, `src/engine/blocks.rs`, `src/engine/tests/macros.rs`. Modify `src/scope` (macro arena), `src/engine/mod.rs` (dispatch; `Ctx.macros`, `Ctx.macro_stack`, `Ctx.nodes_created`; `MAX_DEPTH` for element recursion), `src/engine/error.rs` (Location now includes `macro_stack`), `CHANGELOG.md`.

## Behaviour
- Definition (M1–M10): literal name; `call`, names with `.`, `xacro:` prefix (R9), empty or built-in tag names → `InvalidMacroName`; parameter grammar §2.8.3 with its errors; redefinition replaces; definitions inside a body are local to that expansion; comments before the definition removed (K1).
- Call (§2.8.4 exactly), incl. `RedefinedGlobal` for parameters named like upstream globals (each call), `SiblingDefault` (R9), `UndefinedForward`, `ShadowedGlobal` when `^` forwards an upstream global outside the subset, `MissingParameters` in declaration order, `UnknownParameter`, `UnexpectedContent` for `property`/`macro`/`arg` children and non-whitespace text children (R9), `NotEnoughBlocks`, `UnusedBlock`, xmlns lifting with `NamespaceConflict` on an inconsistent redefinition; `MacroFrame { name, file }` on the stack (file = defining file from `Ctx.files` at definition).
- The macro element's own attributes are never evaluated (M23); call-site blocks are evaluated once (B3).
- `xacro:call` (M26, M27): `macro` required and evaluated with `str()`; other attributes are parameters.
- Block properties (S12): `xacro:property` with neither `value` nor `default` stores `**name` (`Entry::Block`).
- `insert_block` (B1–B5): `**name` inserts the stored element's children, `*name` the element; both visible → `AmbiguousBlock`; missing → `UndefinedBlock`; property blocks are evaluated at insertion in the inserting scope.
- `scope="parent"`/`"global"` now reach caller tables from macro scopes (S15).
- Limits: `MAX_DEPTH = 512` (element recursion + calls + insert_block + lazy), `MAX_NODES = 4,194,304` arena nodes → `SizeLimit`.

## Tests to add (crate)
Replacements for R9 drops: `text_inside_macro_call_is_an_error` (T:849-866 shape → `UnexpectedContent`; plus the same document without the text expands with the body's comment and text kept), `default_naming_sibling_parameter_is_an_error` (T:1290-1298 → `SiblingDefault`), plus `escaped_default_and_property_are_not_reevaluated` (T:1290-1298 without `b`: output `<a><d d="${a}"> a=2 c=${a} </d></a>`), `xacro_prefixed_macro_name_is_an_error` (T:1273-1281 → `InvalidMacroName`); `macro_has_new_scope_output` (the unasserted `res` of T:698-717); every STRICT/REDESIGN row (M3, M6–M11, M15, M18, M19, M23, M25, M27, B2, B3); parameter-grammar unit tests written from §2.8.3 (forward, `^|default`, quoted defaults with spaces, `${…}`/`$(…)` defaults, `\n` separation, whitespace-only); `tests/limits.rs`: self-recursive macro → `RecursionLimit`; 25 nested 2-way fan-out macros → `SizeLimit`; a recursion exactly at the limit succeeding.

## Non-goals
No includes, namespaces (`<xacro:ns.m>` stays `UndefinedMacro` until 10), no `xacro:element`/`attribute`.

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Implement macros, blocks and xacro:call`
Body: "Macros carry most robot descriptions. Calls bind arguments eagerly in the caller, defaults in the caller's scope and blocks in order, as upstream does; macro bodies run with dynamic scoping. The cases upstream accepts silently — duplicate or malformed parameters, defaults on blocks, empty := defaults, parameters lost after a newline, text dropped from calls, defaults binding the outer value of a sibling name, ambiguous *x/**x blocks — are errors (AGENTS correctness; rulings R9). Expansion depth and node count are bounded so a recursive or exponential document fails instead of exhausting the stack or memory."

## Upstream tests

Turning green in this milestone (22):

- `macros::test_dynamic_macro_names` (T:438-446)
- `macros::test_dynamic_macro_name_clash` (T:448-453)
- `macros::test_dynamic_macro_undefined` (T:455-459)
- `macros::test_should_replace_before_macroexpand` (T:506-516)
- `macros::test_macro_params_escaped_string` (T:524-528)
- `macros::test_multiple_insert_blocks` (T:587-599)
- `macros::test_multiple_blocks` (T:601-618)
- `macros::test_integer_stays_integer` (T:620-629)
- `macros::test_macro_has_new_scope` (T:698-717)
- `macros::test_default_param` (T:1002-1024)
- `macros::test_default_param_override` (T:1026-1048)
- `macros::test_param_missing` (T:1050-1064)
- `macros::test_property_forwarding` (T:1301-1310)
- `macros::test_macro_default_param_evaluation_order` (T:1593-1606)
- `macros::test_unicode_macro` (T:1663-1671)
- `expressions::test_restricted_builtins_nested` (T:828-836)
- `properties::test_inorder_processing` (T:487-504)
- `properties::test_insert_block_property` (T:631-644)
- `properties::test_unicode_property_block` (T:1644-1651)
- `properties::test_property_scope_parent` (T:538-544)
- `properties::test_property_scope_global` (T:546-555)
- `document::test_ignore_xacro_comments` (T:869-884)

Must be green at the end of this milestone — cumulative, at least this set (83; write it to `target/expected-green.txt`):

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

Expected to remain red (52), each turning green in the milestone given:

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
