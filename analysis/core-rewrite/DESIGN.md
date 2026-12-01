# Design record: the 0.2.0 rewrite of `xacro`

This record states what the crate implements, how each behaviour relates to
ROS 2 xacro, and why. It describes the code as it is; where it and the code
disagree, the code is right and this file has a bug. It is not shipped (the
Cargo `include` whitelist leaves out `analysis/`).

## Citation keys

- Upstream: ROS 2 xacro, branch `ros2` at commit **da4b384**
  (`https://github.com/ros/xacro`). `I:` = `xacro/__init__.py`,
  `S:` = `xacro/substitution_args.py`, `X:` = `xacro/xmlutils.py`,
  `C:` = `xacro/cli.py`, `T:` = `test/test_xacro.py`,
  `BZ:` = `bazel/integration_test/`; numbers are line numbers.
- `PY:` = CPython 3.12 `Lib/xml/dom/minidom.py` (line numbers not
  re-checked).
- Upstream xacro and CPython are read for behaviour only; nothing is
  transcribed (ruling R11). Every rule below is stated by its observable
  behaviour.
- "Corpus n/m" = n sites in m of 22 public ROS robot-description
  repositories surveyed while planning the rewrite (among them the Franka,
  Clearpath, Husarion and Leo Rover descriptions).
- "UNVERIFIED" marks a claim from reading that was not executed.

## 1. Rulings

The maintainer's rulings of 2026-11-30 are binding on the design.

| Id | Ruling | Consequence |
|---|---|---|
| R0 | The previous code may be thrown away; dependencies are chosen on merit (few, well maintained, each justified) | Runtime: `xml`, `thiserror`, `libm`, `granit-parser`; dev: `roxmltree`. `xmltree`, `log`, `env_logger`, `similar` removed |
| R1 | Non-Goals: "no Python interpreter" and "no ament/rospack package lookup". In scope: a closed Python-expression subset = what upstream's tests need ∪ what the 22-repository corpus uses ∪ the whole `math` module ∪ `xacro.tokenize`; anything else is a specific error. `$(find)` uses caller-supplied absolute package paths | §2.15–§2.17. Only the non-finite `math.inf` and `math.nan` stay out |
| R2 | `xacro.load_yaml` is built on a YAML crate; PyYAML-compatible typing, unit tags and dotted access are written on top | `granit-parser` events plus a hand-written resolver (§2.18) |
| R3 | Duplicate YAML mapping keys are an error | XY8. Known casualty: the Franka FP3 description (`robots/fp3/inertials.yaml`, lines 18-19) |
| R4 | A bool becoming text is written `true`/`false`: `${}` output, `str()`, container repr. Every input spelling is still accepted | XC9, XS1, XS5. `test_yaml_support_key_in_dict` (T:1529-1536) is not ported |
| R5 | Output uses upstream's pretty-print layout (two-space indent, attributes sorted by qualified name, minidom child rules) with **no banner** | XO2, XO3, XO7. The bazel integration tests compare every byte after deleting the four banner lines of the expected files |
| R6 | Own DOM and serializer; `xmltree` removed; parser chosen on merit | `xml` (xml-rs) 1.4 reads; `dom` and `dom::write` are this crate's own |
| R7 | The `libm` crate is approved for host-independent float results | Every transcendental `math` function and float `**` go through `libm` |
| R8 | 0.2.0 breaking API: `process_file(path, &options)`, `process_str(source, base_dir /*absolute*/, &options)` → `Expansion { xml(), into_xml(), diagnostics() }`; `XacroError { location, #[source] error: ExpandError }` with a flat `#[non_exhaustive] ExpandError`; `XacroOptions::without_environment()` / `with_environment(vars)`, `insert_arg`, fallible `insert_package` (absolute paths only) | §3. `location` is a `Box<Location>` (open decision 1) |
| R9 | Five strict deviations: a float `xacro:if`/`unless` condition is an error; a `xacro:`-prefixed macro name is an error; `xacro.error()` aborts; non-whitespace text inside a macro call is an error; a parameter default naming a sibling parameter is an error | CD2, M2, W2, M16, M18. The upstream assertions are dropped from the ports with a header note; crate tests assert the strict behaviour |
| R10 | A differential check against upstream (da4b384) may run outside the repository on upstream's tests and the 22 repositories; only minimised regression tests with code-justified expectations come back | §5 |
| R11 | Reimplement from behaviour; never transcribe upstream xacro or CPython code. The BSD-3-Clause notice stays beside the ported tests and fixtures, which are not shipped | `tests/upstream/LICENSE`, `tests/fixtures/ros_xacro/LICENSE`; Cargo `include` whitelist |
| R12 | One branch, one commit per step, merged to master only when the gate passes and the maintainer has reviewed | — |
| D-A | Idiomatic Rust over upstream quirks; no shipped workarounds; still usable by migrators | Rules R-bug, R-loud below |
| D-B | Follow the `transforms` crate for style where unclear | Module layout, error design, docs, tests |

## 2. Scope table

### 2.0 Legend

Classes:
- **MATCH**: upstream's output or error is reproduced.
- **STRICT**: an error where upstream is lenient, silent or crashes.
- **REDESIGN(i)**: an error where upstream produces output.
- **REDESIGN(ii)**: output different from upstream's.
- **REDESIGN(iii)**: output where upstream fails.
- **OUT**: not implemented; use is a specific error, or the item has no library surface.
- **known gap**: a difference the crate cannot detect; listed again in §6.

Deciding rules: **R-fid** (fidelity, AGENTS priority 3), **R-loud**
(leniency becomes a specific error), **R-bug** (upstream's output for that
input is not sensible, so it is not reproduced), **R-min** (minimal),
**R-det** (determinism), **R-ng** (Non-Goals, no command line or Python
API), and the rulings above. Every STRICT and REDESIGN row has a crate test
asserting its variant or exact output.

### 2.1 Processing model, XML input, namespaces, root

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| P1 | One in-order depth-first pass; definitions affect only later content | I:902-1012; T:487-504 | MATCH | |
| P2 | xacro tags are recognised by the literal qualified prefix `xacro:`; the URI is not checked | I:906, I:924-992 | MATCH | Corpus: 4 distinct URIs, one a typo |
| P3 | Unprefixed `<include>`, `<property>`, `<arg>` pass through | T:661-666, T:1234-1243 | MATCH | |
| P4 | A prefix other than `xacro`, or the default namespace, bound to the URI `xacro` is bound to falls through to the output | I:995-996 | STRICT | `MisboundXacroNamespace`, raised by the reader at the first element where both bindings are in scope, whether or not the prefix is used (the engine drops `xmlns:xacro`, so it could not see the binding later). Fires only when `xacro` itself is bound. A root `xacro:targetNamespace` equal to the xacro URI is the same error. Corpus 0 |
| P5 | An undeclared prefix is an XML error | xml-rs | MATCH | `XmlSyntax` |
| P6 | `xmlns:xacro` is removed from every evaluated element; every other attribute, `xmlns:*` included, becomes `str(eval_text(value))` | I:909-916 | MATCH | |
| P7 | `xacro:*` attributes on ordinary elements are dropped | I:906-907 | STRICT | `UnknownAttribute`. `xacro:targetNamespace` on a non-root element is dropped (T:1327-1330); `xacro:name` is read by `xacro:element` |
| P8 | An unknown `xacro:NAME` element is an unknown macro | I:791-792; T:461-465 | MATCH | `UndefinedMacro { name }`, name without the prefix |
| P9 | CDATA, processing instructions and prolog/epilog comments are kept and never evaluated | I:998-1010, I:1065 | MATCH | Corpus 0 CDATA, 0 PI |
| P10 | DOCTYPE | PY:1349-1360 | STRICT | `DoctypeNotSupported`: xml-rs expands attribute entities wrongly and empties external entities, so any DOCTYPE is rejected before use. Corpus 0 |
| P11 | Several root elements, text outside the root | expat | MATCH | `XmlSyntax` |
| P12 | Attribute-value normalisation (literal TAB/CR/LF become spaces; character references kept) | XML 1.0 §3.3.3 | MATCH | |
| P13 | Input encoding | expat | Files: MATCH. `process_str`: STRICT | Files are decoded per their declaration by xml-rs. `process_str` input is already Unicode, so a declaration naming any encoding but UTF-8 (ASCII case-insensitive) is `UnsupportedEncoding`; the reader is told to ignore the declaration so that it does not re-decode |
| P14 | Duplicate `xmlns`/`xmlns:p` on one element: expat rejects (UNVERIFIED) | — | known gap | xml-rs keeps the first value and does not expose raw declarations. Corpus 0 |
| P15 | A redundant re-declaration of an in-scope binding on a child is written by minidom | — | REDESIGN(ii) | xml-rs reports in-scope bindings, so declarations are rebuilt as the bindings that differ from the parent's. Same XML meaning. Corpus 0 |
| P16 | Unbounded XML depth and namespace bindings | — | STRICT | `XmlTooDeep` (256), `XmlNamespaceLimit` (256 in-scope bindings) |
| P17 | `xmlns=""` on an element whose parent has no default namespace | — | known gap | xml-rs reports in-scope bindings only, so it is indistinguishable from no declaration and is not kept. Below a root `xacro:targetNamespace` (or included below a default namespace) the element then joins that namespace, where upstream keeps it in none. Corpus 0 files with `xmlns=""`, 0 with `targetNamespace` |
| RT1 | The root element is never dispatched; a root `<xacro:foo>` is written | I:1065 | STRICT | `XacroRoot`; also for an included file's root. Corpus 0 |
| RT2 | Root attributes are evaluated before the children | I:905-910 | MATCH | Corpus 9/4 |
| RT3 | A root `xacro:targetNamespace` becomes the root's `xmlns` before the root is evaluated | I:1060-1063; T:1322-1325 | MATCH; STRICT on conflict | A target that is not empty as written is evaluated like any attribute, after the root's other attributes, then applied. An equal existing `xmlns` is kept once; a different one, also when the target evaluates to empty, is `NamespaceConflict` |
| RT4 | An empty (as written) `xacro:targetNamespace` does nothing | I:1060-1063 | MATCH | |
| RT5 | Module-global state (file stack, macro stack, argument dict, a shared mutable default mapping) | I:50-67, I:1050, I:1178 | MATCH (cleaner model) | All state is per expansion; options are borrowed immutably, so arguments never leak from one expansion into the next (R-bug) |

### 2.2 Properties and symbols

Evaluated attributes: property `name` (typed), `remove`, `lazy_eval`;
include `filename`, `ns` (typed); arg `name`, `default`; `xacro:call`
`macro`; if/unless `value`; `xacro:element` `xacro:name`; `xacro:attribute`
`name`, `value`; a non-empty root `xacro:targetNamespace`. Literal: macro
`name`, `params` (parsed; defaults evaluated per call), `insert_block`
`name`, property `scope`, include `optional`.

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| S1 | Properties are lazy by default: evaluated at first use in the owning table, the result kept | I:346-363, I:371-386; T:897-906 | MATCH | |
| S2 | Every stored string is coerced (§2.12) | I:327-344 | see XC | |
| S3 | A lazy cycle is an error carrying the chain | I:349-352; T:908-918 | MATCH | `CircularProperty { chain }`, e.g. `["a2", "a", "a2"]`, built while the error unwinds |
| S4 | The property name is evaluated; a non-`str` result crashes | I:638 | STRICT | `InvalidPropertyName` |
| S5 | `is_valid_name`: a Python identifier that is not a keyword | I:553-569; T:309-320 | MATCH for ASCII; STRICT for non-ASCII | ASCII identifiers only (NFKC rules are Python-specific). Corpus 0 non-ASCII |
| S6 | Names starting with `__` are rejected; `value`, `default` and `remove` exclude each other | I:641-645; T:431-436, T:1697-1710 | MATCH | `InvalidPropertyName`, `ConflictingPropertyAttributes`; `remove` counts only when it evaluates true, and an empty `remove` or `lazy_eval` counts as absent (upstream `or`) |
| S7 | `remove` deletes the key from every table up to the root | I:391-396, I:647-650 | REDESIGN(i)/(ii) | R-bug: deletes from the current table only; a name the current table lacks is `CannotRemove` |
| S8 | `remove` of an undefined name silently defines the block `**name` | I:647, I:661-663 | REDESIGN(i) | R-bug: `CannotRemove` |
| S9 | `remove` of a global only warns | I:397-398 | STRICT | `CannotRemove` |
| S9a | A true `remove` with `scope` (any value) or a non-empty `lazy_eval` ignores them | I:647-650 | STRICT | `ConflictingPropertyAttributes` |
| S10 | `default` applies only when the name is undefined in the whole chain, globals included | I:652-659, I:400-402; T:1608-1624 | MATCH | Corpus 14/5 (include guards) |
| S10a | `default` on a name in upstream's global set is silently ignored | I:652-659 | STRICT | `ShadowedGlobal { name }`, so an upstream global outside the subset cannot diverge silently. Corpus 0 |
| S11 | `default` with `scope` warns but applies the scope | I:653-654 | STRICT | `ConflictingPropertyAttributes` for any `scope` attribute, `local` included, as upstream warns for any |
| S12 | A property with neither `value` nor `default` is the block `**name` (unevaluated children) | I:661-663; T:631-644 | MATCH | |
| S13 | Children of a property with `value` are ignored | I:661 | STRICT | `UnexpectedContent` for any child but comments and whitespace-only text. Corpus 0 |
| S14 | `lazy_eval` is evaluated; empty means true | I:668; T:920-925 | MATCH | Corpus 160/3 |
| S15 | `scope="global"`/`"parent"` (literal) force eager evaluation; `parent` from a macro scope skips namespace tables | I:670-690; T:538-555, T:1465-1482 | MATCH | Corpus `parent` 194/2 |
| S16 | An unknown `scope` silently means local | I:684-685 | STRICT | `InvalidScope` |
| S17 | `scope="parent"` at the top level | I:674-690 | STRICT | `NoParentScope` |
| S18 | `xacro:if`/`unless` create no scope | I:979-990; T:1608-1624 | MATCH | |
| S19 | An explicit true `lazy_eval` with `scope` is silently overridden | I:672, I:676 | STRICT | `ConflictingPropertyAttributes` with `parent` or `global` |
| S20 | Redefining an upstream global warns (also for macro parameters, on every call) | I:372-374, I:804, I:832; T:1283-1288, T:1400-1407 | MATCH | `Warning::RedefinedGlobal`, returned, not printed |
| S21 | Dotted access on a namespace is shadowed by its table's own attributes (`ns.items`, `ns.parent`, …) | I:418-427 | STRICT | `ShadowedAttribute`, for the dict methods and the table's own `depth`, `parent`, `recursive`, `root`, `top`, `unevaluated`, `_eval_literal`, `_resolve_` and `_setitem`. Comparing a namespace, its truth value, its text and its boolean reading are errors. Corpus 0 |
| S22 | `ns=` writes into both tables, so a namespace collides with a property or macro of the same name, silently, in either order; a macro and a property never collide | I:514-515 | STRICT for namespace collisions only | `NameCollision`. A macro and a property sharing a name stay MATCH (corpus: Clearpath macro and property `mesh`) |

### 2.3 Macros

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| M1 | The macro name is literal; `call` and names containing `.` are rejected | I:604-608; T:448-453 | MATCH | `InvalidMacroName` |
| M2 | A `xacro:` prefix on a macro name is stripped with a warning | I:609-611; T:1273-1281 | STRICT | R9: `InvalidMacroName`; T:1273-1281 not ported |
| M3 | Empty and built-in names (`if`, `property`, `include`, `arg`, `macro`, `insert_block`, `element`, `attribute`, `unless`) are accepted but unreachable as tags | I:604-628 vs I:924-991 | STRICT | `InvalidMacroName` |
| M4 | Redefinition replaces; a macro defined in a body is local to that expansion | I:614-629; T:487-504, T:698-717 | MATCH | |
| M5 | Parameter grammar: `name`, `name=default`, `name:=default`, `name:=^`, `name:=^\|default`, quoted defaults, `${…}`/`$(…)` defaults, `*block`, `**block` | I:572-597; T:346-363 | MATCH, with the STRICT details below | `^\|` with an empty default forwards only; `^` followed by other text forwards with that text as the default (`x:=^abc` is `x:=^\|abc`), as upstream reads it. A quoted piece of a default ends at its first matching quote, so a default containing its own quote (`p:='''`, `p:='it's'`) is `InvalidParameterName`, where upstream's backtracking pattern reads `'` and `it's`; an unterminated quote, `${` or `$(` is `InvalidParameterName` too. Whitespace around `:=` separates (`a := 1` is invalid), where upstream allows it |
| M6 | `x:=` with an empty default silently means "required" | I:591-592, I:830-831 | STRICT | `EmptyDefault` at definition; `x:=^` stays MATCH |
| M7 | Whitespace-only `params` raises IndexError | I:596-597 | REDESIGN(iii) | R-bug: no parameters |
| M8 | Duplicate parameter names are accepted | I:620-626 | STRICT | `DuplicateParameter`, also for `*x` with `**x`; a block and a value parameter may share a name |
| M9 | A default on a block parameter is ignored | I:826-827 | STRICT | `BlockParameterDefault` |
| M10 | Parameter names are not validated | I:620-626 | STRICT | `InvalidParameterName` (names after `*`/`**` included must satisfy S5) |
| M11 | The grammar's `.` does not cross `\n`, so parameters after a `&#10;` are silently dropped | I:573, I:593 | REDESIGN(ii) | R-bug: any XML whitespace separates parameters |
| M12 | A call attribute that is not a remaining parameter is an error (`xmlns:*`, `xacro:*` included) | I:800-803 | MATCH | `UnknownParameter` |
| M13 | Call arguments are evaluated eagerly in the caller, coerced, stored non-lazy | I:804; T:620-629 | MATCH | |
| M14 | Call children are expanded in the caller before binding | I:808; T:506-516 | MATCH | |
| M15 | `xacro:property`/`macro`/`arg` as direct children of a call are defined in the caller | I:808 | STRICT | `UnexpectedContent`; `xacro:include` children stay MATCH |
| M16 | Non-element call children are discarded | I:811-821; T:849-866 | Comments: MATCH. Non-whitespace text, CDATA, PIs: STRICT | R9: `UnexpectedContent`; T:849-866 not ported |
| M17 | Blocks bind in declaration order; too few and unused blocks are errors | I:811-821; T:601-618 | MATCH | `NotEnoughBlocks`, `UnusedBlock` |
| M18 | Defaults are evaluated in the caller's scope and cannot see sibling parameters | I:733-742, I:832; T:1290-1298, T:1593-1606 | MATCH for the caller scope; STRICT for a default naming a sibling | R9: `SiblingDefault`, checked when the default is used, on the identifiers of each `${…}` the default evaluates, read after `$(…)` is substituted (so `${a + $(arg n)}`, `$(arg ${a})` and `${$(arg n)}` with `n` = `a` are caught); keyword-argument names are skipped; the expressions of properties the default resolves are not checked. T:1290-1298 not ported |
| M19 | `^` forwards via a whole-chain lookup, globals included, falls back to the default, else errors | I:736-742; T:1301-1310 | MATCH; STRICT for an upstream global | `UndefinedForward`; forwarding an upstream global that no table defines is `ShadowedGlobal`, with or without a default. Corpus 23/5 |
| M20 | Dynamic scoping: the body runs in a new table whose parent is the caller's table; macro lookup uses the caller's chain | I:768-769, I:797-798 | MATCH | A call's argument table is freed when it returns |
| M21 | `<xacro:ns.m>`: the body runs in a table whose parent is the namespace's table; arguments are evaluated in the caller (#373) | I:770-775, I:788; T:1424-1436 | MATCH | Corpus 57/2 |
| M22 | A namespace segment that is not a namespace raises TypeError | I:762-765 | STRICT | `UndefinedMacro` |
| M23 | The body clone is the `xacro:macro` element, so its `name`/`params` are re-evaluated at every call | I:838 → I:905-910 | REDESIGN(iii) | R-bug: never evaluated; only the macro element's `xmlns:*` are lifted (M24). Corpus 18/5 `params` with `${}`/`$()`, all of which succeed upstream: no output change |
| M24 | `xmlns:*` of the macro element are lifted to the call's parent | I:843 | MATCH | Conflicts per I12. `xacro:macro` accepts `xmlns:*` |
| M25 | Unbounded recursion ends in RecursionError | I:1155-1166 | STRICT | `RecursionLimit` (512 levels, §4). Corpus needs about 26 |
| M26 | `xacro:call`: `macro` required and non-empty; `str(eval)`; other attributes are parameters | I:745-756; T:438-459 | MATCH | Empty `macro` is `MissingAttribute`. Corpus 11/1 |
| M27 | `xacro:call` evaluating to `call`, a built-in tag name or a name no macro can have | I:746-755 | STRICT | `InvalidMacroName` for empty, reserved and `xacro:`-prefixed names and for a dotted name with an invalid part; a dotted name whose parts are all valid reaches a namespace |
| M28 | Location of a call | I:780-848 | REDESIGN(ii) for diagnostics | The call's frame is pushed after its arguments, blocks and defaults are bound, so an error or diagnostic raised while they are evaluated names only the calls outside it; upstream pushes the frame first. An error leaves the macro stack as it was, so `Location::macros` names the calls in progress |

### 2.4 `insert_block`

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| B1 | The name is literal; lookup over the whole chain | I:925-936 | MATCH | Attributes other than `name` (namespace declarations included) and content are errors |
| B2 | `**name` anywhere in the chain beats a nearer `*name` | I:927-934 | REDESIGN(i) | R-loud: `AmbiguousBlock` when both are visible. Corpus 0 |
| B3 | Call-site blocks are evaluated twice (in the caller, then after cloning) | I:808, I:939-941 | REDESIGN(ii) | R-bug: evaluated once and inserted as they are; differs only when the first result still contains `${`, `$(` or `$$`. Corpus 0 |
| B4 | Property blocks are evaluated only at insertion, in the inserting scope | T:631-644 | MATCH | |
| B5 | Undefined block | I:935-936 | MATCH | `UndefinedBlock` |
| B6 | Namespace declarations that macro calls inside a kept conditional lift, and those of a `**` block's element, are lost (content-only replacement) | I:986-990, I:939-941 | REDESIGN(ii) | Lifted to the parent, with `NamespaceConflict` on a different binding in scope there. Upstream writes the content with the prefix unbound |

### 2.5 Includes

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| I1 | `filename` is evaluated; a relative path joins the directory of the file being expanded (the call site inside macros); string input's base is `.` | I:69-78, I:472; T:1438-1448 | MATCH | Text as is, no normalisation; no `./` is prefixed when that file's path has no directory part (`os.path.join('', spec)`) |
| I1a | Opened as `join(root_dir, path)`, `root_dir` = working directory | I:1027 | MATCH (cleaner model) | `process_str`: `base_dir.join(path)`; `process_file`: the path as given |
| I2 | `[`, `*` or `?` in the spec triggers `sorted(glob.glob)`: dotfiles skipped, `**` not recursive, codepoint order | I:479-481; T:650-654 | MATCH; REDESIGN(ii) for wildcards in the directory | Wildcards are looked for in the evaluated `filename` text only, never in the including file's directory, which upstream also reads as a pattern. A pattern ending in `/` matches directories only. Listing errors other than not-found or not-a-directory are `Io` |
| I3 | A glob with no match warns and includes nothing | I:482-483 | STRICT | `GlobNoMatch` unless `optional` |
| I4 | `optional` is read literally as a boolean | I:522 | MATCH | |
| I5 | `optional` swallows any IOError-caused failure during the include (nested includes, YAML), keeping partial definitions | I:530-546 | REDESIGN(i) | R-bug: only not-found when opening the include's own resolved file is swallowed |
| I6 | `optional` also swallows permission-denied and is-a-directory | I:539-544 | STRICT | `Io` propagates |
| I7 | Element children of an include warn and are dropped; text children silently | I:524-527 | STRICT | `UnexpectedContent` (comments allowed). Attributes other than `filename`, `ns`, `optional`, `xmlns:*` included, are `UnknownAttribute` (corpus: 0 of 499 includes) |
| I8 | `ns` is evaluated and typed, not validated; it creates namespace tables | I:511-515; T:683-696 | MATCH; STRICT unless a `str` that is a valid name (S5) | `InvalidNamespaceName`; an empty `ns=""` as written means no namespace. Corpus 28/2 |
| I9 | Namespace/macro/property collisions | I:514-515 | STRICT | = S22 |
| I10 | Included root attributes are evaluated, then the root tag and its non-`xmlns` attributes dropped; content outside the root dropped | I:536, I:538, I:494-505 | MATCH | An included root named `xacro:…` is `XacroRoot` |
| I11 | `xmlns:*` of the included root are lifted to the include's parent | I:538; T:1355-1363 | MATCH | |
| I12 | An inconsistent `xmlns:*` redefinition warns and keeps the old value | I:499-503 | STRICT | `NamespaceConflict`, checked against the binding in scope (the target or its nearest ancestor being expanded), where upstream compares with the direct parent only |
| I13 | A missing non-optional file is an error; a malformed include is never swallowed | I:1027-1031; T:656-659, T:1127-1131 | MATCH | `Io { kind: NotFound }`. A file is pushed on `Location::files` once read and popped after a successful expansion, so an error inside it (a malformed include included) is located in it; `Io` precedes the push |
| I14 | Include recursion is unbounded | — | STRICT | `RecursionLimit`: each included file counts one of the 512 content levels |

### 2.6 Args

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| A1 | `default` is required | I:954 | MATCH | `MissingAttribute` |
| A2 | The name is `str(eval_text)` (dynamic names) | I:955; T:1113-1125 | MATCH | Since da4b384 (`5dccc59`); not in the 2.1.1 release |
| A3 | The first definition wins; caller values win; later conflicting defaults are ignored silently | I:956-957; T:1081-1094 | MATCH | Corpus: 26 names in 8 repositories conflict |
| A4 | The default is evaluated only when the name is unset, and stored as `str` | I:956-957; T:1259-1271 | MATCH | |
| A5 | `$(arg x)` with no declaration and no caller value is an error | T:1096-1101 | MATCH | `UndefinedArg` |
| A6 | Caller values that nothing declares or reads are ignored | I:1050 | STRICT (warning) | Output identical; one `Warning::UnusedArgument` per caller argument neither declared by a `xacro:arg` nor read, in name order, after expansion |
| A7 | The caller's mapping is mutated; a shared default mapping | I:1050, I:1178 | MATCH (cleaner model) | Options are borrowed immutably |
| A8 | Content of `xacro:arg` is dropped | I:954-957 | STRICT | `UnexpectedContent` for element, CDATA, PI or non-whitespace text children. `xmlns:*` on it is accepted (it has no content a declaration could bind) |
| A9 | Command-line quirks (`foo:=` dropped, `_x:=` ignored) | C:68-91 | OUT | R-ng; arguments are taken as given |

### 2.7 Conditionals

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| CD1 | `str`: `true/True/false/False`, else `bool(int(s))`; a typed `bool` as it is | I:863-872; T:719-731, T:773-784 | MATCH | Leading zeros per XC3 |
| CD2 | A typed non-bool: `bool(v)` | I:870-872; T:735-771 | int: MATCH. Float (finite included), None, containers, namespaces, functions: STRICT | R9 for floats: `NotBoolean`; T:759-771 not ported |
| CD3 | A false branch is never evaluated; a kept branch replaces the element | I:986-990 | MATCH | |
| CD4 | A kept branch re-evaluates `value` | I:987 | MATCH (cleaner model) | Evaluated once; output identical |
| CD5 | `xmlns:*` on `xacro:if`/`unless` is exempt from the attribute check | I:280 | STRICT | `UnknownAttribute`: the kept children replace the element, so a declaration on it would be lost and a child using its prefix written unbound (upstream does, UNVERIFIED: read, not executed). Corpus 0 of 860 sites. Open decision 4 |

### 2.8 `xacro:element`, `xacro:attribute`

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| E1 | `xacro:element` renames and re-dispatches | I:962-969; T:467-474 | MATCH | |
| E2 | The name is typed, not validated; only falsy names error | I:963-968 | STRICT | `InvalidXmlName` unless a `str` forming a QName whose prefix is bound in scope (or absent), or a `xacro:` name, which dispatches as that tag. For `xacro:attribute` the prefix must be `xml` or bound in scope, never `xacro` or `xmlns`, and an unprefixed `xmlns` is rejected too (a computed declaration would rebind names already read). A non-`str` name's `InvalidXmlName.name` is its text, or its type name when it has none |
| E3 | Extra attributes on `xacro:attribute` are ignored | I:972 | STRICT | `UnknownAttribute`; content inside it is `UnexpectedContent` |
| E4 | A typed `xacro:attribute` value is not stringified (3.12: `""` when falsy, a crash when truthy) | I:976, PY:296-301 | REDESIGN(ii) | R-bug: `str()` as everywhere |
| E5 | An existing attribute is overwritten silently | I:976 | STRICT | `DuplicateAttribute` |
| E6 | On a transparent wrapper (if/unless, macro body, included root, `**` block element, macro-call element, property block) the attribute is lost | I:808, I:976 | STRICT | `AttributeOnWrapper`. On the element of a `**` block, any attribute but a namespace declaration is the same error, static ones included, since they are lost the same way |

### 2.9 Comments

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| K1 | Comments directly before a property, macro, include, arg, if/unless tag or macro call are removed; a blank line or other content stops the removal; a marker text node `"\n\n"` placed before the tag's next sibling stops later removals | I:878-899; T:869-884 | MATCH | Implemented in linear time: the siblings before a tag are the end of its parent's list, so removal walks back from the end. The marker is placed only where the walk stops at a sibling, or at the start of the children right after stepping over a text node; not when the tag is the first child or the removed comments reach the first child (upstream's loop ends without placing it there) |
| K2 | `xacro:eval-comments` / `xacro:eval-comments:off` state machine per sibling loop | I:919-1010; T:1365-1385 | MATCH | Blank text, which keeps evaluation on, is what Python's `str.strip()` empties: Unicode whitespace plus `\x1c`–`\x1f` |
| K3 | An evaluated comment containing `--` fails when written; one ending in `-` is written `--->` | PY:1204-1207 | STRICT | `InvalidComment`, raised when the comment is evaluated, so also for a comment a later xacro tag removes |

### 2.10 Diagnostics

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| W1 | Unknown attributes on xacro tags only warn | I:269-285 | STRICT | `UnknownAttribute`. `xmlns:*` (exempt upstream, I:280) is accepted on `xacro:property`, `xacro:macro` (lifted, M24) and `xacro:arg`, and kept on `xacro:element`; it is rejected on `xacro:if`, `xacro:unless`, `xacro:include`, `xacro:insert_block` and `xacro:attribute`, and is an unknown parameter of a call (M12). Corpus 0 |
| W2 | `xacro.error()` prints and continues | I:219-233; T:1332-1339 | STRICT | R9: `UserError` aborts; the `error` iteration of T:1332-1339 not ported |
| W3 | `xacro.message()`/`warning()` print and return `''` | I:219-227; T:1332-1339 | MATCH | `Warning::Message`, `Warning::UserWarning` (followed by `Warning::PrintLocation`). `message`, `warning` and `error` need at least one argument, `print_location` none, `fatal` any number; a wrong count is `TypeMismatch`. An argument without text (`None`, a module, a namespace) is `NotStringifiable`, where upstream prints `None` |
| W4 | `xacro.print_location()` prints the location | I:1090-1103; T:1387-1398 | MATCH | `Warning::PrintLocation`, whose diagnostic carries the `Location` |
| W5 | Deprecated bare globals warn on each call | I:169-174, I:200-205 | bare `load_yaml`: MATCH (`Warning::DeprecatedCall`). Bare `sorted`, `range`, `abs_filename`, `dotify`: OUT | Corpus: bare `load_yaml` 2/1; the others 0 |

### 2.11 Lexer and `eval_text`

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XL1 | Expression token `${` + no `}` + `}`; `${{}}` lexes, then fails to parse | I:694, I:240; T:1690-1695 | MATCH | `ExpressionSyntax`. So a dict display or comprehension with braces cannot be written in `${…}` |
| XL2 | Extension token `$(` + no `)` + `)` | I:695 | MATCH | |
| XL3 | Two or more `$` followed by `{` or `(` drop exactly one `$` | I:693, I:723-724; T:578-581 | MATCH | |
| XL4 | Text tokens; anything else (`a$$b`, trailing `$$`, `a${`, `$(b`) is invalid | I:457-463, I:696; T:583-585, T:1690-1695 | MATCH | `InvalidExpression`, carrying the whole text evaluated |
| XL5 | One token gives a typed value; several are joined with `str()` | I:725-730 | MATCH | |
| XL6 | The source inside `${…}` is itself run through `eval_text` first (so `$(…)` results splice in as source text) | I:703; T:1312-1315 | MATCH | Corpus 24/3 |
| XL7 | The text inside `$(…)` is run through `eval_text` before substitution | I:710; T:1317-1320 | MATCH | Corpus 19/5 |
| XL8 | Surrounding whitespace of an expression is ignored | I:240; T:886-895 | MATCH | |
| XL9 | `#` comments and non-ASCII characters outside strings in an expression | Python | STRICT | `UnsupportedConstruct`; a reserved `__` name anywhere before the first syntax error wins |

### 2.12 Literal coercion (property store, lazy result, macro argument, default and forward)

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XC1 | `'x'` (length ≥ 2) → `x`, no unescaping | I:331-332; T:524-528 | MATCH | Corpus 195/10 |
| XC2 | Contains `_` → stays `str` | I:337-338; T:1222-1232 | MATCH | |
| XC3 | Python `int()`: sign, ASCII whitespace (with `\x1c`–`\x1f`), leading zeros | I:339 | MATCH for sign and whitespace. STRICT for leading zeros (`007`, `00`, `00.5`) | `AmbiguousLiteral`: Python's `int()` reads `007` as 7 while a Python literal rejects it; the rule covers `00` and `00.5` too, which both read alike, as a precaution |
| XC4 | Unicode digits or whitespace | I:339-340 | STRICT | `AmbiguousLiteral` |
| XC5 | Integers beyond i64 | Python bigint | STRICT | `UnrepresentableLiteral` |
| XC6 | `float()` re-spells (`"1.50"`→`1.5`, `"1e3"`→`1000.0`, `"0.000041"`→`4.1e-05`) | I:340 | MATCH | Corpus 189/12 |
| XC7 | `nan`, `inf`, `Infinity`, `1e400` → non-finite | I:340 | STRICT | `UnrepresentableLiteral` |
| XC8 | `true/True/false/False` → bool | I:341 | MATCH | |
| XC9 | A coerced bool is written `True`/`False` | I:909 | REDESIGN(ii) | R4: `true`/`false`. Corpus 51/9 |
| XC10 | A `str` *result* is coerced too | I:354, I:804, I:832; T:1245-1271 | MATCH | |
| XC11 | `"None"` stays `str` | I:327-344 | MATCH | |

### 2.13 Boolean values

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XB1 | `str`: the four words, else `bool(int(s))`; `"1.0"`, `"yes"`, `""` are errors | I:851-875 | MATCH | `NotBoolean` |
| XB2 | Non-`str` | I:870-872 | = CD2 | |
| XB3 | The same rule decides `optional`, `remove`, `lazy_eval` | I:522, I:643, I:668 | MATCH | |

### 2.14 Text of a value

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XS1 | `int` decimal; `bool` `True`/`False` | I:909 | int: MATCH; bool: REDESIGN(ii) | R4 |
| XS2 | `float` as CPython's `repr` | I:909 | MATCH | Shortest round-tripping digits, ties to even, scientific iff the decimal exponent is ≤ −4 or > 16 |
| XS3 | A non-finite float reaches text | I:909 | STRICT, at the producing operation | Floats are always finite: any literal, operation or function producing a non-finite float is `Overflow`, `DomainError` or `UnrepresentableLiteral` there |
| XS4 | `None` → `None` | I:909 | STRICT | `NotStringifiable`; inside a container repr it is `None` |
| XS5 | list/tuple/dict repr | I:909; T:1210-1220 | MATCH; bools lowercase | R4 |
| XS6 | Functions, namespaces, methods, modules → `<… at 0x…>` | I:909 | STRICT | `NotStringifiable` (R-det) |
| XS7 | = E4 | | REDESIGN(ii) | |
| XS8 | A `str` repr escapes Unicode non-printables (Cf, Co, Cn, Zs other than space, Zl, Zp, Cc) | CPython `str.isprintable` | MATCH for Cc and White_Space characters; REDESIGN(ii) for Cf, Co, Cn, written as they are | R-min: no Unicode category tables. Corpus 0 |

### 2.15 Arithmetic and the evaluator

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XA1 | `/` is true division | T:980-993 | MATCH | Corpus 135/6 int/int |
| XA2 | `//`, `%` floor toward −∞; float `%` takes the divisor's sign | Python | MATCH | Operator families completed (open decision 2) |
| XA3 | `**`: int ** non-negative int stays int; right-associative; `-2**2 = -4`; a negative base with a fractional exponent → complex | Python | MATCH; complex STRICT | `DomainError` |
| XA4 | Division by zero, domain errors, `**` overflow raise | T:995-1000 | MATCH | `DivisionByZero`, `DomainError`, `Overflow` |
| XA5 | Unbounded ints | Python | STRICT | Checked i64 → `Overflow` |
| XA6 | `round(x)` half-even → int; `round(x, n)` → float | Python | MATCH; negative `n` OUT | `UnsupportedConstruct` for negative `n`; `n` is capped at 324, beyond which the result is `x`. Corpus 8/1 one-argument |
| XA7 | `and`/`or` return an operand; `not` returns bool; comparisons chain; the ternary is lazy | Python | MATCH | |
| XA8 | `radians(x) = x * (π/180)`, `degrees(x) = x * (180/π)` | CPython `mathmodule.c` | MATCH | Exact; no `libm` |
| XA9 | `sum()` and version-dependent members | Python | OUT | `UnsupportedConstruct` |
| XA10 | `%`-formatting, `str.format`, f-strings | Python | OUT | Corpus 0 |
| XA11 | `str.rstrip(chars)` strips a character set | Python | MATCH | Corpus: Husarion `camera_mount.urdf.xacro` |
| XA12 | Transcendental functions and float `**` use the platform C library (CPython) | CPython | REDESIGN(ii) | R7: the `libm` crate. Against CPython on glibc (7500 random calls): the exactly defined operations (arithmetic, `sqrt`, `hypot`, `fmod`, `round`, `radians`, `degrees`) agree in every case; `sin` differs in the last digit for 4% of inputs, `cos` 2%, `tan` 4%, `atan2` 15%, `exp` 7%, `log` 8%, `pow`/`**` about 10%, `sinh`, `tanh`, `cbrt`, `gamma`, `lgamma` far more. `x**2` equals the correctly rounded `x*x`. `libm` 0.2.16's `exp(1)` is `2.7182818284590455`, one ulp above glibc's correctly rounded result; tests pin selected results bit for bit |
| XA12a | `fsum`, `sumprod`, `hypot`, `dist` | CPython | REDESIGN(ii) | `fsum`, `sumprod` and n-ary `hypot` sum in exact fixed point, so no intermediate overflow (`fsum([1e308, 1e308, -1e308])` is `1e308`, where CPython raises `OverflowError`); an exactly zero sum is `0.0`. `hypot` and `dist` are correctly rounded; CPython's are faithful and usually correctly rounded, so rare last-digit differences remain. `sumprod` of ints and bools only is an int |
| XA13 | Float `+ - * /` overflow to inf silently | Python | STRICT | `Overflow` |
| XA14 | Bools take part in arithmetic and ordering as 0/1 | Python | STRICT | `TypeMismatch`; `==`/`!=` between a bool and a number stay MATCH |
| XA15 | A dict display with a repeated key keeps the last value | Python | STRICT | `DuplicateKey`. Reachable from a document only in a YAML unit tag's expression (XL1); `dict(k=v)` cannot repeat a keyword (`ExpressionSyntax`, as Python) |
| XA16 | Containers, subscripts, methods | Python | MATCH with STRICT edges | `==`/`!=` with a method operand, at any depth, is `TypeMismatch`, as for a namespace. `str.rstrip`, `str.startswith` and `dict.get` take positional arguments only; `startswith`'s start and end are `UnsupportedConstruct`; `str.split('')` and a zero slice step are `DomainError`. Containers nest at most 64 deep (`ExpressionTooDeep`) |

### 2.16 Substitution `$()`

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XD1 | `$(arg N)`: exactly one argument; the text is split on any whitespace | S:166-182, S:335 | MATCH | Since da4b384 (`38726b3`); the 2.1.1 release splits on spaces only. Corpus 1,933/20 |
| XD2 | `$(find P)` via ament | S:139-155 | MATCH on text; lookup OUT | R1: caller-supplied absolute paths, written as given; `UndefinedPackage` |
| XD3 | `$(env V)` reads `os.environ` | S:57-82 | MATCH semantics, options-sourced | `EnvironmentNotProvided` without `with_environment`; `UndefinedEnv` for a missing variable |
| XD4 | `$(optenv V def…)`: the default is the remaining words joined by one space | S:99-110 | MATCH, options-sourced | Corpus 15/1 |
| XD5 | `$(cwd)` (exact text) → `abspath(root_dir)` | I:297-300 | MATCH | `process_str`: `base_dir`, lexically normalised; `process_file`: `CwdUnavailable` |
| XD6 | `$(dirname)` always fails in xacro (no file name in context) | S:113-136 | MATCH (error) | `UnsupportedSubstitution` |
| XD7 | `$(eval …)` with unrestricted builtins | S:264-288 | STRICT | `UnsupportedSubstitution`. Corpus 0 |
| XD8 | `$(anon …)` / an unknown command | S:332-338 | MATCH | `UnknownSubstitution` |
| XD9 | An empty `$()` is written as it is | S:352-401 | STRICT | `InvalidSubstitution` |
| XD10 | A second pass resolves `$(find)` inside substituted values; others stay as they are | S:313-327 | STRICT | `InvalidSubstitution` when an evaluated `$()` body contains `$`, `(` or `)`, or a substituted value contains `$(` |
| XD11 | Arity errors | S:152-154, S:173-178 | MATCH | `InvalidSubstitution` |

### 2.17 Globals and `xacro.*`

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XG1 | Bare `list dict map len str float int bool True False min max round` | I:202 | `dict len str float int round`: MATCH. `list bool map min max`: OUT | R1 (used by neither the tests nor the corpus): `UnsupportedConstruct`. `int`/`float` of text outside the ASCII grammar is `TypeMismatch` (Python's ValueError), an int beyond i64 `Overflow`, `int(x, base)` `UnsupportedConstruct`; `str()`, `int()`, `float()` are `''`, `0`, `0.0`; `str(None)` is `NotStringifiable`. Keyword arguments only where CPython has keyword-only ones (`isclose`, `nextafter`, `prod`) and for `xacro.tokenize` |
| XG2 | Deprecated bare `sorted range load_yaml abs_filename dotify` | I:200-205, I:215-216 | = W5 | |
| XG3 | All of `math.*`, also bare | I:212 | MATCH for every member but `inf`, `nan` | R1, R7; `inf`/`nan` OUT (XS3). Other `math.*` names are `UnsupportedConstruct` |
| XG4 | `python.*`: 35 builtins | I:205, I:207-209 | `python.str`, `python.int`, `python.ord`: MATCH; the rest OUT | R1 (corpus: Clearpath `common.urdf.xacro`) |
| XG5 | Names starting with `__` are rejected among the top-level `co_names` only | I:239-243; T:824-840 | STRICT | `DunderName` for any identifier starting with `__`, at any depth |
| XG6 | `__builtins__={}` in the scope | I:244 | MATCH (cleaner model) | No builtins beyond §2.15–§2.17 |
| XG7 | `xacro.arg(n)` returns the raw `str` | I:217; T:1108-1111 | MATCH | Marks the argument used; a wrong argument count or type is `TypeMismatch` |
| XG8 | `xacro.fatal` raises | I:229-230 | MATCH | `Fatal { message }` |
| XG9 | `xacro.tokenize(s, sep=',; ', skip_empty=True)`: `sep` is pasted into a regular-expression character class | I:154-159; T:365-375 | MATCH for a `sep` without `\ ] [ ^ -`; STRICT otherwise and for an empty `sep` | `UnsupportedConstruct`: the regular-expression meaning of those characters is a Python artefact |
| XG10 | `xacro.abs_filename(spec)` joins `dirname(top) or '.'` without normalising | I:69-78; T:1438-1448 | MATCH | |
| XG11 | `xacro.dotify(d)`: a dotted dict wrapper | I:215; T:1456-1463 | MATCH | Exactly one dict, positionally (`TypeMismatch` otherwise, also for `dotify()`, where Python gives `{}`); the result shares the dict |
| XG12 | `xacro.load_yaml` | I:134-151 | MATCH per §2.18 | R2 |
| XG13 | `xacro.message/warning/error/print_location` accept `print_location=` | I:219-227 | `print_location`: MATCH. `file=`, `alt_text=`, `color=`: OUT | `UnsupportedConstruct`; any other keyword `TypeMismatch`, where upstream ignores it. `print_location(print_location=True)` reports two `PrintLocation`s, as upstream prints twice |
| XG14 | Other `xacro.*` members | I | OUT | `UnsupportedConstruct` |

### 2.18 YAML (`xacro.load_yaml`)

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XY1 | The path is relative to the current file; the file is on the file stack while loading | I:142-150 | MATCH | Resolved as an include's `filename`. Pushed on `Location::files` once read (before the UTF-8 check) and popped after a successful load, so an error, also one from a unit tag's expression, is located in it |
| XY2 | YAML 1.1 implicit typing of plain scalars | PyYAML resolver | MATCH where YAML 1.1 and the 1.2 core schema agree; STRICT elsewhere | `YamlAmbiguousScalar`. Accepted: null (`~`, `null`, `Null`, `NULL`, empty); bools `true True TRUE false False FALSE`; ints `[-+]?(0\|[1-9][0-9]*)`, `0x…`, and leading-zero integers whose octal and decimal readings agree; floats `[-+]?[0-9]+\.[0-9]*` and `\.[0-9]+` with an optional signed exponent; strings both readings leave strings. Ambiguous, for example: `yes`, `on`, `010`, `0o17`, `0b101`, `1_000`, `1:30`, `1e5`, `1.0e5`, `-.5`. Open decision 7 |
| XY3 | Unit tags: `float(safe_eval(text, globals)) * k` | I:113-131 | MATCH on value; STRICT when the result is not an int or float | `YamlUnitValue` (bools included, which PyYAML converts). The expression sees the globals (`xacro.*` included) and no property, and may not call `xacro.load_yaml` or `load_yaml` (`UnsupportedConstruct`), so loading never recurses; upstream allows it. A tag is matched on its resolved handle and suffix (the verbatim `!<!radians>` is a unit tag). An int result converts as `float(x)` does: beyond ±2⁵³ `Overflow`. Unit tags are evaluated as their scalars are read, in document order, so their diagnostics come in that order and the first failing one wins over a later YAML syntax error; PyYAML composes the whole file first, so only diagnostics differ, never a value |
| XY4 | Anchors and aliases | PyYAML | MATCH | A redefined anchor is `YamlDuplicateAnchor` (PyYAML fails too) |
| XY5 | Merge keys `<<`, `=`, block scalars, multiple documents, non-unit tags (`!!int`, `!foo`, the non-specific `!`), timestamps, `.inf`/`.nan`, directives | PyYAML | STRICT | `YamlUnsupported` (a tag shown as written, `tag !!int`). A block scalar is unsupported even when tagged |
| XY6 | null → `None` | PyYAML | MATCH as a value; XS4 if written | |
| XY7 | Mapping order is preserved | PyYAML ≥ 5.1 | MATCH | |
| XY8 | Duplicate keys: the last wins silently | PyYAML | STRICT | R3: `YamlDuplicateKey` under Python equality after typing (`1 == 1.0 == True`); `key` is the `repr` of the typed key (`1.0`, `true`, `'a'`); checked as each key is read, at that key's position |
| XY9 | Dotted access to a key named like a dict attribute returns the method | I:104-110 | STRICT | `ShadowedAttribute`, only when the dotted dict has that key; otherwise the attribute is the dict's own |
| XY10 | A missing key raises | I:107-108; T:1510-1517 | MATCH | `MissingKey` |
| XY11 | `.get()` returns an unwrapped value | I:104-110 | MATCH | Only the loaded document is marked dotted; subscripts, slices, dotted access and iteration mark what they reach; `d.get(k)` returns a plain value; `==`, `in`, `len`, `str` and repr ignore the mark |
| XY12 | An empty stream or null root returns `None` | PyYAML | STRICT | `YamlEmpty`. Corpus 0 |
| XY13 | A recursive alias builds a cyclic list | PyYAML | STRICT | `YamlRecursiveAlias` |
| XY14 | A collection used as a key | PyYAML "unhashable key" | MATCH | `YamlUnsupported` |
| XY15 | An integer beyond i64 | PyYAML bigint | STRICT | `YamlUnsupported` |
| XY16 | A tab as separator (`a:\tx`); flow continuation lines less indented than the key | PyYAML: error / accepts | tab: REDESIGN(iii); flow: MATCH | `granit-parser` with `strict_indentation` off |
| XY17 | A non-UTF-8 YAML file | `open()` locale | STRICT | `InvalidUtf8` |
| XY18 | Nesting and size | PyYAML | STRICT | 64 levels (`YamlTooDeep`, also for values that aliases nest deeper than the events; granit's flow and block nesting limits are set to the same value), 100,000 nodes after alias expansion, mapping keys included (`SizeLimit`; the largest mapping holds 49,999 keys). The text read and a value slot per node count against the produced-bytes budget |

### 2.19 Output

| id | Behaviour | Ref | Class | Rule / note |
|---|---|---|---|---|
| XO1 | `<?xml version="1.0" ?>` first line | PY:1821 | MATCH | |
| XO2 | Attributes sorted by qualified name (codepoint order) | X:124-130 | MATCH | R5 |
| XO3 | Two-space indent; no children → `<x/>`; exactly one Text child (even whitespace-only) → inline; otherwise one line per child, skipping empty and whitespace-only Text children | X:131-147; BZ:`expected/conditional_false.xml:6-7` | MATCH | R5 |
| XO4 | A Text child among several is written `indent + data + "\n"` (data not stripped); adjacent Text nodes are not merged | PY:1109-1110 | MATCH | |
| XO5 | Escaping: `& < " >` in text and attributes; raw `\n \t \r` in attributes (Python 3.12) | PY:296-301, X:108-114 | Text: MATCH. Attributes: REDESIGN(ii) | R-bug: attributes also escape `\n \r \t` as `&#10; &#13; &#9;` (Python ≥ 3.13 behaviour), because raw ones read back as spaces |
| XO6 | CDATA is written raw, without indent or newline | PY:1216-1219 | MATCH | |
| XO7 | A banner of four comments | I:1112-1124 | REDESIGN(ii) | R5: no banner |
| XO8 | Output file, locale encoding | I:1085 | OUT | The library returns a UTF-8 `String` |
| XO9 | `--deps` | I:1168-1169 | OUT | R-ng |
| XO10 | Process state (environment, working directory, ament index) | S:57-155, I:59 | MATCH semantics via options only | R-det |
| XO11 | An empty processing instruction | PY | MATCH | Written `<?target ?>`; PI data is stored without its leading whitespace |

### 2.20 Out of scope

| id | Item | Ref | Class | Rule |
|---|---|---|---|---|
| T1 | Command line (`-o`, `--root-dir`, `-q`/`-v`, `--inorder`) | C:* | OUT | R-ng |
| T2 | Python API (`Table`, `process`, `process_doc`, `parse_macro_arg`, `resolve_macro`, `is_valid_name`) | I:312-415, I:1178 | OUT | R-ng; their tests are not ported (header notes name them) |
| T3 | ament/rospack package lookup | S:139-155 | OUT | R1 Non-Goal |
| T4 | CMake `xacro_add_xacro_file`, `test-xacro-cmake` | `cmake/`, `test/CMakeLists.txt` | OUT | R-ng; AGENTS: pure Rust |
| T5 | Bazel `defs.bzl` rules (their expected files are vendored as fixtures) | `bazel/defs.bzl` | OUT | R-ng |
| T6 | `scripts/completion.bash` | — | OUT | R-ng |
| T7 | Windows | README Non-Goals | OUT | |
| T8 | `xacro:loop` (a 0.1 extension, not upstream) | — | OUT, deleted | An unknown macro (P8) |

## 3. Public API and dependencies

```rust
pub fn process_file(path: impl AsRef<Path>, options: &XacroOptions) -> Result<Expansion, XacroError>;
pub fn process_str(source: &str, base_dir: impl AsRef<Path>, options: &XacroOptions) -> Result<Expansion, XacroError>;

pub struct XacroOptions { /* private: args, packages, environment */ }
impl XacroOptions {
    pub fn without_environment() -> Self;
    pub fn with_environment<K: Into<String>, V: Into<String>>(vars: impl IntoIterator<Item = (K, V)>) -> Self;
    pub fn insert_arg(&mut self, name: impl Into<String>, value: impl Into<String>);
    pub fn insert_package(&mut self, name: impl Into<String>, share_dir: impl Into<PathBuf>) -> Result<(), OptionsError>;
}

pub struct Expansion { /* private: xml, diagnostics */ }
impl Expansion {
    pub fn xml(&self) -> &str;
    pub fn into_xml(self) -> String;
    pub fn diagnostics(&self) -> &[Diagnostic];
}

#[non_exhaustive] pub struct XacroError { pub location: Box<Location>, #[source] pub error: ExpandError }
#[non_exhaustive] pub struct Location { pub files: Vec<Option<PathBuf>>, pub macros: Vec<MacroFrame> }
#[non_exhaustive] pub struct MacroFrame { pub name: String, pub file: Option<PathBuf> }
#[non_exhaustive] pub struct Diagnostic { pub location: Location, pub warning: Warning }
#[non_exhaustive] pub enum ExpandError { /* 82 variants */ }
#[non_exhaustive] pub enum Warning { UnusedArgument, RedefinedGlobal, Message, UserWarning, PrintLocation, DeprecatedCall }
#[non_exhaustive] pub enum OptionsError { RelativePackagePath, NonUtf8PackagePath }
```

- `ExpandError` is flat and `Clone + PartialEq`; its variants carry no
  types of other crates (`Io { path, kind }` carries the `io::ErrorKind`).
  Struct variants are `#[non_exhaustive]`. Variants and payloads are the
  contract; `Display` and `Debug` text are not.
- `XacroError::location` is boxed: unboxed, the error is 128 bytes and
  every `Result` carrying it trips `clippy::result_large_err`.
  `err.location.files` reads through auto-deref.
- No `Default` and no zero-argument `new`: an options value says whether
  it provides an environment. Package paths are checked to be absolute
  and UTF-8 at insertion; `base_dir` is checked to be absolute before any
  parsing (`RelativeBaseDir`).
- The first error in document and evaluation order is reported; within one
  element, attribute checks precede evaluation.
- Diagnostics are returned in the order they occur, never printed.

Runtime dependencies (each needs maintainer approval to change):

| Crate | Role | Reason |
|---|---|---|
| `xml` 1.4.0 (xml-rs) | XML reader | No dependencies, `forbid(unsafe_code)`. Of 63 malformed probe documents it accepted only duplicate `xmlns` declarations (P14); `quick-xml` accepted about 25 and would leave XML well-formedness checking to this crate; `roxmltree` merges CDATA and drops invalid character references |
| `thiserror` 2.0.21 | `Display`/`Error` derives | |
| `libm` 0.2.16, no default features | float `**` and transcendental `math` functions | R7: host-independent; std documents the precision of its transcendental functions as unspecified, and `gamma`/`lgamma`/`erf`/`erfc` are unstable in std |
| `granit-parser` 2.2.0, `error_messages` only | YAML events for `xacro.load_yaml` | R2: `forbid(unsafe_code)`; the only candidate exposing anchor names (needed to reject a redefined anchor as PyYAML does) and nesting limits. On the corpus's YAML files it gave values identical to PyYAML except for the R3 duplicate key. Transitive: `arraydeque` and `smallvec` (both contain `unsafe`). `serde`-based YAML crates were rejected for their transpiled C parser |

Dev dependency: `roxmltree` 0.21.2, an independent parser for the upstream
test harness, so a reader bug cannot hide on both sides. Rejected on merit:
`proptest` (fixed-seed sweeps cover the in-repository properties; the
oracle for floats is CPython, which runs only outside the repository),
`pretty_assertions`, `quick-xml`, `saphyr`, `yaml-rust2`.

Edition 2024, `rust-version = "1.85"` (the highest declared dependency MSRV
is 1.81, `granit-parser`). Lints: `forbid(unsafe_code)`, `missing_docs`,
`missing_debug_implementations`, `clippy::pedantic`, and outside tests
`unwrap_used`, `expect_used`, `panic`, `indexing_slicing`; no `#[allow]`.
`clippy.toml` forbids `HashMap`/`HashSet` and std's transcendental float
methods.

## 4. Limits

Fixed constants, no option (R-min). `tests/limits.rs` reaches each one, and
runs the costliest documents found at once on a 2 MiB thread in a debug
build.

| Constant | Value | Error | Counts |
|---|---|---|---|
| `MAX_XML_DEPTH` | 256 | `XmlTooDeep` | element nesting in any parsed file |
| `MAX_XML_NAMESPACES` | 256 | `XmlNamespaceLimit` | namespace bindings in scope at one element |
| `MAX_DEPTH` | 512 | `RecursionLimit` | levels of element content being expanded: each element's children, each macro body, each call's children, each kept conditional, each inserted property block, each included file. Above `MAX_XML_DEPTH`, so every document that reads also expands without macros |
| `MAX_LAZY_DEPTH` | 160 | `RecursionLimit` | lazy property resolutions in progress: one level each, plus a quarter level (`OPERATIONS_PER_LEVEL` = 4) per operation enclosing the resolved name in the expression reading it; 128 links of `${p + 1}` resolve |
| `MAX_EXPR_DEPTH` | 64 | `ExpressionTooDeep` | height of the expression tree (each operator of a flat chain counts one level, so `1+1+…` takes at most 65 operands) and nesting of containers |
| `MAX_STRING_BYTES` | 16 MiB | `SizeLimit` | one string value, text joined from several tokens included |
| `MAX_SEQUENCE_LEN` | 1,048,576 | `SizeLimit` | one list, tuple or dict |
| `MAX_NODES` | 4,194,304 | `SizeLimit` | DOM arena nodes, read and copied |
| `MAX_PRODUCED_BYTES` | 256 MiB | `SizeLimit` | text produced by one expansion, counted cumulatively: evaluated attribute values and text nodes, joined text, strings built by expressions, element slots of every container built, the text of every copied node, every diagnostic with its location, YAML text read with a value slot per node. Each list comprehension iteration and each pair of elements compared by container equality, ordering, `in` and tuple-key lookup counts one value slot (24 bytes), about 11.2 million steps per expansion |
| `MAX_YAML_DEPTH` | 64 | `YamlTooDeep` | YAML nesting |
| `MAX_YAML_NODES` | 100,000 | `SizeLimit` | YAML nodes after alias expansion, keys included |

Stack, measured with the nightly of 2026-11-28 in a debug build on x86-64:
an expression operation nests 0.5–1 KiB, a content level at most 1.5 KiB, a
lazy level at most 4.4 KiB (a resolution through `$(…)` in joined text).
The minimal thread stack for 512 content levels holding a 160-level lazy
chain through `$(…)`, ending in: a plain `7`, 1549 KiB; 63 unary
operators, 1587; 64 nested parentheses, 1606; 64 nested `int(…)` calls,
1651; 64 nested comprehensions as the element, 1651; 63 nested as the
iterable (the deepest that parses), 1677; 63 nested subscripts, 1658; 64
nested list displays, 1624. The worst case found ends in 61 nested `int(…)`
around `xacro.load_yaml(…)['a']` whose `!radians` scalar holds 62
comprehensions nested as the iterable: 1793 KiB, 12% below 2 MiB. To keep
frames thin, the parser parses binary operators by precedence climbing in
one function, recursive functions do cold work in helpers, and a failed
step's `Result` is passed on by `match` rather than `?`.

Linear-time guarantees: many sibling properties and conditionals (K1), dict
keys of every kind but tuples (indexed by a canonical form in a `BTreeMap`;
a tuple key is compared with earlier tuple keys only), and `s[i]` (walked
from the end the index counts from).

## 5. Evidence for output parity

- **Ported upstream tests**: the in-scope tests of `test/test_xacro.py` and
  the bazel integration tests, 135 in all, run in `tests/upstream/` with
  upstream's fixtures (BSD-3-Clause) and pass. Output is re-parsed with
  `roxmltree` and compared as upstream's `xml_matches` does; the four bazel
  tests compare every byte after removing the expected files' banner
  lines. Each dropped or translated assertion is named in the port's file
  header with its line range and the ruling (R4, R9).
- **Differential check (R10)**, run outside the repository on 2026-11-30
  against upstream `da4b384` on Python 3.14.10 with PyYAML 6.0.3: 747 runs
  (12 of upstream's own inputs; 368 top-level files and argument variants
  of the 22 corpus repositories; every other xacro file of the corpus
  standalone). 705 succeed on both sides with no output difference: 627
  byte-identical, 78 identical once `True`/`False` is read as `true`/`false`
  (R4). 26 fail on both sides for the same cause, 10 need packages the
  corpus lacks, and 6 fail only here: 3 for the Franka FP3 duplicate YAML
  key (R3) and 3 for the Leo Rover macro parameter `robot_ns:='''` (M5).
  No R7 difference occurred: the corpus calls no transcendental function.
  The one finding (M5, previously recorded as MATCH) is pinned in
  `src/params/tests.rs`.
- **Crate tests** assert every STRICT and REDESIGN row, the exact text of
  float `repr` and container `repr` against CPython's documented rules,
  fixed-seed sweeps of the float formatter and the coercion grammar, and
  byte-identical output across option insertion orders and threads
  (`tests/determinism.rs`).

## 6. Known gaps

Differences the crate cannot detect or does not bound; none was hit by the
corpus.

- **`xmlns=""` undeclarations are lost** (P17): xml-rs reports in-scope
  bindings only, so `xmlns=""` on an element whose parent has no default
  namespace looks like no declaration. Below a root
  `xacro:targetNamespace`, or included below a default namespace, the
  element then joins that namespace, where upstream keeps it in none.
- **A prefix bound only around a macro definition is unbound at the call
  site**: a static element in a macro body whose prefix is declared only on
  an ancestor of the `xacro:macro` (not on the macro element or an
  included root, which are lifted) is written with that prefix unbound, as
  upstream writes it. A computed name (`xacro:element`) with such a prefix
  is `InvalidXmlName`.
- **Duplicate namespace declarations on one element keep the first**
  (P14): xml-rs accepts them silently, where expat rejects them
  (UNVERIFIED). To be reported to xml-rs.
- **`libm` differs from glibc in the last digit** for part of the
  transcendental inputs (XA12: `sin` 4%, `cos` 2%, `tan` 4%, `atan2` 15%,
  `exp` 7%, `log` 8%, `pow`/`**` about 10%; `sinh`, `tanh`, `cbrt`,
  `gamma`, `lgamma` far more). The text is the same on every host, but is
  not CPython-on-glibc's.
- **Work linear in one large string or container per operation is
  unbudgeted**: `in`, `==` and `startswith` on strings, `s[i]`, `len` of a
  string, `fsum`/`prod`/`sumprod`/`hypot`/`dist` over a list and a tuple
  prefix of `startswith` build nothing and count no step, so repeated by
  the most comprehension iterations the budget allows they are polynomial
  (`'b' in s` with a 16 MiB `s` in a comprehension of a million iterations
  scans 16 TB). Upstream behaves the same.

## 7. Open decisions for the maintainer

1. **`Box<Location>` on `XacroError`**: refines the approved R8 shape
   (`location: Location`) to keep the error small (§3). Field access is
   unchanged through auto-deref; constructing or matching the struct by
   value is not.
2. **Operators `<=`, `>=`, `//`, `%`, `is None` / `is not None`** are kept
   in the expression subset, though R1's formula does not name them: a
   language with `<` but not `<=`, or `/` but not `//` and `%`, would fail
   migrating users on well-defined arithmetic; they add no Rust API.
3. **`with_environment` and non-Unicode process variables**: it takes
   `Into<String>` pairs; passing `std::env::vars()` panics in std on a
   variable that is not valid Unicode, which its rustdoc states. Accepting
   `OsString` pairs would change the signature.
4. **`xmlns:*` rejected on `xacro:if`, `xacro:unless` and
   `xacro:include`** (CD5, I7): a declaration there would be lost with the
   element. Lifting it to the parent, as for macros and included roots, is
   the alternative.
5. **The quoted parameter default rule** (M5): a default containing its
   own quote character is `InvalidParameterName`. It stops the Leo Rover
   description, whose `robot_ns:='''` upstream reads as the text `'`
   (almost certainly not what its author meant), until that default is
   written `''`.
6. **`pxfm` as a replacement for `libm`, not adopted**: probed against
   glibc 2.44 with 20,000 inputs per function, `pxfm` 0.1.30 (pure Rust, no
   dependencies, MSRV 1.85, BSD-3-Clause OR Apache-2.0, aiming at correct
   rounding) differs from glibc for 0.03–0.3% of `sin`, `cos`, `tan`,
   `atan2`, `pow`, `exp`, `log` inputs where `libm` differs for 3.6–17.7%;
   for `expm1`/`log1p` it is worse (8–10% against 0.1–0.2%), for `cbrt` and
   `log10` equal. Against it: version 0.1.x, one maintainer, about 225
   `unsafe` occurrences. The differential check found no transcendental
   call in the corpus, so `libm` stays.
7. **The YAML 1.1/1.2 ambiguity rule** (XY2): a plain scalar that YAML 1.1
   (PyYAML) and the YAML 1.2 core schema read differently is an error, so
   no consumer of the same file reads a different value. It rejects
   spellings PyYAML reads unambiguously for itself (`yes`, `1e5`, `010`),
   which then have to be quoted or respelt.

## 8. Decisions settled by rule or ruling

1. Reference revision da4b384 (D-A; the request was "ROS 2 xacro"). The
   README names the two differences from the 2.1.1 release.
2. Python reference CPython 3.12 for `repr`, escaping and the `math`
   member list (R-fid, R-min).
3. One single-pass evaluator; the 0.1 multi-pass pipeline is deleted (R0).
4. Error shape `XacroError { location, error }` + flat `ExpandError` (82
   variants) + a private `ExprError` with total conversions that add the
   expression text (R8, D-B).
5. `Io { path, kind }`, so errors are `Clone + PartialEq` (D-B).
6. Display text is not a contract; tests match variants (D-B).
7. `#[non_exhaustive]` on public error enums, their struct variants and the
   context structs (AGENTS, D-B).
8. Options: named constructors and `insert_*`; no `Default` (R8, D-B).
9. Package paths absolute and UTF-8, checked at insertion (R8).
10. `base_dir` absolute, checked at entry (R8).
11. `$(env)`/`$(optenv)` only from options; `EnvironmentNotProvided`
    otherwise (R-det, R-loud).
12. `$(cwd)` = normalised `base_dir`; `CwdUnavailable` in `process_file`
    (R-det).
13. Path text kept as written, with `os.path.join` semantics (R-fid).
14. Diagnostics returned, never printed (AGENTS).
15. Limits are constants measured on 2 MiB debug threads (AGENTS
    termination, R-min).
16. Integers are checked i64 (AGENTS exactness).
17. Floats are always finite (AGENTS: invalid states unrepresentable).
18. Identifiers are ASCII (R-loud).
19. Coercion matches Python, re-spelling included; leading zeros,
    non-finite and overflowing literals are errors (R-fid, R-loud).
20. Output never contains `None`, non-finite floats or object reprs
    (AGENTS priority 2).
21. DOCTYPE rejected; single root; iterative parse; depth and namespace
    limits (R-loud).
22. Serializer: minidom pretty-print layout, no banner, 3.12 text
    escaping, attribute line breaks and tabs as character references (R5,
    R-bug).
23. Comment removal and its marker reproduced by behaviour, in linear time
    (R-fid, R11).
24. Unknown xacro tags and attributes, and unknown attributes on xacro
    tags, are errors (AGENTS).
25. A glob without a match is an error unless optional; `optional` hides
    only its own missing file (R-loud, R-bug).
26. `*name` and `**name` both visible is an error (R-loud).
27. Call-site blocks, macro element attributes and kept `if` values are
    evaluated once (R-bug).
28. Included roots' attributes are evaluated, then dropped (R-fid).
29. Dotted access shadowed by a container attribute is an error (R-loud).
30. Collisions only between namespaces and properties or macros.
31. `remove` acts on the current table only (R-bug).
32. `default` and `^` on upstream globals outside the subset are errors
    (R-loud, R-fid).
33. `scope` misuse is an error (R-loud).
34. Parameter grammar: whitespace-only means none; duplicates, invalid
    names, block defaults, empty `:=` and self-quoting defaults are
    errors; any XML whitespace separates (R-loud, R-bug).
35. `xacro:attribute`/`xacro:element`: `str()` values; wrappers, extra
    attributes, overwrites and invalid names are errors (R-bug, R-loud).
36. Arguments: the first definition wins silently; unused caller
    arguments warn (R-fid, R-loud).
37. `$()` strictness: empty, `$`/`(`/`)` inside an evaluated body, `eval`,
    `dirname` (R-loud).
38. The five strict deviations of R9; bool spelling R4; no banner R5; YAML
    duplicate keys R3.
39. Expression subset per R1 with the operator families completed; `math`
    whole but `inf`/`nan`; `libm` for transcendental functions and float
    `**` (R1, R7).
40. YAML: `granit-parser` events; the resolver accepts only plain scalars
    both YAML versions read alike; unit tags evaluate in the globals-only
    scope (R2).
41. Edition 2024, `rust-version = "1.85"`, CI checks the MSRV (D-B).
42. Gate: `tests/test_all.sh` with `CARGO_BUILD_WARNINGS=deny`; CI runs it
    verbatim; actions pinned by SHA (D-B).
43. Layout: flat crate root, private area modules with sibling tests; one
    upstream test crate (D-B, AGENTS).
44. No `HashMap`/`HashSet` (clippy configuration; AGENTS determinism).
45. Docs: crate root `# Features`, `# Reliability`, `# Non-Goals` (the
    README's, verbatim), `# Examples`; the README compiled as a doctest; a
    "Relationship with ROS 2 xacro" table (D-B).
46. Ported tests never live in `src`; Python-API tests without a document
    surface are not ported (R11, T2).
47. Encoding: files per their declaration; `process_str` UTF-8 only; YAML
    UTF-8 only (R-loud).
48. Version 0.2.0 (R8; AGENTS API stability); released by the maintainer
    per AGENTS "Releasing".
