# AGENTS.md

Guidance for AI agents (and new human contributors) working on this repository.
This file is normative: follow it unless the maintainer explicitly overrides it.

## What this crate is

`xacro` is a pure-Rust xacro preprocessor: it expands xacro documents into
URDF robot descriptions without a ROS, Python, or C++ installation.
Its priorities, in this order:

1. **A Rust-first library.** Idiomatic, modern Rust and its design ethics come
   first: `Result` over panics, constructors over field-poking, invariants
   enforced at the API boundary rather than promised in documentation, invalid
   states made unrepresentable — or rejected with an error where they cannot be.
2. **A safety-critical mindset.** The output describes robots: joint origins,
   axes, limits, masses. The worst failure mode is not an error and not a
   panic — it is a plausible-looking URDF that is silently wrong, because
   nothing downstream can tell it apart from a correct one. Every design
   decision is weighed against that failure mode first.
3. **Only lastly, fidelity to ROS 2 xacro.** For the in-scope feature set, a
   document must expand to the URDF upstream xacro produces — existing robot
   descriptions are the migration path into native Rust robotics. Zero desire
   to match upstream's Python API, command line, or out-of-scope features.
   Never justify a design with "that is how upstream does it"; justify it by
   the output it produces.

## Mindset: minimal and intentional

Every line must earn its place; the default answer to "should this exist?" is
no. Concretely:

- No speculative API. Nothing is added because a downstream user *might* want
  it — additions follow a demonstrated, concrete need.
- Prefer deletion. A fix that removes code beats one that adds code; treat a
  net-negative diff as evidence of a good change.
- Write the version without the new abstraction first. Keep a trait, wrapper,
  or type parameter only if the concrete version is demonstrably worse.
- One purpose per change. No "while I'm here" refactors, helpers, or options
  riding along with a fix.
- Question single-use generality: a helper with one caller, a type parameter
  with one instantiation, a config knob with one setting.

## Scope: what belongs in the core

The crate owns exactly one computation: expanding a xacro document, the files
it includes and the caller's `XacroOptions` into the text of one XML document.
Its interface exposes that result and what was reported on the way — never
the machinery that produced it. Non-Goals bounds the domain; this bounds the
altitude. To place a proposed capability:

- If it can be built correctly and exactly on the public API, it belongs
  outside — the caller's code or a companion crate, never here. (Writing the
  output to a file, a command line, finding package directories, and handing
  over the process environment all compose on the public API; out.)
- If the correct version needs sealed internals — the document model, the
  expression evaluator, the property and macro tables — the choice is core
  or nowhere. Never resolve it by exposing the internals instead: primitives
  are a larger commitment than the narrow feature they would enable, and
  they hand every downstream the composition mistakes the feature exists to
  prevent. Minimalism is measured in exported commitments, not exported
  functions.
- Between core and nowhere: if the substitute users would build outside is
  merely verbose, wait for demonstrated need. If it is a wrong-output
  generator, ship the correct version — this crate cannot assume a
  well-maintained utility layer will materialize around it, and pushed-out
  expansion logic becomes hand-rolled wrong copies. (`xacro.load_yaml` is
  core because the substitute is reading the YAML outside and passing it in
  as arguments, which arrive as text and lose the typing the document's
  expressions depend on.)
- No addition is precedent for its neighbors. Each expression construct,
  builtin, method and substitution is argued from documents that use it and
  from the output it must produce — the `math` module does not license
  `numpy`, and `str.split` does not license `re`.

## Architecture in five lines

- `process_file` and `process_str` are the public entry points. Each call
  owns all of its state — nothing is global or cached, and nothing is read
  from the process except that the operating system resolves a relative
  path given to `process_file` — and returns an `Expansion` (the XML text
  and the diagnostics) or an `XacroError` (a `Location` and a flat
  `ExpandError`).
- `dom` — the crate's own document model. `read` builds it from the `xml`
  reader's events and resolves namespaces; `write` is the serializer and
  the only place the output layout is decided.
- `engine` — one in-order pass over the document: properties, macros,
  blocks, conditionals, includes, arguments, `xacro:element` /
  `xacro:attribute` and evaluated comments. It owns the limits that make
  expansion terminate and collects the diagnostics.
- `text`, `subst`, `expr`, `literal` — a value's way from text to text:
  `text` splits it into literal, `${…}` and `$(…)` parts, `subst` answers
  `$(…)`, `expr` lexes, parses and evaluates the closed expression subset
  (float `**` and the transcendental `math` functions through `libm`) and
  formats a value as output text, and `literal` holds the one set of rules
  by which stored text becomes a typed value.
- `scope`, `params`, `path`, `yaml`, `options` — the property and macro
  tables, the macro parameter grammar, include resolution and globbing,
  `xacro.load_yaml` on `granit-parser`'s events, and the caller's options.
  The crate root is flat: every module is private, and every public item
  is re-exported from the root.

## Non-negotiables

- `#![forbid(unsafe_code)]`. No exceptions.
- Pure Rust, end to end. No Python, C++, or other language in the crate, its
  dependencies, its tests, or the repository's tooling, and no ROS toolchain
  (`rospack`, `ament`, `colcon`) at build, test, or run time. Native Rust
  robotics without those runtimes is the crate's reason to exist. A check
  that needs the upstream implementation as a reference runs outside the
  repository, is announced to the maintainer first, and leaves nothing behind.
- No new dependencies without maintainer approval. `xml`, `thiserror`, `libm`
  and `granit-parser` are the runtime dependency list. (The
  `[dev-dependencies]` are expected and do not contradict this.)
- The README **Non-Goals** section is load-bearing, and the crate root carries
  the same list verbatim — edit both or neither. Do not implement anything
  it lists even if an issue requests it; redirect to the maintainer.
- Library code must not panic on reachable paths, the crate has no
  documented panic, and it must not print: no
  `println!`, `eprintln!`, or `dbg!` outside tests. A library reports through
  its return values.

## Correctness principles

Every one of these guards against a silently wrong URDF:

- A reference that cannot be resolved — property, macro, macro parameter,
  `$(arg)`, `$(find)`, include target — is an error. Never substitute an empty
  string, a default the document did not declare, or the unexpanded text.
- An expression that cannot be evaluated exactly is an error. Never guess at
  a value, a type, or an operator's meaning.
- A xacro construct the crate does not implement is an error, never copied to
  the output verbatim or dropped. Unknown input fails loudly.
- Expansion terminates: recursion through macros and includes is bounded and
  reports an error when the bound is hit.
- Output never depends on hash-map iteration order or on anything outside the
  document, its includes, and the caller's `XacroOptions`.

When you fix a correctness bug, ship the regression test that fails on the old
code in the same commit.

## Style

The gate below machine-checks lints, formatting, and docs; everything else in
this section is convention, enforced in review — follow it anyway.

- Edition 2024, `rust-version = "1.85"` — the edition floor, verified by a
  CI job. `#![warn(missing_docs)]` and `#![warn(clippy::pedantic)]` must stay
  at **zero warnings**. Never add a new `#[allow]` to get green; fix the
  cause or ask. The tree carries no `allow` at all.
- Construction goes through constructors everywhere — tests, examples, docs.
- Float literals carry digits on both sides of the dot: `1.0`, never `1.`.
- Doc comments come first, then attributes (`#[cfg]`, `#[must_use]`,
  `#[inline]`). Constructors get bare `#[must_use]` — except the fallible
  ones, where `Result` already carries it and clippy's `double_must_use`
  fires; pure transforming operations get the std phrasing
  `#[must_use = "this returns the result of the operation, without modifying the original"]`.
- Rustdoc: no `# Arguments` / `# Returns` / `# Fields` sections — fold anything
  non-obvious into prose. Keep `# Errors` and `# Panics`; `# Examples` comes
  last. No hand-maintained inventories of a module's contents (rustdoc generates
  those). Doc statements must describe actual behavior, not intent; doc examples
  use `.unwrap()` and must compile (they run as doc tests).
- Errors: `Display` messages are lowercase, single-clause, no trailing period
  (Rust API guideline C-GOOD-ERR). Every variant carries a doc comment. Error
  types live in a private `mod error;` re-exported via `pub use`. Public error
  enums are `#[non_exhaustive]`: downstream matches need a wildcard arm, and
  new variants may be added in non-breaking releases.
- Tests: no logging (no `env_logger`, no `debug!`, no `println!`), `assert_eq!`/
  `assert_ne!` over `assert!(a == b)`, and behavior-descriptive snake_case
  names. Tests are deterministic and never touch paths outside the repository.
- `tests/fixtures/ros_xacro/` and the ported upstream tests are the one place
  whose expected outputs do *not* come from this crate: they are upstream's
  own fixtures and assertions (BSD-3-Clause, license kept beside them), and
  they are what catches an expansion that is consistently, plausibly wrong —
  which every self-referential assertion passes. Never regenerate an expected
  output from this crate's output, and never edit a fixture to make a test
  pass; re-derive from upstream, deliberately, or the layer stops existing.
  A ported test file's header names the upstream tests it deliberately skips
  and why.
- Strings into `String` fields: `"a".into()`. Format strings use inline
  captures: `{x}` / `{x:?}`.

## Definition of done — the verification gate

Run `tests/test_all.sh` to completion before a change is complete. It requires
an unpinned recent nightly toolchain with rustfmt and clippy. On rustup
installations:

```sh
rustup run nightly tests/test_all.sh
```

With a Nix or distro nightly on PATH, run the script directly. It checks the
build, tests, clippy, formatting, rustdoc including docs.rs settings, and all
examples. Any compiler warning fails it. It prints `GATE PASSED` only after
all checks finish. Never weaken or bypass it.

CI runs the same script. Change the gate in the script, not in the workflow.
CI additionally checks stable clippy, native x86_64/ARM64 tests, Rust 1.85
(`cargo check --all-targets`), `cargo audit`, and published-API
compatibility. Stable clippy is the arbiter when it differs from nightly, so
a green local gate makes green CI likely, not guaranteed; reproduce with
`rustup run stable cargo clippy --all-targets`. Where another toolchain is
first on `PATH` (a Nix nightly, say), `rustup run` starts the named cargo but
that cargo still finds the other `rustc`: check `rustc --version` under the
same command before trusting the result, and put the toolchain's own `bin`
directory first on `PATH` if it names the wrong compiler.

Update user-facing docs with the behavior they describe. Keep the README
brief, link to rustdoc for API contracts, and update examples and the
changelog when relevant. Documentation drift is a bug.

## API stability

- Breaking changes (signatures, enum variants, trait bounds, public paths) land
  only in a breaking release — a major one, or a minor one (0.x → 0.x+1)
  before 1.0 — and only with explicit maintainer sign-off per release; a
  past approval does not carry forward.
- Additive API (new functions, new trait impls, adding `const` or `#[must_use]`)
  is acceptable, but anything that grows the public surface deserves a note to
  the maintainer.

## Commits and disclosure

- Branch names: `bugfix/<topic>`, `feature/<topic>`, `docs/<topic>`
  (kebab-case). Release branches (`release/vX.Y.Z`) are cut by the maintainer.
- Commit messages: imperative summary line, then a body explaining *why*.
- **AI disclosure (required):** every commit authored with AI assistance must
  carry a Linux-kernel-style trailer identifying the agent and model:

  ```
  Assisted-by: <AgentName>:<model-version>
  ```

  for example `Assisted-by: Claude:claude-fable-5`. The model is the exact
  model ID you are running as — never one copied from this file, an earlier
  commit, or a config. This is assistance, not authorship: an AI agent must
  never add `Signed-off-by:` (only humans can certify the origin of a
  contribution). Harness-added trailers may coexist, but `Assisted-by:` must
  be present. The human maintainer reviews assisted changes and decides what
  is merged; that review is not a warranty (see `LICENSE` and the
  "AI-Assisted Development" section of the README).
- The rule is enforced, not requested. Enable the repository's hooks once
  per clone with `git config core.hooksPath .githooks`. `.githooks/commit-msg`
  checks the final message of every commit an AI agent makes (detected from
  the environment variables agents set) or that carries an AI mark: it needs
  a well-formed `Assisted-by:` trailer, and an agent's commit must not carry
  `Signed-off-by:`. CI runs the same script on every new commit. In Claude
  Code, Codex, and Cursor, `.githooks/agent-guard` also runs before every
  shell command (wired in `.claude/settings.json`, `.codex/config.toml`, and
  `.cursor/hooks.json`): it blocks a commit unless its command line carries
  the trailer naming the running model, which it reads from the harness, and
  blocks commits while the hooks are disabled, `--no-verify`, and any other
  change to `core.hooksPath`. Give the message with `-m` or a heredoc; a
  message the guard cannot see (`-F`, `--amend --no-edit`) is blocked. Never
  disable, edit, or route around these hooks unless the maintainer explicitly
  asks.

## When in doubt

- Prefer a loud error over a silent guess — in code and in your own workflow.
- If a change requires weakening the gate, widening the public API, adding a
  dependency, or touching the Non-Goals, stop and ask the maintainer.
- Read the git history of the code you are changing; the commit messages
  explain why it is the way it is.

## Releasing

Releases are cut by the maintainer. Release prep is one commit on a prep
branch, `docs/vX.Y.Z-release-prep`, cut from master's head and put through a
pull request, so every CI job passes on it before master moves. Master then
takes that commit by fast-forward — never through the merge button, whose
three methods each put a commit on master that no check ran on: a merge
commit, or a squashed or rebased copy under a new hash. The release branch is
then cut from that commit and never receives a commit of its own: the branch
head, the tag, the published crate, and the GitHub release all name the
commit master holds, and that is the commit the gate and the pull request's
CI passed. The checklist, in order:

- Finalize `CHANGELOG.md`: rename `[Unreleased]` to `[X.Y.Z] - YYYY-MM-DD`
  with the release date, drop any "to be released as" wording from the
  section's opening paragraph, add the `[X.Y.Z]` comparison link against
  the previous tag,
  repoint `[Unreleased]` to compare from `vX.Y.Z`, and verify the section's
  migration notes against the released API. The changelog ships in the
  immutable crate package. Releases up to 0.1.3 have no tag: the `[0.2.0]`
  link compares from `7949b1b`, the commit 0.1.3 was published from.
- Set the `version` in `Cargo.toml`, regenerate `Cargo.lock` so it records
  that version (any `cargo build` after the bump does), and bump the version
  pins in the README: the installation snippet and the versioned docs.rs
  links.
- Point the README's links to files that can be renamed — the examples and
  the fixture license — at the release tag, as absolute
  `https://github.com/deniz-hofmeister/xacro/blob/vX.Y.Z/<path>` URLs:
  crates.io resolves relative README links against the repository's default
  branch, so a later rename breaks every published page. The links to
  `CHANGELOG.md`, `AGENTS.md`, `CONTRIBUTING.md` and `SECURITY.md` stay
  relative: a published page should lead to the current ones.
- Commit all of it together on the prep branch as
  `Finalize the changelog and release notes for vX.Y.Z`, with a body that
  says what the commit changed. Do not push yet. `cargo publish` refuses a
  dirty tree, so every check below runs on that commit.
- Run the full verification gate (`tests/test_all.sh`).
- Run `cargo semver-checks check-release --baseline-rev <previous tag>` and
  confirm the diff is exactly the changelogged one. For 0.2.0, which has no
  previous tag, omit `--baseline-rev`: the default baseline is the latest
  published release, as in the `semver` CI job. Against a baseline the
  release already makes a breaking bump over — a major one, or a minor one
  before 1.0 — it enumerates nothing: every breaking lint is skipped as
  permitted, and the run proves only that the tooling works and that the
  declared bump covers whatever changed. To inspect the breaking diff, run
  once more with `--release-type patch`.
- `cargo package --list` and inspect the file list — nothing missing,
  nothing that should not ship — then `cargo publish --dry-run`.
- Push the prep branch, open a pull request against master, and wait for
  every CI job on it to pass. If a check fails, fix it on the prep branch
  and restart from the gate; if master moves, rebase onto it and restart
  from the gate likewise.
- Fast-forward master to the pull request's head:
  `git push origin docs/vX.Y.Z-release-prep:master`. Wait for the CI run on
  that push as well — the pull request's jobs ran on GitHub's merge ref,
  this one runs on the commit itself; never tag a commit CI has not passed.
- Cut `release/vX.Y.Z` from that commit and push it. Nothing is ever
  committed to it.
- Tag `vX.Y.Z` on the branch head as an annotated tag whose message is
  `vX.Y.Z`, and push the tag.
- `cargo publish` from a clean checkout of `release/vX.Y.Z`. It runs before
  the GitHub release because it is the one step that cannot be undone: a
  GitHub release announces the version, and must not announce one crates.io
  does not serve.
- Create the GitHub release for the tag, titled `vX.Y.Z`, with that
  version's `CHANGELOG.md` section, minus its heading, as the notes; mark
  pre-releases as such and the current stable release as latest.
- The `semver` CI job checks against the latest published release; its
  baseline advances automatically after publication.
