# xacro

[![Crates.io](https://img.shields.io/crates/v/xacro.svg)](https://crates.io/crates/xacro)
[![Documentation](https://docs.rs/xacro/badge.svg)](https://docs.rs/xacro)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://opensource.org/licenses/MIT)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)
[![tests](https://github.com/deniz-hofmeister/xacro/actions/workflows/tests.yml/badge.svg?branch=master)](https://github.com/deniz-hofmeister/xacro/actions/workflows/tests.yml)

A pure-Rust xacro preprocessor: it expands xacro documents into URDF robot
descriptions without a ROS, Python or C++ installation. Input it cannot
expand exactly is an error, never a guess: the worst outcome for a robot
description is a plausible URDF that is silently wrong.

[API reference](https://docs.rs/xacro/0.2.0) · [Changelog](CHANGELOG.md)

## Installation

Requires Rust 1.85 or later.

```toml
[dependencies]
xacro = "0.2"
```

The runtime dependencies are `xml`, `thiserror`, `libm` and
`granit-parser`. The crate has no Cargo features.

## Quick start

```rust
use xacro::XacroOptions;

let source = r#"<robot name="arm" xmlns:xacro="http://www.ros.org/wiki/xacro">
  <xacro:property name="radius" value="0.05"/>
  <xacro:macro name="wheel" params="side y">
    <link name="${side}_wheel">
      <visual>
        <origin xyz="0 ${y} 0"/>
        <geometry><cylinder radius="${radius}" length="$(arg width)"/></geometry>
      </visual>
    </link>
  </xacro:macro>
  <xacro:wheel side="left" y="${2 * radius}"/>
</robot>"#;

let mut options = XacroOptions::without_environment();
options.insert_arg("width", "0.02");
// Relative includes and YAML files resolve below this absolute directory.
let expansion = xacro::process_str(source, "/opt/robots/arm", &options).unwrap();

assert_eq!(
    expansion.xml(),
    r#"<?xml version="1.0" ?>
<robot name="arm">
  <link name="left_wheel">
    <visual>
      <origin xyz="0 0.1 0"/>
      <geometry>
        <cylinder length="0.02" radius="0.05"/>
      </geometry>
    </visual>
  </link>
</robot>
"#
);
assert!(expansion.diagnostics().is_empty());
```

`process_file(path, &options)` expands a file, resolving relative includes
against its directory. `$(find pkg)` reads the absolute directories given
to `XacroOptions::insert_package`, and `$(env)` / `$(optenv)` read only the
variables given to `XacroOptions::with_environment`. Messages and warnings
(`xacro.message`, `xacro.warning`, unused arguments, …) are returned as
`Expansion::diagnostics`, never printed. See the
[API reference](https://docs.rs/xacro/0.2.0) for the contracts.

Every error is an `XacroError` holding the `Location` (the files and macro
calls in progress) and an `ExpandError`. Error variants and payloads are
stable; `Display` and `Debug` text are not.

## Supported xacro

`xacro:property`, `xacro:macro` (parameters, defaults, `^` forwarding,
`*`/`**` blocks), `xacro:call`, `xacro:insert_block`, `xacro:if`,
`xacro:unless`, `xacro:include` (globs, `optional`, `ns`), `xacro:arg`,
`xacro:element`, `xacro:attribute`, `xacro:targetNamespace`,
`xacro:eval-comments`; the substitutions `$(arg)`, `$(find)`, `$(env)`,
`$(optenv)` and `$(cwd)`; `${…}` expressions in a closed subset of Python
(numbers, strings, `None`, lists, tuples, dicts, comprehensions, the
`math` module, `len`, `str`, `int`, `float`, `round`, `dict` and the
`xacro.*` functions, among others); and `xacro.load_yaml` with unit tags
and dotted access. The [crate documentation](https://docs.rs/xacro/0.2.0)
has the full list and the limits; anything it does not list is an error.

## Example

[`examples/expand.rs`](https://github.com/deniz-hofmeister/xacro/blob/v0.2.0/examples/expand.rs) expands a document with a
property, a macro, a conditional and an argument, and asserts the result:

```sh
cargo run --example expand
```

## Relationship with ROS 2 xacro

The reference is ROS 2 xacro at commit
[`da4b384`](https://github.com/ros/xacro/tree/da4b384). For the supported
features, a document expands to the URDF it produces: upstream's in-scope
tests are ported and pass (its integration tests byte for byte), except
the assertions that the strict differences below replace. In 747 runs of
both on upstream's own inputs and the xacro files of 22 public robot
descriptions (with argument variants), the output was identical wherever
both succeeded, once `True`/`False` is read as `true`/`false`; six runs
failed only here, for the two differences that name a description below.

Two changes on that commit are not in the 2.1.1 release packaged for ROS 2
distributions: the text of `$(…)` is split on any whitespace, not only
spaces ([`38726b3`](https://github.com/ros/xacro/commit/38726b3)), and an
`xacro:arg` name is evaluated, so it can be computed
([`5dccc59`](https://github.com/ros/xacro/commit/5dccc59)).

The deliberate differences follow. "Error" means expansion stops with the
`ExpandError` named or described; the [changelog](CHANGELOG.md#migrating-from-ros-2-xacro)
details each.

| Aspect | ROS 2 xacro | This crate |
|---|---|---|
| Interface | Python module and command line; writes a file or stdout | `process_file`, `process_str`; returns the text; no command line |
| Banner | Four comments after the XML declaration | **None** |
| Messages and warnings | Printed to stderr | Returned as `Diagnostic`s |
| `$(find)` | ament package index | Absolute paths from `insert_package`; unknown package: error |
| `$(env)`, `$(optenv)` | Process environment | Only `with_environment` variables; error under `without_environment` |
| `$(cwd)` | Process working directory | `process_str`'s `base_dir`; error in `process_file` |
| `$(eval)`, empty `$()`, `$(` in a substituted value | Evaluated, written as is, or substituted again | Error |
| Expressions | Python `eval` with restricted globals | Closed subset; any other name or construct: error |
| A bool written as text | `True`, `False` | **`true`, `false`**, also inside lists and dicts |
| `math` functions, float `**` | Host C library (glibc) | **`libm`**; transcendental results may differ in the last digit; `fsum`, `hypot`, `dist` correctly rounded |
| `math.inf`, `math.nan`, non-finite or 64-bit-overflowing results | Written as `inf`, `nan` or big ints | Error |
| Line feed, carriage return, tab in an attribute | Written raw (Python 3.12) | **Written `&#10;`, `&#13;`, `&#9;`** |
| A namespace declaration repeating the parent's binding | Written | **Not written** (same XML meaning) |
| Format, private-use and unassigned characters in a string's `repr` | Escaped | **Written as they are** |
| Float or `None` `xacro:if`/`xacro:unless` condition | Read by truthiness | Error |
| `xacro.error(…)` | Prints and continues | Error |
| Text inside a macro call | Dropped | Error |
| Parameter default naming another parameter | Reads a caller property of that name | Error |
| Quoted default containing its own quote (`p:='''`) | Text `'` | Error (the Leo Rover description declares one) |
| Macro name with a `xacro:` prefix, empty, dotted or a xacro tag name | Prefix stripped, or never callable | Error |
| Unknown attributes on xacro elements, `xacro:*` attributes on other elements, content xacro elements do not use | Warned about, ignored or dropped | Error |
| `xmlns:p` on `xacro:if`, `xacro:unless`, `xacro:include` | Lost with the element | Error |
| Property `remove` | Deletes from every enclosing scope; undefined name defines an empty block | **Deletes from the current scope only**; undefined name: error |
| `default` on an upstream global; `scope` misuse; content of a valued property | Ignored or warned | Error |
| Numeric text with a leading zero (`007`), non-ASCII digits, `nan`, `inf` | Read by Python's `int()` / `float()` | Error |
| Bools in arithmetic or ordering | 0 and 1 | Error |
| `optional="true"` include | Hides any read error, also of nested includes | **Hides only its own missing file** |
| Glob matching nothing | Warning | Error unless `optional` |
| Wildcards in the including file's directory | Read as a pattern | **Taken literally** |
| Macro parameters after a line feed (`a:=1&#10;b`) | Silently dropped | **Declared**: any XML whitespace separates |
| Whitespace-only `params` | Error | No parameters |
| A block passed to a macro | Evaluated twice | **Evaluated once** |
| `name`, `params` of a macro element | Re-evaluated at every call | **Never evaluated** |
| `*b` and `**b` both visible | `**b` wins | Error |
| `xmlns:p` that a macro call inside a kept conditional lifts, or on a `**` block's element | Lost | **Moved to the parent** |
| Conflicting `xmlns:p` lifted from a macro or included root | Warning, first binding kept | Error |
| Prefix bound to the xacro namespace under another name | Written as ordinary XML | Error |
| `xmlns=""` below a root with `xacro:targetNamespace` and no default namespace | Element stays in no namespace | **Element and its unprefixed descendants written in the target namespace** (known gap) |
| `xacro:attribute` value that is not a string | Empty if falsy, else a crash | **Written as `str()`** |
| Attribute on an element that its content replaces (`xacro:if` body, macro call, …) | Lost | Error |
| Evaluated comment containing `--` or ending in `-` | Fails when written, or `--->` | Error |
| DOCTYPE; non-UTF-8 encoding declared in `process_str` input | Accepted | Error |
| Diagnostics while a call's arguments are evaluated | Name the called macro | **Name the caller only** |
| YAML: repeated mapping key (also `1` and `1.0`) | Last wins | Error (the Franka FP3 description repeats one) |
| YAML: plain scalar that YAML 1.1 and 1.2 read differently (`yes`, `010`, `1e5`, `1_000`) | YAML 1.1 reading | Error: quote it |
| YAML: merge keys, block scalars, timestamps, `.inf`, several documents, other tags, empty file | Accepted | Error |
| YAML: tab after `key:` | Error | Accepted |
| YAML unit tag expression | May call `xacro.load_yaml`; a bool converts to `1.0` or `0.0` | Cannot load YAML; a bool or other non-number is an error |

Bold entries change the output without an error. The changelog marks them
**Silent**.

## Non-Goals

The following are outside this crate's scope:

- Embedding or running a Python interpreter (`${…}` expressions are a closed, documented subset evaluated in Rust)
- ROS package lookup through ament or rospack (`$(find)` uses caller-supplied absolute package paths)
- Windows compatibility

## AI-Assisted Development

This project uses AI assistance. Since October 2026, assisted commits
require an `Assisted-by: <Agent>:<model>` trailer, and the maintainer
reviews changes before merging them. Review is not a warranty: the software
is provided "as is" under the [MIT license](LICENSE), and assessing its
fitness for any use, safety-related ones included, rests with the user. See
[AGENTS.md](AGENTS.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow and verification gate,
and [SECURITY.md](SECURITY.md) for vulnerability reporting.

## License

[MIT](LICENSE). The upstream xacro tests ported under `tests/upstream/` and
their fixtures under `tests/fixtures/ros_xacro/` are BSD-3-Clause (see their
[license](https://github.com/deniz-hofmeister/xacro/blob/v0.2.0/tests/fixtures/ros_xacro/LICENSE)); they are not part of the
published crate.
