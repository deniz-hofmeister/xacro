# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Releases up to and including 0.1.3 predate this file.

## [Unreleased]

The processing core is being rewritten: expansion is a single in-order pass
over the crate's own XML document model. Every `xacro:` element other than
`xacro:property`, `xacro:if` and `xacro:unless` is still reported as an
undefined macro, and every name in a `${…}` expression that no property
defines as undefined or unsupported, until its feature lands.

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
- Property definitions that upstream xacro accepts silently or with a
  printed warning are errors: removing a property the current scope does
  not define (upstream removes it from enclosing scopes, warns for a
  global, or defines an empty block), a `default` for one of upstream's
  global names, `default` with `scope`, an explicit `lazy_eval="true"` with
  `scope="parent"` or `"global"`, an unknown `scope`, `scope="parent"` at
  the top level, `scope` or `lazy_eval` on a removal, content inside a
  property with a value, unknown attributes, and non-ASCII property names.
- Stored numeric text with a leading zero (`007`, which Python's `int()`
  reads as 7 but a Python literal rejects; `00` and `00.5` alike) or with
  non-ASCII digits or whitespace is an error, as is a number that is not
  a finite 64-bit value (`nan`, `inf`, `1e400`, ints beyond `i64`).
- **Silent:** a property `remove` deletes the property from the current scope
  only, where upstream xacro deletes it from every enclosing scope too.
- A `xacro:if` or `xacro:unless` condition that is a float (`${x-0.3}`,
  `${0.0}`) or `None` is an error, where upstream xacro reads it by its
  truthiness, so rounding noise can flip a float condition; so is an int
  condition with a leading zero (`01`), and an attribute other than `value`,
  a namespace declaration (`xmlns:p`) included: the kept content replaces
  the element, so its declarations would be lost.

### Added

- `xacro:property` with `value`, `default`, `remove`, `scope` and
  `lazy_eval`. Properties are evaluated lazily by default, at first use and
  in the scope that defines them, and keep their value; stored text is
  coerced to an int, float or bool where Python's `int()` or `float()` or
  the words `true` / `True` / `false` / `False` read it (so `1.50` is written
  `1.5`), and `'…'` quotes are removed. A cycle of properties is an error
  naming the chain. Lazy resolutions in progress count at most 64 levels,
  one each plus one per operator enclosing the name resolved.
  `Warning::RedefinedGlobal` reports a property named like one of upstream
  xacro's globals. Comments directly before a property are removed, as
  upstream does.
- `xacro:if` and `xacro:unless`. The condition is evaluated once; a kept
  branch is expanded in the enclosing scope and replaces the element, and a
  dropped branch is removed without anything inside it being evaluated.
  Comments directly before a conditional are removed, as upstream does.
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
