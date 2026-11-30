# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Releases up to and including 0.1.3 predate this file.

## [Unreleased]

The processing core is being rewritten: expansion is a single in-order pass
over the crate's own XML document model. Every `xacro:` element is still
reported as an undefined macro, and every name in a `${…}` expression as
undefined or unsupported, until its feature lands.

### Breaking

- New API. `process_file(path, &options)` and
  `process_str(source, base_dir, &options)` return an `Expansion` (the XML
  text plus `diagnostics()`) instead of a `String` or writing a file.
  `process_str` requires an absolute `base_dir`.
- `XacroError` is a struct `{ location, error }`: `location` (boxed) lists
  the files (and later macro calls) being expanded, and `error` is the flat,
  `#[non_exhaustive]` `ExpandError`, whose variants carry no types of other
  crates. `ExpandError` and `Warning` already list every error and warning
  the rewrite reports; most are not produced yet.
- `XacroOptions` has private fields and is built with
  `XacroOptions::without_environment()`, `insert_arg` and the fallible
  `insert_package` (absolute, UTF-8 paths only; `OptionsError`).
- The public modules `error`, `features`, `processor`, `types` and `utils` and
  `XacroProcessor` are removed.
- The `xmltree` dependency is removed; `xml` (xml-rs) reads the input.
- Output uses upstream xacro's pretty-print layout (two-space indent,
  attributes sorted by name) without the banner comment.
- Edition 2024; the minimum supported Rust version is 1.85.
- **Silent:** a bool becoming text is written `true` / `false`, where
  upstream xacro writes `True` / `False`.
- **Silent:** a float becoming text is written as Python's `repr`
  (`21.0`, `1e-05`, `0.30000000000000004`); float `**` is computed with the
  `libm` crate, so it can differ from Python on glibc in the last digit.

### Added

- `${…}` expressions over `None`, bools, 64-bit ints, finite floats and
  strings, with Python's semantics: true division, floor division and
  modulo, right-associative `**`, chained comparisons, `in` on strings,
  `is None`, operand-returning `and` / `or`, and the ternary. The source of
  an expression is evaluated as text first, so `$(…)` splices into it.
  Results that Python would compute differently or not at all are errors:
  integer overflow, non-finite floats, complex powers, bools in arithmetic
  or ordering, `None` reaching the output, calls, containers and names
  outside the supported subset. Expressions nest at most 64 levels, where
  each operator of a chain such as `1+1+…+1` counts as one level, so such a
  chain takes at most 65 operands; strings hold at most 16 MiB.
- The `libm` dependency, which makes float `**` independent of the host.
- `$(arg name)`, `$(find package)` and `$(cwd)` substitution.
  `Warning::UnusedArgument` reports arguments the document never reads.
- Malformed XML, document type declarations, non-UTF-8 encoding declarations
  in `process_str` input, `xacro:` attributes on ordinary elements and a
  `xacro:` root element are errors. XML nesting and in-scope namespace
  bindings are limited to 256 each.
- The in-scope tests of the upstream ROS 2 xacro suite and its bazel
  integration tests, ported with their fixtures (BSD-3-Clause) into one test
  crate that re-parses output with an independent parser and asserts error
  variants. They specify the target feature set; most fail until their
  features land.

### Removed

- The unused `hashbrown` dependency.

[Unreleased]: https://github.com/deniz-hofmeister/xacro/compare/7949b1b...HEAD
