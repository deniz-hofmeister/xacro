//! Expands xacro documents into URDF robot descriptions, in pure Rust and
//! without a ROS, Python or C++ installation.
//!
//! [`process_file`] and [`process_str`] take a document and
//! [`XacroOptions`] and return an [`Expansion`]: the expanded XML in ROS 2
//! xacro's pretty-print layout, without its banner comment, and the
//! [`Diagnostic`]s the document produced, which are returned and never
//! printed. An expansion that cannot be completed exactly stops with an
//! [`XacroError`] carrying the [`Location`] (files and macro calls in
//! progress) and the [`ExpandError`] that stopped it.
//!
//! The reference is ROS 2 xacro at commit `da4b384`. For the features below
//! a document expands to the URDF it produces, except where the README's
//! "Relationship with ROS 2 xacro" table lists a deliberate difference:
//! most of them turn input that upstream accepts silently into an error.
//!
//! # Features
//!
//! - `xacro:property` (with `value`, `default`, `remove`, `scope` and
//!   `lazy_eval`), property blocks and lazy evaluation;
//! - `xacro:macro` with parameters, defaults, forwarding (`x:=^`) and
//!   blocks (`*b`, `**b`), called as `<xacro:NAME>` or through
//!   `xacro:call`, and `xacro:insert_block`;
//! - `xacro:if` and `xacro:unless`;
//! - `xacro:include` with globs, `optional` and namespaces (`ns`);
//! - `xacro:arg` and the substitutions `$(arg)`, `$(find)`, `$(env)` and
//!   `$(optenv)`, whose values come from [`XacroOptions`], and `$(cwd)`,
//!   which is [`process_str`]'s `base_dir` and an error in
//!   [`process_file`];
//! - `xacro:element`, `xacro:attribute`, a root `xacro:targetNamespace`
//!   and `xacro:eval-comments`;
//! - `${…}` expressions in a closed subset of Python with Python's
//!   semantics: `None`, bools, 64-bit ints, finite floats, strings, lists,
//!   tuples and dicts, their operators, subscripts, slices and list
//!   comprehensions, the string methods `lower`, `split`, `startswith` and
//!   `rstrip`, the dict method `get`, `len`, `str`, `int`, `float`,
//!   `round`, `dict`, `python.str`, `python.int`, `python.ord`, the whole
//!   `math` module but `inf` and `nan` (its members also as bare names),
//!   `xacro.arg`, `xacro.abs_filename`, `xacro.tokenize`, `xacro.dotify`
//!   and the message functions `xacro.message`, `xacro.warning`,
//!   `xacro.error`, `xacro.fatal` and `xacro.print_location`;
//! - `xacro.load_yaml` (and the bare `load_yaml`, which reports a
//!   [`Warning::DeprecatedCall`]) on the subset of YAML whose plain scalars
//!   YAML 1.1 and 1.2 type alike, with the unit tags (`!radians`,
//!   `!degrees`, …) and dotted access to the loaded keys.
//!
//! A name, construct or tag outside this list is an error, never copied to
//! the output. The crate has no Cargo features.
//!
//! # Reliability
//!
//! This crate forbids unsafe code and has no documented panic: library code
//! does not panic on reachable paths. Allocation failure follows the global
//! allocator's handling.
//!
//! Expansion terminates and its resources are bounded by fixed limits, each
//! an error when exceeded: XML nesting 256 levels and 256 namespace
//! bindings in scope; element content, macro calls, block insertions,
//! conditionals and includes 512 levels; lazy property resolutions 160
//! levels; expressions and containers 64 levels; strings 16 MiB; lists,
//! tuples and dicts 1,048,576 elements; YAML 64 levels and 100,000 nodes
//! once aliases are expanded; a document 4,194,304 nodes; and the text,
//! containers and diagnostics one expansion produces 256 MiB, which also
//! counts each comprehension iteration and each pair of elements compared.
//! The costliest documents the tests build at these limits expand on a
//! 2 MiB thread in a debug build on x86-64. Work that builds nothing but is
//! linear in one string or list per operation (`'b' in s` for a 16 MiB `s`
//! inside a comprehension of a million iterations) is not budgeted.
//!
//! The output depends only on the document, the files it includes or
//! loads and the [`XacroOptions`]: the crate reads no environment variable,
//! clock or working directory (the operating system resolves a relative
//! path given to [`process_file`]), iterates no hash map, and computes float
//! `**` and the transcendental `math` functions with the `libm` crate, so the
//! text is the same on every host. It can differ in the last digit from
//! what Python computes with the host's C library.
//!
//! [`ExpandError`] variants and their payloads are part of the API; the
//! `Display` and `Debug` text of every type is not.
//!
//! # Non-Goals
//!
//! The following are outside this crate's scope:
//!
//! - Embedding or running a Python interpreter (`${…}` expressions are a closed, documented subset evaluated in Rust)
//! - ROS package lookup through ament or rospack (`$(find)` uses caller-supplied absolute package paths)
//! - Windows compatibility
//!
//! # Examples
//!
//! ```
//! use xacro::XacroOptions;
//!
//! let mut options = XacroOptions::without_environment();
//! options.insert_arg("width", "0.5");
//! let expansion = xacro::process_str(
//!     r#"<robot name="r" xmlns:xacro="http://www.ros.org/wiki/xacro">
//!   <xacro:property name="height" value="2"/>
//!   <link name="base">
//!     <box size="$(arg width) 1 ${height / 4}"/>
//!   </link>
//! </robot>"#,
//!     "/",
//!     &options,
//! )
//! .unwrap();
//! assert_eq!(
//!     expansion.xml(),
//!     "<?xml version=\"1.0\" ?>\n<robot name=\"r\">\n  <link name=\"base\">\n    <box size=\"0.5 1 0.5\"/>\n  </link>\n</robot>\n"
//! );
//! assert!(expansion.diagnostics().is_empty());
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]
#![warn(clippy::pedantic)]
#![cfg_attr(
    not(test),
    warn(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

mod dom;
mod engine;
mod expr;
mod literal;
mod options;
mod params;
mod path;
mod scope;
mod subst;
mod text;
mod yaml;

pub use engine::{Diagnostic, ExpandError, Expansion, Location, MacroFrame, Warning, XacroError};
pub use options::{OptionsError, XacroOptions};

use std::path::Path;

/// Expands the xacro document in the file at `path` and returns the result.
///
/// The file is read as bytes and decoded per its XML declaration. A relative
/// `path` is resolved by the operating system against the process's working
/// directory, and so are the files `xacro:include` names: a relative
/// `filename` is joined, as text, to the directory part of the including
/// file's path as given. Nothing is written.
///
/// # Errors
///
/// Returns [`XacroError`] with the [`Location`] where expansion stopped; its
/// `error` is the first [`ExpandError`] in document and evaluation order
/// (attribute checks of an element precede its evaluation).
/// [`ExpandError::Io`] reports a file that cannot be read,
/// [`ExpandError::NonUtf8Path`] a relative include in a file whose path is
/// not valid UTF-8, and `$(cwd)` is [`ExpandError::CwdUnavailable`].
pub fn process_file(
    path: impl AsRef<Path>,
    options: &XacroOptions,
) -> Result<Expansion, XacroError> {
    engine::expand_file(path.as_ref(), options)
}

/// Expands xacro `source` text and returns the result.
///
/// `base_dir` must be absolute; `$(cwd)` expands to its lexically normalised
/// text. A relative `filename` of `xacro:include` in `source` resolves
/// against `.`, and the file read is that path below `base_dir`.
///
/// # Errors
///
/// As [`process_file`], plus [`ExpandError::RelativeBaseDir`] before any
/// parsing, [`ExpandError::UnsupportedEncoding`] when the XML declaration
/// names an encoding other than UTF-8, and [`ExpandError::NonUtf8Path`] when
/// `$(cwd)` is used with a `base_dir` that is not valid UTF-8. The
/// [`Location`] of every error names the source text as `None`.
///
/// # Examples
///
/// ```
/// use xacro::XacroOptions;
///
/// let mut options = XacroOptions::without_environment();
/// options.insert_arg("width", "0.5");
/// let expansion = xacro::process_str(
///     r#"<robot name="r"><box size="$(arg width) 1 1"/></robot>"#,
///     "/",
///     &options,
/// )
/// .unwrap();
/// assert_eq!(
///     expansion.xml(),
///     "<?xml version=\"1.0\" ?>\n<robot name=\"r\">\n  <box size=\"0.5 1 1\"/>\n</robot>\n"
/// );
/// ```
pub fn process_str(
    source: &str,
    base_dir: impl AsRef<Path>,
    options: &XacroOptions,
) -> Result<Expansion, XacroError> {
    engine::expand_str(source, base_dir.as_ref(), options)
}

// Compile and run the README examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
