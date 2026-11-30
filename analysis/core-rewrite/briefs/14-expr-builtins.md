# Milestone 14 — expr-builtins

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.

Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.


## Goal
The numeric/text builtins `str int float round`, `python.str/int/ord`, the full `math` family (bare and `math.`), and `xacro.tokenize`.

## Read
PLAN-v3 §1.15 (XA6, XA8, XA12), §1.17 (XG1, XG3, XG4, XG9), §2.9.5, §2.9.6, §2.10, §2.12, §5.3. Evidence: `scratchpad/depprobe-misc/` (`mathprobe/` libm vs CPython, `sqprobe/` `x**2`), `scratchpad/v3probe/r.rs` (fixed-precision formatting ties). Upstream: `I:154-159` (tokenize behaviour), `I:202-212`; tests `T:365-375`, `T:814-821`. CPython semantics from the Python documentation of `math`, `round`, `int`, `float`; do not transcribe CPython.

## Files
Create `src/expr/math/{mod,tests}.rs`; modify `src/expr/builtins` (globals: `str int float round`, modules `math`, `python`; `xacro.tokenize`), `CHANGELOG.md`.

## Behaviour
- §2.9.5 rows marked 14 exactly; §2.10 table exactly (libm vs exact column; `inf`/`nan` → `UnsupportedConstruct`; domain/overflow errors; integer functions checked).
- `round`: half-even, int result for one argument; `n ≥ 0` via exact fixed formatting; negative `n` → `UnsupportedConstruct`.
- `xacro.tokenize(s, sep=',; ', skip_empty=True)`: split at any character of `sep`; `sep` empty or containing `\ ] [ ^ -` → `UnsupportedConstruct`.
- Every libm call is preceded by argument conversion and followed by the finite check.

## Tests to add (crate)
Bit pins (with a comment naming libm 0.2.16) for `sin(pi)`, `cos(pi/3)`, `exp(1)`, `pow(2.759, 2)` = `2.759*2.759`, `atan2(1, 1)`, `log(10, 2)`; exact functions (`radians(-180)` bits, `degrees`, `floor(-0.5) == -1` (an int), `fmod`, `remainder`, `frexp`, `modf`, `ldexp`, `nextafter`, `ulp`, `fsum([0.1]*10) == 1.0`, `isclose`, `comb`, `perm`, `gcd`, `lcm`, `isqrt`, `factorial` overflow); domain errors (`sqrt(-1)`, `log(0)`, `asin(2)`, `gamma(0)`); `round(2.5) == 2`, `round(0.125, 2) == 0.12`, `round(2.675, 2) == 2.67`; `str(1.0) == "1.0"`, `str(True) == "true"`, `int(" 42 ")`, `float("1e3")`, `float("inf")` → `UnrepresentableLiteral`; `ord('a')`; tokenize keep-empty and restricted separators; `max(1, 2)` → `UnsupportedConstruct`.

## Non-goals
No YAML; no `list bool min max map sorted range sum abs` (R1).

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Add the math family and numeric builtins`
Body: "Ruling R1 puts the full math function family, str/int/float/round, python.str/int/ord and xacro.tokenize in scope. Transcendental functions use the libm crate (ruling R7), so results do not depend on the host's math library; they may differ from CPython-on-glibc in the last bit, which itself varies across hosts. Exact functions (sqrt, floor, fmod, radians, …) are computed exactly. math.inf and math.nan stay unsupported because a non-finite value can never be valid output."

## Upstream tests

Turning green in this milestone (3):

- `expressions::test_math_expressions` (T:814-821)
- `functions::test_tokenize` (T:365-368)
- `functions::test_tokenize_keep_empty` (T:370-375)

Must be green at the end of this milestone — cumulative, at least this set (125; write it to `target/expected-green.txt`):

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
```

Expected to remain red (10), each turning green in the milestone given:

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
