# Milestone 13 — expr-containers

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
Lists, tuples and dicts: displays, subscripts, slices, `in`, comprehensions, repr, `len`, `dict(k=v)`, keyword arguments, the str methods `lower split startswith rstrip`, dict `get`, and the sequence-length budget.

## Read
PLAN-v3 §1.14 (XS5, XS8), §1.15 (XA11, XA15), §1.18 (XY10 subscript part, XY11), §2.6, §2.9.2 (13 grammar), §2.9.3 (containers), §2.9.4, §2.9.5 (`len`, `dict`, methods), §2.12 (containers, str repr), §2.16 (`MAX_SEQUENCE_LEN`). Upstream tests `T:518-522`, `T:557-563`, `T:920-925`, `T:1210-1220`. Corpus method uses: `R/husarion_rosbot_ros/…/camera_mount.urdf.xacro:20-23`.

## Files
Modify `src/expr/{lex,parse,eval,value,format,builtins}`; wire the `print_location=` keyword of `xacro.message/warning/error`; create tests in `src/expr/*/tests.rs` and `src/engine/tests/expressions.rs`; `tests/limits.rs` (`[0] * 10000000` → `SizeLimit`); `CHANGELOG.md`.

## Behaviour
- `Value::{List, Tuple, Dict, Method}`; immutable, `Rc`-shared; hashable keys; Python key equality.
- Grammar additions per §2.9.2; comprehension target names are bound in a fresh scope layered over the current table (they do not leak); the iterable may be a str (characters), list, tuple or dict (keys).
- Dict display with a repeated key → `DuplicateKey` (XA15). Unhashable key → `TypeMismatch`.
- Subscripts/slices per §2.9.4. `len`. `dict(k=v, …)` keyword form only.
- Methods: `str.lower()`, `str.split(sep=None, maxsplit=-1)`, `str.startswith(prefix)` (str or tuple), `str.rstrip(chars=None)`, `dict.get(key, default=None)`; other attribute names on str/list/tuple/dict → `UnsupportedConstruct`.
- Repr per §2.12, bools lowercase (R4), `None` inside a container prints `None`.
- Keyword arguments: only builtins that declare them accept them; unknown keyword → `TypeMismatch`.
- Budgets: sequence length ≤ `MAX_SEQUENCE_LEN = 1,048,576` for `*`, `+`, comprehensions.

## Tests to add (crate)
Exact repr texts (`[1, 4, 9]`, `(1,)`, `()`, `{'a': 1}`, `[true, None]`, quote selection, escapes), slicing table, negative index, `IndexOutOfRange`, `MissingKey`, `DuplicateKey`, comprehension scoping, method semantics (`'a b'.split()`, `'x,y'.split(',')`, `rstrip('0')`), `${'arms' in d}`, `${'baz' in d}` printing `true false` (the R4 replacement for the dropped `test_yaml_support_key_in_dict`, using a dict display instead of YAML; the YAML form is re-asserted in 15).

## Non-goals
No `list()`, `tuple()`, `min`, `max`, `sorted`, `range` (R1: unsupported). No dotted access (16).

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Add lists, tuples, dicts and string methods to expressions`
Body: "Robot descriptions pass lists and dicts between macros and index YAML data; upstream tests need comprehensions, slicing and str.lower. This milestone adds the container values with Python semantics and repr (bools lowercase, ruling R4), the four str methods and dict.get the corpus uses, and dict(k=v). Everything else stays a specific unsupported-construct error (ruling R1). Container growth is bounded."

## Upstream tests

Turning green in this milestone (4):

- `macros::test_evaluate_macro_params_before_body` (T:518-522)
- `properties::test_property_in_comprehension` (T:557-563)
- `properties::test_greedy_property_evaluation` (T:920-925)
- `properties::test_iterable_literals_eval` (T:1210-1220)

Must be green at the end of this milestone — cumulative, at least this set (122; write it to `target/expected-green.txt`):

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
```

Expected to remain red (13), each turning green in the milestone given:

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
