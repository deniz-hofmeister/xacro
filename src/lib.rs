//! Expands xacro documents into URDF robot descriptions, in pure Rust and
//! without a ROS, Python or C++ installation: [`process_file`] and
//! [`process_str`] take a document and [`XacroOptions`] and return the
//! expanded XML in upstream xacro's pretty-print layout, or an
//! [`XacroError`] saying where and why expansion stopped. The rewrite towards
//! full ROS 2 xacro coverage is in progress: `$(arg)`, `$(find)`, `$(cwd)`,
//! and `$(env)` / `$(optenv)` from the variables the options provide are
//! substituted, and `${…}` expressions over numbers, strings, bools and
//! `None` are evaluated with Python's semantics (bools are written `true` /
//! `false`, floats as Python's `repr`), `str`, `int`, `float`, `round`,
//! the `math` module, `xacro.tokenize(s)`, `xacro.arg(name)`,
//! `xacro.abs_filename(spec)`, `xacro.load_yaml(spec)`, which reads a
//! YAML file into lists and dicts whose keys also read as attributes
//! (`settings.arm.port`), and `xacro.dotify(d)`, which gives a dict such
//! dotted access, included; `xacro.message`, `xacro.warning`
//! and `xacro.print_location` are returned as diagnostics, and
//! `xacro.error` and `xacro.fatal` stop expansion.
//! `xacro:arg` declares argument defaults; `xacro:property` defines
//! properties, evaluated lazily, that expressions read; `xacro:if` /
//! `xacro:unless` keep or drop their content; `xacro:macro` defines macros
//! that `<xacro:NAME>` and `xacro:call` expand, with parameters, defaults
//! and blocks for `xacro:insert_block`; `xacro:include` expands other files
//! in place, optionally into a namespace (`ns`) whose properties and macros
//! are reached as `ns.name`; `xacro:element` and `xacro:attribute` create
//! elements and attributes with computed names; and a root
//! `xacro:targetNamespace` sets the default namespace.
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
