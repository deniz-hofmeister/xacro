# PLAN v3: rewriting the `xacro` crate (0.2.0)

This is the final, implementation-ready plan. It supersedes `plan/PLAN.md` (v2). It applies:
- the maintainer rulings R0–R12 (2026-11-30, §0.1), which are binding;
- all 16 corrections of the adversarial check of v2 (`scan2/check.md`, cited K1–K16), except where a ruling supersedes one;
- the three dependency reports (`dep-xml`, `dep-yaml`, `dep-support`, whose probes live in `scratchpad/depprobe-{xml,yaml,misc}/`) (reports were agent outputs and are not on disk; their load-bearing facts are restated here).

It is self-contained. An implementer needs this file, the repository and the brief of their milestone (`plan/briefs/NN-*.md`).

## As-built amendments

Where a landed milestone deviates from the text below, the code and this list win.

- **01** `NodeId` wraps `usize` (not `u32`), so pushing a node cannot fail.
- **01** XD10: an evaluated `$(…)` body containing any `$`, `(` or `)` is `InvalidSubstitution` (upstream rejects all three), not only `$(` or `)`.
- **01** `XacroOptions` stores package directories as validated UTF-8 text.
- **01** The scoped push/pop helper for `Ctx.files` lands in 10 with its first user.
- **01** `InvalidExpression.text` carries the whole text being evaluated.
- **01** §2.3: for string input only, the reader sets `ignore_invalid_encoding_declarations(true)` so a non-UTF-8 declaration surfaces as `UnsupportedEncoding`.
- **01** §2.5 rule 6: an empty processing instruction is written `<?target ?>`, as upstream does (R5).
- **01** Processing-instruction data is stored without its leading whitespace.
- **01** The namespace limit is tested with declarations on one element; nested ones would hit `XmlTooDeep` first.
- **03** `XacroError.location` is `Box<Location>`: with an unboxed location the error is 128 bytes and trips `clippy::result_large_err`. `err.location.files` still reads through auto-deref. Flagged for the maintainer at merge (it refines the approved R8 shape).
- **03** The harness keeps one function, `text_matches`, with upstream's `text_values_match` behaviour.
- **03** `test_macro_has_new_scope`: upstream never runs the document, so it asserts nothing; the port keeps asserting upstream's unused `res`.
- **03** The crate tests that replace dropped upstream assertions (R4, R9) land with the milestone implementing each behaviour; port headers say so in the future tense.
- **04** The parser bounds the height of the expression tree at `MAX_EXPR_DEPTH` (64); each operator of a flat chain counts as one level, so `1+1+…` takes at most 65 operands. The evaluator needs no depth counter of its own.
- **04** `ExprError::TooDeep` and `ExprError::SizeLimit` carry no limit; the conversion to `ExpandError` fills it in.
- **04** `eval_text` returns a typed `Value`; `text::eval_string` stringifies it. Text joined from several tokens is also held to `MAX_STRING_BYTES`.
- **04** `UPSTREAM_GLOBALS` holds only top-level names; the `python.*` and `xacro.*` member lists land with their first reader (09, 14). The globals table itself lands with its first entry.
- **04** `#` comments and any non-ASCII character outside a string are `UnsupportedConstruct`; a reserved `__` name anywhere before the first syntax error wins over other unsupported tokens.
- **04** Open: `MAX_STRING_BYTES` bounds each value, not the total alive at once (64 operands of 16 MiB are possible). A document-wide budget is to be settled with the node budget in 07.
- **05** `MAX_DEPTH` is 64, not 512, and counts levels: a lazy resolution counts one level plus one per operation enclosing the resolved name in the expression reading it (the evaluator passes that nesting to `expr::Resolve`), since each such operation keeps an `eval` frame (about 3.2 KiB in a debug build on x86-64) alive below the resolution. Counting resolutions alone let a short chain of deep expressions overflow the stack. A resolution reached inside a `$(…)` nests about 11.1 KiB (`resolve`, `eval_text`, `eval_token`, `eval_string`, `evaluate`, `eval`); a 63-long such chain ending in a 64-deep expression inside 255 elements needs about 1.52 MiB, a quarter below 2 MiB. 07 must re-measure before counting `eval_all`, calls and includes against the same budget, which must then stay above `MAX_XML_DEPTH`.
- **05** Names reach the evaluator through a `&mut dyn FnMut(&str, usize) -> Result<Option<Value>, ExpandError>` (`expr::Resolve`, given the name and its operation nesting); `ExprError::Resolve(Box<ExpandError>)` carries a resolution error through unchanged, so `ExprError` is no longer `Eq`.
- **05** `CircularProperty.chain` is built while the error unwinds: each resolution in progress prepends its name. The marker records the element holding it, since nodes have no parent links.
- **05** `default` with any `scope` attribute (also `local`) is `ConflictingPropertyAttributes`, as upstream warns for any; an explicit true `lazy_eval` conflicts only with `parent`/`global`. `remove`/`lazy_eval` that are empty count as absent (upstream `or`). Children allowed in a valued property: comments and whitespace-only text.
- **05** §2.8.5: the marker is placed only when the walk stops at a sibling, or at the start of the children right after stepping over a text node; when `tag` is the first child, or the comments removed reach the first child, it is not placed (upstream's loop ends without placing it). Placing it there would turn `<c><xacro:property …/>${y}</c>` into multi-line text.
- **05** §2.11 rule 3: the ASCII whitespace stripped also includes `\x1c`–`\x1f`, which Python's `int()`/`float()` strip as whitespace. Rule 4's leading-zero error is a precaution, not Python's literal grammar: Python literals accept `00`, `00.5` and `01e3`; only a nonzero int such as `007` reads differently in `int()` (7) and a literal (syntax error).
- **05** A true `remove` with `scope` (any value) or a non-empty `lazy_eval` is `ConflictingPropertyAttributes`: upstream ignores both on a removal.
- **06** W1: `xmlns:*` is not exempt on `xacro:if`/`xacro:unless`; it is `UnknownAttribute`. The kept children replace the element, so a declaration on it would be lost and a child using its prefix written unbound (upstream does, UNVERIFIED: read from `X:49-68`, not executed). Lifting it to the parent (as M24/I11) would need the `NamespaceConflict` handling of 07/10. Corpus 0 of 860 sites. Flagged for the maintainer at merge.
- **06** Open: comment removal and the marker rescan the parent's children for every property and conditional, so n such siblings cost O(n²) (100000 sibling conditionals: 7.8 s in a release build). Real documents have hundreds at most; to be bounded or removed with the node budget.
- **07** Closes the two "Open" items above and the 05 note on `MAX_DEPTH`. The budgets are separate: `MAX_DEPTH` = 512 counts levels of element content being expanded (each element's children, each macro body, each call's children, each kept conditional, each inserted property block); `MAX_LAZY_DEPTH` = 160 counts lazy resolutions, one level each plus a quarter level (`OPERATIONS_PER_LEVEL` = 4) per enclosing operation: 05 counted a whole level per operation, which let only about 64 links of `${p + 1}` resolve. The recursive frames were shrunk (cold work in helpers; a failed step's `Result` passed on by `match`, since each `?` holds copies of the 80-byte `ExpandError` in a debug frame): an operation 0.5–1 KiB (was 3.6), a content level at most 1.4 KiB, a lazy level at most 4.4 KiB (through `$(…)` in joined text; was 11.1). The worst case, 512 content levels holding a 160-level chain through `$(…)` in joined text ending in a 64-deep expression, needs 1.38 MiB of a 2 MiB debug thread (measured; `tests/limits.rs` runs it); 128 links of `${p + 1}` resolve.
- **07** Memory: `MAX_NODES` (4,194,304) bounds the arena (read and copied nodes, checked after each copy; no `nodes_created` field, the arena length is the count), and `MAX_PRODUCED_BYTES` (256 MiB) bounds the text one expansion produces, counted cumulatively: every evaluated attribute value and text node, every joined text, every string an expression's `+`/`*` builds, the text of every copied node, and every diagnostic with its location (each `RedefinedGlobal` of a call clones the macro stack). A call's argument table is freed when the call returns (`Scopes::unnest`). The evaluator reports strings through `expr::Env::produced`; `expr::Resolve` became the trait `expr::Env { resolve, produced }`, which `Ctx` implements.
- **07** K1 in linear time: `eval_children` takes the children and hands them back one by one, so the siblings before a tag are the end of its parent's list. Comment removal walks back from the end, the marker is always placed last and searched for from the end, and a removed tag is simply not handed back. Kept content (conditional, macro body, block list) is spliced before the marker when the marker was placed for that tag and is still last.
- **07** Namespace declarations (`xmlns:p`, not `xmlns:xacro`) are lifted from the macro element, from a kept conditional (which macro calls inside lifted them to) and from a block list's element to the parent, with `NamespaceConflict` on a different binding there. Upstream loses them on conditionals and blocks (content-only replacement).
- **07** Grammar details (§2.8.3): `^|` with an empty default forwards only (upstream reads it so; `test_property_forwarding`); `^` followed by text other than `|` forwards with that text as the default (`x:=^abc` is `x:=^|abc`), as upstream reads it; an unterminated quote, `${` or `$(` in a default is `InvalidParameterName` carrying the whole specification; `*x` and `**x` together are `DuplicateParameter`; a block and a value parameter may share a name. Whitespace around `:=` separates (`a := 1` is invalid), where upstream allows it.
- **07** `SiblingDefault` is checked when the default is used (§2.8.4 step 5), on the identifiers of each `${…}` the default evaluates, as `expr::lex` reads its source once evaluated as text: so a sibling named next to or through a `$(…)` (`${a + $(arg n)}`, `$(arg ${a})`, `${$(arg n)}` with `n` = `a`) is caught; the expressions of properties the default resolves are not checked. A forward of an upstream global no table defines is `ShadowedGlobal` with or without a default (no global resolves yet).
- **07** `xacro:call` with an empty `macro` is `MissingAttribute`; a computed name that no macro can have (empty, reserved, dotted, `xacro:`-prefixed) is `InvalidMacroName`. `xacro:insert_block` rejects attributes other than `name` (namespace declarations included) and content; `xacro:macro` accepts `xmlns:*`. Non-whitespace text, CDATA and processing instructions among a call's expanded children are `UnexpectedContent`.
- **07** An error leaves the macro stack as it was, so `Location::macros` names the calls in progress; a call's frame is pushed after its arguments are bound.
- **08** K3: `InvalidComment` is raised when the comment is evaluated. Upstream fails on `--` only when writing, so not at all for an evaluated comment a later xacro tag removes; here that is an error too. Blank text (which keeps comment evaluation on) is what Python's `str.strip()` empties: Unicode whitespace plus `\x1c`–`\x1f`.
- **09** No `ArgState.caller` field: `used` means declared by a `xacro:arg` or read; a default stored by `xacro:arg` is inserted as used, so `UnusedArgument` reports exactly the caller arguments neither declared nor read.
- **09** `xacro:arg` with element, CDATA, processing-instruction or non-whitespace text content is `UnexpectedContent` (upstream drops it). `xmlns:*` on it is exempt, as W1 says: it has no content a declaration could bind.
- **09** `Value::is_true` became the fallible `Value::truth()` (a module or function has no truth value). `Value::Module`/`Value::Builtin` exist; every `xacro.*` member other than `arg` is `UnsupportedConstruct` until its milestone. A wrong argument count or type for `xacro.arg` is `TypeMismatch`.
- **09** `with_environment` takes `Into<String>` pairs; passing `std::env::vars()` panics in std on a non-Unicode variable, which its rustdoc states. Flag for the maintainer whether OS strings should be accepted.
- **10** No scoped helper for `Ctx.files`: a file is pushed once it has been read and popped after a successful expansion; an error leaves it on the stack (as the macro stack), which is what locates a malformed include in its own file. An `Io` error precedes the push.
- **10** A relative spec joins the directory text of the file being expanded as it is: no `./` is prefixed when that file's path has no directory part (upstream `os.path.join('', spec)`); `.` is used only for string input.
- **10** Wildcards are looked for only in the evaluated `filename` text, never in the including file's directory. A pattern ending in `/` matches directories only. Listing errors other than not-found/not-a-directory are `Io`.
- **10** Narrows 07: a computed `xacro:call` name may be dotted when every part is a valid macro name. An included root with a `xacro:` name is `XacroRoot`. `xmlns:*` on `xacro:include` is `UnknownAttribute` (corpus: 0 of 499 includes). An empty raw `ns=""` means no namespace.
- **10** `ShadowedAttribute` also covers upstream Table's own attributes `unevaluated`, `recursive`, `_eval_literal`, `_resolve_`, `_setitem`. Comparing a namespace, its truth value, its text and its boolean reading are errors.
- **10** `lift_namespaces` checks the binding in scope (the target or its nearest ancestor being expanded), not only the direct parent. `Scopes::unnest` keeps tables when a namespace is among them.
- **11** P4 is checked by the reader (`dom::read`), not the engine: the first element where a prefix other than `xacro` (or the default namespace) and `xacro` are bound to the same URI is `MisboundXacroNamespace`, whether or not anything uses that prefix. The engine drops `xmlns:xacro` from evaluated elements, so it cannot see the binding later; checking declarations also covers names computed by `xacro:element` in the same file. A root `xacro:targetNamespace` equal to the `xacro` URI is `MisboundXacroNamespace` too.
- **11** RT3 (corrects "read literally" in RT3 and the list of literal attributes: upstream sets it as the root's `xmlns` before `eval_all`, which evaluates it): a target namespace that is not empty as written is evaluated like any attribute, after the root's other attributes, then applied. An equal existing `xmlns` is kept once; a different one, also when the target evaluates to empty, is `NamespaceConflict`. Known silent gap: an `xmlns=""` below a root without a default namespace cannot be seen through xml-rs (it reports in-scope bindings only), so it is lost and its element moves into the target namespace.
- **11** E2/E3: the `xacro:attribute` name must be a `str` forming an XML QName whose prefix is `xml` or bound in scope (never `xacro` or `xmlns`; an unprefixed `xmlns` neither: a computed namespace declaration would rebind names already read), else `InvalidXmlName`; content inside `xacro:attribute` is `UnexpectedContent` (upstream drops it). A non-`str` name's `InvalidXmlName.name` is its text, or its type name when it has none.
- **11** E6: the `**` wrapper of a call is detected when the block is inserted: any attribute on that element other than a namespace declaration (`xmlns`, `xmlns:p`) is `AttributeOnWrapper`, static ones included, since they are lost the same way. Included roots are tracked in `Ctx.included_roots`; every other wrapper has a `xacro:` name.
- **11** Accepted gap (reader): xml-rs reports only the bindings in scope, so `xmlns=""` on an element whose parent has no default namespace is indistinguishable from no declaration and is not kept. With a root `xacro:targetNamespace` (or when such an element is included below a default namespace) the element then joins that namespace, where upstream keeps it in none. Corpus: 0 files with `xmlns=""`, 0 with `targetNamespace`.
- **11** Accepted gap: a static element in a macro body whose prefix is bound only on an ancestor of the definition (not on the macro element or an included root, which are lifted) is written with that prefix unbound at the call site, as upstream writes it. Computed names (`xacro:element`) with such a prefix are `InvalidXmlName`.
- **11** P4 fires only when `xacro` itself is bound: the xacro URI under another prefix alone is ordinary content, as upstream treats it.
- **12** The message functions reach the engine through `Env::report`; `ExprError::UserError` and `ExprError::Fatal` keep their names. `message`, `warning` and `error` need at least one argument, `print_location` none, `fatal` any number; a wrong count is `TypeMismatch`. An argument without text (`None`, a module, a namespace) is `NotStringifiable` where upstream prints `None`.
- **12** A diagnostic raised while a call's arguments, block children or defaults are evaluated does not name the called macro: the frame is pushed after the arguments are bound (07), for errors and diagnostics alike. Upstream pushes it first.
- **13** `Value::List`/`Tuple` hold `Rc<Seq>` and `Value::Dict` `Rc<Dict>`, each recording its nesting; containers nest at most `MAX_EXPR_DEPTH` (64) deep (`ExpressionTooDeep`), so writing, comparing and dropping a value recurse boundedly (a property redefined as `${[l]}` could otherwise nest without bound). `MAX_SEQUENCE_LEN` also bounds dicts. `Value::Method(Method)` carries its receiver in the variant (`Lower(Rc<str>)` … `Get(Rc<Dict>)`), so a method of the wrong receiver type is unrepresentable; `Value` stays 24 bytes.
- **13** Every container an operation builds counts its element slots (`len × size_of::<Value>()`) against `MAX_PRODUCED_BYTES`, as do the strings that `lower`, `rstrip`, `split` and slices build: `MAX_SEQUENCE_LEN` bounds one list, not `[[0] * 2**20 for i in …]`.
- **13** A `}` ends `${…}` (as upstream), so dict and set displays and comprehensions cannot be written in a document; `DuplicateKey` is reachable from the evaluator only (`dict(k=v)` cannot repeat a key: a repeated keyword, like a positional argument after a keyword one, is `ExpressionSyntax`, Python's SyntaxError) until 15, whose unit tags evaluate their scalar text directly, braces included (§2.15.4).
- **13** `==`/`!=` with a method operand, at any depth inside containers, is `TypeMismatch`, as for a namespace. `str.rstrip`, `str.startswith` and `dict.get` take positional arguments only (as Python); `startswith`'s start/end are `UnsupportedConstruct`; `str.split('')` and a zero slice step are `DomainError` (`str.split`, `slice`). The message functions' `file`, `alt_text` and `color` keywords are `UnsupportedConstruct`, any other unknown keyword `TypeMismatch`; `xacro.print_location(print_location=True)` reports two `PrintLocation`s, as upstream prints twice. `expr::names` skips keyword-argument names, so `SiblingDefault` ignores `dict(a=…)`.
- **13** The parser's `Parsed` boxes its expression: a bracket level takes about 13 parser frames, each holding several, and the larger `Expr` pushed 64 nested brackets at the bottom of the worst lazy chain past 2 MiB. Measured with the nightly of 2026-11-28 in a debug build, minimal stack for 512 content levels, a 160-level chain through `$(…)` and a 64-deep innermost expression: unary operators 1.55 MiB (as before); 64 nested parentheses or comprehensions, or 63 nested calls, 1.94 MiB (64 parentheses needed 2.14 MiB before this milestone, overflowing). Open: the margin is about 3%; shortening the parser's per-level frame chain is left to the maintainer.
- **13** A container compares equal to itself without a walk (Python's identity check), unless it holds a namespace or a method; each `Seq` caches whether it is hashable and whether it holds one, so a container sharing its elements at every level (`[l, l]` doubled 63 times) compares, hashes and is found by `in` at once. A `Dict` indexes its string keys in a `BTreeMap`, so `dict(k=v)` builds in O(n log n) and reads a key in O(log n); `s[i]` walks from the end the index counts from. Open: there is no evaluation-time budget. Comprehensions whose filter is false build nothing and so meet no size budget (`[0 for a in s if [0 for b in s if …]]` is polynomial in `len(s)` with nesting up to 64), two equal containers that do not share their elements compare element by element (a doubled list built twice: 2⁶³ steps), and `s[i]` deep inside a long string is linear; upstream behaves the same. Bounding this needs a work budget (§2.16 has none; §6 lists hangs as a contract risk), left to the maintainer.
- **14** Closes the 13 "Open" stack item. The parser parses `or` to `* / // %` by precedence climbing in one function (`Parser::binary`, with `Level`), and every function that stays on the stack while an operand is parsed keeps its own frame thin, building the node in a helper called after the operand; the evaluator's call and comprehension paths likewise (`eval::arguments`, `Clauses`). Output and errors are unchanged (the parser tests pass unmodified). Measured with the nightly of 2026-11-28 in a debug build on x86-64, minimal thread stack for 512 content levels and a 160-level chain through `$(…)` ending in: a plain `7`, 1549 KiB; 63 unary operators, 1587; 64 nested parentheses, 1606 (1992 before); 64 nested `int(…)` calls, 1651 (1988); 64 nested comprehensions as the element, 1651 (1984); 63 nested as the iterable (`[c for c in [c for c in …]]`, the deepest that parses), 1677, the worst case found, about 1.64 MiB (18% below 2 MiB; above the 1.6 MiB aimed at, flagged for the maintainer); 63 nested subscripts, 1658; 63 nested `0+(…)`, 1639; 64 nested list displays, 1624. `tests/limits.rs` runs parentheses, calls, both comprehension positions, subscripts and `0+(…)` in that document on a 2 MiB thread.
- **14** Closes the 13 "Open" work-budget item with the existing budget: each list comprehension iteration and each pair of elements compared by container equality, ordering, `in` and non-string dict key lookup counts one value slot (`size_of::<Value>()`, 24 bytes) through `Env::produced` against `MAX_PRODUCED_BYTES`, about 11.2 million steps per expansion. `value::{equals, order, contains, subscript}` and `Dict::{new, get}` take a `Step` callback for this. Still unbudgeted (flag for the maintainer): an operation that builds nothing but is linear in one string or container (`in`, `==` and `startswith` on strings, `s[i]`, `len` of a string, `fsum`/`prod`/`sumprod`/`hypot`/`dist` over a list, a tuple prefix of `startswith`), repeated by up to that many comprehension iterations: polynomial, but e.g. `'b' in s` with a 16 MiB `s` in a 10⁶-iteration comprehension scans 16 TB.
- **14** §2.9.5/§2.10 details: other `python.*` members and unknown `math.*`/`python.*` names are `UnsupportedConstruct`, as for `xacro.*`. `int`/`float` of text outside the ASCII grammar is `TypeMismatch` (Python's ValueError), an int beyond `i64` `Overflow`, `int(x, base)` `UnsupportedConstruct`; `str()`, `int()`, `float()` are `''`, `0`, `0.0`; `str(None)` is `NotStringifiable`. The text grammar is `literal::int_text`/`float_text` (surrounding ASCII whitespace, single underscores between digits, leading zeros allowed). Keyword arguments only where CPython has keyword-only ones (`isclose` `rel_tol`/`abs_tol`, `nextafter` `steps`, `prod` `start`) and for `xacro.tokenize` (`sep`, `skip_empty`, also positional); `str int float round ord` take none (Python accepts `round(number=…, ndigits=…)`; `TypeMismatch` here). `round(x, n)` caps `n` at 324, beyond which the result is `x`. `fsum`/`sumprod`/n-ary `hypot` sum in exact fixed point (base 2³² digits from 2⁻²¹⁷⁶): no intermediate `OverflowError` where CPython's `fsum([1e308, 1e308, -1e308])` raises one; an exactly zero sum is `0.0`, as CPython 3.12's `fsum` (it keeps no zero partial and starts from `0.0`) and `sumprod` (its sum starts from `0`) give (read from source, not executed). `hypot` and `dist` are correctly rounded, superseding the §2.10 row: the estimate (`libm::hypot` for two coordinates, the scaled sum otherwise) is corrected float by float against the exact sum of the squares; CPython's `vector_norm` is faithful and usually correctly rounded, so rare last-digit differences remain possible. `sumprod` of ints and bools only is an int (as CPython 3.12). `remainder`, `frexp`, `ldexp` (`scalbn`) use libm's exact operations; `nextafter` steps through the bit patterns; `dist` takes lists and tuples. libm 0.2.16's `exp(1)` is `2.7182818284590455`, one ulp above glibc's correctly rounded result; the pin documents it.
- **14** Measured outside the repository against CPython 3 on glibc, 7500 random calls: the exactly defined operations (arithmetic, `sqrt`, `hypot`, `fmod`, `round`, `radians`, `degrees`) agree in every case; the transcendental functions through `libm` differ in the last digit for part of their inputs (`sin` 4%, `cos` 2%, `tan` 4%, `atan2` 15%, `exp` 7%, `log` 8%, `pow`/`**` about 10%, `sinh`/`tanh`/`cbrt`/`gamma`/`lgamma` far more). The text is host-independent, as R7 intends, but is not glibc's. Open: the differential check (R10) decides whether a correctly rounded implementation should replace `libm` for these functions.
- **14** Candidate for that decision, probed outside the repository against glibc 2.44 with 20000 inputs per function: `pxfm` 0.1.30 (pure Rust, no dependencies, MSRV 1.85, BSD-3-Clause OR Apache-2.0, aims at correct rounding) differs from glibc for 0.03–0.3% of `sin`/`cos`/`tan`/`atan2`/`pow`/`exp`/`log` inputs where `libm` differs for 3.6–17.7%; for `expm1`/`log1p` it is worse (8–10% against 0.1–0.2%), for `cbrt`/`log10` equal. Against it: version 0.1.x, one maintainer, about 225 `unsafe` occurrences. Not adopted; a dependency change is the maintainer's decision.
- **15** Narrows 13: a YAML unit tag evaluates its scalar text as an expression directly, so a dict display, with its `DuplicateKey` check, is reachable from a document (`!degrees "len({1: 'a', 1.0: 'b'})"`; `src/yaml/tests.rs`); the display code stays.
- **15** Closes 13's quadratic dict: `Keys` indexes every key but a tuple by a canonical form (a bool or an integral float within `i64` as that int, another float by its bits) in a `BTreeMap`, so a key of any such kind is found in O(log n) without steps; a tuple key is compared with the earlier tuple keys only (one step each). The YAML loader checks each mapping key against `Keys` as it is read, so the error points at the repeated key. A mapping with 49,999 int keys (99,999 nodes) loads in about 0.3 s in a debug build (`tests/limits.rs`); that 100,002 scalar keys of every kind take no step is asserted in `src/expr/value/tests.rs`, so a return to pairwise comparison fails a test rather than only slowing one. The YAML limits tests write their inputs to `CARGO_TARGET_TMPDIR` and remove each file after use.
- **15** Every YAML node counts toward `MAX_YAML_NODES`, mapping keys included, so a 100,000-key mapping (200,001 nodes) is `SizeLimit`; the largest mapping is 49,999 keys. The text read and a value slot per node also count against `MAX_PRODUCED_BYTES`, so a comprehension loading a file repeatedly is bounded.
- **15** granit's `flow_nesting_limit` is also set to `MAX_YAML_DEPTH`; its `RecursionLimitExceeded` is `YamlTooDeep`, its `DirectiveDisallowed` `YamlUnsupported` ("directive"). Aliases can nest values deeper than the events: a value nesting more than 64 containers is `YamlTooDeep` too.
- **15** A unit tag's expression sees no property (globals only, `xacro.*` included) and may not call `xacro.load_yaml` or `load_yaml` (`UnsupportedConstruct`), so loading never recurses; upstream allows it. A tag is matched on its resolved handle and suffix, so the verbatim `!<!radians>` is a unit tag; the non-specific `!` and every other tag is `YamlUnsupported` (shown as written, `tag !!int`). A block scalar is unsupported even when tagged. An int result converts as `float(x)` does (§2.9.5): beyond ±2⁵³ it is `Overflow`, even where the int has an exact float. Unit tags are evaluated as their scalars are read, in document order, so their messages come in that order and the first failing one wins over a later YAML syntax error; PyYAML composes the whole file first and then evaluates a collection's direct scalars before its nested collections, so only diagnostics differ, never a value.
- **15** The YAML file is pushed on `files` once read, before the UTF-8 check, and popped after a successful load; an error (also from a unit tag's expression) leaves it there, as for includes. `YamlDuplicateKey.key` is the `repr` of the typed key (`1.0`, `true`, `'a'`); positions are those granit gives for the node (a tagged or anchored scalar's content, not its tag), and `YamlSyntax` for an unclosed bracket points at the bracket.
- **15** Stack, measured with the nightly of 2026-11-28 in a debug build on x86-64: the costliest lazy chain in the deepest content ending in 61 nested `int(…)` around `xacro.load_yaml(…)['a']`, whose `!radians` scalar holds 62 comprehensions nested as the iterable, needs 1793 KiB (12% below 2 MiB; the deepest plain expression there needs 1677). `tests/limits.rs` runs it on a 2 MiB thread. Flagged for the maintainer: the margin shrank from 18%.
- **16** The dotted mark is the second field of `Value::List(Rc<Seq>, bool)` and `Value::Dict(Rc<Dict>, bool)` (`Value` stays 24 bytes); `xacro.dotify` shares the dict's `Rc`. Only the loaded document is marked, so `d.get(k)` returns a plain value; subscripts, slices of a dotted list (as upstream's list wrapper), dotted access and iteration mark what they reach; `==`, `in`, `len`, `str` and repr ignore the mark. A name of a dict attribute is `ShadowedAttribute` only when the dotted dict has that key; without it the attribute is the dict's own (`get`, else `UnsupportedConstruct` as on a plain dict). `xacro.dotify` takes exactly one dict, positionally (`TypeMismatch` otherwise, also for `dotify()`, where Python gives `{}`); the bare `dotify` stays `UnsupportedConstruct` (W5).
- **16a** Differential check (R10, §5.9), run outside the repository on 2026-11-30 against upstream `da4b384` on Python 3.14.10 with PyYAML 6.0.3: 747 runs (12 of upstream's own inputs, 368 top-level files and argument variants of the 22 repositories, and every other xacro file of the corpus standalone). 705 succeed on both sides with no output difference: 627 byte-identical, 78 identical once `True`/`False` is read as `true`/`false` (R4). 26 fail on both sides for the same cause, 10 need packages the corpus lacks, and 6 fail only here: 3 for the Franka FP3 duplicate YAML key (R3) and 3 for the Leo Rover macro parameter `robot_ns:='''`. No R7 difference occurred: the corpus calls no transcendental function, so `libm` stays.
- **16a** Corrects row M5 (tagged MATCH): a quoted piece of a default ends at its first matching quote, so a default containing its own quote character (`p:='''`, `p:='it's'`) is `InvalidParameterName`, where upstream's backtracking pattern reads `'` and `it's`. Kept as a loud error and pinned in `params::tests`: upstream's reading of `'''` is almost certainly not what its author meant. Flag for the maintainer: it stops the Leo Rover description until that default is written `''`.

## Citation keys

- Upstream: `U/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/upstream/xacro`, ros/xacro branch `ros2` at **da4b384**.
  - `I:` = `U/xacro/__init__.py`, `S:` = `U/xacro/substitution_args.py`, `X:` = `U/xacro/xmlutils.py`, `C:` = `U/xacro/cli.py`, `T:` = `U/test/test_xacro.py`, `BZ:` = `U/bazel/integration_test/`.
  - `PY:` = CPython 3.12 `Lib/xml/dom/minidom.py` (not checked out; line numbers from the v2 scans, UNVERIFIED here).
- `XR/` = `/home/deniz/repos/other/xacro` (this crate). `TF/` = `/home/deniz/repos/other/transforms` (style reference, D-B).
- `R/` = `scratchpad/survey/repos` (22 robot-description repos). "Corpus n/m" = n sites in m of the 22 repos.
- `AG` = `XR/AGENTS.md` (normative). `D-A`, `D-B` = earlier maintainer directives (§0.1).
- Scratch reports (`scratchpad/` = `/tmp/claude-1000/-home-deniz-repos-other-xacro/2f4ef362-c347-47a6-b264-e40c165dd85c/scratchpad/`): `scan/{upstream-core,upstream-eval,upstream-tests,xml-layer,repo-gap,real-world}.md`, `scan2/{classify-doc,classify-expr,urdf-lens,transforms-style,check}.md`.
- **R11 applies to every upstream reference in this file:** upstream xacro and CPython are read for behaviour only. Nothing is transcribed. Every algorithm below is specified by its observable behaviour.
- "UNVERIFIED" marks a claim from reading or memory that was not executed.

---

## 0. Rulings, and what changed from v2

### 0.1 Binding inputs

| Id | Ruling (2026-11-30) | Consequences traced in this plan |
|---|---|---|
| R0 | The current code may be thrown away; the dependency set is chosen on merit (few, well-maintained, each justified) | §2.2: `xml`, `thiserror`, `libm`, `granit-parser` at runtime; `roxmltree` for tests; `xmltree`, `log`, `env_logger` and `similar` removed |
| R1 | Non-Goals reworded to "no Python interpreter" and "no ament/rospack package lookup". In scope: a closed Python-expression subset = what upstream's tests need ∪ what the 22-repo corpus uses ∪ the **full** `math` function family ∪ `xacro.tokenize`. Anything else is a specific error. `$(find)` uses caller-supplied absolute package paths | §1.15–§1.17, §2.9, §2.10. The tokenize tests are ported. Only the non-finite constants `math.inf` and `math.nan` stay out (§2.10). README Non-Goals reworded in M01 |
| R2 | `xacro.load_yaml` is built on a YAML crate; PyYAML-compatible typing, unit tags and dotted access are written on top | §1.18, §2.15: `granit-parser` events plus a hand-written resolver |
| R3 | Duplicate YAML mapping keys are an error | XY8 STRICT. Known casualty: `R/frankarobotics_franka_description/robots/fp3/inertials.yaml:18-19` |
| R4 | A bool becoming text is written `true`/`false`: `${}` output, `str()`, container repr. All input spellings are still accepted | XC9, XS1, XS5 REDESIGN(ii). `test_yaml_support_key_in_dict` (T:1529-1536) is dropped from the port |
| R5 | Output uses upstream's pretty-print layout (2-space indent, attributes sorted by qualified name, minidom child rules) with **no banner** from any entry point | XO7 REDESIGN(ii); `NonUtf8Path` no longer serves a banner; the four bazel `diff_test`s compare every byte after deleting expected lines 2–5 (§5.5) |
| R6 | Own DOM and serializer; `xmltree` removed; parser chosen on merit | §2.3: `xml` (xml-rs) 1.4 |
| R7 | The `libm` crate is approved for host-independent float results | §2.10: every `math.*` transcendental and float `**` goes through `libm` |
| R8 | 0.2.0 breaking API approved: `process_file(path, &options)`, `process_str(source, base_dir /*absolute*/, &options)` → `Expansion { xml(), into_xml(), diagnostics() }`; `XacroError { location: Location, #[source] error: ExpandError }` with a flat `#[non_exhaustive] ExpandError`; `XacroOptions::without_environment()` / `with_environment(vars)`, `insert_arg`, fallible `insert_package` (absolute paths only) | §3 |
| R9 | Five strict deviations: a float `xacro:if`/`unless` condition is an error; a `xacro:`-prefixed macro name is an error; `xacro.error()` aborts; non-whitespace text inside a macro call is an error; a parameter default naming a sibling parameter is an error. The upstream assertions are dropped from the ports with a header note; crate tests assert the strict behaviour | CD2, M2, W2, M16, M18; §5.2 |
| R10 | A differential check against upstream Python xacro (ros2 @ da4b384) may run outside the repository on upstream's tests and the 22 repos; only minimised regression tests with code-justified expectations come back | §5.9 |
| R11 | Reimplement from behaviour; never transcribe upstream xacro or CPython code. The BSD-3 notice stays beside the ported tests and fixtures, which are not shipped | Every spec here is behavioural. Cargo `include` whitelist (M01). `tests/upstream/LICENSE` beside the ports |
| R12 | Local branch `feature/core-rewrite`, one commit per milestone, nothing pushed. Merged to master only when the gate passes and the maintainer has reviewed. Intermediate milestones may have failing ported tests, but every milestone commit builds warning-free, is clippy-clean and rustfmt-clean | §4.1 milestone invariant |
| D-A | Idiomatic Rust over upstream quirks; no shipped workarounds; significantly better implemented; still usable by migrators | rule R-bug, R-loud (§1.0) |
| D-B | Follow transforms for style where unclear | §2.1, §2.17, §3 |

### 0.2 Dependency decisions (R0)

| Crate | Role | Reason (evidence) |
|---|---|---|
| `xml` 1.4.0 (xml-rs) | runtime XML reader | Zero dependencies, MSRV 1.73, `#![forbid(unsafe_code)]`. Of 63 malformed probe cases it accepts only duplicate `xmlns` declarations; quick-xml accepts ~25 and would leave an XML 1.0 well-formedness checker to this crate; roxmltree silently merges CDATA and drops invalid character references (dep-xml §2.2, §3) |
| `thiserror` 2.0.21 (default features) | error derives | Already used; `std` feature needed to display `Path` fields (dep-support §4) |
| `libm` 0.2.16 (`default-features = false`) | math | R7. Host-independent; std's transcendental precision is documented as non-deterministic; `gamma`/`lgamma`/`erf`/`erfc` are unstable in std (dep-support §1) |
| `granit-parser` 2.2.0 (`default-features = false, features = ["error_messages"]`) | YAML event parser | R2. `forbid(unsafe_code)`; the only candidate exposing anchor names (needed to reject a redefined anchor as PyYAML does) and a block-nesting limit; 117/118 load_yaml targets give values identical to PyYAML, the 118th being the R3 duplicate key; 0 value mismatches over 769 files (dep-yaml). Runner-up `saphyr-parser` 0.4.1 hides anchor names. Transitive: `arraydeque` 0.5 and `smallvec` 1.x (both contain `unsafe`; smallvec has past RUSTSEC advisories, none open for 1.16). The rejection of serde-YAML is about unsafe-libyaml's transpiled C parser, not about any `unsafe` at all |
| `roxmltree` 0.21.2 (dev) | independent re-parse in the test harness | A different codebase from the runtime parser, so a reader bug cannot hide on both sides; MSRV 1.60 (dep-xml §7); transitive `memchr` 2.8 |
| removed | `xmltree`, `log`, `env_logger`, `similar` | R6; AG "tests: no logging"; mismatch messages go into panic text |
| rejected | `proptest`, `pretty_assertions`, `quick-xml`, `saphyr`, `yaml-rust2` (BOM bug), serde-YAML crates (unsafe C transpiles) | On merit: the real oracle for floats is CPython, which runs only out of repo (R10); fixed-seed sweeps cover the in-repo properties (dep-support §3) |

MSRV: the highest declared dependency MSRV is 1.81 (granit-parser); edition 2024 needs 1.85. `rust-version = "1.85"`.

### 0.3 Changes from v2

| # | v2 | v3 | Source |
|---|---|---|---|
| V1 | Seven open questions Q1–Q7 | None; all answered by R0–R12 | rulings |
| V2 | Banner emitted by `process_file`; byte tests skip the path line | No banner anywhere; `NonUtf8Path` kept only for `$(cwd)` and for path text derived from a non-UTF-8 `process_file` path (include/YAML resolution, `xacro.abs_filename`); bazel tests compare all bytes after removing the four banner lines from the expected file | R5 |
| V3 | Math surface `pi radians sin` | Full `math` family via `libm` except `inf`/`nan`; `xacro.tokenize` in; `min max list bool map sorted range` out (not used by tests or corpus) | R1, R7 |
| V4 | Hand-written YAML parser (Q4 option 1) | `granit-parser` events + hand-written resolver; unit tags evaluate an expression in the globals-only scope (v2 XY3 "numeric literal only" contradicted `test_yaml_custom_constructors`) | R2, dep-yaml |
| V5 | Bool spelling pending | Lowercase everywhere a bool becomes text | R4 |
| V6 | Q5 D1–D5 pending | Approved; assertions dropped from ports with header notes; strict behaviour asserted in crate tests | R9, K2, K3 |
| V7 | "Port literally" (`remove_previous_comments`, `re_macro_arg`, CPython `float_floordiv`) | Every algorithm specified by behaviour | R11, K16 |
| V8 | `NameCollision` between namespace, macro and property | Only namespace vs property (symbol table) and namespace vs macro (macro table); a macro and a property may share a name (corpus: clearpath `mesh`) | K1 |
| V9 | Deviations "change exactly one assertion" | The deviating assertion is deleted from the port; header note names `test_xacro.py:line`, da4b384 and the ruling; replacement assertion lives in crate tests. `test_macro_has_new_scope`'s unasserted `res` also moves to crate tests | K3 |
| V10 | Reference revision justified by fixtures | Justified by D-A and the request ("ros2 xacro"); README states that apt xacro 2.1.1 differs on whitespace `$()` splitting (#380, `38726b3`) and dynamic arg names (`5dccc59`) | K4 |
| V11 | Relative `base_dir` accepted, `$(cwd)` fails later | `process_str` rejects a relative `base_dir` up front (`RelativeBaseDir`) | K5, R8 |
| V12 | S1 lands storage nobody reads | Every private field lands with its first reader: S1 ships `$(arg)`, `$(find)`, `$(cwd)`; `environment` and `with_environment` land in M09 | K6 |
| V13 | "Passing upstream tests only grow" | "Tests passing **for the asserted reason** only grow"; M01 lists the tests that go red | K7 |
| V14 | temp_dir removal in S1; M0 via `docs/` branch | Harness hygiene inside M01 (the harness is rewritten there); packaging also on the feature branch (R12) | K8 |
| V15 | Q7 evidence (ARM origin; 82 `**`) | `libm` pow is fdlibm-derived (`pow.rs:1`); corpus float exponents are 66 sites, all `**2`; `libm::pow(x, 2.0)` equals the correctly rounded `x*x` in 10⁶/10⁶ probes while CPython-on-glibc differs in 770 (dep-support §1) | K9 |
| V16 | No-proptest cites D-B | Cites merit under R0 (dep-support §3) | K15 |
| V17 | xml-rs in the harness | `roxmltree` in the harness; `xml` only at runtime | dep-xml §7 |
| V18 | Encoding unspecified | `process_str`: a declared encoding must be UTF-8 (`UnsupportedEncoding`); files: whatever xml-rs decodes per the declaration (MATCH); YAML files UTF-8 only | dep-xml §2.5, §1.1 P13 |
| V19 | Floats may be non-finite until stringified | `Value::Float` is always finite: any operation, literal or function producing a non-finite float is an error at that point (`Overflow`/`DomainError`/`UnrepresentableLiteral`); `NonFiniteValue` deleted | AG "invalid states unrepresentable" |
| V20 | Float repr from Rust `{:e}` digits | Plus the tie fix: 228 of 1.7 M values differ at exact ties unless the digits are recomputed with half-even rounding (dep-support §2) | dep-support |
| V21 | 23 milestones incl. M0/M1/H1–H3/R1–R3 | 17 milestones, each one session; one tests-only milestone (03) ports every remaining upstream test up front so later milestones only implement | R12, task |
| V22 | Function-level ports in `src` (`test_is_valid_name`, `test_parse_macro_arg`, …) | Ported tests never live in `src` (R11: not shipped). `test_is_valid_name` is ported at document level; `test_resolve_macro`, `test_parse_macro_arg`, `test_parse_macro_whitespace` exercise Python functions with no document surface and are not ported (header note); their behaviour is covered by crate tests written from §1 | R11 |

---

## 1. Scope table

### 1.0 Legend

Classes:
- **MATCH**: reproduce upstream's output or error.
- **STRICT**: error where upstream is lenient, silent or crashes.
- **REDESIGN(i)**: error where upstream produced output.
- **REDESIGN(ii)**: output different from upstream's.
- **REDESIGN(iii)**: output where upstream errored.
- **OUT**: not implemented; use is a specific error, or the item has no library surface.

Deciding rules: **R-fid** (AG priority 3: fidelity), **R-loud** (AG correctness + D-A: leniency becomes a specific error), **R-bug** (D-A: upstream's output for that input is not sensible, so it is not reproduced), **R-min** (AG minimal), **R-det** (AG determinism), **R-ng** (Non-Goals / no CLI or Python API), plus the rulings R0–R12.

`MS` = the milestone that implements the row (§4). No row is pending.

### 1.1 Processing model, XML input, namespaces, root

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| P1 | One in-order depth-first pass; definitions affect only later content; each child's next sibling is captured before the child is processed | I:902-1012; T:487-504 | MATCH | R-fid | 01 |
| P2 | xacro tags are recognised by the literal qualified prefix `xacro:`; the URI is not checked | I:906, I:924-992 | MATCH | Corpus: 4 distinct URIs incl. a typo | 01 |
| P3 | Unprefixed `<include>`, `<property>`, `<arg>` pass through | T:661-666, T:1234-1243 | MATCH | | 01 |
| P4 | A prefix other than `xacro` bound to the URI that `xacro` is bound to, or a default `xmlns` equal to it, falls through to output | I:995-996 | STRICT | `MisboundXacroNamespace`. Corpus 0 | 11 |
| P5 | An undeclared prefix is an XML error | xml-rs | MATCH | `XmlSyntax` | 01 |
| P6 | `xmlns:xacro` is removed from every evaluated element; every other attribute (incl. `xmlns:*`) becomes `str(eval_text(value))` | I:909-916 | MATCH | | 01 |
| P7 | `xacro:*` attributes on ordinary elements are silently dropped | I:906-907 | STRICT | `UnknownAttribute`. Carve-outs: `xacro:targetNamespace` on a non-root element is dropped (T:1327-1330); `xacro:name` is consumed by `xacro:element` (M11) | 01 |
| P8 | An unknown `xacro:NAME` element is an "unknown macro" error | I:791-792; T:461-465 | MATCH | `UndefinedMacro { name }` (name without prefix). Until a tag's milestone lands, that tag is also `UndefinedMacro` | 01 |
| P9 | CDATA, PIs and prolog/epilog comments are kept and never evaluated | I:998-1010, I:1065 | MATCH | Corpus 0 CDATA, 0 PI | 01 |
| P10 | DOCTYPE | PY:1349-1360; dep-xml §2.3 | STRICT | `DoctypeNotSupported`. xml-rs expands attribute entities wrongly and empties external entities, so any `Doctype` event is rejected before use. Corpus 0 | 01 |
| P11 | Multiple root elements, text outside the root | expat | MATCH | xml-rs with `allow_multiple_root_elements(false)` → `XmlSyntax` | 01 |
| P12 | Attribute-value normalisation (literal TAB/CR/LF → space; character references kept) | XML 1.0 §3.3.3; dep-xml c02 | MATCH | Precondition for multi-line conditions | 01 |
| P13 | Input encoding | expat; dep-xml §2.5 | Files: MATCH (whatever xml-rs decodes per the declaration). `process_str`: STRICT | `process_str` input is already Unicode; a declaration naming any encoding other than UTF-8 (ASCII case-insensitive) is `UnsupportedEncoding`, because xml-rs would re-decode the UTF-8 bytes (dep-xml e07) | 01 |
| P14 | Duplicate `xmlns`/`xmlns:p` on one element: expat rejects (UNVERIFIED) | dep-xml c03c, n1 | known gap | xml-rs keeps the first value silently and does not expose raw declarations; this crate cannot detect it. Corpus 0. Risk §6 #9; report upstream to xml-rs | — |
| P15 | A redundant re-declaration of an in-scope binding on a child is written by minidom | dep-xml §1 | REDESIGN(ii) | R6/R0 accepted cost: xml-rs reports in-scope bindings, so declarations are rebuilt as the bindings that differ from the parent's. No XML-meaning change. Corpus 0 | 01 |
| P16 | Unbounded XML depth and namespace bindings | dep-xml §2.4 | STRICT | `XmlTooDeep` (256), `XmlNamespaceLimit` (256 in-scope bindings); bounds xml-rs's O(depth+bindings) per element | 01 |
| RT1 | The root element is never dispatched; a root `<xacro:foo>` is emitted | I:1065 | STRICT | `XacroRoot`. Corpus 0 | 01 |
| RT2 | Root attributes are evaluated before the children | I:905-910 | MATCH | Corpus 9/4 | 01 |
| RT3 | Root `xacro:targetNamespace` is read literally and becomes `xmlns` | I:1060-1063; T:1322-1325 | MATCH; STRICT when the root already has a different `xmlns` | `NamespaceConflict` | 11 |
| RT4 | An empty `xacro:targetNamespace` does nothing | I:1060-1063 | MATCH | | 11 |
| RT5 | Module-global state (`filestack`, `macrostack`, args dict, shared `mappings={}`) | I:50-67, I:1050, I:1178 | MATCH (cleaner model) | All state per call; arg leakage across calls not reproduced (R-bug) | 01 |

### 1.2 Properties and symbols

Evaluated attributes: property `name` (typed), `remove`, `lazy_eval`; include `filename`, `ns` (typed); arg `name`, `default`; `xacro:call` `macro`; if/unless `value`; `xacro:element` `xacro:name`; `xacro:attribute` `name`, `value` (I:638, 643, 668, 511, 472, 955-957, 749, 982, 963, 972). Literal: macro `name`, `params` (parsed, values evaluated per call), `insert_block` `name`, property `scope`, include `optional`, root `xacro:targetNamespace` (I:604, 925, 670, 522, 1060).

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| S1 | Properties are lazy by default: evaluated at first use in the owning table, result memoised | I:346-363, I:371-386; T:897-906, T:940-950 | MATCH | | 05 |
| S2 | Every stored string is coerced (§2.11) | I:327-344 | see XC | | 05 |
| S3 | A lazy cycle is an error carrying the chain | I:349-352; T:908-918 | MATCH | `CircularProperty { chain: ["a2","a","a2"] }` | 05 |
| S4 | The property name is evaluated; a non-`str` result crashes | I:638 | STRICT | `InvalidPropertyName` | 05 |
| S5 | `is_valid_name`: a Python identifier that is not a keyword | I:553-569; T:309-320 | MATCH for ASCII; STRICT for non-ASCII | ASCII identifiers only (NFKC rules are Python-specific). Corpus 0 non-ASCII | 05 |
| S6 | Names starting with `__` are rejected; `value`/`default`/`remove` are mutually exclusive | I:641-645; T:431-436, T:1697-1710 | MATCH | `InvalidPropertyName`, `ConflictingPropertyAttributes`; `remove` counts only when it evaluates true | 05 |
| S7 | `remove` deletes the key from every table up to the root | I:391-396, I:647-650 | REDESIGN(i) | R-bug: only when the current table defines it, else `CannotRemove`. T:1712-1718 still passes | 05 |
| S8 | `remove` of an undefined name silently defines block `**name` | I:647, I:661-663 | REDESIGN(i) | R-bug: `CannotRemove` | 05 |
| S9 | `remove` of a global only warns | I:397-398 | STRICT | `CannotRemove` | 05 |
| S10 | `default` applies only when the name is undefined in the whole chain incl. globals | I:652-659, I:400-402; T:1608-1624 | MATCH | Corpus 14/5 (include guards) | 05 |
| S10a | `default` on a name in upstream's global set is silently ignored | I:652-659 | STRICT | `ShadowedGlobal { name }`. Prevents silent divergence for upstream globals outside the subset (v2 C28). Corpus 0 | 05 |
| S11 | `default` with `scope` warns but applies the scope | I:653-654 | STRICT | `ConflictingPropertyAttributes` | 05 |
| S12 | A property with neither `value` nor `default` is block `**name` (unevaluated children); coexists with `name` | I:661-663; T:631-644 | MATCH | | 07 |
| S13 | Children of a property with `value` are ignored | I:661 | STRICT | `UnexpectedContent` for any non-whitespace text or element child (comments allowed). Corpus 0 | 05 |
| S14 | `lazy_eval` is evaluated; empty means true | I:668; T:920-925 | MATCH | Corpus 160/3 | 05 |
| S15 | `scope="global"`/`"parent"` (literal) force eager evaluation; `parent` from a macro scope skips namespace tables | I:670-690; T:538-555, T:1465-1482 | MATCH | Corpus `parent` 194/2 | 05 |
| S16 | Unknown `scope` value silently means local | I:684-685 | STRICT | `InvalidScope` | 05 |
| S17 | `scope="parent"` at top level | I:674-690 | STRICT | `NoParentScope` | 05 |
| S18 | `xacro:if`/`unless` create no scope | I:979-990; T:1608-1624 | MATCH | | 06 |
| S19 | Explicit `lazy_eval="true"` with `scope` is silently overridden | I:672, I:676 | STRICT | `ConflictingPropertyAttributes` | 05 |
| S20 | Redefining an upstream global warns (also for macro parameters, on every call) | I:372-374, I:804, I:832; T:1283-1288, T:1400-1407 | MATCH | `Warning::RedefinedGlobal`, returned not printed; uses `UPSTREAM_GLOBALS` (§2.9.6) | 05 (params: 07) |
| S21 | Dotted access on a NameSpace is shadowed by dict/Table attributes (`ns.items`, `ns.depth`) | I:418-427 | STRICT | `ShadowedAttribute`. Corpus 0 | 10 |
| S22 | `ns=` writes into both tables (I:514-515), so a namespace collides with a property (symbol table) or a macro (macro table) of the same name, silently, in either order. A macro and a property never collide (separate tables, I:628 vs I:690, I:1056-1057) | I:514-515 | STRICT for namespace collisions only | `NameCollision` when an include `ns` names an existing property/macro in the current tables, or a later property/macro definition would overwrite a namespace. Macro and property sharing a name stays MATCH (corpus: clearpath macro `mesh` and properties `mesh`). K1 | 10 |

### 1.3 Macros

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| M1 | Macro name is literal; `call` and names containing `.` are rejected | I:604-608; T:448-453 | MATCH | `InvalidMacroName` | 07 |
| M2 | A `xacro:` prefix on a macro name is stripped with a warning | I:609-611; T:1273-1281 | STRICT | R9: `InvalidMacroName`; T:1273-1281 dropped | 07 |
| M3 | Empty and built-in names (`if`, `property`, `include`, `arg`, `macro`, `insert_block`, `element`, `attribute`, `unless`) are accepted but unreachable as tags | I:604-628 vs I:924-991 | STRICT | `InvalidMacroName` | 07 |
| M4 | Redefinition replaces; a macro defined in a body is local to that expansion | I:614-629; T:487-504, T:698-717 | MATCH | | 07 |
| M5 | Parameter grammar: `name`, `name=default`, `name:=default`, `name:=^`, `name:=^\|default`, quoted defaults, `${…}`/`$(…)` defaults, `*block`, `**block` | I:572-597; T:346-363 | MATCH | §2.8.3 | 07 |
| M6 | `x:=` with empty default silently means "required" | I:591-592, I:830-831 | STRICT | `EmptyDefault` at definition; `x:=^` (forward or error) stays MATCH | 07 |
| M7 | Whitespace-only `params` raises IndexError | I:596-597 | REDESIGN(iii) | R-bug: no parameters | 07 |
| M8 | Duplicate parameter names accepted | I:620-626 | STRICT | `DuplicateParameter` | 07 |
| M9 | A default on a block parameter is ignored | I:826-827 | STRICT | `BlockParameterDefault` | 07 |
| M10 | Parameter names are not validated | I:620-626 | STRICT | `InvalidParameterName` (non-block names must satisfy S5; block names after `*`/`**` likewise) | 07 |
| M11 | `.` in the grammar does not cross `\n`, so parameters after a `&#10;` are silently misbound | I:573, I:593 | REDESIGN(ii) | R-bug: any XML whitespace separates parameters | 07 |
| M12 | A call attribute that is not a remaining parameter is an error (incl. `xmlns:*`, `xacro:*`) | I:800-803 | MATCH | `UnknownParameter` | 07 |
| M13 | Call arguments are evaluated eagerly in the caller, coerced, stored non-lazy | I:804; T:620-629 | MATCH | | 07 |
| M14 | Call children are expanded in the caller before binding | I:808; T:506-516 | MATCH | | 07 |
| M15 | `xacro:property`/`macro`/`arg` as direct children of a call are defined in the caller | I:808 | STRICT | `UnexpectedContent`; `include` children stay MATCH | 07 |
| M16 | Non-element call children are discarded | I:811-821; T:849-866 | Comments: MATCH. Non-whitespace text: STRICT | R9: `UnexpectedContent`; T:849-866 dropped | 07 |
| M17 | Blocks bind in declaration order; "Not enough blocks" and "Unused block" are errors | I:811-821; T:601-618 | MATCH | `NotEnoughBlocks`, `UnusedBlock` | 07 |
| M18 | Defaults are evaluated in the caller's scope; they cannot see sibling parameters | I:733-742, I:832; T:1290-1298, T:1593-1606 | MATCH for caller scope. STRICT: a default naming a sibling parameter | R9: `SiblingDefault`; T:1290-1298 dropped. Detection: any identifier token of the default's `${…}` source equal to another parameter of the same macro | 07 |
| M19 | `^` forwards via a whole-chain lookup incl. globals, falls back to the default, else errors | I:736-742; T:1301-1310 | MATCH; STRICT when the name is an upstream global outside the subset | `UndefinedForward`, `ShadowedGlobal`. Corpus 23/5 | 07 |
| M20 | Dynamic scoping: the body runs in a new table whose parent is the caller's table; macro lookup uses the caller's chain | I:768-769, I:797-798 | MATCH | | 07 |
| M21 | `<xacro:ns.m>`: the body runs in a table whose parent is the namespace's symbol table; arguments are evaluated in the caller (#373) | I:770-775, I:788; T:1424-1436 | MATCH | Corpus 57/2 | 10 |
| M22 | A namespace segment that is not a namespace raises TypeError | I:762-765 | STRICT | `UndefinedMacro` | 10 |
| M23 | The body clone is the `xacro:macro` element, so its `name`/`params` attributes are re-evaluated at every call | I:838 → I:905-910 | REDESIGN(iii) | R-bug: only the body's `xmlns:*` attributes are lifted (M24); nothing else is evaluated. Corpus 18/5 `params` with `${}`/`$()`, all of which succeed upstream: no output change | 07 |
| M24 | `xmlns:*` of the body element are lifted to the call's parent | I:843 | MATCH | conflicts per I12 | 07 |
| M25 | Unbounded recursion ends in RecursionError | I:1155-1166 | STRICT | `RecursionLimit`. Corpus needs ~26 levels | 07 |
| M26 | `xacro:call`: `macro` required and non-empty; `str(eval)`; other attributes are parameters | I:745-756; T:438-459 | MATCH | Corpus 11/1 | 07 |
| M27 | `xacro:call` evaluating to `call` or a built-in tag name | I:746-755 | STRICT | `InvalidMacroName` | 07 |

### 1.4 `insert_block`

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| B1 | Name is literal; lookup over the whole chain | I:925-936 | MATCH | | 07 |
| B2 | `**name` anywhere in the chain beats a nearer `*name` | I:927-934 | REDESIGN(i) | R-loud: `AmbiguousBlock` when both are visible. Corpus 0 | 07 |
| B3 | Call-site blocks are evaluated twice (caller, then after cloning) | I:808, I:939-941 | REDESIGN(ii) | R-bug: evaluated once, inserted verbatim; differs only when first-pass text still contains `${`, `$(`, `$$`. Corpus 0 | 07 |
| B4 | Property blocks are evaluated only at insertion, in the inserting scope | T:631-644 | MATCH | | 07 |
| B5 | Undefined block | I:935-936 | MATCH | `UndefinedBlock` | 07 |

### 1.5 Includes

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| I1 | `filename` is evaluated; a relative path joins `dirname(top of filestack)` (the call site inside macros); string input's base is `.` | I:69-78, I:472; T:1438-1448 | MATCH | Text verbatim, no normalisation | 10 |
| I1a | Opened as `join(root_dir, path)`, `root_dir` = cwd | I:1027 | MATCH (cleaner model) | `process_str`: `base_dir.join(path)`; `process_file`: path as given | 10 |
| I2 | `[*[?]` in the spec triggers `sorted(glob.glob)`: dotfiles skipped, `**` not recursive, codepoint order | I:479-481; T:650-654 | MATCH | Hand-written matcher (§2.14) | 10 |
| I3 | A glob with no match warns and includes nothing | I:482-483 | STRICT | `GlobNoMatch` unless `optional` | 10 |
| I4 | `optional` read literally via get_boolean_value | I:522 | MATCH | | 10 |
| I5 | `optional` swallows any IOError-caused exception during the include (nested includes, YAML), keeping partial definitions | I:530-546 | REDESIGN(i) | R-bug: only not-found when opening the include's own resolved file is swallowed | 10 |
| I6 | `optional` also swallows permission-denied and is-a-directory | I:539-544 | STRICT | `Io` propagates | 10 |
| I7 | Element children of an include warn and are dropped; text children silently | I:524-527 | STRICT | `UnexpectedContent` (comments allowed) | 10 |
| I8 | `ns` is evaluated and typed, not validated; creates namespace tables | I:511-515; T:683-696 | MATCH; STRICT unless a `str` that is a valid name (S5) | `InvalidNamespaceName`. Corpus 28/2 | 10 |
| I9 | Namespace/macro/property collisions | I:514-515 | STRICT | = S22 | 10 |
| I10 | Included root attributes are evaluated, then the root tag and its non-`xmlns` attributes dropped; content outside the root dropped | I:536, I:538, I:494-505 | MATCH | | 10 |
| I11 | `xmlns:*` of the included root are lifted to the include's parent | I:538; T:1355-1363 | MATCH | | 10 |
| I12 | Inconsistent `xmlns:*` redefinition warns and keeps the old value | I:499-503 | STRICT | `NamespaceConflict` | 07 (bodies), 10 |
| I13 | A missing non-optional file is an error; a malformed include is never swallowed | I:1027-1031; T:656-659, T:1127-1131 | MATCH | `Io { kind: NotFound }`; `XmlSyntax` with `location.files == [None, Some("./broken.xacro")]` | 10 |
| I14 | Include recursion/cycles unbounded | — | STRICT | `RecursionLimit` | 10 |

### 1.6 Args

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| A1 | `default` is required | I:954 | MATCH | `MissingAttribute` | 09 |
| A2 | Name is `str(eval_text)` (dynamic names) | I:955; T:1113-1125 | MATCH | da4b384 (`5dccc59`) | 09 |
| A3 | First definition wins; caller mappings win; later conflicting defaults ignored silently | I:956-957; T:1081-1094 | MATCH | Corpus 26 names / 8 repos conflict | 09 |
| A4 | Default evaluated only when the name is unset, stored as `str` | I:956-957; T:1259-1271 | MATCH | | 09 |
| A5 | `$(arg x)` with no declaration and no mapping is an error | T:1096-1101 | MATCH | `UndefinedArg` | 01 |
| A6 | Mappings nothing declares or reads are ignored | I:1050 | STRICT (warning) | Output identical; `Warning::UnusedArgument` per unused caller mapping, in key order, after expansion | 01 (declared: 09) |
| A7 | Caller's mapping dict is mutated; shared default | I:1050, I:1178 | MATCH (cleaner model) | options borrowed immutably | 01 |
| A8 | CLI quirks (`foo:=` dropped, `_x:=` ignored) | C:68-91 | OUT | R-ng; args are taken verbatim | — |

### 1.7 Conditionals

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| CD1 | `str`: `true/True/false/False`, else `bool(int(s))`; typed `bool` as is | I:863-872; T:719-731, T:773-784 | MATCH | leading zeros per XC3 | 06 |
| CD2 | Typed non-bool: `bool(v)` | I:870-872; T:735-771 | int: MATCH. Float (incl. finite): STRICT. None, containers, namespaces, functions: STRICT | R9 for floats: `NotBoolean`; T:759-771 dropped | 06 |
| CD3 | False branch never evaluated; kept branch hoisted | I:986-990 | MATCH | | 06 |
| CD4 | A kept branch re-evaluates `value` | I:987 | MATCH (cleaner model) | evaluated once; output identical | 06 |

### 1.8 `xacro:element`, `xacro:attribute`

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| E1 | `xacro:element` renames and re-dispatches | I:962-969; T:467-474 | MATCH | | 11 |
| E2 | Name typed, not validated; only falsy names error | I:963-968 | STRICT | `InvalidXmlName` unless a `str` QName with a bound (or no) prefix, or a name that dispatches as `xacro:*` | 11 |
| E3 | Extra attributes on `xacro:attribute` ignored | I:972 | STRICT | `UnknownAttribute` | 11 |
| E4 | A typed `xacro:attribute` value is not stringified (3.12: `""` when falsy, crash when truthy) | I:976, PY:296-301 | REDESIGN(ii) | R-bug: `str()` as everywhere | 11 |
| E5 | Overwrites an existing attribute silently | I:976 | STRICT | `DuplicateAttribute` | 11 |
| E6 | On a transparent wrapper (if/unless, macro body, included root, `**` block wrapper, macro-call element) the attribute is lost | I:808, I:976 | STRICT | `AttributeOnWrapper` | 11 |

### 1.9 Comments

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| K1 | Comments directly before property, macro, include, arg, if/unless tags and macro calls are removed; a blank line or other content stops the removal, and a marker text node `"\n\n"` (one per expansion, moved, never copied) is placed before the tag's next sibling so later removals stop there | I:878-899 (marker I:878), I:881-899; T:869-884 | MATCH | Behaviour spec §2.8.5 | 05 (hooks added with each tag: 06, 07, 09, 10) |
| K2 | `xacro:eval-comments` / `xacro:eval-comments:off` state machine per sibling loop | I:919-1010; T:1365-1385 | MATCH | | 08 |
| K3 | An evaluated comment containing `--` raises at write time; one ending in `-` writes `--->` | PY:1204-1207 | STRICT | `InvalidComment`, at evaluation | 08 |

### 1.10 Diagnostics

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| W1 | `check_attrs` only warns about unknown attributes on xacro tags | I:269-285 | STRICT | `UnknownAttribute` (`xmlns:*` exempt, I:280). Corpus 0 | with each tag |
| W2 | `xacro.error()` prints and continues | I:219-233; T:1332-1339 | STRICT | R9: `UserError` aborts; the `error` iteration of T:1332-1339 dropped | 12 |
| W3 | `xacro.message()`/`warning()` print and return `''` | I:219-227; T:1332-1339 | MATCH | `Warning::Message`, `Warning::UserWarning` | 12 |
| W4 | `xacro.print_location()` prints the location | I:1090-1103; T:1387-1398 | MATCH | `Warning::PrintLocation` with the `Location` | 12 |
| W5 | Deprecated direct globals warn on each call | I:169-174, I:200-205 | bare `load_yaml`: MATCH (`Warning::DeprecatedCall`). Bare `sorted`, `range`, `abs_filename`, `dotify`: OUT | Corpus: bare `load_yaml` 2/1; others 0 | 15 |

### 1.11 Lexer and `eval_text`

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XL1 | Expression token `${` + no `}` chars + `}`; `${{}}` lexes then fails to parse | I:694, I:240; T:1690-1695 | MATCH | `ExpressionSyntax` (04) | 01 |
| XL2 | Extension token `$(` + no `)` chars + `)` | I:695 | MATCH | | 01 |
| XL3 | Two or more `$` followed by `{` or `(` drop exactly one `$` | I:693, I:723-724; T:578-581 | MATCH | | 01 |
| XL4 | Text tokens; anything else (`a$$b`, trailing `$$`, `a${`, `$(b`) is invalid | I:457-463, I:696; T:583-585, T:1690-1695 | MATCH | `InvalidExpression` | 01 |
| XL5 | One token gives a typed value; several are joined with `str()` | I:725-730 | MATCH | | 01 |
| XL6 | The source inside `${…}` is itself run through eval_text first (so `$(…)` results splice in as source text) | I:703; T:1312-1315 | MATCH | Corpus 24/3 | 04 |
| XL7 | The text inside `$(…)` is run through eval_text before substitution | I:710; T:1317-1320 | MATCH | Corpus 19/5 | 01 |
| XL8 | Surrounding whitespace of an expression is ignored | I:240; T:886-895 | MATCH | | 04 |

### 1.12 Literal coercion (property store, lazy result, macro argument/default/forward)

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XC1 | `'x'` (length ≥ 2) → `x`, no unescaping | I:331-332; T:524-528 | MATCH | Corpus 195/10 | 05 |
| XC2 | Contains `_` → stays `str` | I:337-338; T:1222-1232 | MATCH | | 05 |
| XC3 | Python `int()`: sign, ASCII whitespace, leading zeros | I:339 | MATCH for sign/whitespace. STRICT for leading zeros (`"007"`) | `AmbiguousLiteral` | 05 |
| XC4 | Unicode digits or whitespace | I:339-340 | STRICT | `AmbiguousLiteral` | 05 |
| XC5 | Integers beyond i64 | Python bigint | STRICT | `UnrepresentableLiteral` | 05 |
| XC6 | `float()` re-spells (`"1.50"`→`1.5`, `"1e3"`→`1000.0`, `"0.000041"`→`4.1e-05`) | I:340 | MATCH | Corpus 189/12 | 05 |
| XC7 | `nan`, `inf`, `Infinity`, `1e400` → non-finite | I:340 | STRICT | `UnrepresentableLiteral` | 05 |
| XC8 | `true/True/false/False` → bool | I:341 | MATCH | | 05 |
| XC9 | A coerced bool prints `True`/`False` | I:909 | REDESIGN(ii) | R4: `true`/`false`. Corpus 51/9 | 04 |
| XC10 | A `str` *result* is coerced too | I:354, I:804, I:832; T:1245-1271 | MATCH | | 05 |
| XC11 | `"None"` stays `str` | I:327-344 | MATCH | | 05 |

### 1.13 Boolean values (`get_boolean_value`)

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XB1 | `str`: the four words, else `bool(int(s))`; `"1.0"`, `"yes"`, `""` are errors | I:851-875 | MATCH | `NotBoolean` | 05 |
| XB2 | Non-`str` | I:870-872 | = CD2 | | 06 |
| XB3 | The same rule decides `optional`, `remove`, `lazy_eval` | I:522, I:643, I:668 | MATCH | | 05 |

### 1.14 Stringification into output

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XS1 | `int` decimal; `bool` `True`/`False` | I:909 | int MATCH; bool REDESIGN(ii) | R4 | 04 |
| XS2 | `float` CPython repr | I:909 | MATCH | §2.12 | 04 |
| XS3 | non-finite float reaches text | I:909 | STRICT, now at the producing operation | V19: never representable | 04 |
| XS4 | `None` → `None` | I:909 | STRICT | `NotStringifiable` | 04 |
| XS5 | list/tuple/dict repr | I:909; T:1210-1220 | MATCH; bools lowercase | R4 | 13 |
| XS6 | Functions, namespaces, methods, modules → `<… at 0x…>` | I:909 | STRICT | `NotStringifiable` (R-det) | 04/10/13 |
| XS7 | = E4 | | REDESIGN(ii) | | 11 |
| XS8 | `str` repr escapes Unicode non-printables (Cf, Co, Cn, Zs ≠ space, Zl, Zp, Cc) | CPython `str.isprintable` | MATCH for Cc and White_Space characters; REDESIGN(ii) for Cf/Co/Cn, written literally | R-min: no Unicode category tables. Corpus 0 | 13 |

### 1.15 Arithmetic and evaluator

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XA1 | `/` is true division | `upstream-eval` §4c.1; T:980-993 | MATCH | Corpus 135/6 int/int | 04 |
| XA2 | `//`, `%` floor toward −∞; float `%` takes the divisor's sign | `upstream-eval` §4c.2 | MATCH | operator family completed (D-A, §7 #57) | 04 |
| XA3 | `**`: int**non-negative int stays int; right-associative; `-2**2 = -4`; negative base with fractional exponent → complex | `upstream-eval` §4c.3 | MATCH; complex STRICT | `DomainError` | 04 |
| XA4 | Division by zero, domain errors, `**` overflow raise | T:995-1000 | MATCH | `DivisionByZero`, `DomainError`, `Overflow` | 04 |
| XA5 | Unbounded ints | Python | STRICT | checked i64 → `Overflow` | 04 |
| XA6 | `round(x)` half-even → int; `round(x, n)` → float | `upstream-eval` §4c.8 | MATCH; negative `n` OUT | `UnsupportedConstruct` for negative `n`. Corpus 8/1 one-arg | 14 |
| XA7 | `and`/`or` return an operand; `not` returns bool; comparisons chain; ternary lazy | `upstream-eval` §4d | MATCH | | 04 |
| XA8 | `radians(x) = x * (π/180)`, `degrees(x) = x * (180/π)` | CPython `mathmodule.c` (dep-support: 10⁶/10⁶) | MATCH | exact; no libm | 14 |
| XA9 | `sum()`, version-dependent members | `upstream-eval` §4a.7 | OUT | `UnsupportedConstruct` | — |
| XA10 | `%`-formatting, `str.format`, f-strings | `upstream-eval` §4d.7 | OUT | Corpus 0 | — |
| XA11 | `str.rstrip(chars)` strips a character set | Python | MATCH | `R/husarion_rosbot_ros/…/camera_mount.urdf.xacro:23` | 13 |
| XA12 | Transcendentals and float `**` use the platform libm (CPython) | CPython | REDESIGN(ii) | R7: `libm` crate; may differ from CPython-on-glibc by 1–2 ulp; CPython itself differs across hosts (dep-support §1). `**2` equals the correctly rounded `x*x` | 04 (`**`), 14 |
| XA13 | Float `+ - * /` overflow to inf silently | Python | STRICT | `Overflow` (V19) | 04 |
| XA14 | Bools take part in arithmetic and ordering as 0/1 | Python | STRICT | `TypeMismatch`; `==`/`!=` between bool and number stay MATCH (Python equality) | 04 |
| XA15 | A dict display with a repeated key keeps the last value | Python | STRICT | `DuplicateKey` (same spirit as R3) | 13 |

### 1.16 Substitution `$()`

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XD1 | `$(arg N)`: exactly one argument, split on any whitespace | S:166-182, S:335 | MATCH | da4b384 (`38726b3`). Corpus 1,933/20 | 01 |
| XD2 | `$(find P)` via ament | S:139-155 | MATCH on text; lookup OUT | R1: caller-supplied absolute paths; `UndefinedPackage` | 01 |
| XD3 | `$(env V)` reads `os.environ` | S:57-82 | MATCH semantics, options-sourced | `EnvironmentNotProvided` without `with_environment`; `UndefinedEnv` when missing | 01 (variants), 09 |
| XD4 | `$(optenv V def…)`: default is the remaining words joined by one space | S:99-110 | MATCH, options-sourced | Corpus 15/1 | 09 |
| XD5 | `$(cwd)` (exact text) → `abspath(root_dir)` | I:297-300 | MATCH | `process_str`: `base_dir`, lexically normalised (§2.13); `process_file`: `CwdUnavailable` | 01 |
| XD6 | `$(dirname)` always errors in xacro (no filename in context) | S:113-136 | MATCH (error) | `UnsupportedSubstitution` | 01 |
| XD7 | `$(eval …)` with unrestricted builtins | S:264-288 | STRICT | `UnsupportedSubstitution`. Corpus 0 | 01 |
| XD8 | `$(anon …)` / unknown command | S:332-338 | MATCH | `UnknownSubstitution` | 01 |
| XD9 | Empty `$()` emitted verbatim | S:352-401 | STRICT | `InvalidSubstitution` | 01 |
| XD10 | Second pass resolves `$(find)` inside substituted values; others stay verbatim | S:313-327 | STRICT | `InvalidSubstitution` when an evaluated `$()` body contains `$(` or `)`, or a substituted value contains `$(` | 01 |
| XD11 | Arity errors | S:152-154, S:173-178 | MATCH | `InvalidSubstitution` | 01 |

### 1.17 Globals and `xacro.*`

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XG1 | Direct `list dict map len str float int bool True False min max round` | I:202 | `dict len str float int round`: MATCH. `list bool map min max`: OUT | R1 (not used by tests or corpus): `UnsupportedConstruct` | 13/14 |
| XG2 | Deprecated direct `sorted range load_yaml abs_filename dotify` | I:200-205, I:215-216 | = W5 | | 15 |
| XG3 | All of `math.*`, also bare | I:212 | MATCH for every member except `inf`, `nan` | R1, R7; §2.10. `inf`/`nan` OUT (V19) | 14 |
| XG4 | `python.*`: 35 builtins | I:205, I:207-209 | `python.str`, `python.int`, `python.ord`: MATCH; rest OUT | R1 (corpus `R/clearpathrobotics_…/common.urdf.xacro:79,115`) | 14 |
| XG5 | Names starting with `__` rejected in top-level `co_names` only | I:239-243; T:824-840 | STRICT | `DunderName` for any identifier token starting with `__`, at any depth | 04 |
| XG6 | `__builtins__={}` written into the scope | I:244 | MATCH (cleaner model) | no builtins beyond §2.9 | 04 |
| XG7 | `xacro.arg(n)` returns the raw `str` | I:217; T:1108-1111 | MATCH | marks the arg used | 09 |
| XG8 | `xacro.fatal` raises | I:229-230 | MATCH | `Fatal { message }` | 12 |
| XG9 | `xacro.tokenize(s, sep=',; ', skip_empty=True)`: `sep` pasted into a regex character class | I:154-159; T:365-375 | MATCH for `sep` made of characters other than `\ ] [ ^ -`; STRICT otherwise and for empty `sep` | R1; `UnsupportedConstruct` (the regex meaning of those characters is a Python artefact) | 14 |
| XG10 | `xacro.abs_filename(spec)` joins `dirname(top) or '.'` without normalising | I:69-78; T:1438-1448 | MATCH | | 10 |
| XG11 | `xacro.dotify(d)` = dotted dict wrapper | I:215; T:1456-1463 | MATCH | | 16 |
| XG12 | `xacro.load_yaml` | I:134-151 | MATCH per §2.15 | R2 | 15 |
| XG13 | `xacro.message/warning/error/print_location` accept `print_location=` keyword | I:219-227 | `print_location` keyword: MATCH. Others (`file=`, `end=`, `sep=`, `color=`) OUT | `UnsupportedConstruct` | 12 |

### 1.18 YAML (`xacro.load_yaml`)

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XY1 | Path relative to the current file; pushed on the filestack while loading | I:142-150 | MATCH | string input: `base_dir.join("./x")` | 15 |
| XY2 | YAML 1.1 implicit typing of plain scalars | PyYAML resolver | MATCH where YAML 1.1 and 1.2-core agree; STRICT elsewhere | `YamlAmbiguousScalar`; §2.15.3 | 15 |
| XY3 | Unit tags: `float(safe_eval(text, globals)) * k` | I:113-131 | MATCH on value and order; STRICT when the result is not int/float | `YamlUnitValue`; expression errors surface as their own variant | 15 |
| XY4 | Anchors and aliases | PyYAML | MATCH | redefined anchor → `YamlDuplicateAnchor` (PyYAML errors too) | 15 |
| XY5 | Merge keys `<<`, `=`, block scalars, multiple documents, non-unit tags (`!!int`, `!foo`, non-specific `!`), timestamps, `.inf`/`.nan`, directives | PyYAML | STRICT | `YamlUnsupported`. Block scalars: all Rust parsers differ from PyYAML at end-of-file (dep-yaml §1) | 15 |
| XY6 | null → `None` | PyYAML | MATCH as value; XS4 if printed | | 15 |
| XY7 | Mapping order preserved | PyYAML ≥ 5.1 dict | MATCH | | 15 |
| XY8 | Duplicate keys: last wins silently | PyYAML `constructor.py:354` | STRICT | R3: `YamlDuplicateKey` (Python equality after typing: `1 == 1.0 == True`) | 15 |
| XY9 | Dotted access to a key named like a dict attribute returns the method | I:104-110 | STRICT | `ShadowedAttribute` | 16 |
| XY10 | Missing key raises | I:107-108; T:1510-1517 | MATCH | `MissingKey` | 13 (subscript), 16 (dotted) |
| XY11 | `.get()` returns an unwrapped value | I:104-110 | MATCH | wrapping only changes dotted access, never values | 13 |
| XY12 | Empty stream / null root returns `None` | PyYAML | STRICT | `YamlEmpty`. Corpus 0 | 15 |
| XY13 | Recursive alias builds a cyclic list | PyYAML | STRICT | `YamlRecursiveAlias` | 15 |
| XY14 | Collection used as a key | PyYAML "unhashable key" | MATCH | `YamlUnsupported` | 15 |
| XY15 | Integer beyond i64 | PyYAML bigint | STRICT | `YamlUnsupported` | 15 |
| XY16 | Tab as separator (`a:\tx`), flow continuation lines less indented than the key | PyYAML: error / accept | tab: REDESIGN(iii); flow: MATCH | granit default `strict_indentation = false` | 15 |
| XY17 | Non-UTF-8 YAML file | `open()` locale | STRICT | `InvalidUtf8` | 15 |

### 1.19 Output

| id | Behaviour | Ref | Class | Rule / note | MS |
|---|---|---|---|---|---|
| XO1 | `<?xml version="1.0" ?>` first line | PY:1821 | MATCH | | 01 |
| XO2 | Attributes sorted by qualified name (codepoint order) | X:124-130 | MATCH | R5 | 01 |
| XO3 | 2-space indent; no children → `<x/>`; exactly one Text child (even whitespace-only) → inline; otherwise multi-line skipping empty/whitespace-only Text children | X:131-147; BZ:`expected/conditional_false.xml:6-7` | MATCH | R5 | 01 |
| XO4 | Multi-child Text written as `indent + data + "\n"` (data not stripped); adjacent Text nodes not merged | PY:1109-1110 | MATCH | | 01 |
| XO5 | 3.12 escaping: `& < " >` in text and attributes; raw `\n \t \r` in attributes | PY:296-301, X:108-114 | Text: MATCH. Attributes: REDESIGN(ii) | R-bug: attributes also escape `\n \r \t` as `&#10; &#13; &#9;` (Python ≥ 3.13 behaviour, `X:108-114`), because raw ones change the value on re-parse | 01 |
| XO6 | CDATA written raw, no indent/newline | PY:1216-1219 | MATCH | | 01 |
| XO7 | Banner of 4 comments | I:1112-1124 | REDESIGN(ii) | R5: no banner | — |
| XO8 | Output file, locale encoding | I:1085 | OUT | the library returns a UTF-8 `String` | — |
| XO9 | `--deps` | I:1168-1169 | OUT | R-ng | — |
| XO10 | Process state (environment, cwd, ament index) | S:57-155, I:59 | MATCH semantics via options only | R-det | 01/09 |

### 1.20 Out of scope

| id | Item | Ref | Class | Rule |
|---|---|---|---|---|
| T1 | Command line (`-o`, `--root-dir`, `-q/-v`, `--inorder`) | C:* | OUT | R-ng |
| T2 | Python API (`Table`, `process`, `process_doc`, `parse_macro_arg`, `resolve_macro`, `is_valid_name`) | I:312-415, I:1178 | OUT | R-ng |
| T3 | ament/rospack package lookup | S:139-155 | OUT | R1 Non-Goal |
| T4 | CMake `xacro_add_xacro_file`, `test-xacro-cmake` | `U/cmake/`, `U/test/CMakeLists.txt` | OUT | R-ng, AG pure Rust |
| T5 | Bazel `defs.bzl` rules (expected files are vendored as fixtures) | `U/bazel/defs.bzl` | OUT | R-ng |
| T6 | `scripts/completion.bash` | — | OUT | R-ng |
| T7 | Windows | README Non-Goal | OUT | |
| T8 | `xacro:loop` (not an upstream feature) | `XR/src/features/loops` | OUT, deleted | an unknown macro (P8) |

---

## 2. Target architecture

### 2.1 Module layout (D-B, `TF/src/lib.rs:114-120`)

Flat crate root; every module private; public items re-exported from `lib.rs`. Each area is a directory with `mod.rs` and a sibling `tests.rs` hooked by `#[cfg(test)] mod tests;` at the bottom of `mod.rs`; a large area splits tests under `tests/mod.rs` by area (`TF/src/registry/tests/`). Every file starts with a one-line `//!`; private items are documented. One private `error.rs` per area that owns public errors.

```
src/lib.rs                     crate docs, lints, mod decls, pub use, process_file, process_str
src/options/{mod,error,tests}.rs        XacroOptions, OptionsError                      (01; env 09)
src/engine/mod.rs              Ctx, entry (expand), eval_all, dispatch, attribute rules   (01)
src/engine/error.rs            XacroError, Location, MacroFrame, ExpandError              (01, 03)
src/engine/diagnostic.rs       Expansion, Diagnostic, Warning                              (01, 03)
src/engine/property.rs         xacro:property                                              (05)
src/engine/comments.rs         comment removal marker (05), eval-comments (08)
src/engine/conditional.rs      xacro:if / unless                                           (06)
src/engine/macros.rs           definition, call, xacro:call, binding, defaults, forwarding (07)
src/engine/blocks.rs           insert_block                                                (07)
src/engine/args.rs             xacro:arg                                                   (09)
src/engine/include.rs          xacro:include, ns, optional, xmlns lifting                  (10)
src/engine/element.rs          xacro:element, xacro:attribute, targetNamespace, P4         (11)
src/engine/tests/{mod,…}.rs    document-level crate tests by area
src/dom/mod.rs                 arena Document / Node / NodeId                              (01)
src/dom/read/{mod,tests}.rs    xml-rs events → arena                                       (01)
src/dom/write/{mod,tests}.rs   pretty-print serializer                                     (01)
src/text/{mod,tests}.rs        `$`-lexer and eval_text driver                              (01)
src/subst/{mod,tests}.rs       $() commands                                                (01; env 09)
src/expr/mod.rs                evaluate(): the closed subset's entry point                 (04)
src/expr/error.rs              private ExprError + total From<ExprError> for ExpandError  (04)
src/expr/lex/{mod,tests}.rs    Python-subset tokenizer                                     (04)
src/expr/parse/{mod,tests}.rs  precedence-climbing parser → AST                            (04)
src/expr/eval/{mod,tests}.rs   tree-walking evaluator                                      (04)
src/expr/value/{mod,tests}.rs  Value, Python arithmetic and comparison                    (04)
src/expr/format/{mod,tests}.rs str()/repr(), float repr                                    (04)
src/expr/builtins/{mod,tests}.rs globals, UPSTREAM_GLOBALS, builtin functions             (04; 09–16)
src/expr/math/{mod,tests}.rs   math family                                                 (14)
src/literal/{mod,tests}.rs     coercion, get_boolean_value, int()/float() grammars        (05)
src/scope/{mod,tests}.rs       symbol and macro table arenas, lazy entries, namespaces    (05; macros 07)
src/params/{mod,tests}.rs      macro parameter grammar                                     (07)
src/path/{mod,tests}.rs        abs_filename join, glob, lexical normalisation              (01 cwd; 10)
src/yaml/{mod,tests}.rs        load_yaml: granit events → Value, resolver, unit tags       (15)
```

Integration tests (`TF/tests/` precedent):

```
tests/tests.rs           public API as a downstream crate sees it                (01)
tests/limits.rs          recursion, size and stack limits on 2 MiB threads        (01, grows)
tests/determinism.rs     option insertion order, repeated runs                    (01, grows)
tests/upstream/main.rs   one test crate for all ports (shared harness, no dead code)
tests/upstream/{common,args,bazel,conditionals,document,element,expressions,functions,
                includes,macros,match_xml,messages,pr2,properties,yaml}.rs
tests/upstream/LICENSE   BSD-3-Clause text of ros/xacro (byte copy of tests/fixtures/ros_xacro/LICENSE)
tests/fixtures/ros_xacro/{LICENSE, test/**, bazel/integration_test/{inputs,expected}/**}
tests/test_all.sh
examples/expand.rs       asserting example                                         (17)
analysis/core-rewrite/DESIGN.md   rulings, scope table, decisions (Markdown only)  (17)
```

Stated deviation from TF: `tests/upstream/` is one crate with submodules, because a `common` module shared by several test crates needs `#![allow(dead_code)]`, which AG forbids.

### 2.2 Dependencies, manifest, lints

Final `Cargo.toml` (lines marked with the milestone that adds them):

```toml
[package]
name = "xacro"
version = "0.2.0"                                   # 17 (0.1.3 until then)
edition = "2024"                                    # 01
rust-version = "1.85"                               # 01
description = "Expands xacro documents into URDF without ROS or Python"   # 17
authors = ["Deniz Hofmeister"]                      # 17
license = "MIT"
repository = "https://github.com/deniz-hofmeister/xacro"
documentation = "https://docs.rs/xacro"             # 17
keywords = ["robotics", "urdf", "xacro", "ros", "xml"]                    # 17
categories = ["science::robotics", "parser-implementations"]             # 17
include = ["/src", "/Cargo.toml", "/README.md", "/CHANGELOG.md", "/LICENSE"]   # 01

[dependencies]
# XML reader; the DOM and serializer are this crate's own.
xml = "1.4.0"                                       # (kept)
thiserror = "2.0.21"                                # 01 (bump)
# Host-independent math (`math.*`, float `**`).
libm = { version = "0.2.16", default-features = false }                   # 04
# YAML event parser for `xacro.load_yaml`; typing is this crate's own.
granit-parser = { version = "2.2.0", default-features = false, features = ["error_messages"] }  # 15

[dev-dependencies]
# Independent parser for the upstream test harness.
roxmltree = "0.21.2"                                # 01

[package.metadata.docs.rs]
all-features = true                                 # 17
```

`libm` lands in 04 because float `**` (XA3, XA12) is its first user.

Crate attributes (`src/lib.rs`, from 01; TF precedent `TF/src/lib.rs:90-105` minus the no_std lints):

```rust
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]
#![warn(clippy::pedantic)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing))]
```

No `#[allow]` anywhere (AG). `clippy.toml` (01):

```toml
disallowed-types = [
  { path = "std::collections::HashMap", reason = "iteration order must not reach output (AGENTS determinism)" },
  { path = "std::collections::HashSet", reason = "iteration order must not reach output (AGENTS determinism)" },
]
disallowed-methods = [
  # std's precision for these is documented as non-deterministic; use libm (R7)
  "f64::sin", "f64::cos", "f64::tan", "f64::asin", "f64::acos", "f64::atan", "f64::atan2",
  "f64::sinh", "f64::cosh", "f64::tanh", "f64::asinh", "f64::acosh", "f64::atanh",
  "f64::exp", "f64::exp2", "f64::exp_m1", "f64::ln", "f64::log", "f64::log2", "f64::log10",
  "f64::ln_1p", "f64::powf", "f64::powi", "f64::hypot", "f64::cbrt",
]
```

### 2.3 XML reader (`dom::read`)

xml-rs `EventReader` over a byte slice, configured exactly (dep-xml §5, verified on 63 cases and the corpus):

```rust
xml::ParserConfig::new()
    .trim_whitespace(false)
    .whitespace_to_characters(true)
    .cdata_to_characters(false)
    .ignore_comments(false)
    .coalesce_characters(true)
    .ignore_root_level_whitespace(true)
    .allow_multiple_root_elements(false)
// defaults kept: replace_unknown_entity_references(false), ignore_invalid_encoding_declarations(false),
// ignore_end_of_stream(false), override_encoding(None)
```

Checks the crate adds (dep-xml §6):
1. `Doctype` event → `DoctypeNotSupported`.
2. Iterative build; element depth > `MAX_XML_DEPTH` → `XmlTooDeep`.
3. In-scope namespace bindings > `MAX_XML_NAMESPACES` → `XmlNamespaceLimit`.
4. Encoding (P13): for `process_str` only, `StartDocument.encoding` must equal `utf-8` ignoring ASCII case (xml-rs reports `UTF-8` when there is no declaration; UNVERIFIED detail, check in the M01 unit tests), else `UnsupportedEncoding`.
5. `xmlns` attributes: for each element, the in-scope bindings that differ from the parent's are stored as attributes `xmlns` / `xmlns:p` (minidom keeps declarations as attributes). The predefined `xml`/`xmlns` bindings are never written.
6. Errors: an xml-rs error becomes `XmlSyntax { line, column, message }`, 1-based (xml-rs `TextPosition` fields are 0-based; columns count chars). No xml-rs type is public.
7. Element and attribute names: `prefix:local` reconstructed from `OwnedName`.

Node positions are not tracked (Location has no line numbers; additive later).

### 2.4 DOM (`dom`)

```rust
struct Document { nodes: Vec<Node>, prolog: Vec<NodeId>, root: NodeId, epilog: Vec<NodeId> }
struct NodeId(u32);
enum Node {
    Element { qname: String, attrs: Vec<(String, String)>, children: Vec<NodeId> },
    Text(String), Comment(String), CData(String), Pi { target: String, data: String },
}
```
- Parent links are not stored; the engine walks with explicit indices (`children` vectors are edited in place).
- Deep clone, replace-by-children ("content only"), insert-before and remove are index operations. Removed nodes stay in the arena; `MAX_NODES` bounds total growth.
- Text nodes are never merged after parsing (XO4).
- The attribute order is insertion order; the writer sorts.
- Every included file is parsed into its own `Document` and its root's children are moved (deep-copied) into the main arena.

### 2.5 Serializer (`dom::write`)

Iterative (explicit stack). Output is a `String`.
1. `<?xml version="1.0" ?>` + `\n`.
2. Prolog nodes, root element, epilog nodes, each at indent `""`.
3. Element at indent `ind`:
   - `ind<qname`, then attributes sorted by qualified name (byte order of UTF-8 = codepoint order), each ` name="escaped"`.
   - No children: `/>\n`.
   - Exactly one child and it is Text (CDATA does not count): `>` + escaped text + `</qname>\n`.
   - Otherwise `>\n`; each child except Text that is empty or whitespace-only (`char::is_whitespace`) at indent `ind + "  "`; then `ind</qname>\n`.
4. Text child in the multi-child case: `ind2 + escaped(data) + \n` (data written as is, not stripped).
5. Comment: `ind<!--data-->\n`. A comment whose data contains `--` or ends with `-` cannot be written (K3; caught at evaluation).
6. PI: `ind<?target data?>\n`; the space is written even when data is empty (`<?target ?>`), as upstream does.
7. CDATA: `<![CDATA[data]]>` raw, no indent, no newline.
8. Escaping: text and attributes replace `&`→`&amp;`, `<`→`&lt;`, `"`→`&quot;`, `>`→`&gt;`; attributes additionally `\n`→`&#10;`, `\r`→`&#13;`, `\t`→`&#9;` (XO5).
9. No banner (R5).

### 2.6 Values (`expr::value`)

```rust
enum Value {
    None, Bool(bool), Int(i64), Float(f64 /* always finite */), Str(Rc<str>),
    List(Rc<[Value]>), Tuple(Rc<[Value]>), Dict(Rc<Dict>),          // 13
    Namespace(TableId),                                              // 10
    Module(Module),          // `xacro` (09), `math`, `python` (14)
    Builtin(Builtin),        // a callable global or module member: 09 (`xacro.arg`)
    Method(Rc<(Value, Method)>),                                     // 13
}
struct Dict(Vec<(Value, Value)>);   // insertion order, Python key equality
```
- Variants land with their first producer (milestone in comment). Milestone 04 has no callables: the grammar parses calls, and calling anything is `UnsupportedConstruct` until 09.
- The YAML/dotify "dotted" mark (16) is a `bool` field on `List` and `Dict` added in 16: values reached through a dotted container are dotted (I:81-110).
- **Finite invariant**: the only constructor of `Value::Float` is a checked one; non-finite → the operation's error (V19).
- Containers are immutable (no mutating methods in the subset), so sharing via `Rc` is sound. Each expansion is single-threaded; nothing `Rc` crosses the API (`Expansion` holds `String`s).
- Hashable (usable as dict keys): `None`, `Bool`, `Int`, `Float`, `Str`, `Tuple` of hashables. Key equality is Python `==` (`1 == 1.0 == True`).

### 2.7 Scopes (`scope`)

- Symbol tables: arena `Vec<Table>`, `Table { parent: Option<TableId>, entries: BTreeMap<String, Entry> }` (05; `kind: Local | Namespace` lands in 10 with the first namespace table); `Entry = Lazy(Rc<str>) | Resolving | Value(Value) | Block(BlockRef)`. Block keys are `"*x"` (single block: an element node) and `"**x"` (multi-block: a wrapper whose children are inserted).
- The root of every chain is the immutable globals table, built once per expansion from §2.9.6.
- Lookup walks parents. A namespace table's parent is the table active at the include site (I:513).
- Lazy resolution (S1, S3): mark the entry `Resolving`, evaluate its text in the **owning** table, coerce a `Str` result (§2.11), memoise. Meeting `Resolving` → `CircularProperty { chain }`, the chain listing names from the outermost resolution to the repeated name (T:916: `a2 -> a -> a2`). Each nested resolution counts toward `MAX_DEPTH`.
- `remove` only in the current table (S7). `scope="global"` targets the outermost non-globals table; `scope="parent"` targets the parent, skipping namespace tables when the current table is a macro scope (I:673-680).
- Macro tables: a separate arena with the same shape; a namespace's macro table has **no** parent (I:513). `Macro { body: NodeId, params: Vec<Param>, file: Option<PathBuf> }`.
- Collisions (S22): only between a namespace and a property, or a namespace and a macro, in the same table.
- Tables are never freed during one expansion.

### 2.8 Engine (`engine`)

#### 2.8.1 Context

```rust
struct Ctx<'o> {
    options: &'o XacroOptions,
    base_dir: Option<PathBuf>,        // Some for process_str (absolute)         01
    doc: Document,                                                                // 01
    args: BTreeMap<String, ArgState>, // seeded from options; ArgState { value, used } 01; caller 09
    files: Vec<Option<PathBuf>>,      // filestack; push/pop via a scoped helper  01
    diagnostics: Vec<Diagnostic>,                                                 // 01
    symbols: Scopes,                                                              // 05
    marker: NodeId,                   // the moving "\n\n" text node              05
    depth: usize,                     // lazy resolution (05); eval_all, calls, includes (07)
    macros: MacroScopes, macro_stack: Vec<MacroFrame>,                            // 07
    nodes_created: usize,                                                         // 07
}
```
Every field lands with its first reader (K6).

#### 2.8.2 `eval_all(element, table)` (I:902-1012, behaviour)
1. Attributes, in document order: a `xacro:*` attribute is an error (P7) except the carve-outs; every other attribute becomes `str(eval_text(value))`; then `xmlns:xacro` is removed. Structural checks of the element (unknown attributes on a xacro tag) run before any evaluation.
2. Children are walked by index; the next sibling is captured before each child is processed (P1). An element child dispatches on its literal qualified name: `xacro:insert_block`, `xacro:include`, `xacro:property`, `xacro:macro`, `xacro:arg`, `xacro:element`, `xacro:attribute`, `xacro:if`, `xacro:unless`, `xacro:call`; any other `xacro:*` is a macro call (P8); anything else recurses.
3. A Text child: `str(eval_text(data))`; non-empty after trimming disables comment evaluation (K2). A Comment child: K2 state machine.
4. After the root: `Warning::UnusedArgument` for each caller mapping that no `xacro:arg` declared and no `$(arg)`/`xacro.arg` read, in key order (A6).

The first failure in document and evaluation order wins.

#### 2.8.3 Macro parameter grammar (`params`, M5–M11), behaviour

`params` is split into specs separated by XML whitespace (any of space, `\t`, `\n`, `\r`), except inside a quoted default, a `${…}` or a `$(…)`. Each spec:
- `*name` / `**name`: block parameter; any `=`/`:=` after it is `BlockParameterDefault`.
- `name` alone: required.
- `name=VALUE` or `name:=VALUE`: VALUE is `^` (forward, no default), `^|` + DEFAULT (forward, else default), or DEFAULT. An empty DEFAULT after `:=`/`=` without `^` is `EmptyDefault`.
- DEFAULT is a concatenation of pieces up to the next whitespace outside quotes: `'…'`, `"…"` (quotes kept: they are stripped later by coercion XC1, T:524-528), `${…}`, `$(…)`, or any run of non-whitespace non-quote characters; a quoted piece may contain whitespace.
- `name` must satisfy S5 (`InvalidParameterName`); duplicates → `DuplicateParameter`.
- An empty or whitespace-only `params` means no parameters (M7).

#### 2.8.4 Macro call (I:780-848), behaviour
1. Resolve the macro by name in the caller's macro chain; `a.b.m` resolves `m` in namespace `a`'s namespace `b` (M21). Undefined → `UndefinedMacro`.
2. Each call attribute must name a remaining non-block parameter (M12); its value is evaluated in the caller, coerced, and bound eagerly (M13). A parameter named like an upstream global adds `Warning::RedefinedGlobal` (S20).
3. The call element's children are expanded in the caller (M14) — `property`/`macro`/`arg` children are `UnexpectedContent` (M15), non-whitespace text is `UnexpectedContent` (M16), comments are dropped.
4. Block parameters bind the remaining element children in order (M17).
5. Remaining non-block parameters: forward (`^`) looks the name up in the caller's chain incl. globals (M19), else the default evaluated in the caller's scope (M18; `SiblingDefault` check); none → `MissingParameters { params }` in declaration order.
6. The body (a deep copy of the macro element's children) is expanded in a new table whose parent is the caller's table (M20) or the namespace's table (M21), with a new macro table likewise. `MacroFrame { name, file }` is pushed for Location.
7. Comments before the call are removed (K1); the body element's `xmlns:*` attributes are lifted to the call's parent (M24, I12); the call element is replaced by the expanded body's children.

#### 2.8.5 Comment removal (K1), behaviour

Given a xacro tag N about to be removed or replaced:
- Starting at N's previous sibling, repeat: if the sibling is a Text node that is whitespace-only and contains at most one `\n`, step over it to its previous sibling (once per round); then, if the current sibling is a Comment, delete it and continue with its previous sibling; otherwise stop.
- On stopping: if N has a next sibling and that sibling is not the marker, move the marker (a Text node `"\n\n"` created once per expansion) so it sits directly before N's next sibling (removing it from wherever it was).
- Because the marker contains two newlines it is never stepped over, so comments before it survive later removals. It is whitespace-only, so the writer drops it unless it becomes an element's only child (XO3) — upstream does the same.
- Called for property, macro, include, arg, if/unless, and after a macro call (I:548, 602, 634, 959, 980, 841).

#### 2.8.6 Includes — see §2.14. Conditionals — CD1–CD4 (the kept element's children replace it). `xacro:element`/`attribute` — E1–E6. eval-comments — K2: a Comment child containing `xacro:eval-comments` sets the state to "on" unless it also contains `xacro:eval-comments:off`, and is deleted; while on, comments are `str(eval_text(data))`; any element child or non-blank text turns it off.

### 2.9 Expression language: the closed subset (`expr`)

The subset is R1: tests ∪ corpus ∪ full `math` ∪ `xacro.tokenize`, plus the completed operator families `<=`, `>=`, `//`, `%`, `is None` / `is not None` (settled under D-A, §7 #57; flagged for the maintainer's review at merge). Everything else is `UnsupportedConstruct { expr, construct }` naming the construct, or `UndefinedName` for a name that is neither in scope nor in `UPSTREAM_GLOBALS`.

#### 2.9.1 Tokens
- Identifiers: ASCII `[A-Za-z_][A-Za-z0-9_]*`; a non-ASCII identifier character is `UnsupportedConstruct`. Any identifier starting with `__` is `DunderName` (XG5), checked before parsing so `"".__class__` fails even in otherwise unsupported syntax.
- Keywords: `and or not in is if else for None True False`; other Python keywords (`lambda yield await import def class …`) are `UnsupportedConstruct`.
- Numbers: decimal int without leading zeros (except `0`) and without `_`; float `1.`, `.5`, `1.5`, `1e5`, `1.5e-3`, `1E+3`. Hex/octal/binary, `_`, imaginary `j`, leading-zero ints → `UnsupportedConstruct`. A literal whose value is not finite (`1e400`) → `UnrepresentableLiteral`; an int beyond i64 → `UnrepresentableLiteral`.
- Strings: `'…'` / `"…"`, optional `u`/`U` prefix; escapes `\\ \' \" \n \r \t \xNN \uNNNN \UNNNNNNNN` and backslash-newline; any other escape → `UnsupportedConstruct`. `r`/`b`/`f` prefixes, triple quotes, and adjacent-literal concatenation → `UnsupportedConstruct`.
- Operators/punctuation: `+ - * / // % ** == != < <= > >= ( ) [ ] { } , : .` and `=` (keyword arguments only). Bitwise `| & ^ ~ << >>`, `@`, `:=`, `;`, `->` → `UnsupportedConstruct`.

#### 2.9.2 Grammar (precedence low → high)

```
expr        := or_test [ 'if' or_test 'else' expr ]
or_test     := and_test ( 'or' and_test )*
and_test    := not_test ( 'and' not_test )*
not_test    := 'not' not_test | comparison
comparison  := sum ( comp_op sum )*                 # chained: a < b < c
comp_op     := '<' | '>' | '==' | '>=' | '<=' | '!=' | 'in' | 'not' 'in' | 'is' | 'is' 'not'
sum         := term ( ('+' | '-') term )*
term        := factor ( ('*' | '/' | '//' | '%') factor )*
factor      := ('+' | '-') factor | power
power       := primary [ '**' factor ]              # right-associative; -2**2 == -4
primary     := atom ( '(' [args] ')' | '[' subscript ']' | '.' NAME )*
args        := arg ( ',' arg )* [',']   ;  arg := expr | NAME '=' expr   (keywords after positionals)
subscript   := expr | [expr] ':' [expr] [':' [expr]]
atom        := NAME | NUMBER | STRING | 'None' | 'True' | 'False'
             | '(' ')' | '(' expr ')' | '(' expr ',' [expr (',' expr)* [',']] ')'
             | '[' [expr (',' expr)* [',']] ']' | '[' expr 'for' target 'in' or_test ['if' or_test] ']'
             | '{' [expr ':' expr (',' expr ':' expr)* [',']] '}'
target      := NAME | NAME (',' NAME)+ | '(' NAME (',' NAME)+ ')'
```
- `is` / `is not` only with `None` on the right; otherwise `UnsupportedConstruct`.
- Set displays, dict/set comprehensions, nested `for`, starred arguments, lambda, slices assignment, conditional imports: `UnsupportedConstruct`.
- Nesting deeper than `MAX_EXPR_DEPTH` (parser and evaluator) → `ExpressionTooDeep`.
- Milestones (each grammar piece lands with its first evaluator use, so no AST field is unread):
  - 04: everything except calls, subscripts/slices, list/tuple/dict displays and comprehensions; a `(` call trailer, `[` trailer or display is `UnsupportedConstruct` at parse time. Attribute access parses; evaluating it is `UnsupportedConstruct { construct: "attribute .NAME" }` until a target kind exists, so the AST `name` field has a reader. A display or trailer whose closing bracket is missing is `ExpressionSyntax`; a syntactically complete one is `UnsupportedConstruct`.
  - 09: call trailers with positional arguments (first callable: `xacro.arg`).
  - 13: subscripts, slices, displays, comprehensions, keyword arguments (first user: `dict(k=v)`; the message functions' `print_location=` keyword is wired here too).

#### 2.9.3 Operators (Python semantics; operands `None Bool Int Float Str List Tuple Dict`)
- Arithmetic `+ - * / // % **`, unary `+ -`:
  - int ∘ int: checked i64 (`Overflow`); `/` always float: both operands converted to f64 exactly (|n| ≤ 2⁵³, else `Overflow`) then divided.
  - mixed int/float: the int converts exactly (|n| ≤ 2⁵³ else `Overflow`).
  - `//`, `%`: result has the divisor's sign (floor semantics). Float `%`: `r = fmod(a, b)`; if `r != 0` and `sign(r) != sign(b)`, `r += b`; a zero result takes the sign of `b`. Float `//`: `(a - r) / b` with `r` as above, then floored; `-0.0` results follow Python (`-1.0 // 1.0 == -1.0`, `1.0 // -inf` impossible: no inf). Int `//`/`%`: floor division / modulo with checked arithmetic. Zero divisor → `DivisionByZero`.
  - `**`: int ** int ≥ 0 → checked int; int ** negative int → float (`0 ** -1` → `DivisionByZero`); float or mixed → `libm::pow`; a negative base with a non-integral float exponent → `DomainError`; a non-finite result → `Overflow`.
  - `str + str`, `list + list`, `tuple + tuple`; `str|list|tuple * int` and `int * …` (negative → empty); results bounded by `MAX_STRING_BYTES` / `MAX_SEQUENCE_LEN` → `SizeLimit`. Any other operand combination → `TypeMismatch`.
  - Bool operands in arithmetic or ordering → `TypeMismatch` (XA14).
- Comparison: `==`/`!=` follow Python for every pair (numbers compare by value incl. bool; different kinds unequal; containers element-wise). Ordering `< <= > >=`: numbers (int/float exact comparison, ints beyond 2⁵³ against floats → `Overflow`), str (codepoint order), list/tuple (lexicographic); else `TypeMismatch`. Chains evaluate each operand once and stop at the first false.
- `in` / `not in`: substring for str in str; element equality for list/tuple; key equality for dict; else `TypeMismatch`.
- `and`/`or` return an operand, short-circuit; `not` returns bool. Truthiness (operands of `and/or/not/if`): `None` false; bool; int ≠ 0; float ≠ 0.0; non-empty str/list/tuple/dict; namespaces, modules, builtins, methods → `TypeMismatch` (no Python truthiness for objects).
- Ternary: only the selected branch is evaluated.

#### 2.9.4 Subscripts, attribute access, calls
- `seq[i]` on str (by code point), list, tuple; negative from the end; out of range → `IndexOutOfRange`; non-int index → `TypeMismatch`.
- Slices `[a:b:c]` with Python clamping; step 0 → `DomainError`.
- `dict[key]` → value; missing → `MissingKey`.
- `x.name`: Namespace member, falling back along the namespace's parent chain (I:368-369); Module member; dotted container key (16); str/dict method (13). A name a dict/Namespace attribute would shadow upstream (`items keys values get pop copy update clear setdefault popitem fromkeys`, and Table attributes `parent root depth top`) on a Namespace or dotted container → `ShadowedAttribute`.
- Calls: positional then keyword arguments; only builtins and methods are callable; anything else → `TypeMismatch`.

#### 2.9.5 Builtins, modules and methods (complete list)

| Name | Behaviour | MS |
|---|---|---|
| `True False None` | literals | 04 |
| `str(x)` | §2.12 text of `x` (R4 bools) | 14 |
| `int(x)` | int → same; bool → 0/1; float → truncate (beyond i64 → `Overflow`); str → ASCII `int()` grammar (sign, surrounding ASCII whitespace, decimal digits, `_` between digits) else `TypeMismatch` | 14 |
| `float(x)` | int/bool → exact or `Overflow` beyond 2⁵³; str → ASCII `float()` grammar incl. `inf`/`nan` spellings, non-finite → `UnrepresentableLiteral` | 14 |
| `round(x[, n])` | half-even → int (`Overflow` beyond i64); `n ≥ 0`: `float(format(x, fixed n))` (Rust `{:.n$}` formatting is exact with half-even ties — probe in `scratchpad/v3probe/r.rs`); int `x` with `n` returns int; negative `n` → `UnsupportedConstruct` | 14 |
| `len(x)` | str (code points), list, tuple, dict | 13 |
| `dict(k=v, …)` | keyword form only; any positional argument → `UnsupportedConstruct`; `dict()` → `{}` | 13 |
| `python.str`, `python.int`, `python.ord` | as `str`, `int`; `ord(c)` for a one-character str | 14 |
| `math.*` and bare names | §2.10 | 14 |
| `xacro.arg(name)` | the arg's raw `str`, marks it used; undefined → `UndefinedArg` | 09 |
| `xacro.abs_filename(spec)` | I:69-78 join (§2.14); `str` | 10 |
| `xacro.message(*args, print_location=False)`, `xacro.warning(*args, print_location=True)` | `Warning::Message`/`UserWarning { text }` with the args' `str()` joined by one space; with `print_location` a second diagnostic `PrintLocation`; return `''` | 12 |
| `xacro.error(*args, …)` | `UserError { message }` (R9) | 12 |
| `xacro.fatal(*args)` | `Fatal { message }` | 12 |
| `xacro.print_location()` | `Warning::PrintLocation`; returns `''` | 12 |
| `xacro.tokenize(s, sep=',; ', skip_empty=True)` | split `s` at every character of `sep`; drop empty pieces unless `skip_empty` is false; returns a list of str (XG9 restrictions) | 14 |
| `xacro.load_yaml(path)`, bare `load_yaml(path)` (+ `DeprecatedCall`) | §2.15 | 15 |
| `xacro.dotify(d)` | dotted copy of a dict (shallow mark; values reached through it are dotted) | 16 |
| str methods `lower()`, `split(sep=None, maxsplit=-1)`, `startswith(prefix)` (str or tuple of str), `rstrip(chars=None)` | Python semantics; `split()` with no sep splits on ASCII + Unicode whitespace runs | 13 |
| dict method `get(key, default=None)` | Python semantics | 13 |

Everything else in `UPSTREAM_GLOBALS` (e.g. `list bool map min max sorted range`, `python.zip`, `math.inf`) → `UnsupportedConstruct`.

#### 2.9.6 Global name sets (`expr::builtins`)
- **Globals table** (resolvable): the builtins above, `math`, `python`, `xacro` modules, every IN math member as a bare name.
- **`UPSTREAM_GLOBALS`** (a constant name list; resolvable or not): `list dict map len str float int bool True False min max round sorted range python math xacro load_yaml abs_filename dotify` + every CPython 3.12 `math` member: `acos acosh asin asinh atan atan2 atanh cbrt ceil comb copysign cos cosh degrees dist e erf erfc exp exp2 expm1 fabs factorial floor fmod frexp fsum gamma gcd hypot inf isclose isfinite isinf isnan isqrt lcm ldexp lgamma log log10 log1p log2 modf nan nextafter perm pi pow prod radians remainder sin sinh sqrt sumprod tan tanh tau trunc ulp` (CPython 3.14 adds `fma`, 3.13; verified with `python3 -I -c 'import math; …'` on 3.14.10, minus `fma` — the 3.12 list itself is UNVERIFIED). Module member lists: `python.*` = the 33 names of I:207-209 plus `sorted`, `range` (I:205); `xacro.*` = `load_yaml abs_filename dotify arg message warning error print_location fatal tokenize`.
- Uses: `RedefinedGlobal` (S20), `ShadowedGlobal` for `default` and `^` on upstream globals (S10a, M19), `UnsupportedConstruct` vs `UndefinedName`.

### 2.10 Math family (`expr::math`, milestone 14; R1, R7)

All functions accept int, float or bool arguments where CPython does (converted exactly; ints beyond 2⁵³ → `Overflow`), return float unless stated, and raise `DomainError { function }` where CPython raises ValueError and `Overflow` where CPython raises OverflowError or the result is not finite. Source column: **libm** = the `libm` crate function of the same name; **exact** = computed exactly in Rust (correctly rounded by IEEE or integer arithmetic; std methods allowed here are not in `disallowed-methods`).

| Members | Source | Notes |
|---|---|---|
| `pi e tau` | constants (`std::f64::consts`) | |
| `inf nan` | OUT | non-finite values are unrepresentable (V19) |
| `sin cos tan asin acos atan atan2 sinh cosh tanh asinh acosh atanh` | libm | domain per CPython (e.g. `asin(2)`, `atanh(1)` → `DomainError`) |
| `exp exp2 expm1 log log2 log10 log1p cbrt` | libm | `log(x, b)` = `libm::log(x) / libm::log(b)` (dep-support: equals CPython in 10⁵/10⁵); `log(0)` → `DomainError` |
| `pow(x, y)` | libm | always float; CPython's special cases (`pow(0, -1)` → `DomainError`, negative base with non-integral exponent → `DomainError`) |
| `sqrt` | exact (`f64::sqrt`, correctly rounded) | negative → `DomainError` |
| `hypot(*xs)` | 2 args: libm `hypot`; other arities: scale by the largest magnitude, sum squares with `fsum`, `sqrt`, rescale | CPython uses its own algorithm (< 1 ulp); last-bit differences possible (§6 #6) |
| `dist(p, q)` | `hypot` of the coordinate differences | equal-length sequences, else `DomainError` |
| `degrees radians` | exact formula `x * (180/π)`, `x * (π/180)` | XA8 |
| `fabs copysign fmod remainder ldexp frexp modf nextafter(x, y, steps=1) ulp trunc floor ceil` | exact | `floor ceil trunc` return int (`Overflow` beyond i64); `frexp` returns `(float, int)`; `modf` returns `(frac, int part)` as floats; `fmod(x, 0)` → `DomainError` |
| `isfinite isinf isnan isclose(a, b, rel_tol=1e-09, abs_tol=0.0)` | exact | return bool |
| `fsum(iterable) prod(iterable, start=1) sumprod(p, q)` | exact | `fsum`: correctly rounded sum of the exact values; `prod`: left fold with Python `*`; `sumprod`: correctly rounded exact dot product (CPython 3.12 claims extended precision; differences UNVERIFIED, R10 tolerance) |
| `erf erfc lgamma` | libm (same name); `gamma` | `libm::tgamma` | `gamma` at non-positive integers → `DomainError` |
| `factorial comb perm gcd lcm isqrt` | exact integer arithmetic | int arguments only (`TypeMismatch` for float); checked i64 |

Bit pins: tests pin a handful of libm results bit for bit with a comment naming `libm 0.2.16` (TF `rotation/tests.rs:986-993` precedent), so a libm upgrade that moves a bit is noticed.

### 2.11 Coercion and booleans (`literal`)

`coerce(text: &str) -> Result<Value, ExprError>`, called at exactly three sites: property store, lazy-resolution result, macro argument/default/forward (S2, XC10). Rules in order:
1. Length ≥ 2 and starts and ends with `'` → `Str` of the inside (XC1).
2. Contains `_` → `Str` (XC2).
3. Trim ASCII whitespace (` \t\n\r\x0b\x0c`). If the trimmed text still contains a non-ASCII character for which `char::is_whitespace` or `char::is_numeric` holds, and removing that consideration would leave a numeric spelling, → `AmbiguousLiteral` (XC4; over-approximation: any non-ASCII numeric or whitespace character in otherwise numeric-looking text errors — documented loud false positive).
4. `[+-]?[0-9]+`: a leading `0` followed by a digit → `AmbiguousLiteral`; else checked i64 or `UnrepresentableLiteral` (XC3, XC5).
5. Python `float()` ASCII grammar (`[+-]?` then digits with optional `.` and fraction, or `.` fraction, optional `[eE][+-]?digits`; or `inf`/`infinity`/`nan` in any case): integer-part leading-zero rule as in 4; non-finite or overflowing → `UnrepresentableLiteral` (XC6, XC7).
6. `true True false False` → `Bool` (XC8).
7. Otherwise `Str` (XC11).

`get_boolean_value(value)` (XB1–XB3, CD1, CD2): `Str`: the four words, else the int grammar of rule 4 (`"1"`, `"0"`, `" 1 "`) → `≠ 0`; anything else (incl. `"1.0"`, `""`) → `NotBoolean`. `Bool` → itself. `Int` → `≠ 0`. Every other value (float — R9 —, None, containers, namespaces, callables) → `NotBoolean { condition, value }`.

### 2.12 Text of a value (`expr::format`, R4)

`str(v)`:
- `None` → `NotStringifiable` when it reaches output text (XS4); inside a container repr it is `None`.
- `Bool` → `true` / `false` (R4) — in output, in `str()`, and inside container repr.
- `Int` → decimal.
- `Float` → CPython `repr`:
  1. Digits: the shortest decimal digit string d₁…dₙ that reads back to exactly `x`; among strings of that length, the one closest to `x`; an exact tie goes to the even last digit. Implementation (dep-support §2, verified 0 mismatches over 1,732,516 values): n = digit count of `format!("{x:e}")`; `exact = format!("{x:.p$e}", p = n - 1)`; use `exact` if it parses back to `x`, else the `{:e}` digits.
  2. With decimal exponent `k` (value = 0.d₁…dₙ × 10^k, `decpt = k`): scientific iff `decpt <= -4 || decpt > 16`: `d₁[.d₂…dₙ]e±XX` with at least two exponent digits (`1e+16`, `1e-05`, `1.2345678901234568e+17`); otherwise fixed notation with at least one fractional digit (`21.0`, `0.0001`, `9999999999999998.0`).
  3. `-0.0` → `-0.0`.
- `Str` → itself.
- Containers → repr: `[a, b]`, `(a,)`, `()`, `(a, b)`, `{k: v}` in insertion order, elements by repr: strings quoted with `'` unless they contain `'` and no `"`; escapes `\\`, the quote, `\n`, `\r`, `\t`; other characters for which `char::is_control()` or (`char::is_whitespace()` and not space) holds → `\xNN` (< 0x100), `\uNNNN` (< 0x10000) or `\UNNNNNNNN`; everything else literal (XS8).
- Namespace, Module, Builtin, Method → `NotStringifiable { type_name }` (XS6).

### 2.13 Substitution args (`subst`)

Input: the body of one `$(…)` token after eval_text (XL7).
1. A body that contains `$(` or `)` (from a `${}` result) → `InvalidSubstitution` (XD10); so does a substituted value (arg, env or package text) that contains `$(` (a `)` alone is inert and stays verbatim). An empty or whitespace-only body → `InvalidSubstitution` (XD9).
2. Exactly `cwd` (the token was `$(cwd)`, before trimming) → `process_str`: `base_dir` lexically normalised as `os.path.abspath` would (drop `.` components, resolve `..` lexically, collapse repeated separators, no trailing separator; `/..` stays `/`); `process_file` → `CwdUnavailable`. Non-UTF-8 → `NonUtf8Path`.
3. Split on whitespace: command + arguments.
   - `arg NAME` (exactly 1 argument) → the arg's value, marks it used; undefined → `UndefinedArg`.
   - `find PKG` (exactly 1) → the package path's text (UTF-8 guaranteed at insertion); unknown → `UndefinedPackage`.
   - `env VAR` (exactly 1), `optenv VAR [DEFAULT…]` (≥ 1; default = the remaining words joined by one space) → from `with_environment` vars; without them `EnvironmentNotProvided`; `env` of a missing var → `UndefinedEnv`.
   - `dirname`, `eval` → `UnsupportedSubstitution`. Anything else → `UnknownSubstitution`.
   - Wrong argument count → `InvalidSubstitution`.

### 2.14 Includes and paths (`path`, `engine::include`)

- **Resolve** (I1, XG10): `spec` absolute → `spec`; else `dirname(top)` joined with `spec`, where `top` is the innermost filestack entry, `dirname("")`/`None` → `.`. Python `os.path.join`/`dirname` semantics on text, no normalisation; this text is also what `xacro.abs_filename` returns. `NonUtf8Path` applies to `$(cwd)` and to path text derived from a non-UTF-8 `process_file` path (include/YAML resolution, `xacro.abs_filename`).
- **Open** (I1a): `process_str` opens `base_dir.join(resolved)`; `process_file` opens `resolved` as given (relative paths are resolved by the OS against the process's working directory, as `std::fs` does; documented).
- **Glob** (I2): when the evaluated spec contains `*`, `?` or `[`: per path component, match directory entries with `*`, `?`, `[…]` (ranges, `!` negation; `]` first in a set is literal); entries starting with `.` match only a pattern component starting with `.`; `**` is two `*`; results sorted by byte order of the UTF-8 path text; non-UTF-8 entries are skipped. No match → `GlobNoMatch` unless `optional`.
- **Optional** (I5): only `NotFound` when opening this include's own resolved file is swallowed.
- **Processing**: push `Some(resolved)` on `files`; parse; evaluate the included root's attributes (I10); expand its children in the include's tables (namespace tables if `ns`); lift its root's `xmlns:*` to the include element's parent (I11, I12); replace the include element by the children; pop (scoped helper pops on every path).
- **ns** (I8, S22): `ns` evaluated; must be a `str` valid name (S5); creates a namespace symbol table (parent = current) and macro table (no parent).

### 2.15 YAML (`yaml`, milestones 15–16; R2, R3)

#### 2.15.1 Parser use
`granit_parser::Parser::new_from_str_with_options(text, opts)` with `opts = Options::default()` plus `emit_anchor_events = true`, `disallow_directives = true`, `block_nesting_limit = MAX_YAML_DEPTH`; `strict_indentation` left `false`. Iterate `Result<(Event, Span), ScanError>`:
- `ScanError` → `YamlSyntax { line: marker().line(), column: marker().col() + 1, message: info() }`.
- `Span.start.line()`, `.col() + 1` give node positions for semantic errors.
- Events used: `DocumentStart`, `Scalar(text, style, anchor_id, tag)`, `SequenceStart(_, anchor_id, tag)`, `MappingStart(_, anchor_id, tag)`, `SequenceEnd`, `MappingEnd`, `Alias(id)`, `Anchor(id, name)`.
- API names are from the working prototype `scratchpad/depprobe-yaml/probe/src/bin/typed_granit.rs` (granit-parser 2.2.0; read for API usage, do not copy its regex resolver).

#### 2.15.2 Loader rules
1. File read as bytes; not UTF-8 → `InvalidUtf8 { path }`; BOM stripped by the parser.
2. Exactly one document: a second `DocumentStart` → `YamlUnsupported { feature: "multiple documents" }`; no document or a null root → `YamlEmpty`.
3. Iterative build with an explicit stack; depth > `MAX_YAML_DEPTH` → `YamlTooDeep`.
4. Anchors: a name defined twice → `YamlDuplicateAnchor`; an alias to a still-open anchor → `YamlRecursiveAlias`; alias expansion copies the value; total nodes after expansion > `MAX_YAML_NODES` → `SizeLimit`.
5. Tags: on scalars only, `handle + suffix` ∈ {`!radians`, `!degrees`, `!meters`, `!millimeters`, `!foot`, `!inches`} → unit value (2.15.4). Any other tag, any tag on a collection, non-specific `!` → `YamlUnsupported`.
6. Styles: single/double-quoted untagged → `Str`; block (literal/folded) → `YamlUnsupported`; plain untagged → resolver (2.15.3).
7. Mapping keys: typed by the same rules; a collection key → `YamlUnsupported`; a key equal (Python equality after typing) to an earlier key → `YamlDuplicateKey` (R3); order kept.
8. Result: `Value` (None/Bool/Int/Float/Str/List/Dict), marked dotted (16).

#### 2.15.3 Plain-scalar resolver (behaviour)
Accept a plain scalar only when its YAML 1.1 (PyYAML 6 SafeLoader) reading and its YAML 1.2.2 core-schema reading give the same type and value; the value is then that value. Otherwise `YamlAmbiguousScalar` ("quote it or use a spelling both versions read alike"), except the `YamlUnsupported` cases below. The accepted set, stated directly:
- **null**: `~`, `null`, `Null`, `NULL`, empty.
- **bool**: `true True TRUE false False FALSE`.
- **int**: `[-+]?(0|[1-9][0-9]*)` (i64, else `YamlUnsupported`); `0x[0-9a-fA-F]+` (no sign, no `_`); a leading-zero decimal whose octal and decimal readings agree (all digits 0–7 and value < 8, e.g. `007`, `-00`).
- **float**: `[-+]?[0-9]+\.[0-9]*` and `\.[0-9]+` (no sign before a leading `.`), each optionally followed by `[eE][-+][0-9]+` (the exponent sign is required); finite.
- **str**: everything both readings leave a string (e.g. `hello`, `y`, `n`, `0X1F`, `tRue`, `nULL`).
- **ambiguous** (examples, from PyYAML 6.0.3 runs in dep-yaml): `yes No on OFF`, `010`, `09`, `0o17`, `0b101`, `-0x1F`, `0x_1F`, `1_000`, `1:30`, `190:20:30.15`, `1e5`, `1e-5`, `1.0e5`, `12e03`, `-.5`, `+.5`, `1._5`.
- **unsupported**: timestamps (`2001-12-14`), `<<`, `=`, `.inf`, `-.Inf`, `.nan`, integers beyond i64.
The §2.15.3 lists are the unit-test vector set; their expected verdicts are PyYAML 6.0.3 behaviour as recorded in `scratchpad/depprobe-yaml/out/` (never this crate's output).

#### 2.15.4 Unit tags (I:113-131)
Value = `float(evaluate(text, globals-only scope)) * k`, with `k`: `!radians` 1.0, `!degrees` π/180 (= `std::f64::consts::PI / 180.0`), `!meters` 1.0, `!millimeters` 0.001, `!foot` 0.3048, `!inches` 0.0254. `text` is the scalar text after YAML unescaping; YAML typing does not apply. The result must be int or float (bool/str/other → `YamlUnitValue`); it is converted to f64, then multiplied, in that order. Expression failures surface as their own variants (e.g. `UndefinedName` for `os.system('clear')`, `DunderName` for `__import__`).

#### 2.15.5 Dotted access (16; I:81-110)
- A dotted dict answers `d.key` like `d[key]` (str keys only via dots); a missing key → `MissingKey`; a key named like a dict attribute → `ShadowedAttribute` (XY9).
- Values reached from a dotted container by subscript, dotted access, iteration or comprehension are dotted; `len`, `in`, `str`, repr, `.get()` see plain values (XY11).

### 2.16 Limits

Fixed constants, no option (R-min). Each is confirmed by a test that reaches the limit on a `std::thread::Builder::new().stack_size(2 << 20)` thread in a debug build without overflowing (`tests/limits.rs`); a value is lowered if that fails.

| Constant | Value | Error | Covers | MS |
|---|---|---|---|---|
| `MAX_XML_DEPTH` | 256 | `XmlTooDeep` | element nesting in any parsed file | 01 |
| `MAX_XML_NAMESPACES` | 256 | `XmlNamespaceLimit` | in-scope namespace bindings | 01 |
| `MAX_EXPR_DEPTH` | 64 | `ExpressionTooDeep` | parser and evaluator nesting | 04 |
| `MAX_STRING_BYTES` | 16 MiB | `SizeLimit` | any string value | 04 |
| `MAX_DEPTH` | 512 | `RecursionLimit` | `eval_all` element recursion + macro calls + includes + insert_block + lazy resolution (lazy chains from 05 count too) | 05 (lazy), 07 |
| `MAX_NODES` | 4,194,304 | `SizeLimit` | DOM arena nodes | 07 |
| `MAX_SEQUENCE_LEN` | 1,048,576 | `SizeLimit` | list/tuple length | 13 |
| `MAX_YAML_DEPTH` | 64 | `YamlTooDeep` | YAML nesting | 15 |
| `MAX_YAML_NODES` | 100,000 | `SizeLimit` | YAML nodes after alias expansion | 15 |

### 2.17 Errors (`engine/error.rs`, `options/error.rs`; D-B)

```rust
/// Where expansion stopped, and why. [`source`](std::error::Error::source) returns the [`ExpandError`].
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
#[error("expansion failed in {}", describe(&self.location))]  // "expansion failed in ./a.xacro (macro m)" / "… in string input"
pub struct XacroError { pub location: Location, #[source] pub error: ExpandError }

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Location {
    /// Files being expanded, outermost first; `None` is `process_str`'s source.
    pub files: Vec<Option<PathBuf>>,
    /// Macro calls in progress, outermost first.
    pub macros: Vec<MacroFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MacroFrame { pub name: String, /** defining file; `None` = string input */ pub file: Option<PathBuf> }
```

`ExpandError`: `#[derive(Debug, Clone, PartialEq, Error)] #[non_exhaustive] pub enum`. Struct variants are `#[non_exhaustive]`; unit variants are not. Every variant and field has a doc comment. Display texts below are lowercase, single-clause, no trailing period, no quotes around names (TF convention). `MS` = milestone in which the variant is added (01 lands those the skeleton produces plus those the adapted existing tests reference; 03 adds all others).

| Group | Variant { fields } | Display | MS |
|---|---|---|---|
| Input | `Io { path: PathBuf, kind: io::ErrorKind }` | `cannot read {path}: {kind}` | 01 |
| | `XmlSyntax { line: u64, column: u64, message: String }` | `malformed XML at {line}:{column}: {message}` | 01 |
| | `DoctypeNotSupported` | `document type declarations are not supported` | 01 |
| | `UnsupportedEncoding { encoding: String }` | `source text declares encoding {encoding}, not UTF-8` | 01 |
| | `RelativeBaseDir { path: PathBuf }` | `base directory {path} is not absolute` | 01 |
| | `NonUtf8Path { path: PathBuf }` | `path {path} is not valid UTF-8` | 01 |
| | `InvalidUtf8 { path: PathBuf }` | `file {path} is not valid UTF-8` | 03 |
| Structure | `XacroRoot { name: String }` | `root element {name} is a xacro element` | 01 |
| | `MisboundXacroNamespace { name: String }` | `{name} uses the xacro namespace under another prefix` | 03 |
| | `MissingAttribute { element: String, attribute: String }` | `{element} lacks required attribute {attribute}` | 03 |
| | `UnknownAttribute { element: String, attribute: String }` | `{element} does not accept attribute {attribute}` | 01 |
| | `UnexpectedContent { element: String }` | `{element} contains content it does not use` | 03 |
| | `NamespaceConflict { prefix: String, existing: String, new: String }` | `namespace prefix {prefix} is bound to {existing}, not {new}` | 03 |
| | `InvalidXmlName { name: String }` | `{name} is not a valid XML element name` | 03 |
| | `DuplicateAttribute { element: String, attribute: String }` | `{element} already has attribute {attribute}` | 03 |
| | `AttributeOnWrapper { name: String }` | `attribute {name} has no element to attach to` | 03 |
| | `InvalidComment { text: String }` | `comment text cannot be written as XML` | 03 |
| Properties, scopes | `InvalidPropertyName { name: String }` | `{name} is not a valid property name` | 01 |
| | `ConflictingPropertyAttributes { name: String, first: String, second: String }` | `property {name} combines {first} with {second}` | 03 |
| | `InvalidScope { value: String }` | `property scope {value} is not local, parent or global` | 03 |
| | `NoParentScope { name: String }` | `property {name} has no parent scope at top level` | 03 |
| | `CannotRemove { name: String }` | `property {name} is not defined in this scope` | 03 |
| | `ShadowedGlobal { name: String }` | `{name} names a built-in global` | 03 |
| | `CircularProperty { chain: Vec<String> }` | `properties refer to each other in a cycle: {chain joined by " -> "}` | 01 |
| | `NameCollision { name: String }` | `{name} is already a namespace or names one` | 03 |
| | `InvalidNamespaceName { ns: String }` | `{ns} is not a valid namespace name` | 03 |
| Macros, blocks | `UndefinedMacro { name: String }` | `macro {name} is not defined` | 01 |
| | `InvalidMacroName { name: String }` | `{name} is not a valid macro name` | 03 |
| | `InvalidParameterName { macro_name: String, param: String }` | `macro {macro_name} declares invalid parameter {param}` | 03 |
| | `DuplicateParameter { macro_name, param }` | `macro {macro_name} declares parameter {param} twice` | 03 |
| | `BlockParameterDefault { macro_name, param }` | `block parameter {param} of macro {macro_name} has a default` | 03 |
| | `EmptyDefault { macro_name, param }` | `parameter {param} of macro {macro_name} has an empty default` | 03 |
| | `UnknownParameter { macro_name, param }` | `macro {macro_name} has no parameter {param}` | 03 |
| | `MissingParameters { macro_name: String, params: Vec<String> }` | `macro {macro_name} call lacks parameters {params joined by ", "}` | 01 |
| | `UndefinedForward { macro_name, param }` | `parameter {param} of macro {macro_name} forwards an undefined property` | 03 |
| | `SiblingDefault { macro_name, param, referenced: String }` | `default of {param} in macro {macro_name} refers to parameter {referenced}` | 03 |
| | `NotEnoughBlocks { macro_name }` | `macro {macro_name} call has too few blocks` | 03 |
| | `UnusedBlock { macro_name, element: String }` | `macro {macro_name} call has unused block {element}` | 03 |
| | `UndefinedBlock { name: String }` | `block {name} is not defined` | 03 |
| | `AmbiguousBlock { name: String }` | `block {name} is defined both as *{name} and **{name}` | 03 |
| Expressions | `InvalidExpression { text: String }` | `invalid $ syntax in {text}` | 01 |
| | `ExpressionSyntax { expr: String, offset: usize }` | `syntax error in expression {expr} at offset {offset}` | 01 |
| | `UnsupportedConstruct { expr: String, construct: String }` | `expression {expr} uses unsupported {construct}` | 01 |
| | `UndefinedName { expr, name: String }` | `name {name} is not defined in {expr}` | 03 |
| | `DunderName { expr, name }` | `name {name} in {expr} is reserved` | 01 |
| | `ShadowedAttribute { expr, name }` | `{name} in {expr} is shadowed by a container attribute` | 03 |
| | `TypeMismatch { expr, detail: String }` | `type error in {expr}: {detail}` | 03 |
| | `DivisionByZero { expr }` | `division by zero in {expr}` | 01 |
| | `DomainError { expr, function: String }` | `math domain error in {function} in {expr}` | 03 |
| | `Overflow { expr }` | `numeric overflow in {expr}` | 03 |
| | `IndexOutOfRange { expr }` | `index out of range in {expr}` | 03 |
| | `MissingKey { expr, key: String }` | `key {key} is missing in {expr}` | 03 |
| | `DuplicateKey { expr, key: String }` | `key {key} repeats in {expr}` | 03 |
| | `NotStringifiable { expr, type_name: String }` | `a {type_name} from {expr} cannot become text` | 03 |
| Literals, conditions | `AmbiguousLiteral { value: String }` | `literal {value} has no unambiguous number reading` | 03 |
| | `UnrepresentableLiteral { value: String }` | `literal {value} is not a finite 64-bit number` | 03 |
| | `NotBoolean { condition: String, value: String }` | `condition {condition} evaluated to {value}, not a boolean` | 01 |
| User | `Fatal { message: String }` | `xacro.fatal: {message}` | 03 |
| | `UserError { message: String }` | `xacro.error: {message}` | 03 |
| Substitution | `UndefinedArg { name }` | `argument {name} is not defined` | 01 |
| | `UndefinedPackage { name }` | `package {name} is not known` | 01 |
| | `UndefinedEnv { name }` | `environment variable {name} is not set` | 01 |
| | `EnvironmentNotProvided` | `no environment was provided for $(env) or $(optenv)` | 01 |
| | `CwdUnavailable` | `$(cwd) is only available with process_str` | 01 |
| | `UnknownSubstitution { command: String }` | `unknown substitution command {command}` | 01 |
| | `UnsupportedSubstitution { command }` | `substitution command {command} is not supported` | 01 |
| | `InvalidSubstitution { text: String }` | `invalid substitution $({text})` | 01 |
| Includes | `GlobNoMatch { pattern: String }` | `include pattern {pattern} matches no file` | 03 |
| YAML | `YamlSyntax { line: u64, column: u64, message: String }` | `malformed YAML at {line}:{column}: {message}` | 03 |
| | `YamlUnsupported { line, column, feature: String }` | `YAML feature not supported at {line}:{column}: {feature}` | 03 |
| | `YamlAmbiguousScalar { line, column, scalar: String }` | `YAML scalar {scalar} at {line}:{column} reads differently in YAML 1.1 and 1.2` | 03 |
| | `YamlDuplicateKey { line, column, key: String }` | `YAML key {key} repeats at {line}:{column}` | 03 |
| | `YamlDuplicateAnchor { line, column, anchor: String }` | `YAML anchor {anchor} is defined twice at {line}:{column}` | 03 |
| | `YamlRecursiveAlias { line, column, alias: String }` | `YAML alias {alias} refers to itself at {line}:{column}` | 03 |
| | `YamlUnitValue { line, column, tag: String }` | `YAML {tag} value at {line}:{column} is not a number` | 03 |
| | `YamlEmpty` | `YAML file holds no value` | 03 |
| Limits | `XmlTooDeep { limit: usize }` | `XML nesting exceeds {limit} levels` | 01 |
| | `XmlNamespaceLimit { limit }` | `more than {limit} XML namespaces in scope` | 01 |
| | `RecursionLimit { limit }` | `expansion nesting exceeds {limit} levels` | 03 |
| | `ExpressionTooDeep { limit }` | `expression nesting exceeds {limit} levels` | 03 |
| | `YamlTooDeep { limit }` | `YAML nesting exceeds {limit} levels` | 03 |
| | `SizeLimit { limit: usize }` | `value size exceeds {limit}` | 03 |

82 variants (28 land in 01, 54 in 03). Fields shown without a type are `String`, except `line`/`column` (`u64`) and `limit` (`usize`). `Display` of `PathBuf` fields uses `.display()`.

Private `ExprError` (`expr/error.rs`, 04) has one variant per expression/literal `ExpandError` it can produce, without `expr` text; each variant lands with its first producer (04: syntax, unsupported, undefined name, dunder, type mismatch, division by zero, domain, overflow, size limit, depth, unrepresentable literal, not stringifiable; 05: `AmbiguousLiteral`, `NotBoolean`; 10: `ShadowedAttribute`; 13: `IndexOutOfRange`, `MissingKey`, `DuplicateKey`); `From<(ExprError, &str)>`-style total conversion adds the expression text at the `${}` boundary (TF `NumericError` precedent). Every conversion is total.

Diagnosis order: within one element, attribute checks before evaluation; otherwise first failure in document/evaluation order. `process_file`/`process_str` rustdoc state this under `# Errors` (TF `registry/mod.rs:248-250`).

`OptionsError` (`options/error.rs`, 01): `#[derive(Debug, Clone, PartialEq, Eq, Error)] #[non_exhaustive] pub enum OptionsError { RelativePackagePath { package: String, path: PathBuf } /* "package {package} path {path} is not absolute" */, NonUtf8PackagePath { package, path } /* "package {package} path {path} is not valid UTF-8" */ }`.

Stability (README, 17): variants and payloads are stable; `Display`/`Debug` text is not (`TF/README.md:127-128`).

### 2.18 Diagnostics (`engine/diagnostic.rs`)

```rust
#[derive(Debug, Clone, PartialEq)] #[non_exhaustive]
pub struct Diagnostic { pub location: Location, pub warning: Warning }
#[derive(Debug, Clone, PartialEq, Eq)] #[non_exhaustive]
pub enum Warning {                           // Display implemented by hand (not an Error)
    #[non_exhaustive] UnusedArgument { name: String },      // 01
    #[non_exhaustive] RedefinedGlobal { name: String },     // 03
    #[non_exhaustive] Message { text: String },             // 03
    #[non_exhaustive] UserWarning { text: String },         // 03
    PrintLocation,                                          // 03
    #[non_exhaustive] DeprecatedCall { name: String },      // 03
}
```
Diagnostics are returned in occurrence order, never printed (AG).

### 2.19 Determinism (R-det)
- No `HashMap`/`HashSet` (clippy `disallowed-types`); maps are `BTreeMap` or ordered `Vec`.
- Attributes sorted at write; glob results sorted; diagnostics in occurrence order; `UnusedArgument` in key order.
- No environment, clock or working-directory reads by the crate (the OS resolves `process_file`'s relative path).
- Transcendentals via `libm` (R7); bit pins name the library.
- `tests/determinism.rs` asserts byte-identical output for options built in different insertion orders and for repeated runs on separate threads.

---

## 3. Public API (0.2.0, R8)

```rust
/// Expands the xacro document in the file at `path` and returns the result.
///
/// Relative include paths resolve against `path`'s directory, as text (no normalisation);
/// a relative `path` itself is resolved by the operating system. Nothing is written.
///
/// # Errors
/// Returns [`XacroError`] with the [`Location`] where expansion stopped; its `error` is the
/// first [`ExpandError`] in document and evaluation order (attribute checks of an element
/// precede its evaluation). `$(cwd)` is [`ExpandError::CwdUnavailable`].
pub fn process_file(path: impl AsRef<Path>, options: &XacroOptions) -> Result<Expansion, XacroError>;

/// Expands xacro `source` text. `base_dir` must be absolute: relative includes and YAML files
/// open under it, and `$(cwd)` is its lexically normalised text.
///
/// # Errors
/// As [`process_file`], plus [`ExpandError::RelativeBaseDir`] before any expansion,
/// [`ExpandError::UnsupportedEncoding`] when the XML declaration names an encoding other
/// than UTF-8, and [`ExpandError::NonUtf8Path`] when `$(cwd)` is used with a non-UTF-8 `base_dir`.
pub fn process_str(source: &str, base_dir: impl AsRef<Path>, options: &XacroOptions) -> Result<Expansion, XacroError>;

/// Inputs an expansion reads besides the document: `$(arg)` values, `$(find)` package
/// directories and, optionally, the variables `$(env)`/`$(optenv)` see.
#[derive(Debug, Clone)]
pub struct XacroOptions { /* args: BTreeMap<String, String>, packages: BTreeMap<String, PathBuf>,
                             environment: Option<BTreeMap<String, String>>  (09) */ }
impl XacroOptions {
    /// Options under which `$(env)` and `$(optenv)` fail with [`ExpandError::EnvironmentNotProvided`].
    #[must_use] pub fn without_environment() -> Self;                                       // 01
    /// Options whose `$(env)`/`$(optenv)` read only `vars`; pass `std::env::vars()` to mirror the process.
    #[must_use] pub fn with_environment<K: Into<String>, V: Into<String>>(vars: impl IntoIterator<Item = (K, V)>) -> Self;  // 09
    /// Sets the value `$(arg name)` and `xacro.arg(name)` see; it overrides any `xacro:arg` default.
    pub fn insert_arg(&mut self, name: impl Into<String>, value: impl Into<String>);         // 01
    /// Maps `$(find name)` to `share_dir`.
    /// # Errors
    /// [`OptionsError::RelativePackagePath`] if `share_dir` is relative;
    /// [`OptionsError::NonUtf8PackagePath`] if it is not valid UTF-8.
    pub fn insert_package(&mut self, name: impl Into<String>, share_dir: impl Into<PathBuf>) -> Result<(), OptionsError>;  // 01
}

/// The expanded document and the diagnostics expansion produced.
#[derive(Debug, Clone, PartialEq)]
pub struct Expansion { /* xml: String, diagnostics: Vec<Diagnostic> */ }
impl Expansion {
    /// The expanded document as XML text.
    #[must_use] pub fn xml(&self) -> &str;
    /// Consumes the expansion, returning the XML text.
    #[must_use] pub fn into_xml(self) -> String;
    /// Diagnostics in the order they occurred; expansion never prints.
    #[must_use] pub fn diagnostics(&self) -> &[Diagnostic];
}

pub use {Diagnostic, Expansion, Warning, XacroError, ExpandError, Location, MacroFrame, OptionsError, XacroOptions};
```

- No `Default`, no zero-argument `new` (`TF/AGENTS.md:348`). `#![warn(missing_debug_implementations)]` covers every public type.
- **Breaking changes vs 0.1.3** (R8 approved): public modules `error features processor types utils` and `XacroProcessor` removed; `process_file` gains `options` and returns `Expansion` instead of writing `<input>.urdf`; `XacroError` becomes the struct + flat `ExpandError` (no xmltree/xml-rs types); `XacroOptions` fields become private with constructors; `process_str` (unreleased on master) returns `Expansion` and rejects a relative `base_dir`. Version 0.2.0.

---

## 4. Milestones

### 4.1 Workflow and invariant (R12)

- Branch: `feature/core-rewrite` exists before milestone 01 and carries one commit with this plan under `analysis/core-rewrite/`; every milestone commits on it. Implementers do not commit: they leave changes in the working tree, and the orchestrator verifies and commits. Nothing is pushed. One commit per milestone. Merge to master happens after milestone 17 when `tests/test_all.sh` prints `GATE PASSED` and the maintainer has reviewed.
- Hooks: `git config core.hooksPath .githooks` once per clone. Commits use `git commit -m "<summary>" -m "<body>" -m "Assisted-by: <Agent>:<exact model id>"` (the guard must see the trailer on the command line; no `-F`, no `--amend --no-edit`, no `--no-verify`, never `Signed-off-by:`).
- **Invariant for every milestone commit**:
  1. `CARGO_BUILD_WARNINGS=deny cargo build --all-targets` passes (warning-free; no dead code — every private item lands with its first user).
  2. `cargo clippy --all-targets -- -D warnings` passes (pedantic from 01).
  3. `cargo fmt --check` passes (nightly rustfmt, repo `rustfmt.toml`).
  4. `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` passes.
  4a. `rustup run 1.85 cargo check --all-targets` passes.
  5. No `#[allow]`/`#![allow]` anywhere; no `#[ignore]`.
  6. All crate tests (src unit tests, `tests/tests.rs`, `tests/limits.rs`, `tests/determinism.rs`, doctests) pass.
  7. In `tests/upstream`, at least the tests listed as green for the milestone (§4.3, cumulative) pass. Tests passing **for the asserted reason** only grow (K7). An upstream test that passes earlier than listed is reported in the commit body, not suppressed.
  8. Ported tests are never `#[ignore]`d and never deleted, except the R4/R9 drops done in milestone 03.
  9. The `AGENTS.md` "Current state" bullets closed by the milestone are deleted or narrowed; CHANGELOG `[Unreleased]` gets the milestone's user-facing changes.
- Toolchain: nightly (`rustc --version` contains `nightly`; otherwise prefix commands with `rustup run nightly`).

### 4.2 Milestone list

| NN | Slug | Goal | Size (non-test lines, UNVERIFIED estimate) | Upstream tests green at end |
|---|---|---|---|---|
| 01 | skeleton | Delete the multi-pass pipeline; single-pass skeleton on own DOM/reader/serializer; new public API (R8 shape) with options, errors, diagnostics; `$`-lexer; `$(arg)`/`$(find)`/`$(cwd)` substitution; attribute rules; edition 2024, MSRV, lints, clippy.toml, deps, `include` whitelist; harness rewritten as one `tests/upstream` crate on roxmltree with variant assertions; `tests/tests.rs`, `tests/limits.rs`, `tests/determinism.rs` | ~1,500 added, ~1,500 deleted | 17 |
| 02 | gate-ci | Gate exports `CARGO_BUILD_WARNINGS=deny`; CI drops blank `rustflags`, SHA-pins `actions/checkout`, adds an `msrv` job | ~30 | 17 |
| 03 | port-tests | Complete `ExpandError`/`Warning`; vendor every remaining fixture; port every remaining upstream test (red until its milestone); harness dict matching; apply the R4/R9 drops with header notes | ~350 (declarative) | 20 |
| 04 | expr-scalar | Expression engine over None/Bool/Int/Float/Str: tokenizer, parser, evaluator, Python arithmetic, CPython float repr, lowercase bools, `${}` in text and attributes; `libm` for `**` | ~1,450 | 26 |
| 05 | properties | Scopes, lazy evaluation, coercion, get_boolean_value, `xacro:property` (value/default/remove/scope/lazy_eval), name validation, `RedefinedGlobal`, comment-removal marker | ~850 | 51 |
| 06 | conditionals | `xacro:if` / `xacro:unless` | ~100 | 61 |
| 07 | macros | Macro definitions, parameter grammar, calls, defaults, forwarding, blocks, `insert_block`, block properties (S12), `xacro:call`, xmlns lifting from bodies, `MAX_DEPTH`, `MAX_NODES` | ~800 | 83 |
| 08 | eval-comments | `xacro:eval-comments` state machine, `InvalidComment` | ~80 | 84 |
| 09 | args-env | `xacro:arg`, `with_environment`, `$(env)`, `$(optenv)`, `xacro` module with `xacro.arg` | ~250 | 95 |
| 10 | includes | Includes: resolution, glob, optional, ns namespaces and namespaced calls, xmlns lifting, recursion bound, `xacro.abs_filename`, `NameCollision`, `ShadowedAttribute` on namespaces | ~700 | 112 |
| 11 | element-attribute | `xacro:element`, `xacro:attribute`, root `xacro:targetNamespace`, misbound xacro namespace (P4) | ~200 | 116 |
| 12 | messages-location | `xacro.message/warning/error/fatal/print_location` (positional arguments; the `print_location=` keyword lands in 13) | ~150 | 118 |
| 13 | expr-containers | list/tuple/dict values and displays, subscripts, slices, `in` on containers, comprehensions, container repr, str/dict methods, `len`, `dict()`, `MAX_SEQUENCE_LEN` | ~1,050 | 122 |
| 14 | expr-builtins | `str int float round`, `python.str/int/ord`, the full `math` family, `xacro.tokenize` | ~750 | 125 |
| 15 | yaml-load | `xacro.load_yaml` (+ deprecated bare `load_yaml`) on granit-parser: loader rules, resolver, unit tags, limits | ~750 | 127 |
| 16 | yaml-dotted | Dotted containers, `xacro.dotify`, `ShadowedAttribute`/`MissingKey` on dotted access | ~200 | 135 |
| 17 | docs-release | README, crate docs (# Features / # Reliability / # Non-Goals verbatim / # Examples), README doctest, CHANGELOG 0.2.0 with migration notes, `examples/expand.rs` + gate step + CI job, Cargo metadata, version 0.2.0, AGENTS.md "Current state" removed, `analysis/core-rewrite/DESIGN.md`, and delete `analysis/core-rewrite/PLAN.md` and `analysis/core-rewrite/briefs/` in the same commit (the distilled DESIGN.md replaces the working plan) | docs | 135 (gate passes) |
| D | differential (no commit unless findings) | R10 check after 16 (§5.9); findings become a milestone `16a-differential-fixes` before 17 | — | — |

### 4.3 Ported upstream tests and the milestone that turns each green

`G` = milestone at whose end the test must pass (and keep passing). `src` = existing port adapted in 01 / new port added in 03. 135 test functions in `tests/upstream/` (binary `upstream`), named `<module>::<function>`.

| Module | Function | Upstream | G | src |
|---|---|---|---|---|
| args | `test_substitution_args_arg` | T:574-576 | 01 | 01 |
| args | `test_default_arg_missing` | T:1096-1101 | 01 | 01 |
| document | `test_enforce_xacro_ns` | T:1234-1243 | 01 | 01 |
| document | `test_unicode_literal_parsing` | T:1626-1628 | 01 | 01 |
| expressions | `test_escaping_dollar_braces` | T:578-581 | 01 | 01 |
| expressions | `test_just_a_dollar_sign` | T:583-585 | 01 | 01 |
| includes | `test_substitution_args_find` | T:570-572 | 01 | 01 |
| includes | `test_include_deprecated` | T:661-666 | 01 | 01 |
| macros | `test_macro_undefined` | T:461-465 | 01 | 01 |
| match_xml | `test_normalize_whitespace_text` | T:276-278 | 01 | 01 |
| match_xml | `test_normalize_whitespace_trim` | T:279-281 | 01 | 01 |
| match_xml | `test_match_similar_numbers` | T:282-284 | 01 | 01 |
| match_xml | `test_mismatch_different_numbers` | T:285-287 | 01 | 01 |
| match_xml | `test_empty_node_vs_whitespace` | T:294-296 | 01 | 01 |
| match_xml | `test_whitespace_vs_empty_node` | T:297-299 | 01 | 01 |
| match_xml | `test_normalize_whitespace_nested` | T:300-302 | 01 | 01 |
| match_xml | `test_ignore_comments` | T:303-306 | 01 | 01 |
| document | `test_target_namespace_only_from_root` | T:1327-1330 | 03 | 03 |
| match_xml | `test_match_unordered_dicts` | T:288-290 | 03 | 03 |
| match_xml | `test_mismatch_different_dicts` | T:291-293 | 03 | 03 |
| expressions | `test_math_ignores_spaces` | T:565-568 | 04 | 01 |
| expressions | `test_restricted_builtins` | T:824-826 | 04 | 01 |
| expressions | `test_safe_eval` | T:838-840 | 04 | 01 |
| expressions | `test_extension_in_expression` | T:1312-1315 | 04 | 03 |
| expressions | `test_expression_in_extension` | T:1317-1320 | 04 | 03 |
| expressions | `test_invalid_syntax` | T:1690-1695 | 04 | 01 |
| bazel | `sample1_test` | BZ:BUILD.bazel:4-7,41-45 | 05 | 03 |
| document | `test_process_return_value` | T:1685-1688 | 05 | 01 |
| document | `test_process_file_types` | T:1720-1728 | 05 | 01 |
| functions | `test_is_valid_name` | T:309-320 | 05 | 03 |
| properties | `test_invalid_property_name` | T:426-429 | 05 | 01 |
| properties | `test_double_underscore_property_name_raises` | T:431-436 | 05 | 03 |
| properties | `test_property_replacement` | T:530-536 | 05 | 01 |
| properties | `test_no_evaluation` | T:804-812 | 05 | 01 |
| properties | `test_recursive_evaluation` | T:886-895 | 05 | 01 |
| properties | `test_recursive_evaluation_wrong_order` | T:897-906 | 05 | 01 |
| properties | `test_recursive_definition` | T:908-918 | 05 | 01 |
| properties | `test_multiple_recursive_evaluation` | T:927-938 | 05 | 01 |
| properties | `test_multiple_definition_and_evaluation` | T:940-951 | 05 | 01 |
| properties | `test_transitive_evaluation` | T:953-964 | 05 | 01 |
| properties | `test_multi_tree_evaluation` | T:966-978 | 05 | 01 |
| properties | `test_from_issue` | T:980-993 | 05 | 01 |
| properties | `test_recursive_bad_math` | T:995-1000 | 05 | 01 |
| properties | `test_iterable_literals_plain` | T:1198-1208 | 05 | 01 |
| properties | `test_literals_eval` | T:1222-1232 | 05 | 01 |
| properties | `test_overwrite_globals` | T:1283-1288 | 05 | 03 |
| properties | `test_redefine_global_symbol` | T:1400-1407 | 05 | 03 |
| properties | `test_unicode_property` | T:1630-1635 | 05 | 01 |
| properties | `test_unicode_property_attribute` | T:1637-1642 | 05 | 01 |
| properties | `test_invalid_property_definitions` | T:1697-1710 | 05 | 03 |
| properties | `test_remove_property` | T:1712-1718 | 05 | 03 |
| conditionals | `test_boolean_if_statement` | T:719-731 | 06 | 01 |
| conditionals | `test_invalid_if_statement` | T:733-737 | 06 | 01 |
| conditionals | `test_integer_if_statement` | T:739-757 | 06 | 01 |
| conditionals | `test_property_if_statement` | T:773-784 | 06 | 01 |
| conditionals | `test_consecutive_if` | T:786-790 | 06 | 01 |
| conditionals | `test_equality_expression_in_if_statement` | T:792-802 | 06 | 01 |
| conditionals | `test_consider_non_elements_if` | T:842-847 | 06 | 01 |
| conditionals | `test_default_property` | T:1608-1624 | 06 | 03 |
| conditionals | `test_unicode_conditional` | T:1653-1661 | 06 | 03 |
| includes | `test_include_lazy` | T:1409-1412 | 06 | 01 |
| document | `test_ignore_xacro_comments` | T:869-884 | 07 | 01 |
| expressions | `test_restricted_builtins_nested` | T:828-836 | 07 | 01 |
| macros | `test_dynamic_macro_names` | T:438-446 | 07 | 03 |
| macros | `test_dynamic_macro_name_clash` | T:448-453 | 07 | 03 |
| macros | `test_dynamic_macro_undefined` | T:455-459 | 07 | 03 |
| macros | `test_should_replace_before_macroexpand` | T:506-516 | 07 | 01 |
| macros | `test_macro_params_escaped_string` | T:524-528 | 07 | 01 |
| macros | `test_multiple_insert_blocks` | T:587-599 | 07 | 01 |
| macros | `test_multiple_blocks` | T:601-618 | 07 | 01 |
| macros | `test_integer_stays_integer` | T:620-629 | 07 | 01 |
| macros | `test_macro_has_new_scope` | T:698-717 | 07 | 01 |
| macros | `test_default_param` | T:1002-1024 | 07 | 01 |
| macros | `test_default_param_override` | T:1026-1048 | 07 | 01 |
| macros | `test_param_missing` | T:1050-1064 | 07 | 01 |
| macros | `test_property_forwarding` | T:1301-1310 | 07 | 03 |
| macros | `test_macro_default_param_evaluation_order` | T:1593-1606 | 07 | 01 |
| macros | `test_unicode_macro` | T:1663-1671 | 07 | 03 |
| properties | `test_inorder_processing` | T:487-504 | 07 | 01 |
| properties | `test_property_scope_parent` | T:538-544 | 07 | 03 |
| properties | `test_property_scope_global` | T:546-555 | 07 | 03 |
| properties | `test_insert_block_property` | T:631-644 | 07 | 01 |
| properties | `test_unicode_property_block` | T:1644-1651 | 07 | 01 |
| document | `test_comments` | T:1365-1385 | 08 | 03 |
| args | `test_default_arg` | T:1066-1079 | 09 | 01 |
| args | `test_default_arg_override` | T:1081-1094 | 09 | 01 |
| args | `test_default_arg_empty` | T:1103-1106 | 09 | 01 |
| args | `test_arg_function` | T:1108-1111 | 09 | 03 |
| args | `test_dynamic_arg_default` | T:1113-1118 | 09 | 03 |
| args | `test_dynamic_arg_specified` | T:1120-1125 | 09 | 03 |
| args | `test_issue_68_numeric_arg` | T:1245-1258 | 09 | 01 |
| args | `test_transitive_arg_evaluation` | T:1260-1271 | 09 | 01 |
| bazel | `conditional_default_test` | BZ:BUILD.bazel:28-32,59-63 | 09 | 03 |
| bazel | `conditional_false_test` | BZ:BUILD.bazel:34-39,65-69 | 09 | 03 |
| includes | `test_issue_63_fixed_with_inorder_processing` | T:1414-1422 | 09 | 01 |
| bazel | `sample2_test` | BZ:BUILD.bazel:9-13,47-51 | 10 | 03 |
| includes | `test_include` | T:646-648 | 10 | 01 |
| includes | `test_include_glob` | T:650-654 | 10 | 03 |
| includes | `test_include_nonexistent` | T:656-659 | 10 | 01 |
| includes | `test_include_from_variable` | T:668-672 | 10 | 01 |
| includes | `test_include_recursive` | T:674-681 | 10 | 01 |
| includes | `test_include_with_namespace` | T:683-696 | 10 | 03 |
| includes | `test_broken_include_error_reporting` | T:1127-1131 | 10 | 01 |
| includes | `test_xml_namespace_lifting` | T:1355-1363 | 10 | 03 |
| includes | `test_property_resolution_with_namespaced_include` | T:1424-1436 | 10 | 03 |
| includes | `test_include_from_macro` | T:1438-1448 | 10 | 03 |
| includes | `test_property_scope_parent_namespaced` | T:1465-1482 | 10 | 03 |
| includes | `test_xacro_exist_required` | T:1578-1583 | 10 | 01 |
| includes | `test_xacro_exist_optional` | T:1585-1591 | 10 | 03 |
| messages | `test_error_reporting` | T:1341-1353 | 10 | 03 |
| pr2 | `test_pr2` | T:404-418 | 10 | 01 |
| pr2 | `test_pr2_comments_compared` | T:421-424 | 10 | 03 |
| document | `test_target_namespace` | T:1322-1325 | 11 | 03 |
| element | `test_xacro_element` | T:467-474 | 11 | 03 |
| element | `test_xacro_attribute` | T:476-485 | 11 | 03 |
| includes | `test_namespace_propagation` | T:1450-1454 | 11 | 03 |
| messages | `test_message_functions` | T:1332-1339 | 12 | 03 |
| messages | `test_print_location` | T:1387-1398 | 12 | 03 |
| macros | `test_evaluate_macro_params_before_body` | T:518-522 | 13 | 03 |
| properties | `test_property_in_comprehension` | T:557-563 | 13 | 03 |
| properties | `test_greedy_property_evaluation` | T:920-925 | 13 | 03 |
| properties | `test_iterable_literals_eval` | T:1210-1220 | 13 | 03 |
| expressions | `test_math_expressions` | T:814-821 | 14 | 01 |
| functions | `test_tokenize` | T:365-368 | 14 | 03 |
| functions | `test_tokenize_keep_empty` | T:370-375 | 14 | 03 |
| yaml | `test_yaml_support` | T:1484-1495 | 15 | 03 |
| yaml | `test_yaml_custom_constructors_illegal_expr` | T:1564-1571 | 15 | 03 |
| yaml | `test_dotify` | T:1456-1463 | 16 | 03 |
| yaml | `test_yaml_support_dotted` | T:1497-1508 | 16 | 03 |
| yaml | `test_yaml_support_dotted_key_error` | T:1510-1517 | 16 | 03 |
| yaml | `test_yaml_support_dotted_arith` | T:1519-1527 | 16 | 03 |
| yaml | `test_yaml_support_list_of_x` | T:1538-1545 | 16 | 03 |
| yaml | `test_yaml_support_dotted_list_iterator` | T:1547-1553 | 16 | 03 |
| yaml | `test_yaml_custom_constructors` | T:1555-1562 | 16 | 03 |
| yaml | `test_yaml_hasattr_support` | T:1573-1576 | 16 | 03 |

Not ported (header notes, with reason): `TestTable` × 4 (T:218-273; Python internals, T2); `test_resolve_macro` (T:322-344), `test_parse_macro_arg` (T:346-359), `test_parse_macro_whitespace` (T:361-363) (Python functions without document surface, T2; behaviour covered by crate tests in `src/params/tests.rs` and `src/scope/tests.rs` written from §1); CLI × 4: `test_broken_input_doesnt_create_empty_output_file` (T:1133-1143), `test_create_subdirs` (T:1145-1156), `test_set_root_directory` (T:1158-1196), `test_unicode_file` (T:1673-1683) (T1); bazel `complex_example_test` (`BZ:BUILD.bazel:20-26,53-57`: its dependency `deeply/nested/dependency.xml` exists only as a bazel build product, and generating it with this crate would be self-referential).

Dropped by ruling (header note giving the upstream line, da4b384 and the ruling; strict behaviour asserted in crate tests): `test_float_if_statement` (T:759-771, R9 → `engine::tests::conditional`), `test_consider_non_elements_block` (T:849-866, R9 → `engine::tests::macros`), `test_macro_name_with_colon` (T:1273-1281, R9), `test_no_double_evaluation` (T:1290-1298, R9), the `error` iteration of `test_message_functions` (T:1335-1338, R9 → `engine::tests::messages`), `test_yaml_support_key_in_dict` (T:1529-1536, R4 → `yaml::tests` asserts `true false`).

Translated ports (header note): `test_is_valid_name` (each `is_valid_name(x)` becomes `<xacro:property name="x" value="1"/>` succeeding or failing with `InvalidPropertyName`); `test_tokenize`, `test_tokenize_keep_empty` (called from an expression; list results compared with `==` inside the expression; the `' '.join(results) == tokens` assertion becomes list equality with `['ab', '', '', 'cd', 'ef']` because `str.join` is outside the subset); `test_yaml_hasattr_support` (`hasattr(yaml, 'arms')` → `${settings.arms}` evaluates; `hasattr(…, 'this_key_does_not_exist')` false → `MissingKey`); `test_substitution_args_find` (compares against `include1.xml`, since `test_xacro.py` is Python and is not vendored); `test_process_return_value`/`test_process_file_types` (`xacro.process`/`process_file` → `process_file`); `test_yaml_custom_constructors_illegal_expr` (upstream's loop only checks the last file, unquoted, so upstream raises a NameError for `constructors_bad2`: the port asserts exactly that, `UndefinedName { name: "constructors_bad2" }`; the intended check — both bad files fail through the evaluator — is a crate test); `test_macro_has_new_scope` (upstream asserts only that expansion succeeds; the unasserted `res` is a crate test); `test_pr2_comments_compared` (= `TestXacro.test_pr2`, T:421-424 inherits T:410-418 with `ignore_nodes = []`); `test_restricted_builtins_nested` (asserts `MissingParameters { params: ["arg"], .. }`: upstream's `assertRaises` is satisfied by the missing parameter, so the `__import__` inside the body is never reached; header note; a crate test in `engine::tests::macros` asserts `DunderName` for the same body called with `arg` supplied); `test_dynamic_macro_undefined` asserts `UndefinedMacro { name: "foo" }`.

### 4.4 Tests that turn red in milestone 01 (K7)

Seven pass on master for a reason other than the asserted one (any error accepted): `test_invalid_if_statement`, `test_restricted_builtins`, `test_restricted_builtins_nested`, `test_safe_eval`, `test_param_missing`, `test_recursive_bad_math`, `test_recursive_definition`. Three pass on master for the asserted reason and regress deliberately in 01 because includes are removed until 10: `test_include_nonexistent`, `test_xacro_exist_required`, `test_broken_include_error_reporting`. The 'only grow' invariant is measured from the end of 01. The 11 `src/features/*/tests.rs` tests are deleted with the pipeline (self-referential expectations, AG Style).

---

## 5. Test strategy

### 5.1 Layers
1. **Upstream ports** (`tests/upstream/`, §4.3): upstream's assertions only; fixtures byte-identical to da4b384; never regenerated from this crate.
2. **Crate tests** (`src/**/tests.rs`, `src/engine/tests/`): unit and document-level tests written from §1–§2, including every STRICT/REDESIGN row (§5.4) and the R4/R9 replacements.
3. **API tests** (`tests/tests.rs`): only `use xacro::{…}`; error variants matched with `..` (non_exhaustive), TF `tests/tests.rs:1-5`.
4. **Limits** (`tests/limits.rs`) and **determinism** (`tests/determinism.rs`).
5. **Byte-exact** (`tests/upstream/bazel.rs`, `pr2.rs`).
6. **Out-of-repo differential** (§5.9).

### 5.2 Port rules
- Error ports assert the variant with `matches!` and `..`, plus the payload where upstream asserts text or state: the cycle chain (T:916-918), `Location.files` (T:1131), `Location.macros` (T:1348-1353), `PrintLocation` location (T:1394-1397). Display text is never compared.
- A dropped or translated assertion is recorded in the file header (`//!`): upstream function, `test_xacro.py:lines`, `ros/xacro da4b384`, and the ruling or reason. Each file header also lists that file's not-ported tests (AG Style).
- `tests/upstream/LICENSE` (BSD-3 text, byte copy of `tests/fixtures/ros_xacro/LICENSE`) sits beside the ports; `tests/upstream/main.rs`'s `//!` names it. Neither directory is in the package (`include` whitelist).
- The harness (`tests/upstream/common.rs`) ports upstream's `xml_matches` (T:78-187) by behaviour: parse both sides with roxmltree; compare the document elements; element names by qualified name (sliced from the source text), attributes by qualified name incl. namespace declarations (rebuilt as the in-scope bindings that differ from the parent's); skip whitespace-only text and (optionally) comments; text values equal after whitespace normalisation, or equal as dict literals ignoring key order (T:83-89, 03), or token-wise equal with numbers within 1e-9. A mismatch returns `Err(description)` with the node path; the harness never prints.

### 5.3 Exact-text tests (beyond the harness tolerance)
Unit tests in `expr/format`, `expr/value`, `expr/math`, `literal`, with expected strings derived from CPython's documented rules (never from this crate): `21.0`, `1e+16`, `1e-05`, `9.999999999999999e-05`, `0.30000000000000004`, `1.0000000000000002` (= `1. + sin(pi)`, which T:814-821 hides), `-0.0`, `2.9802322387695312e-08` (tie case), `[1, 4, 9]`, `(1,)`, `{'a': 1}`, `[true]`, `round(2.5) == 2`, `-7 // 2 == -4`, `-7 % 2 == 1`, `-7.0 % 2.0 == 1.0`, `-2**2 == -4`, `0 < 5 < 3` is false, `radians(-180)` bit pattern, `${108/255}`, `str(True) == "true"`.

### 5.4 Negative space
Every STRICT and REDESIGN row of §1 has at least one crate test asserting its variant (or, for (ii)/(iii) rows, its exact output). The milestone that implements a row adds its test. The commit body of each milestone lists `row id → test name` for the rows it implements.

### 5.5 Byte-exact layer
`tests/upstream/bazel.rs`: for `sample1`, `sample2`, `conditional_default` (no args) and `conditional_false` (`myarg:=false`), run `process_file` on the vendored `BZ:inputs/<name>.xml.xacro` with the inputs directory as the include base, read `BZ:expected/<out>.xml`, assert that its lines 2–5 are the four banner comments (each starts with `<!-- ` and ends with ` -->`), delete exactly those four lines, and `assert_eq!` the remainder with the output byte for byte (R5). `pr2::test_pr2_comments_compared` compares comments too.

### 5.6 Sweeps (no dependency)
Fixed-seed LCG `struct Sweep(u64)` as `TF/src/geometry/rotation/tests.rs:85-115`, with stated case counts:
- float repr: round trip (`to_bits` equal), grammar, scientific iff `decpt <= -4 || decpt > 16`, minimality (no shorter digit string round-trips), tie rule on the powers-of-two edge set; 10⁵ random bit patterns + edges (subnormals, `MIN_POSITIVE`, `MAX`, powers of ten around 1e-5 and 1e16, integers up to 2⁵³);
- coercion acceptance sets for ASCII `int()`/`float()`;
- `round(x, n)` against the decimal definition;
- YAML resolver against the §2.15.3 vectors (fixed vectors, not a sweep).

### 5.7 Limits (`tests/limits.rs`)
Each case on a 2 MiB thread in a debug build: 100k-deep XML → `XmlTooDeep` (01); 300 nested namespace declarations → `XmlNamespaceLimit` (01); 10k nested parentheses → `ExpressionTooDeep` (04); `'a' * 10**8` → `SizeLimit` (04); 10k-long lazy property chain → `RecursionLimit` (05); self-recursive macro and 2²⁵ macro fan-out → `RecursionLimit` / `SizeLimit` (07); self-including file → `RecursionLimit` (10); `[0] * 10**7` → `SizeLimit` (13); 100k nested YAML `[` and a billion-laughs alias file → `YamlTooDeep`/`YamlSyntax` and `SizeLimit` (15). Each limit is also hit exactly at its value.

### 5.8 Determinism (`tests/determinism.rs`)
Same expansion with options inserted in different orders → byte-identical (01; environment order 09); PR2 expanded three times in one process and on separate threads → byte-identical (10).

### 5.9 Out-of-repo differential check (R10)
Runs after milestone 16, by an agent with no write access to the repository.
1. **Where**: a new directory `scratchpad/differential/` (outside the repository); nothing is created inside the repository.
2. **Reference**: a Python 3.12 environment (`uv venv --python 3.12` or a `ros:jazzy` container; availability UNVERIFIED) with PyYAML 6.0.x and upstream checked out at da4b384 from `U/`, imported via `PYTHONPATH`. `$(find)` needs `ament_index_python`: provide a 10-line shim module `ament_index_python/packages.py` in the scratch directory whose `get_package_share_directory(name)` reads a JSON map of package name → absolute path (built by scanning `R/` for `package.xml` files). Run through `xacro.process_file(path, mappings=args)` then `toprettyxml(indent='  ')`, removing the four banner comments.
3. **Crate side**: a throwaway binary crate in `scratchpad/differential/runner/` with `xacro = { path = "/home/deniz/repos/other/xacro" }` and `CARGO_TARGET_DIR` inside the scratch directory; it calls `process_file` with `insert_package` for the same map and `without_environment()`.
4. **Inputs**: every upstream `test/*.xacro` and bazel input; for each of the 22 repos, every `.xacro`/`.urdf.xacro` file that no other file includes (grep of `xacro:include` targets), with default args, plus each `xacro:arg` choice that the repo's launch files enumerate (best effort; coverage reported).
5. **Comparison**: byte-exact first; then XML-semantic with these normalisations only: bool tokens `True/False` ≡ `true/false` (R4); attribute `&#10; &#13; &#9;` ≡ raw (XO5); redundant `xmlns` re-declarations (P15); numeric tokens within 2 ulp where an operand comes from a transcendental or float `**` (R7). Every other difference is a finding. Expected error-vs-success differences: every STRICT/REDESIGN(i) row.
6. **Recording**: `scratchpad/differential/RESULTS.md` with counts per class and one entry per finding (input path, both outputs' first difference, classification). Not committed.
7. **Findings → tests**: each finding is minimised to the smallest document reproducing it; its expected output is justified by citing upstream code (`I:line`) or a §1 row, never by copying upstream output; it becomes a crate test in `src/engine/tests/` named after the behaviour; the fix lands in milestone `16a-differential-fixes` (one commit; body lists findings and tests). The maintainer is told the run happened (AG "announced to the maintainer first": R10 is that announcement).

---

## 6. Risks (ranked by silently-wrong-URDF potential)

1. **Arithmetic/formatting plausible but wrong** (true division, floor `//`/`%`, `**` associativity, chained comparisons, `and/or` operands, half-even `round`, repr thresholds and ties). Mitigation: §2.9.3, §2.12, §5.3, §5.6, byte-exact layer, differential run.
2. **Literal coercion divergence** (`"1e3"`→`1000.0`, typed results re-coerced). Mitigation: one function, three call sites; sweeps; STRICT for meaning-changing forms.
3. **Scope and laziness** (owning-table evaluation, dynamic scoping, caller-scope defaults, #373 namespaced calls; older distros differ). Mitigation: ports + differential; README relationship table.
4. **Path resolution** (call-site resolution, glob order, optional scope, verbatim path text reaching mesh URIs). Mitigation: I1/I1a/I5 tests, restored `include-recursive` fixture.
5. **YAML typing**: the 1.1/1.2 split. Mitigation: accept only agreeing readings (§2.15.3); verdict-table vectors; differential on the corpus YAML. Known casualty: franka fp3 (R3), documented.
6. **libm last-bit differences** (R7): float `**` other than `**2` and transcendentals may print differently from CPython-on-glibc; CPython's own output varies by host (dep-support: 770/10⁶ glibc `x**2` cases differ from the correctly rounded `x*x`, which `libm` returns). Corpus exposure: 66 `**2` sites, 0 transcendental calls. Mitigation: bit pins; differential tolerance.
7. **Bool spelling** (R4): consumers comparing with `"True"` would invert; verified consumers accept lowercase (`scan2/urdf-lens.md`). Documented as a **Silent** CHANGELOG entry.
8. **Harness leniency** (1e-9, whitespace normalisation) hides regressions. Mitigation: variant assertions, §5.3, §5.5.
9. **Duplicate `xmlns` declarations undetected** (P14): xml-rs keeps the first silently. Corpus 0. Mitigation: report upstream to kornelski/xml-rs; pin the fixed version when available.
10. **granit-parser churn**: majors 1.0 → 2.0 → 3.0-rc within four months; small maintainer base (dep-yaml). Mitigation: `2.2.0` caret pin (no 3.x), dependabot review; `saphyr-parser` 0.4 as documented fallback.
11. **R1 operator scope**: §2.9 keeps the operator families completed (`<= >= // %`, `is None` / `is not None`), which R1's formula does not name explicitly. Settled under D-A (§7 #57), not open: an expression language with `<` but not `<=`, or `/` but not `//` and `%`, is ill-defined and would fail migrating users on well-defined arithmetic; the operators add no public Rust API. Flagged for the maintainer's review at merge.

Contract risks (not silent): stack overflow, hangs, allocation failure. Mitigation: §2.16, §5.7.

---

## 7. Decisions settled by rule or ruling

1. Reference revision da4b384 (D-A; request "ros2 xacro"; K4). README notes apt 2.1.1 differences.
2. Python reference CPython 3.12 for repr, escaping and the `math` member list (R-fid + R-min).
3. One single-pass evaluator; the multi-pass code is deleted (R0; AG prefer deletion).
4. Branch `feature/core-rewrite`, one commit per milestone, nothing pushed (R12).
5. Error shape `XacroError { location, #[source] error }` + flat `ExpandError` (82 variants) + private `ExprError` with total conversions (R8; D-B).
6. `Io { path, kind }` so errors are `Clone + PartialEq` (D-B).
7. Display text is not a contract; tests match variants (D-B; AG C-GOOD-ERR).
8. `#[non_exhaustive]` on public error enums, their struct variants, and the context structs (AG; D-B).
9. Options: named constructors + `insert_*`; no `Default` (R8; D-B).
10. Package paths absolute and UTF-8, checked at insertion (R8; AG boundary invariants).
11. `base_dir` absolute, checked at entry (R8; K5).
12. `$(env)`/`$(optenv)` only from options; `EnvironmentNotProvided` otherwise (R-det, R-loud).
13. `$(cwd)` = normalised `base_dir`; `CwdUnavailable` in `process_file` (R-det).
14. Path text verbatim with `os.path.join` semantics (R-fid).
15. Diagnostics returned, never printed (AG).
16. Limits are constants measured on 2 MiB debug threads (AG termination; R-min).
17. Integers are checked i64 (AG exactness).
18. Floats are always finite (AG unrepresentable invalid states; V19).
19. Identifiers ASCII (R-loud).
20. Coercion MATCH incl. re-spelling; leading zeros, non-finite and overflowing literals error (R-fid + R-loud).
21. Output never contains None, non-finite floats, or object reprs (AG priority 2).
22. DOCTYPE rejected; single root; iterative parse; depth and namespace limits (R-loud; dep-xml).
23. Serializer: toprettyxml layout, no banner, 3.12 text escaping, attribute CR/LF/TAB as character references (R5; R-bug).
24. Comment marker reproduced by behaviour (R-fid; R11).
25. Unknown xacro tags/attributes and unknown attributes on xacro tags are errors (AG).
26. Glob without match errors unless optional; optional swallows only its own not-found (R-loud, R-bug).
27. `*name` and `**name` both visible is an error (R-loud).
28. Single evaluation of call-site blocks, macro element attributes and kept `if` values (R-bug).
29. Included roots' attributes evaluated then dropped (R-fid).
30. Dotted access shadowed by a container attribute is an error (R-loud).
31. Collisions only between namespaces and properties/macros (K1).
32. `remove` only in the current table (R-bug).
33. `default`/`^` on upstream globals outside the subset error (R-loud + R-fid).
34. `scope` misuse errors (R-loud).
35. Parameter grammar: whitespace-only means none; duplicates, invalid names, block defaults and empty `:=` error; any XML whitespace separates (R-loud, R-bug).
36. `xacro:attribute`/`element`: `str()` values; wrapper, extra attribute, overwrite and invalid names error (R-bug, R-loud).
37. Args first-wins silent; unused caller mappings warn (R-fid; R-loud).
38. `$()` strictness (empty, `$(` inside, `eval`, `dirname`) (R-loud).
39. Five strict deviations of R9; bool spelling R4; no banner R5; YAML duplicate keys R3.
40. Expression subset per R1, operator families completed (§7 #57); `math` full except `inf`/`nan`; `libm` for transcendentals and float `**` (R1, R7).
41. YAML: granit-parser events, resolver accepts only 1.1/1.2-agreeing plain scalars, unit tags evaluate expressions in globals scope (R2, dep-yaml).
42. Dependencies: `xml`, `thiserror`, `libm`, `granit-parser`; dev `roxmltree` (R0, §0.2).
43. Edition 2024, `rust-version = "1.85"`, CI `msrv` job (D-B).
44. Gate: `CARGO_BUILD_WARNINGS=deny`; CI without blank `rustflags`; SHA-pinned actions (D-B).
45. Lints: pedantic, missing_docs, missing_debug_implementations, unwrap/expect/panic/indexing outside tests; no `#[allow]` (AG; D-B).
46. Layout: flat root, private area directories with sibling tests; one upstream test crate (D-B; AG).
47. No proptest; fixed-seed sweeps (R0 merit; dep-support §3).
48. No HashMap/HashSet (clippy config) (AG determinism).
49. Docs: crate root `# Features`, `# Reliability`, `# Non-Goals` (verbatim with README), `# Examples`; README doctest; "Relationship with ROS 2 xacro" table (D-B).
50. CHANGELOG Keep a Changelog with **Breaking:**/**Silent** markers and a "Migrating from 0.1" section (D-B).
51. `analysis/core-rewrite/DESIGN.md`, Markdown only, not shipped (D-B; R11 include whitelist).
52. Version 0.2.0 (R8; AG API stability).
53. Ported tests never live in `src`; Python-API tests without document surface are not ported (R11; T2).
54. Encoding: files per declaration; `process_str` UTF-8 only; YAML UTF-8 only (dep-xml; R-loud).
55. Differential check per §5.9 (R10).
56. Release per AG "Releasing" (maintainer).
57. The completed operator families (`<=`, `>=`, `//`, `%`, `is None` / `is not None`) stay in the expression subset alongside `<`, `>`, `==`, `!=`, `in`, `not in` (D-A: idiomatic Rust over ill-defined behaviour; an expression language that has `<` but rejects `<=`, or `/` but rejects `//` and `%`, is an ill-defined surface that would fail migrating users on well-defined arithmetic; no public Rust API is added). Flagged for the maintainer's review at merge (§6 #11).
