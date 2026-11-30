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
    ///
    /// Boxed to keep the error, and every `Result` carrying it, small.
    pub location: Box<Location>,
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
    /// Macro calls in progress, outermost first. A call is in progress once
    /// its arguments, blocks and defaults are bound: those are expanded in
    /// the caller, outside it.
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
    /// A file that has to be read as text is not valid UTF-8.
    #[error("file {} is not valid UTF-8", .path.display())]
    #[non_exhaustive]
    InvalidUtf8 {
        /// The file.
        path: PathBuf,
    },
    /// The root element is a xacro element.
    #[error("root element {name} is a xacro element")]
    #[non_exhaustive]
    XacroRoot {
        /// The root element's qualified name.
        name: String,
    },
    /// A prefix other than `xacro`, or the default namespace, is bound to
    /// the namespace `xacro` is bound to, so elements and attributes in the
    /// xacro namespace would reach the output.
    #[error("{name} binds the xacro namespace to another prefix")]
    #[non_exhaustive]
    MisboundXacroNamespace {
        /// The qualified name, as written, of the first element in whose
        /// scope both bindings are.
        name: String,
    },
    /// A xacro element lacks an attribute it requires.
    #[error("{element} lacks required attribute {attribute}")]
    #[non_exhaustive]
    MissingAttribute {
        /// The element's qualified name.
        element: String,
        /// The missing attribute's name.
        attribute: String,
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
    /// A xacro element has element children or non-whitespace text that
    /// its processing would discard.
    #[error("{element} contains content it does not use")]
    #[non_exhaustive]
    UnexpectedContent {
        /// The element's qualified name.
        element: String,
    },
    /// A namespace declaration would rebind a prefix that an output element
    /// already binds to a different namespace.
    #[error("namespace prefix {prefix} is bound to {existing}, not {new}")]
    #[non_exhaustive]
    NamespaceConflict {
        /// The prefix; empty for the default namespace.
        prefix: String,
        /// The namespace the prefix is bound to.
        existing: String,
        /// The namespace that would rebind it.
        new: String,
    },
    /// The name computed for `xacro:element` or `xacro:attribute` is not a
    /// string forming a valid XML name whose prefix is bound, or names a
    /// namespace declaration.
    #[error("{name} is not a valid XML name")]
    #[non_exhaustive]
    InvalidXmlName {
        /// The rejected name, or for a value that is not a string, its text
        /// or else its type name.
        name: String,
    },
    /// An attribute is added to an element that already has it.
    #[error("{element} already has attribute {attribute}")]
    #[non_exhaustive]
    DuplicateAttribute {
        /// The element's qualified name.
        element: String,
        /// The attribute's qualified name.
        attribute: String,
    },
    /// An attribute would be lost because its element is replaced by its
    /// content: `xacro:attribute` directly inside a xacro element (such as
    /// `xacro:if`, a macro body or a macro call) or an included file's root,
    /// or an attribute on the element of a `**` block a call passes.
    #[error("attribute {name} has no element to attach to")]
    #[non_exhaustive]
    AttributeOnWrapper {
        /// The attribute's name.
        name: String,
    },
    /// An evaluated comment contains text that a comment cannot hold, such
    /// as `--`.
    #[error("comment text cannot be written as XML")]
    #[non_exhaustive]
    InvalidComment {
        /// The evaluated comment text.
        text: String,
    },
    /// A property name is not a valid name.
    #[error("{name} is not a valid property name")]
    #[non_exhaustive]
    InvalidPropertyName {
        /// The rejected name.
        name: String,
    },
    /// A property definition combines attributes that exclude each other,
    /// such as `value` and `default`.
    #[error("property {name} combines {first} with {second}")]
    #[non_exhaustive]
    ConflictingPropertyAttributes {
        /// The property name.
        name: String,
        /// The first of the conflicting attributes.
        first: String,
        /// The second of the conflicting attributes.
        second: String,
    },
    /// A property's `scope` attribute is not `local`, `parent` or `global`.
    #[error("property scope {value} is not local, parent or global")]
    #[non_exhaustive]
    InvalidScope {
        /// The attribute's value.
        value: String,
    },
    /// A property is defined with `scope="parent"` at the top level, which
    /// has no parent scope.
    #[error("property {name} has no parent scope at top level")]
    #[non_exhaustive]
    NoParentScope {
        /// The property name.
        name: String,
    },
    /// A property removal names a property the current scope does not
    /// define.
    #[error("property {name} is not defined in this scope")]
    #[non_exhaustive]
    CannotRemove {
        /// The property name.
        name: String,
    },
    /// A property `default` or a forwarded macro parameter names a built-in
    /// global.
    #[error("{name} names a built-in global")]
    #[non_exhaustive]
    ShadowedGlobal {
        /// The name.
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
    /// A name is defined both as a namespace of an include and as a
    /// property or macro.
    #[error("{name} is already a namespace or names one")]
    #[non_exhaustive]
    NameCollision {
        /// The name.
        name: String,
    },
    /// The `ns` attribute of an include is not a valid namespace name.
    #[error("{ns} is not a valid namespace name")]
    #[non_exhaustive]
    InvalidNamespaceName {
        /// The rejected name.
        ns: String,
    },
    /// An element in the xacro namespace names no defined macro.
    #[error("macro {name} is not defined")]
    #[non_exhaustive]
    UndefinedMacro {
        /// The macro name, without the `xacro:` prefix.
        name: String,
    },
    /// A macro definition's name is not a valid macro name.
    #[error("{name} is not a valid macro name")]
    #[non_exhaustive]
    InvalidMacroName {
        /// The rejected name.
        name: String,
    },
    /// A macro declares a parameter whose name is not valid.
    #[error("macro {macro_name} declares invalid parameter {param}")]
    #[non_exhaustive]
    InvalidParameterName {
        /// The macro name.
        macro_name: String,
        /// The parameter as declared.
        param: String,
    },
    /// A macro declares the same parameter twice.
    #[error("macro {macro_name} declares parameter {param} twice")]
    #[non_exhaustive]
    DuplicateParameter {
        /// The macro name.
        macro_name: String,
        /// The parameter name.
        param: String,
    },
    /// A block parameter (`*name` or `**name`) declares a default.
    #[error("block parameter {param} of macro {macro_name} has a default")]
    #[non_exhaustive]
    BlockParameterDefault {
        /// The macro name.
        macro_name: String,
        /// The parameter name.
        param: String,
    },
    /// A parameter declares a default separator with nothing after it.
    #[error("parameter {param} of macro {macro_name} has an empty default")]
    #[non_exhaustive]
    EmptyDefault {
        /// The macro name.
        macro_name: String,
        /// The parameter name.
        param: String,
    },
    /// A macro call sets an attribute that is not a parameter of the macro.
    #[error("macro {macro_name} has no parameter {param}")]
    #[non_exhaustive]
    UnknownParameter {
        /// The macro name.
        macro_name: String,
        /// The attribute name.
        param: String,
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
    /// A parameter forwards (`^`) a property that is not defined and has no
    /// default.
    #[error("parameter {param} of macro {macro_name} forwards an undefined property")]
    #[non_exhaustive]
    UndefinedForward {
        /// The macro name.
        macro_name: String,
        /// The parameter name.
        param: String,
    },
    /// A parameter default refers to another parameter of the same macro.
    #[error("default of {param} in macro {macro_name} refers to parameter {referenced}")]
    #[non_exhaustive]
    SiblingDefault {
        /// The macro name.
        macro_name: String,
        /// The parameter whose default is rejected.
        param: String,
        /// The parameter the default refers to.
        referenced: String,
    },
    /// A macro call has fewer child elements than the macro has block
    /// parameters.
    #[error("macro {macro_name} call has too few blocks")]
    #[non_exhaustive]
    NotEnoughBlocks {
        /// The macro name.
        macro_name: String,
    },
    /// A macro call has a child element that no block parameter takes.
    #[error("macro {macro_name} call has unused block {element}")]
    #[non_exhaustive]
    UnusedBlock {
        /// The macro name.
        macro_name: String,
        /// The unused child's qualified name.
        element: String,
    },
    /// `xacro:insert_block` names a block that is not defined.
    #[error("block {name} is not defined")]
    #[non_exhaustive]
    UndefinedBlock {
        /// The block name.
        name: String,
    },
    /// A name is declared both as a single block (`*name`) and as a block
    /// list (`**name`).
    #[error("block {name} is defined both as *{name} and **{name}")]
    #[non_exhaustive]
    AmbiguousBlock {
        /// The block name.
        name: String,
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
    /// An expression uses a name that is not defined.
    #[error("name {name} is not defined in {expr}")]
    #[non_exhaustive]
    UndefinedName {
        /// The expression.
        expr: String,
        /// The undefined name.
        name: String,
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
    /// Dotted access names a key that a method or attribute of the
    /// container shadows.
    #[error("{name} in {expr} is shadowed by a container attribute")]
    #[non_exhaustive]
    ShadowedAttribute {
        /// The expression.
        expr: String,
        /// The shadowed name.
        name: String,
    },
    /// An operation is applied to values of types it does not accept.
    #[error("type error in {expr}: {detail}")]
    #[non_exhaustive]
    TypeMismatch {
        /// The expression.
        expr: String,
        /// The operation and the types involved.
        detail: String,
    },
    /// An expression divides by zero.
    #[error("division by zero in {expr}")]
    #[non_exhaustive]
    DivisionByZero {
        /// The expression.
        expr: String,
    },
    /// A math function or operator is applied outside its domain.
    #[error("math domain error in {function} in {expr}")]
    #[non_exhaustive]
    DomainError {
        /// The expression.
        expr: String,
        /// The function or operator.
        function: String,
    },
    /// A numeric result is out of range: a float that is not finite, or an
    /// integer beyond 64 bits.
    #[error("numeric overflow in {expr}")]
    #[non_exhaustive]
    Overflow {
        /// The expression.
        expr: String,
    },
    /// A subscript is outside the bounds of a sequence.
    #[error("index out of range in {expr}")]
    #[non_exhaustive]
    IndexOutOfRange {
        /// The expression.
        expr: String,
    },
    /// A subscript or dotted access names a key the mapping lacks.
    #[error("key {key} is missing in {expr}")]
    #[non_exhaustive]
    MissingKey {
        /// The expression.
        expr: String,
        /// The missing key.
        key: String,
    },
    /// A dictionary display or `dict()` call gives a key twice.
    #[error("key {key} repeats in {expr}")]
    #[non_exhaustive]
    DuplicateKey {
        /// The expression.
        expr: String,
        /// The repeated key.
        key: String,
    },
    /// A value that has no text form reaches the output.
    #[error("a {type_name} from {expr} cannot become text")]
    #[non_exhaustive]
    NotStringifiable {
        /// The text whose evaluation produced the value, `${…}` included.
        expr: String,
        /// The value's type.
        type_name: String,
    },
    /// A literal reads as a number in more than one way, so its value would
    /// be a guess.
    #[error("literal {value} has no unambiguous number reading")]
    #[non_exhaustive]
    AmbiguousLiteral {
        /// The literal.
        value: String,
    },
    /// A numeric literal does not fit a finite 64-bit number.
    #[error("literal {value} is not a finite 64-bit number")]
    #[non_exhaustive]
    UnrepresentableLiteral {
        /// The literal.
        value: String,
    },
    /// A condition evaluated to a value that is not a boolean.
    #[error("condition {condition} evaluated to {value}, not a boolean")]
    #[non_exhaustive]
    NotBoolean {
        /// The condition as written.
        condition: String,
        /// The text of the value it evaluated to, or the value's type name
        /// when it has no text.
        value: String,
    },
    /// The document called `xacro.fatal`.
    #[error("xacro.fatal: {message}")]
    #[non_exhaustive]
    Fatal {
        /// The arguments' text, joined by single spaces.
        message: String,
    },
    /// The document called `xacro.error`.
    #[error("xacro.error: {message}")]
    #[non_exhaustive]
    UserError {
        /// The arguments' text, joined by single spaces.
        message: String,
    },
    /// `$(arg name)` or `xacro.arg(name)` names an argument that neither the
    /// options nor an earlier `xacro:arg` define.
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
    /// A required include's glob pattern matches no file.
    #[error("include pattern {pattern} matches no file")]
    #[non_exhaustive]
    GlobNoMatch {
        /// The pattern.
        pattern: String,
    },
    /// A YAML file is not well-formed YAML.
    #[error("malformed YAML at {line}:{column}: {message}")]
    #[non_exhaustive]
    YamlSyntax {
        /// 1-based line of the error.
        line: u64,
        /// 1-based column of the error, in characters.
        column: u64,
        /// The parser's description of the error.
        message: String,
    },
    /// A YAML file uses a feature outside the supported subset, such as an
    /// unknown tag or a non-scalar mapping key.
    #[error("YAML feature not supported at {line}:{column}: {feature}")]
    #[non_exhaustive]
    YamlUnsupported {
        /// 1-based line of the feature.
        line: u64,
        /// 1-based column of the feature, in characters.
        column: u64,
        /// The feature.
        feature: String,
    },
    /// A plain YAML scalar has different types in YAML 1.1 and 1.2, so its
    /// value would be a guess.
    #[error("YAML scalar {scalar} at {line}:{column} reads differently in YAML 1.1 and 1.2")]
    #[non_exhaustive]
    YamlAmbiguousScalar {
        /// 1-based line of the scalar.
        line: u64,
        /// 1-based column of the scalar, in characters.
        column: u64,
        /// The scalar as written.
        scalar: String,
    },
    /// A YAML mapping has the same key twice.
    #[error("YAML key {key} repeats at {line}:{column}")]
    #[non_exhaustive]
    YamlDuplicateKey {
        /// 1-based line of the repeated key.
        line: u64,
        /// 1-based column of the repeated key, in characters.
        column: u64,
        /// The key.
        key: String,
    },
    /// A YAML file defines the same anchor twice.
    #[error("YAML anchor {anchor} is defined twice at {line}:{column}")]
    #[non_exhaustive]
    YamlDuplicateAnchor {
        /// 1-based line of the second definition.
        line: u64,
        /// 1-based column of the second definition, in characters.
        column: u64,
        /// The anchor name.
        anchor: String,
    },
    /// A YAML alias occurs inside the node its anchor names.
    #[error("YAML alias {alias} refers to itself at {line}:{column}")]
    #[non_exhaustive]
    YamlRecursiveAlias {
        /// 1-based line of the alias.
        line: u64,
        /// 1-based column of the alias, in characters.
        column: u64,
        /// The alias name.
        alias: String,
    },
    /// The expression of a YAML unit tag such as `!degrees` does not
    /// evaluate to a number.
    #[error("YAML {tag} value at {line}:{column} is not a number")]
    #[non_exhaustive]
    YamlUnitValue {
        /// 1-based line of the tagged scalar.
        line: u64,
        /// 1-based column of the tagged scalar, in characters.
        column: u64,
        /// The tag.
        tag: String,
    },
    /// A YAML file holds no document, or a null one.
    #[error("YAML file holds no value")]
    YamlEmpty,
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
    /// Element content, macro calls, block insertions, includes or lazy
    /// property resolutions nest deeper than their limit.
    #[error("expansion nesting exceeds {limit} levels")]
    #[non_exhaustive]
    RecursionLimit {
        /// The deepest nesting allowed.
        limit: usize,
    },
    /// An expression nests deeper than the limit, each operator of a chain
    /// such as `1+1+…+1` counting as one level.
    #[error("expression nesting exceeds {limit} levels")]
    #[non_exhaustive]
    ExpressionTooDeep {
        /// The deepest nesting allowed.
        limit: usize,
    },
    /// A YAML file nests deeper than the limit.
    #[error("YAML nesting exceeds {limit} levels")]
    #[non_exhaustive]
    YamlTooDeep {
        /// The deepest nesting allowed.
        limit: usize,
    },
    /// A string, sequence, YAML document or expanded document exceeds its
    /// size limit.
    #[error("value size exceeds {limit}")]
    #[non_exhaustive]
    SizeLimit {
        /// The largest size allowed.
        limit: usize,
    },
}
