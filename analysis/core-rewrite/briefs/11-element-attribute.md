# Milestone 11 — element-attribute

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
`xacro:element`, `xacro:attribute`, the root `xacro:targetNamespace`, and the misbound-xacro-namespace check (P4).

## Read
PLAN-v3 §1.8 (E1–E6), §1.1 (P4, RT3, RT4), §1.14 XS7. Upstream for behaviour: `I:960-977`, `I:1058-1066`; tests `T:467-485`, `T:1322-1330`, `T:1450-1454`.

## Files
Create `src/engine/element.rs`, `src/engine/tests/element.rs`; modify `src/engine/mod.rs` (dispatch; root `xacro:targetNamespace` no longer `UnknownAttribute`; P4 check on element and attribute prefixes), `CHANGELOG.md`.

## Behaviour
- `xacro:element`: `xacro:name` required, evaluated; the element is renamed and re-dispatched (a `xacro:*` result dispatches as that tag; otherwise the name must be a `str` QName whose prefix is bound or absent, else `InvalidXmlName`); `xacro:name` removed.
- `xacro:attribute`: `name` and `value` required and evaluated, value stringified with `str()` (E4); other attributes → `UnknownAttribute`; existing attribute on the parent → `DuplicateAttribute`; parent is a transparent wrapper (if/unless, macro body, included root, `**` block wrapper, macro-call element) → `AttributeOnWrapper`.
- Root `xacro:targetNamespace`: literal; non-empty sets `xmlns` on the root; an existing different `xmlns` → `NamespaceConflict`; empty does nothing.
- P4: an element or attribute whose prefix is not `xacro` but is bound to the same URI as `xacro` in scope, or an unprefixed element when the default namespace equals that URI → `MisboundXacroNamespace`.

## Tests to add (crate)
E2, E3, E5, E6 (each wrapper kind), E4 (`${3}` → `"3"`, `${True}` → `"true"`), RT3 conflict, P4 both forms.

## Non-goals
Nothing else.

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Implement xacro:element, xacro:attribute and targetNamespace`
Body: "Computed element and attribute names complete the document constructs. Upstream does not validate the computed names, stringifies attribute values inconsistently and loses attributes placed on transparent wrappers; this crate validates names, applies str() as everywhere else and reports the lost or overwritten attribute as an error (D-A). A prefix other than xacro bound to the xacro namespace would silently pass xacro tags through to the URDF, so it is an error."

## Upstream tests

Turning green in this milestone (4):

- `element::test_xacro_element` (T:467-474)
- `element::test_xacro_attribute` (T:476-485)
- `document::test_target_namespace` (T:1322-1325)
- `includes::test_namespace_propagation` (T:1450-1454)

Must be green at the end of this milestone — cumulative, at least this set (116; write it to `target/expected-green.txt`):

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
expressions::test_math_ignores_spaces
expressions::test_restricted_builtins
expressions::test_restricted_builtins_nested
expressions::test_safe_eval
functions::test_is_valid_name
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
pr2::test_pr2
pr2::test_pr2_comments_compared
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

Expected to remain red (19), each turning green in the milestone given:

- `messages::test_message_functions` → 12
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
