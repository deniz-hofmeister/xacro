# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Releases up to and including 0.1.3 predate this file.

## [Unreleased]

- Updated `xacro.load_yaml` to use `granit-parser` 3.x. 

## [0.2.0] - 2026-12-01

The processing core is rewritten: expansion is a single in-order pass over
the crate's own XML document model, implementing ROS 2 xacro (commit
`da4b384`) without Python. Every 0.1 program needs changes (see "Migrating
from 0.1"). For the supported features a document expands to what ROS 2
xacro writes, except for the deliberate differences listed under "Migrating
from ROS 2 xacro": most turn input that upstream accepts silently into an
error; those that change the output without an error are marked **Silent**.

### Migrating from 0.1

- **Breaking:** `process_file(path)` and `XacroProcessor::new().run(path)`
  wrote `<path without .xacro>.urdf` and returned that path. Use
  `xacro::process_file(path, &XacroOptions::without_environment())`, which
  takes the new required options argument, writes nothing and returns an
  `Expansion`: the XML text (`xml()`, `into_xml()`) and the
  `diagnostics()`; write the text yourself. The new
  `process_str(source, base_dir, &options)` expands text and requires an
  absolute `base_dir`.
- **Breaking:** `XacroError` is a struct `{ location, error }` instead of
  an enum wrapping `io::Error` and `xmltree` errors. `location` (a
  `Box<Location>`) lists the files and macro calls in progress, and `error`
  is the flat, `#[non_exhaustive]` `ExpandError`, whose variants carry no
  types of other crates and are `Clone + PartialEq`. Match on
  `err.error`; variants and payloads are stable, `Display` and `Debug` text
  are not.
- The new `XacroOptions` is built with
  `XacroOptions::without_environment()` or
  `XacroOptions::with_environment(vars)`, then `insert_arg` and the
  fallible `insert_package` (absolute, UTF-8 paths only; `OptionsError`).
- **Breaking:** the public modules `error`, `features`, `processor`,
  `types` and `utils` and `XacroProcessor` are removed; every public item
  is at the crate root.
- **Breaking:** `xacro:loop`, which upstream xacro does not have, is
  removed and is now an undefined macro (`UndefinedMacro`).
- **Silent:** output uses upstream xacro's pretty-print layout (two-space
  indent, attributes sorted by name, `<?xml version="1.0" ?>` first)
  without its banner comment.
- Edition 2024; the minimum supported Rust version is 1.85.
- The `xmltree` dependency is removed; `xml` (xml-rs) reads the input, and
  `libm` and `granit-parser` are added.

### Migrating from ROS 2 xacro

- The library reads nothing from the process. `$(find pkg)` expands to the
  absolute directory given to `XacroOptions::insert_package`, not one from
  the ament index (`UndefinedPackage` otherwise); `$(env)` and `$(optenv)`
  read only the variables given to `XacroOptions::with_environment`
  (`EnvironmentNotProvided` under `without_environment`); `$(cwd)` is the
  `base_dir` of `process_str` and `CwdUnavailable` in `process_file`.
  Messages, warnings and unused arguments are returned as diagnostics
  instead of being printed. There is no command line.
- `$(eval …)` is unsupported (`UnsupportedSubstitution`); an empty `$()`,
  which upstream writes as it is, and an evaluated `$(…)` text holding
  `$`, `(` or `)`, or a substituted value holding `$(`, which upstream
  substitutes again, are `InvalidSubstitution`.
- `${…}` expressions are a closed subset of Python, not Python's `eval`:
  any name, builtin, module member or construct outside it is an error
  (`UndefinedName`, `UnsupportedConstruct`), never evaluated otherwise.
- Two behaviours of `da4b384` differ from the xacro 2.1.1 release that ROS
  2 distributions package: the text of `$(…)` is split on any whitespace,
  not only spaces (`38726b3`), and a `xacro:arg` name is evaluated
  (`5dccc59`).
- **Silent:** the output has no banner comment; upstream writes four
  comment lines after the XML declaration.
- **Silent:** a bool becoming text is written `true` / `false`, where
  upstream xacro writes `True` / `False`, also inside lists and dicts.
- **Silent:** floats are written as Python's `repr` (`21.0`, `1e-05`,
  `0.30000000000000004`), as upstream does, but float `**` and the
  transcendental `math` functions are computed with the `libm` crate, so
  they can differ from Python on glibc in the last digit (`exp(1)` is
  `2.7182818284590455` where glibc gives `2.718281828459045`; measured,
  `sin` differs for 4% of random inputs, `atan2` 15%, `pow` about 10%);
  `x**2` equals the correctly rounded `x*x`.
- **Silent:** line feeds, carriage returns and tabs in attribute values are
  written as `&#10;`, `&#13;` and `&#9;`, where upstream (on Python 3.12)
  writes them raw, which a parser reads back as spaces. A namespace
  declaration on an element that repeats the binding already in scope is
  not written; the XML means the same. A string's `repr` writes format,
  private-use and unassigned characters as they are, where Python escapes
  them.
- **Silent:** a diagnostic or error raised while a call's arguments,
  blocks or defaults are evaluated names only the macros in progress
  outside the call, where upstream also names the called macro.
- Unknown attributes on xacro elements (upstream warns), `xacro:`
  attributes on other elements (upstream drops them), document type
  declarations and, in `process_str` input, an encoding declaration other
  than UTF-8 are errors, as is a root element named `xacro:…`.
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
- Macro definitions and calls that upstream xacro accepts silently or with
  a printed warning are errors: a duplicate, malformed or non-identifier
  parameter name, a default on a block parameter, an empty `x:=` default,
  a quoted default containing its own quote character (`p:='''`, which
  upstream reads as the text `'`; the Leo Rover description's `leo_gazebo`
  macro declares one and must be changed to `''`),
  a macro name that is empty, contains `.`, starts with `xacro:` (upstream
  strips it) or names a xacro element or `call`; non-whitespace text,
  CDATA or processing instructions inside a call (upstream drops them),
  `xacro:property`, `xacro:macro` or `xacro:arg` directly inside a call
  (upstream defines them in the caller); a default that names another
  parameter of the macro (upstream reads the caller's property of that
  name); forwarding one of upstream's globals; both `*b` and `**b` visible
  to `xacro:insert_block` (upstream prefers `**b`); content inside
  `xacro:insert_block`; and namespace declarations lifted from a macro that
  conflict with the binding of the prefix in scope at the call (declared on
  the parent or an enclosing element).
- **Silent:** parameters are separated by any XML whitespace. Upstream,
  after a parameter with a default, keeps the text only up to the first
  line feed that follows more text and drops the parameters after it
  without notice (`x:=1&#10;y:=2&#10;z:=3` declares no `z`).
  Whitespace-only `params` declares no parameter, where upstream fails.
- **Silent:** namespace declarations (`xmlns:p`) are lifted to the parent
  from a kept `xacro:if` or `xacro:unless` (where the macro calls inside it
  lifted them) and from the element of a `**b` block whose children are
  inserted; upstream drops them there.
- **Silent:** a block passed to a macro is evaluated once, in the caller,
  and inserted as it is; upstream evaluates it again where it is inserted,
  which differs only for text that still contains `${`, `$(` or `$$`
  after the first evaluation. The `name` and `params` of a macro element
  are never evaluated, where upstream evaluates them at every call.
- A comment evaluated after `xacro:eval-comments` whose text contains `--`
  or ends with `-` is an error. Upstream fails on `--` only when writing
  the comment, so not at all if a later xacro tag removes it, and writes a
  trailing `-` as malformed `--->`.
- Includes that upstream xacro handles silently or with a printed warning
  are errors: a glob that matches no file (unless `optional`), element or
  text children of `xacro:include`, attributes other than `filename`, `ns`
  and `optional` (namespace declarations included), a namespace
  declaration of an included root that conflicts with the binding of the
  prefix in scope at the include (declared on the parent or an enclosing
  element; upstream compares only with the parent's), an `ns` that is not
  a valid name, a namespace named like a property or macro of the same
  scope (in either order), an included file whose root is a `xacro:`
  element, and `==`, `!=`, truth or text of a namespace. Namespace
  attributes that upstream's table object defines itself (`ns.items`,
  `ns.parent`, …) are errors (`ShadowedAttribute`) instead of the
  object's attribute.
- **Silent:** `optional="true"` skips only a missing file of the include
  itself; upstream also hides a missing file of a nested include and read
  errors such as permission denied or a directory, keeping what was
  defined before the failure.
- **Silent:** a glob is matched only against the `filename` text; the
  directory of the including file is taken literally, where upstream reads
  wildcard characters in it as a pattern too.
- `xacro:element` and `xacro:attribute` reject what upstream xacro accepts
  silently: a computed name that is not a string, not an XML name, or uses
  an unbound prefix (`xacro:` excepted for elements, which are then handled
  as that xacro tag); a computed attribute name that is a namespace
  declaration (`xmlns`, `xmlns:p`), which would rebind names already read
  under it; an attribute the element already has (upstream
  overwrites it); attributes other than `name` and `value`, and content,
  on `xacro:attribute`; and an attribute that would be lost because its
  element is replaced by its content: `xacro:attribute` directly inside
  `xacro:if` / `xacro:unless`, a macro body, a macro call, a property block
  or an included file's root, and any attribute other than a namespace
  declaration on the element of a `**` block passed to a macro.
- **Silent:** a `xacro:attribute` value is written as `str()` writes it
  (`${3}` → `3`, `${True}` → `true`), where upstream xacro writes a falsy
  non-string value as an empty string and fails on a truthy one.
- A prefix other than `xacro`, or the default namespace, bound to the
  namespace `xacro` is bound to is an error wherever both bindings are in
  scope, used or not; upstream writes elements and attributes under such a
  prefix to the output as ordinary ones. So is a root
  `xacro:targetNamespace` naming that namespace, or conflicting with the
  root's own `xmlns`.
- **Silent:** with a root `xacro:targetNamespace`, an `xmlns=""` on an
  element below a root without a default namespace is not kept, so that
  element and its unprefixed descendants are written in the target
  namespace, where upstream xacro leaves them in no namespace. The XML
  reader reports in-scope bindings only, so the declaration cannot be told
  apart from no declaration.
- `xacro.error(…)` stops expansion with `ExpandError::UserError`, where
  upstream xacro prints the message and goes on, writing a document that
  lacks whatever the call guarded.
- Conversions and math that upstream xacro computes with Python are
  errors where Python's answer cannot be written exactly or depends on
  Python itself: `math.inf` and `math.nan` (and bare `inf`, `nan`), and a
  `float('inf')` or `float('nan')`, which no robot description can hold
  (`UnrepresentableLiteral`); `round(x, n)` with a negative `n`;
  `int(x, base)`; `str(None)`; `int()` and `float()` of text that is not
  an ASCII decimal number (Python also reads non-ASCII digits and
  whitespace); results beyond 64-bit ints or finite floats; and a
  `xacro.tokenize` separator that is empty or holds `\ ] [ ^ -`, which
  upstream pastes into a regular expression. `python.*` other than
  `python.str`, `python.int` and `python.ord` is unsupported.
- **Silent:** `math.fsum` and `math.sumprod` round the exact sum, also
  where an intermediate sum would overflow (upstream raises
  `OverflowError`), and `math.hypot` and `math.dist` are correctly
  rounded, where CPython's are within one unit in the last place and,
  per its source comments, usually correctly rounded, so a rare result
  may differ in its last digit.

- YAML loaded by `xacro.load_yaml` is stricter than upstream's PyYAML. A key repeated in a mapping (also as
  `1` and `1.0`, or `1` and `true`) is an error (`YamlDuplicateKey`),
  where PyYAML keeps the last value silently; the Franka FP3 description's
  `robots/fp3/inertials.yaml` (lines 18-19) repeats a key. A plain scalar
  that YAML 1.1 and the YAML 1.2 core schema read differently (`yes`,
  `on`, `010`, `0o17`, `0b101`, `1e5`, `1.0e5`, `1_000`, `1:30`, `-.5`)
  must be quoted (`YamlAmbiguousScalar`), so the next tool cannot read a
  different value. Timestamps, merge keys (`<<`), `.inf` and `.nan`,
  integers beyond 64 bits, block scalars (`|`, `>`), directives, several
  documents in one file and tags other than the unit tags are errors; so
  are a sequence or mapping as a key and a redefined anchor, as in PyYAML,
  and an empty or null file and a recursive alias, from which PyYAML
  returns `None` and builds a cyclic list. A unit tag whose expression is
  a bool or anything but a number is an error (`YamlUnitValue`), where
  PyYAML converts a bool with `float()`; an int beyond ±2⁵³ is `Overflow`,
  as in `float(x)`, where upstream takes the nearest float; and the
  expression cannot call `xacro.load_yaml`. Unit tags are evaluated in
  document order as the file is read, so their messages come in that order
  and the first failing one is reported even before a later YAML syntax
  error; PyYAML reads the whole file first and evaluates a mapping's or
  sequence's direct scalars before its nested ones.
- A tab between a mapping key and its value (`a:\tx`), which PyYAML
  rejects, is read as a separator.
- A dict display repeating a key, reachable in a YAML unit tag's
  expression, is `DuplicateKey`, where Python keeps the last value.

### Added

- `xacro.load_yaml(path)` (and the deprecated bare `load_yaml`, which
  reports `Warning::DeprecatedCall`), on the `granit-parser` dependency:
  the file is resolved as `xacro:include` resolves `filename` and is the
  innermost file of `Location::files` while it loads. Sequences become
  lists and mappings dicts, in order; quoted scalars are strings, and plain
  scalars are typed as both YAML versions read them: `None`, bools, ints
  (decimal, `0x` hexadecimal, and leading-zero integers that octal and
  decimal read alike), floats (`1.5`, `.5`, `1.0e+3`) and strings.
  Anchors and aliases are expanded. The unit tags `!radians`, `!degrees`,
  `!meters`, `!millimeters`, `!foot` and `!inches` evaluate their text as
  an expression over the global names (no properties) and scale it, as
  upstream does. YAML nests at most 64 levels and holds at most 100,000
  nodes once aliases are expanded; errors carry the line and column. Dict
  keys of every kind but tuples are found in logarithmic time.

- Dotted access: the dict or list `xacro.load_yaml` returns, and the dict
  `xacro.dotify(d)` returns, read their string keys as attributes
  (`settings.arms.left.port` is `settings['arms']['left']['port']`), as do
  the dicts and lists reached through them by subscript, slice, attribute or
  iteration. A missing key is `MissingKey`. A key named like a dict
  attribute (`items`, `keys`, `get`, …) is `ShadowedAttribute`, where
  upstream silently returns the dict's method. `d.get(key)` returns the
  stored value without marking it, so what `xacro.load_yaml` nests has no
  dotted access; comparison, `in`, `len` and the written
  text are those of the plain container.

- `str(x)`, `int(x)`, `float(x)` and `round(x[, n])`, also as
  `python.str` and `python.int`, and `python.ord(c)`, with Python's
  semantics: `str` writes a value as output does, `int` truncates a float
  and reads decimal text with surrounding whitespace and underscores
  between digits, `float` converts exactly, and `round` rounds half to
  even, to an int without `n` and to the float nearest the decimal
  rounding with it (`round(2.675, 2)` is `2.67`, as the float lies below
  2.675).
- The whole `math` module, as `math.name` and as a bare name as upstream
  exposes it: the constants `pi`, `e` and `tau`, and every function of
  Python 3.12's `math` (`sin`, `atan2`, `sqrt`, `radians`, `floor`,
  `fsum`, `isclose`, `comb`, `gcd`, `nextafter`, …). Transcendental
  functions use `libm`; the others, `hypot` and `dist` included, are
  correctly rounded or exact. Arguments outside a
  function's domain are `DomainError` (`sqrt(-1)`, `log(0)`, `asin(2)`,
  `gamma(0)`), results beyond the finite floats or 64-bit ints `Overflow`.
- `xacro.tokenize(s, sep=',; ', skip_empty=True)`: the pieces of `s`
  between any characters of `sep`, without the empty ones unless
  `skip_empty` is false.
- The 256 MiB an expansion may produce also bound work that builds
  nothing: each list comprehension iteration and each pair of elements
  compared by container equality, ordering, `in` and the lookup of a
  tuple dict key counts 24 bytes, so a comprehension whose filter is always false, or a
  comparison of equal containers that share their elements internally but
  not with each other, ends with `SizeLimit` instead of running for
  hours.
- `xacro:include` with `filename` (evaluated; a relative path is joined,
  as text and without normalising, to the directory of the file being
  expanded, the call site's inside a macro, `.` for `process_str`, whose
  files are read below `base_dir`), glob patterns (`*`, `?`, `[…]`,
  matched per path component, sorted, dotfiles only for a pattern starting
  with `.`, `**` not recursive), `optional` and `ns`. A namespaced include
  defines its properties and macros in a namespace reached as
  `ns.name` in expressions (falling back to the including scope) and as
  `<xacro:ns.macro>` or `xacro:call macro="ns.macro"`, whose body runs in
  the namespace's scope with arguments evaluated in the caller, as ROS 2
  xacro does since #373; `scope="parent"` in a macro skips namespaces. The
  included root's namespace declarations move to the include's parent,
  `Location::files` names the file being expanded, and nested includes
  count toward the 512 levels of content. `xacro.abs_filename(spec)`
  returns a path resolved the same way.
- `xacro:property` with `value`, `default`, `remove`, `scope` and
  `lazy_eval`. Properties are evaluated lazily by default, at first use and
  in the scope that defines them, and keep their value; stored text is
  coerced to an int, float or bool where Python's `int()` or `float()` or
  the words `true` / `True` / `false` / `False` read it (so `1.50` is written
  `1.5`), and `'…'` quotes are removed. A cycle of properties is an error
  naming the chain. Lazy resolutions in progress count at most 160 levels,
  one each plus a quarter per operator enclosing the name resolved.
  `Warning::RedefinedGlobal` reports a property named like one of upstream
  xacro's globals. Comments directly before a property are removed, as
  upstream does.
- `xacro:if` and `xacro:unless`. The condition is evaluated once; a kept
  branch is expanded in the enclosing scope and replaces the element, and a
  dropped branch is removed without anything inside it being evaluated.
  Comments directly before a conditional are removed, as upstream does.
- Macros: `xacro:macro` definitions, calls (`<xacro:NAME>` and
  `xacro:call` with a computed name), parameters with defaults (`x:=1`),
  forwarding (`x:=^`, `x:=^|default`) and blocks (`*b`, `**b`),
  `xacro:insert_block`, and properties without a value as blocks. Arguments
  are evaluated eagerly in the caller and coerced; defaults are evaluated
  in the caller's scope at each call; a body runs in a new scope nested in
  the caller's, and the namespace declarations of the macro element move
  to the call's parent. `Location::macros` names the calls in progress.
  Comments directly before a definition or call are removed, as upstream
  does.
- `xacro:element` (`xacro:name` evaluated; the element keeps its other
  attributes and its children) and `xacro:attribute` (`name` and `value`
  evaluated, setting an attribute of the enclosing element), and a root
  `xacro:targetNamespace`, which, when not empty as written, is evaluated
  and becomes the root's default namespace.
- `xacro.message(…)`, `xacro.warning(…)` and `xacro.print_location()` are
  returned as diagnostics instead of being printed: `Warning::Message`,
  `Warning::UserWarning` followed by `Warning::PrintLocation`, and
  `Warning::PrintLocation`, each carrying the files and macro calls in
  progress; their text is the arguments' text joined by single spaces, and
  each returns an empty string. `xacro.fatal(…)` stops expansion with
  `ExpandError::Fatal`. The keyword argument `print_location` of
  `message`, `warning` and `print_location` adds (or, for `warning`,
  drops) the `Warning::PrintLocation`; `xacro.error` accepts it with no
  effect, its error carrying the location already. Their other keyword
  arguments (`file`, `alt_text`, `color`) are unsupported and any other
  is a type error, where upstream ignores it.
- Lists, tuples and dicts in `${…}`: displays (`[a, b]`, `(a,)`, `()`,
  `{k: v}`; a `}` still ends `${…}`, as upstream, so a dict display
  cannot be written in `${…}`: dicts come from `dict(k=v, …)` and
  `xacro.load_yaml`, and a YAML unit tag's expression can hold a display),
  subscripts with negative indices, slices, `in`, `+` and `*`, comparisons, list
  comprehensions with one `for`, an optional `if` and a target of one or
  several names (bound in a scope of their own, so they do not leak), and
  `len`. Properties and macro arguments keep them as values. They are
  written as Python's `repr` writes them, with `true` / `false` for bools
  and `None` for `None` inside them. Strings have the methods `lower()`,
  `split(sep=None, maxsplit=-1)`, `startswith(prefix)` and
  `rstrip(chars=None)`, and dicts `get(key, default=None)`; every other
  attribute of a string or container is unsupported. Only `dict`,
  `str.split` and the message functions take keyword arguments; any other
  keyword argument is a type error.
- A keyword repeated in `dict(k=v, …)`, or in any call, is a syntax
  error (`ExpressionSyntax`), as in Python. An unhashable key, a
  container used as a condition, an index that is not an int (bools
  included), a zero slice step and `str.split('')` are errors too.
- A list, tuple or dict holds at most 1,048,576 elements
  (`SizeLimit`), and containers nest at most 64 deep
  (`ExpressionTooDeep`); each container built counts its element slots
  against the 256 MiB an expansion may produce.
- `xacro:eval-comments`: after a comment containing it, comments are
  evaluated as text until the next element or text that is not blank, or
  a comment containing `xacro:eval-comments:off`; the marker comments are
  dropped, and each element's children start with evaluation off.
- Expansion is bounded: element content, macro calls, block insertions and
  conditionals nest at most 512 levels; a document holds at most 4,194,304
  nodes; and one expansion produces at most 256 MiB of text and
  diagnostics, so a recursive or exponential document fails instead of
  exhausting the stack or memory. Many sibling properties and conditionals
  cost linear time.
- `${…}` expressions over `None`, bools, 64-bit ints, finite floats and
  strings, with Python's semantics: true division, floor division and
  modulo, right-associative `**`, chained comparisons, `in` on strings,
  `is None`, operand-returning `and` / `or`, and the ternary. The source of
  an expression is evaluated as text first, so `$(…)` splices into it.
  Results that Python would compute differently or not at all are errors:
  integer overflow, non-finite floats, complex powers, bools in arithmetic
  or ordering, `None` reaching the output, and names and constructs
  outside the supported subset. Expressions nest at most 64 levels, where
  each operator of a chain such as `1+1+…+1` counts as one level, so such a
  chain takes at most 65 operands; strings hold at most 16 MiB.
- The `libm` dependency, which makes float `**` and the `math` functions
  independent of the host.
- `$(arg name)`, `$(find package)` and `$(cwd)` substitution.
  `Warning::UnusedArgument` reports arguments that the document neither
  declares with `xacro:arg` nor reads.
- `xacro:arg` with `name` (evaluated) and `default`: the default is
  evaluated as text and stored only when neither the caller nor an
  earlier `xacro:arg` set the argument, so the first definition wins.
  Content inside `xacro:arg`, which upstream drops, is an error. Comments
  directly before it are removed, as upstream does.
- `$(env VAR)` and `$(optenv VAR default…)` (the default being the
  remaining words joined by single spaces) over the variables given to
  `XacroOptions::with_environment`, never the process environment, so the
  output depends only on the document and the options. `$(env)` of a
  variable not given is an error (`UndefinedEnv`), and both are an error
  under `XacroOptions::without_environment` (`EnvironmentNotProvided`).
- Function calls in `${…}`, and the `xacro` module with `xacro.arg(name)`,
  the argument's text as a string. Every `xacro.*` member not listed in
  this section and starred arguments are unsupported; calling anything but
  a function is a type error, and so is the truth value of a module or
  function.
- Malformed XML, document type declarations, non-UTF-8 encoding declarations
  in `process_str` input, `xacro:` attributes on ordinary elements and a
  `xacro:` root element are errors. XML nesting and in-scope namespace
  bindings are limited to 256 each.
- The in-scope tests of the upstream ROS 2 xacro suite and its bazel
  integration tests, ported with their fixtures (BSD-3-Clause) into one test
  crate that re-parses output with an independent parser and asserts error
  variants. All of them pass; the assertions that this crate's deliberate
  differences replace are dropped from the ports, which name each, and
  asserted the other way in crate tests.

### Removed

- The unused `hashbrown` dependency, and `xmltree`, `log`, `env_logger` and
  `similar`.
- `xacro:loop`, which upstream xacro does not have.

[Unreleased]: https://github.com/deniz-hofmeister/xacro/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/deniz-hofmeister/xacro/compare/7949b1b...v0.2.0
