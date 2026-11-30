//! Errors of an expansion.

use std::{io, path::PathBuf};
use thiserror::Error;

/// Where expansion stopped, and why.
///
/// [`source`](std::error::Error::source) returns the [`ExpandError`].
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
#[error("expansion failed in {}", describe(.location))]
pub struct XacroError {
    /// The files and macro calls being expanded when expansion stopped.
    pub location: Location,
    /// Why expansion stopped.
    #[source]
    pub error: ExpandError,
}

/// The files and macro calls in progress at some point of an expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Location {
    /// Files being expanded, outermost first; `None` is the source text of
    /// [`process_str`](crate::process_str).
    pub files: Vec<Option<PathBuf>>,
    /// Macro calls in progress, outermost first.
    pub macros: Vec<MacroFrame>,
}

/// One macro call in progress.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MacroFrame {
    /// The macro's name.
    pub name: String,
    /// The file that defines the macro; `None` is the source text of
    /// [`process_str`](crate::process_str).
    pub file: Option<PathBuf>,
}

/// The innermost file of `location`, and its innermost macro call if any.
fn describe(location: &Location) -> String {
    let file = match location.files.last() {
        Some(Some(path)) => path.display().to_string(),
        Some(None) | None => "string input".into(),
    };
    match location.macros.last() {
        Some(frame) => format!("{file} (macro {})", frame.name),
        None => file,
    }
}

/// Why an expansion failed.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum ExpandError {
    /// A file could not be read.
    #[error("cannot read {}: {kind}", .path.display())]
    #[non_exhaustive]
    Io {
        /// The file.
        path: PathBuf,
        /// What the operating system reported.
        kind: io::ErrorKind,
    },
    /// The input is not well-formed XML, or uses a namespace prefix it does
    /// not declare.
    #[error("malformed XML at {line}:{column}: {message}")]
    #[non_exhaustive]
    XmlSyntax {
        /// 1-based line of the error.
        line: u64,
        /// 1-based column of the error, in characters.
        column: u64,
        /// The parser's description of the error.
        message: String,
    },
    /// The input has a document type declaration.
    ///
    /// Entity declarations in it would change the document's text in ways
    /// the reader cannot reproduce faithfully.
    #[error("document type declarations are not supported")]
    DoctypeNotSupported,
    /// The source text of [`process_str`](crate::process_str) declares an
    /// encoding other than UTF-8.
    #[error("source text declares encoding {encoding}, not UTF-8")]
    #[non_exhaustive]
    UnsupportedEncoding {
        /// The declared encoding.
        encoding: String,
    },
    /// The base directory given to [`process_str`](crate::process_str) is
    /// not absolute.
    #[error("base directory {} is not absolute", .path.display())]
    #[non_exhaustive]
    RelativeBaseDir {
        /// The rejected directory.
        path: PathBuf,
    },
    /// A path that has to become text is not valid UTF-8.
    #[error("path {} is not valid UTF-8", .path.display())]
    #[non_exhaustive]
    NonUtf8Path {
        /// The path.
        path: PathBuf,
    },
    /// The root element is a xacro element.
    #[error("root element {name} is a xacro element")]
    #[non_exhaustive]
    XacroRoot {
        /// The root element's qualified name.
        name: String,
    },
    /// An element carries an attribute it does not accept, such as a
    /// `xacro:` attribute on an ordinary element.
    #[error("{element} does not accept attribute {attribute}")]
    #[non_exhaustive]
    UnknownAttribute {
        /// The element's qualified name.
        element: String,
        /// The attribute's qualified name.
        attribute: String,
    },
    /// A property name is not a valid name.
    #[error("{name} is not a valid property name")]
    #[non_exhaustive]
    InvalidPropertyName {
        /// The rejected name.
        name: String,
    },
    /// Properties refer to each other in a cycle.
    #[error("properties refer to each other in a cycle: {}", .chain.join(" -> "))]
    #[non_exhaustive]
    CircularProperty {
        /// The property names from the outermost resolution to the name
        /// that repeats.
        chain: Vec<String>,
    },
    /// An element in the xacro namespace names no defined macro.
    #[error("macro {name} is not defined")]
    #[non_exhaustive]
    UndefinedMacro {
        /// The macro name, without the `xacro:` prefix.
        name: String,
    },
    /// A macro call lacks parameters that have no default.
    #[error("macro {macro_name} call lacks parameters {}", .params.join(", "))]
    #[non_exhaustive]
    MissingParameters {
        /// The macro name.
        macro_name: String,
        /// The missing parameters, in declaration order.
        params: Vec<String>,
    },
    /// Text uses `$` in a way that is neither literal text nor a complete
    /// `${…}`, `$(…)` or `$$` escape.
    #[error("invalid $ syntax in {text}")]
    #[non_exhaustive]
    InvalidExpression {
        /// The text being evaluated.
        text: String,
    },
    /// An expression does not parse.
    #[error("syntax error in expression {expr} at offset {offset}")]
    #[non_exhaustive]
    ExpressionSyntax {
        /// The expression.
        expr: String,
        /// Byte offset of the error in `expr`.
        offset: usize,
    },
    /// An expression uses a construct outside the supported subset.
    #[error("expression {expr} uses unsupported {construct}")]
    #[non_exhaustive]
    UnsupportedConstruct {
        /// The expression.
        expr: String,
        /// The unsupported construct.
        construct: String,
    },
    /// An expression uses a name starting with `__`.
    #[error("name {name} in {expr} is reserved")]
    #[non_exhaustive]
    DunderName {
        /// The expression.
        expr: String,
        /// The reserved name.
        name: String,
    },
    /// An expression divides by zero.
    #[error("division by zero in {expr}")]
    #[non_exhaustive]
    DivisionByZero {
        /// The expression.
        expr: String,
    },
    /// A condition evaluated to a value that is not a boolean.
    #[error("condition {condition} evaluated to {value}, not a boolean")]
    #[non_exhaustive]
    NotBoolean {
        /// The condition as written.
        condition: String,
        /// The value it evaluated to.
        value: String,
    },
    /// `$(arg name)` names an argument that is not defined.
    #[error("argument {name} is not defined")]
    #[non_exhaustive]
    UndefinedArg {
        /// The argument name.
        name: String,
    },
    /// `$(find name)` names a package the options do not map.
    #[error("package {name} is not known")]
    #[non_exhaustive]
    UndefinedPackage {
        /// The package name.
        name: String,
    },
    /// `$(env name)` names a variable the provided environment lacks.
    #[error("environment variable {name} is not set")]
    #[non_exhaustive]
    UndefinedEnv {
        /// The variable name.
        name: String,
    },
    /// `$(env)` or `$(optenv)` is used, but the options provide no
    /// environment.
    #[error("no environment was provided for $(env) or $(optenv)")]
    EnvironmentNotProvided,
    /// `$(cwd)` is used in a file expanded by
    /// [`process_file`](crate::process_file), which has no base directory.
    #[error("$(cwd) is only available with process_str")]
    CwdUnavailable,
    /// A `$(…)` command is not a substitution command.
    #[error("unknown substitution command {command}")]
    #[non_exhaustive]
    UnknownSubstitution {
        /// The command.
        command: String,
    },
    /// A `$(…)` command exists upstream but is not supported.
    #[error("substitution command {command} is not supported")]
    #[non_exhaustive]
    UnsupportedSubstitution {
        /// The command.
        command: String,
    },
    /// A `$(…)` is empty, has the wrong number of arguments, or contains or
    /// produces text that would be substituted again.
    #[error("invalid substitution $({text})")]
    #[non_exhaustive]
    InvalidSubstitution {
        /// The text inside `$(…)`, after evaluation.
        text: String,
    },
    /// Elements nest deeper than the limit.
    #[error("XML nesting exceeds {limit} levels")]
    #[non_exhaustive]
    XmlTooDeep {
        /// The deepest nesting allowed.
        limit: usize,
    },
    /// More namespace bindings are in scope at one element than the limit.
    #[error("more than {limit} XML namespaces in scope")]
    #[non_exhaustive]
    XmlNamespaceLimit {
        /// The most bindings allowed in scope.
        limit: usize,
    },
}
