# Milestone 10 — includes

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
`xacro:include` with call-site-relative resolution, glob, `optional`, `ns` namespaces (symbol and macro tables, dotted access, namespaced macro calls), xmlns lifting from included roots, include recursion bound, and `xacro.abs_filename`.

## Read
PLAN-v3 §1.5 (I1–I14), §1.2 (S21, S22), §1.3 (M21, M22), §1.17 XG10, §2.7 (namespace tables, collisions), §2.8.4 step 1, §2.9.4 (attribute access, shadowing), §2.14, §2.16 (`MAX_DEPTH`), §5.8. Upstream for behaviour: `I:69-78`, `I:470-552`, `I:755-795`, `I:418-427` (NameSpace attribute access); tests `T:646-696`, `T:1127-1131`, `T:1355-1363`, `T:1424-1448`, `T:1465-1482`, `T:1578-1591`, `T:404-424` (pr2). Python `glob`/`fnmatch` behaviour: read the Python documentation; do not transcribe CPython.

## Files
Create `src/engine/include.rs`, `src/engine/tests/include.rs`; extend `src/path/{mod,tests}.rs` (resolve, glob); modify `src/scope` (`Table.kind`, namespace tables, the S15 namespace skip, `NameCollision`), `src/expr` (`Value::Namespace`, attribute access on namespaces with parent fallback and `ShadowedAttribute`, `xacro.abs_filename`), `src/engine/macros.rs` (dotted macro names, M21, M22), `src/engine/mod.rs` (dispatch), `tests/limits.rs` (self-including file → `RecursionLimit`), `tests/determinism.rs` (PR2 three times, and on two threads, byte-identical), `CHANGELOG.md`.

## Behaviour
- PLAN §2.14 exactly: resolution text, opening (`process_str` under `base_dir`; `process_file` as given), glob (sorted, dotfiles, no recursive `**`), `GlobNoMatch` unless optional, `optional` swallowing only `NotFound` on the include's own file, `UnexpectedContent` for element/text children, `filename` required (`MissingAttribute`), `ns`/`optional` the only other attributes (`UnknownAttribute`); comment removal (K1).
- Processing: push the resolved path on `files` (Location shows `[None, Some("./broken.xacro")]` for a malformed include), parse, evaluate the included root's attributes, expand its children in the current tables or the namespace tables, lift its `xmlns:*` to the include element's parent (`NamespaceConflict` on an inconsistent value), replace the include by the children, pop.
- `ns`: evaluated; a `str` satisfying S5 else `InvalidNamespaceName`; creates namespace symbol table (parent = current) and macro table (no parent); `NameCollision` per S22 (namespace vs property or macro only).
- Namespaced calls `<xacro:a.b.m>`: arguments evaluated in the caller; body table's parent is the namespace's symbol table (#373 semantics, T:1424-1436). A segment that is not a namespace → `UndefinedMacro`.
- `xacro.abs_filename(spec)`: the resolution text as `str` (`NonUtf8Path` if needed).
- Every include level counts toward `MAX_DEPTH`.

## Tests to add (crate)
Every STRICT/REDESIGN row (I3, I5 incl. a nested missing include inside an optional include propagating, I6 directory → `Io`, I7, I8, I12, I14, S21, S22 both orders, M22); glob unit tests (`*`, `?`, `[1-2]`, `[!1]`, dotfiles, sorting); resolution text (`./x`, `../x`, absolute, inside a macro called from another file). File fixtures live under `tests/fixtures/crate/<area>/` (not shipped, not upstream), referenced via `env!("CARGO_MANIFEST_DIR")`.

## Non-goals
No YAML, no `xacro:element`. Do not normalise path text.

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Implement xacro:include with namespaces and glob`
Body: "Includes assemble robot descriptions from packages. Paths resolve against the including file as text, exactly as upstream joins them, because the text reaches mesh URIs; a string input opens files under its absolute base directory. Namespaced includes and calls follow ros2 xacro's current semantics (#373). Upstream's silent cases become errors: a glob matching nothing, children of an include, inconsistent xmlns redefinitions, namespace names that collide, and `optional` hiding failures other than the include's own missing file (AGENTS correctness; D-A)."

## Upstream tests

Turning green in this milestone (17):

- `includes::test_include` (T:646-648)
- `includes::test_include_glob` (T:650-654)
- `includes::test_include_nonexistent` (T:656-659)
- `includes::test_include_from_variable` (T:668-672)
- `includes::test_include_recursive` (T:674-681)
- `includes::test_include_with_namespace` (T:683-696)
- `includes::test_broken_include_error_reporting` (T:1127-1131)
- `includes::test_property_resolution_with_namespaced_include` (T:1424-1436)
- `includes::test_include_from_macro` (T:1438-1448)
- `includes::test_property_scope_parent_namespaced` (T:1465-1482)
- `includes::test_xacro_exist_required` (T:1578-1583)
- `includes::test_xacro_exist_optional` (T:1585-1591)
- `includes::test_xml_namespace_lifting` (T:1355-1363)
- `pr2::test_pr2` (T:404-418)
- `pr2::test_pr2_comments_compared` (T:421-424)
- `bazel::sample2_test` (BZ:BUILD.bazel:9-13,47-51)
- `messages::test_error_reporting` (T:1341-1353)

Must be green at the end of this milestone — cumulative, at least this set (112; write it to `target/expected-green.txt`):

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

Expected to remain red (23), each turning green in the milestone given:

- `element::test_xacro_element` → 11
- `element::test_xacro_attribute` → 11
- `document::test_target_namespace` → 11
- `includes::test_namespace_propagation` → 11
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
