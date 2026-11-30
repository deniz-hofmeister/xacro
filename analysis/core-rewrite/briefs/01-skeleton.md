# Milestone 01 — skeleton

Read first: the plan, `analysis/core-rewrite/PLAN.md` in the repository (authoritative once committed; fallback if not yet committed: `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/plan/PLAN-v3.md`) §0.1 (rulings), §4.1 (workflow and invariant), and the sections named below; `XR/AGENTS.md` (normative). Upstream sources are at `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro` (ros/xacro da4b384). **R11: read upstream for behaviour only; never transcribe upstream xacro or CPython code.** Never run anything that writes outside the repository except `target/`.


## Goal
Replace the multi-pass xmltree pipeline by the single-pass skeleton of the rewrite: own XML reader, arena DOM and serializer; the R8 public API; the `$`-lexer; `$(arg)`, `$(find)`, `$(cwd)` substitution; attribute rules; crate lints and tooling; and the upstream test harness rewritten as one `tests/upstream` crate on roxmltree with variant assertions. Every xacro tag is still an unknown macro and every `${…}` is `UnsupportedConstruct`; later milestones fill these in.

The branch `feature/core-rewrite` already exists and is checked out (it carries one commit with this plan under `analysis/core-rewrite/`). Do not switch branches. Do not commit: leave all changes in the working tree; the orchestrator verifies and commits.

## Read
PLAN-v3 §1.1 (P1–P16, RT1, RT2, RT5), §1.11 (XL1–XL5, XL7), §1.16 (XD1–XD11), §1.19 (XO1–XO6), §2.1, §2.2, §2.3, §2.4, §2.5, §2.8.1–§2.8.2, §2.13, §2.16 (`MAX_XML_DEPTH`, `MAX_XML_NAMESPACES`), §2.17 (variants with MS 01), §2.18 (`UnusedArgument` only), §3, §4.3, §4.4, §5.1, §5.2.
Upstream, for behaviour: `I:440-470` (lexer), `I:700-731` (eval_text), `I:290-300` (`$(cwd)`), `S:139-182`, `S:300-401` (substitution), `X:116-147` (writer), `I:902-1012` (attribute loop of eval_all), `T:78-187` (xml_matches). Dependency evidence: `scratchpad/depprobe-xml/` (`src/bin/xmlrs.rs` shows the reader configuration in use; read for API usage).

## Files
Delete:
- `src/features/` (all, incl. `*/tests.rs`), `src/processor.rs`, `src/types.rs`, `src/utils/`, `src/error.rs`
- `tests/data/`, `tests/common/`, `tests/{args,conditionals,document,expressions,includes,macros,match_xml,pr2,properties}.rs` (moved, see below)

Create (each private item with its first user; nothing for later milestones):
- `src/lib.rs` (rewrite): one-paragraph `//!` crate doc, the lint header of PLAN §2.2, `mod` declarations, `pub use`, `process_file`, `process_str`.
- `src/options/{mod,error,tests}.rs`: `XacroOptions { args, packages }` with `without_environment`, `insert_arg`, `insert_package`; `OptionsError` (both variants). No `environment` field yet (it lands in 09 with its reader); `without_environment`'s doc states that `$(env)`/`$(optenv)` fail with `EnvironmentNotProvided`.
- `src/engine/{mod,error,diagnostic}.rs` + `src/engine/tests/mod.rs`: `Ctx` with `options`, `base_dir`, `doc`, `args`, `files`, `diagnostics`; `eval_all` with P1, P6, P7 (incl. the non-root `xacro:targetNamespace` carve-out; a root `xacro:targetNamespace` is `UnknownAttribute` until 11), P8 (every `xacro:*` element → `UndefinedMacro { name }` without prefix), RT1, RT2; `XacroError`, `Location`, `MacroFrame`, `ExpandError` with exactly the variants marked MS 01 in PLAN §2.17; `Expansion`, `Diagnostic`, `Warning` with only `UnusedArgument`.
- `src/dom/mod.rs`, `src/dom/read/{mod,tests}.rs`, `src/dom/write/{mod,tests}.rs` per PLAN §2.3–§2.5.
- `src/text/{mod,tests}.rs`: lexer (XL1–XL4) and eval_text (XL5, XL7). An expression token yields `UnsupportedConstruct { expr, construct: "expression evaluation" }` until 04.
- `src/subst/{mod,tests}.rs`: PLAN §2.13 with `env`/`optenv` → `EnvironmentNotProvided`.
- `src/path/{mod,tests}.rs`: only the lexical normalisation used by `$(cwd)`.
- `clippy.toml` (PLAN §2.2).
- `tests/upstream/main.rs` (`//!`: what the crate is, BSD-3 notice pointer to `tests/upstream/LICENSE`; `mod` lines), `tests/upstream/common.rs` (harness, PLAN §5.2; prints nothing; only helpers some test uses), `tests/upstream/LICENSE` (byte copy of `tests/fixtures/ros_xacro/LICENSE`), and the modules `args conditionals document expressions includes macros match_xml pr2 properties` (moved from `tests/*.rs`).
- `tests/tests.rs` (public API: `process_str` round trip, `RelativeBaseDir`, `OptionsError` for relative and non-UTF-8 package paths, `XacroError` Display + `source()`, `Expansion::into_xml`, `UnusedArgument`), `tests/limits.rs` (`XmlTooDeep`, `XmlNamespaceLimit` on 2 MiB debug threads, at and beyond the limit), `tests/determinism.rs` (args/packages inserted in different orders → byte-identical output; the same expansion on two threads → identical).

Modify:
- `Cargo.toml`: `edition = "2024"`, `rust-version = "1.85"`, `include = ["/src", "/Cargo.toml", "/README.md", "/CHANGELOG.md", "/LICENSE"]`; `[dependencies]` `xml = "1.4.0"`, `thiserror = "2.0.21"` (remove `xmltree`), each with a one-line comment; `[dev-dependencies]` only `roxmltree = "0.21.2"` (remove `log`, `env_logger`, `similar`). `Cargo.lock` regenerated by the build.
- `README.md`: Non-Goals become exactly "- Embedding or running a Python interpreter (`${…}` expressions are a closed, documented subset evaluated in Rust)", "- ROS package lookup through ament or rospack (`$(find)` uses caller-supplied absolute package paths)", "- Windows compatibility" (R1); replace the WIP/TODO sections by a two-sentence status note ("rewrite in progress on `feature/core-rewrite`; see the changelog"). The full README is milestone 17.
- `AGENTS.md`: line 53 runtime dependency list becomes `xml` and `thiserror`; in "Current state" delete the bullets about printing/unwraps, `xml` only used by the harness, and edition 2021; narrow the pedantic/fmt bullet to "the gate does not pass until every ported upstream test is green (core rewrite on `feature/core-rewrite`)".
- `CHANGELOG.md` `[Unreleased]`: replace the now-false entries (process_str not reading options, macro expansion printing, `MissingParameter`, `Macro` rename, xmltree bump) by: **Breaking:** new API (`process_file(path, &options)`, `process_str` returning `Expansion`, `XacroError { location, error }` + `ExpandError`, `XacroOptions` constructors); removed public modules and `XacroProcessor`; `xmltree` removed; output layout = upstream pretty-print without banner. Added: `$(arg)`, `$(find)`, `$(cwd)`.

## Behaviour to implement
- Reader (PLAN §2.3): configuration verbatim; DOCTYPE rejection; iterative build with `MAX_XML_DEPTH = 256` and `MAX_XML_NAMESPACES = 256`; `process_str` encoding check; xmlns declarations rebuilt as attributes; 1-based `XmlSyntax` positions; prolog/epilog comments and PIs kept, CDATA kept.
- Serializer (PLAN §2.5) exactly; no banner.
- Entry points (PLAN §3): `process_str` rejects a relative `base_dir` with `RelativeBaseDir` (location `files: [None]`) before parsing; `files[0]` is `None` for strings and `Some(path)` for files; read files with `std::fs::read` (`Io { path, kind }`).
- `eval_all` attributes: `xacro:*` attributes → `UnknownAttribute` (except the carve-out), others `str(eval_text)`, then remove `xmlns:xacro`.
- `$(…)`: body eval_text'd first (XL7), then §2.13; `$(arg)` marks the arg used; at the end, `Warning::UnusedArgument` for each unused caller arg in key order.
- Harness (`tests/upstream/common.rs`): `package_dir()`, `test_dir()`, `options()` (`without_environment` + `insert_package("xacro", package_dir())`), `cli(&["k:=v"])`, `xacro`, `xacro_with`, `xacro_err`, (only helpers an 01 port calls; `expansion` lands in 03 with the diagnostic ports; add `xacro_err_with` only if a port needs it), `assert_matches`, `assert_matches_ignoring_comments`, `xml_matches -> Result<(), String>`; no watchdog thread, no printing, no temp directories. Error tests assert variants with `matches!` and `..`, plus payloads (`CircularProperty.chain == ["a2","a","a2"]`, `Location.files == [None, Some("./broken.xacro")]`, `Io { kind: NotFound, .. }`, `UndefinedMacro { name: "undefined" }`, `MissingParameters { params: ["arg"] }` (`test_restricted_builtins_nested`)).
- Port adaptations: keep every existing test function (79 after splitting `test_process_file` into `test_process_return_value` and `test_process_file_types`, which call `process_file` directly on `test_dir().join("emoji.xacro")` — no temp dir); assertions become variant assertions; headers keep their "Not ported" lists. `test_float_if_statement`, `test_consider_non_elements_block`, `test_no_double_evaluation` stay unchanged in this milestone (red); milestone 03 drops them.

## Tests to add (crate)
Unit tests for: reader configuration effects (CDATA kept, comment EOL normalised, attribute normalisation, DOCTYPE, multiple roots, UTF-8 BOM, encoding declaration in `process_str`, xmlns rebuilding), serializer (each rule of §2.5 incl. `<root>\n</root>` for whitespace-only children, attribute sorting and escaping, CDATA, PI), lexer (every XL case incl. `a$$b`, trailing `$$`, `$$${x}`), substitution (each XD row), `$(cwd)` normalisation, `UnusedArgument`.

## Non-goals
No property, macro, if, include, arg, element handling (they are `UndefinedMacro`); no expression evaluation; no `environment` field; no `RedefinedGlobal`; no gate/CI edits (milestone 02); no new upstream ports (milestone 03).

## Commit message
For the orchestrator: it commits with this message after verifying the milestone; do not commit yourself.
Summary: `Replace the multi-pass pipeline with a single-pass skeleton`
Body: "The xmltree pipeline lost attribute prefixes, ordered attributes by HashMap and dropped whitespace nodes, so no correct expansion could be built on it (maintainer rulings R0, R6). This commit lands the skeleton of the rewrite: an xml-rs reader into an arena DOM, upstream's pretty-print layout without banner (R5), the 0.2.0 API (R8), `$`-lexing and `$(arg)`/`$(find)`/`$(cwd)`. The upstream ports now form one test crate on an independent parser (roxmltree) and assert error variants, so ten tests that pass on master are red until their features land: seven passed for the wrong reason, three regress until includes return in 10 (PLAN-v3 §4.4). Edition 2024, MSRV 1.85, pedantic lints and the package include whitelist land with it."

## Upstream tests

Turning green in this milestone (17):

- `match_xml::test_normalize_whitespace_text` (T:276-278)
- `match_xml::test_normalize_whitespace_trim` (T:279-281)
- `match_xml::test_match_similar_numbers` (T:282-284)
- `match_xml::test_mismatch_different_numbers` (T:285-287)
- `match_xml::test_empty_node_vs_whitespace` (T:294-296)
- `match_xml::test_whitespace_vs_empty_node` (T:297-299)
- `match_xml::test_normalize_whitespace_nested` (T:300-302)
- `match_xml::test_ignore_comments` (T:303-306)
- `expressions::test_escaping_dollar_braces` (T:578-581)
- `expressions::test_just_a_dollar_sign` (T:583-585)
- `macros::test_macro_undefined` (T:461-465)
- `document::test_enforce_xacro_ns` (T:1234-1243)
- `document::test_unicode_literal_parsing` (T:1626-1628)
- `includes::test_include_deprecated` (T:661-666)
- `args::test_substitution_args_arg` (T:574-576)
- `includes::test_substitution_args_find` (T:570-572)
- `args::test_default_arg_missing` (T:1096-1101)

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
