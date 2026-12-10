//! YAML text read into expression values, for `xacro.load_yaml`.
//!
//! The events come from `granit-parser`; typing the scalars is this
//! module's own. A plain scalar is typed only where YAML 1.1 (which
//! upstream xacro's `PyYAML` implements) and the YAML 1.2 core schema
//! read it alike, so that the next tool reading the same file cannot read
//! a different value.

use crate::{
    ExpandError,
    expr::{Dict, ExprError, Finite, Keys, Seq, Value, exact_f64, repr},
};
use granit_parser::{ErrorKind, Event, Options, Parser, ScalarKind, ScanError, Span, Tag};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    rc::Rc,
};

/// Deepest nesting of sequences and mappings in a YAML file, aliases
/// expanded; it equals the deepest nesting of containers a value may have
/// ([`MAX_EXPR_DEPTH`](crate::expr::MAX_EXPR_DEPTH)).
pub(crate) const MAX_YAML_DEPTH: usize = 64;

/// Most nodes a YAML file may hold once every alias is expanded: each
/// scalar, mapping key included, and each sequence and mapping counts one,
/// and an alias as many as the node it names.
pub(crate) const MAX_YAML_NODES: usize = 100_000;

/// The unit tags, each with the factor its value is multiplied by: angles
/// in radians, lengths in meters.
const UNITS: [(&str, f64); 6] = [
    ("!radians", 1.0),
    ("!degrees", PI / 180.0),
    ("!meters", 1.0),
    ("!millimeters", 0.001),
    ("!foot", 0.3048),
    ("!inches", 0.0254),
];

/// The value of the single YAML document in `text`, and the number of its
/// nodes, counted as [`MAX_YAML_NODES`] counts them.
///
/// Sequences become lists and mappings dicts, in their order; a list or
/// dict document is dotted (see [`Value::dotted`]), so that its keys read
/// as attributes; the values nested in it are marked only as they are
/// reached through it. A single- or
/// double-quoted scalar without a tag is a string; a plain one without a
/// tag is typed where YAML 1.1 and the YAML 1.2 core schema agree:
///
/// - `~`, `null`, `Null`, `NULL` and the empty scalar are `None`;
/// - `true`, `True`, `TRUE`, `false`, `False` and `FALSE` are bools;
/// - decimal integers without a leading zero, `0x` hexadecimal integers
///   without a sign, and integers with leading zeros whose octal and
///   decimal readings agree (`007`, `-00`) are ints;
/// - decimal numbers with a point, and an exponent with a sign if any
///   (`1.5`, `-2.`, `.5`, `1.0e+3`; no sign before a leading point), are
///   floats;
/// - scalars both versions read as strings (`hello`, `y`, `0X1F`) are
///   strings.
///
/// A scalar tagged `!radians`, `!degrees`, `!meters`, `!millimeters`,
/// `!foot` or `!inches` is evaluated by `evaluate`, which is given its text
/// after YAML unescaping, untyped; the int or float it returns is converted
/// to a float and multiplied by the tag's factor (π/180 for `!degrees`,
/// 0.001, 0.3048 and 0.0254 for the last three, 1 for the others). An alias
/// is the value of the node its anchor names.
///
/// # Errors
///
/// - [`ExpandError::YamlSyntax`] for text that is not YAML;
/// - [`ExpandError::YamlEmpty`] for text without a document, or whose
///   document is null;
/// - [`ExpandError::YamlUnsupported`] for a second document, a directive
///   (`%YAML`, `%TAG`), a block scalar (`|`, `>`), any other tag, a tag on
///   a sequence or mapping, a sequence or mapping used as a key, a
///   timestamp, the merge key `<<`, the value key `=`, an infinite or NaN
///   float, an integer beyond `i64` and a float beyond `f64`;
/// - [`ExpandError::YamlAmbiguousScalar`] for a plain scalar that YAML 1.1
///   and the YAML 1.2 core schema read differently (`yes`, `010`, `1e5`,
///   `1_000`, `-.5`);
/// - [`ExpandError::YamlDuplicateKey`] for a key equal to an earlier key of
///   its mapping as Python compares them (`1`, `1.0` and `true` are equal);
/// - [`ExpandError::YamlDuplicateAnchor`] for an anchor name defined twice
///   and [`ExpandError::YamlRecursiveAlias`] for an alias inside the node
///   its anchor names;
/// - [`ExpandError::YamlTooDeep`] carrying [`MAX_YAML_DEPTH`] for deeper
///   nesting and [`ExpandError::SizeLimit`] carrying [`MAX_YAML_NODES`] for
///   more nodes;
/// - [`ExpandError::YamlUnitValue`] for a unit tag whose expression is not
///   an int or float, bools included, and [`ExpandError::Overflow`] for an
///   int beyond ±2⁵³, where not every int has a float, as `float(x)`
///   refuses it;
/// - the errors of `evaluate`.
///
/// The errors with a line and column carry the 1-based position of the
/// node, or of the place the parser stopped at.
pub(crate) fn load(
    text: &str,
    evaluate: &mut dyn FnMut(&str) -> Result<Value, ExpandError>,
) -> Result<(Value, usize), ExpandError> {
    let mut options = Options::default();
    options.emit_anchor_events = true;
    // Another dependency may enable granit-parser's comments feature.
    options.emit_comments = false;
    options.disallow_directives = true;
    options.block_nesting_limit = MAX_YAML_DEPTH;
    options.flow_nesting_limit = MAX_YAML_DEPTH;
    let mut loader = Loader::default();
    for event in Parser::new_from_str_with_options(text, options) {
        match event {
            Ok((event, span)) => loader.event(event, span, evaluate)?,
            Err(error) => return Err(scan_error(&error)),
        }
    }
    match loader.root {
        None | Some(Value::None) => Err(ExpandError::YamlEmpty),
        Some(root) => Ok((root.dotted(), loader.nodes)),
    }
}

/// The error the parser reports as `error`.
fn scan_error(error: &ScanError) -> ExpandError {
    let (line, column) = position(error.marker().line(), error.marker().col());
    match error.kind() {
        ErrorKind::RecursionLimitExceeded => ExpandError::YamlTooDeep {
            limit: MAX_YAML_DEPTH,
        },
        ErrorKind::DirectiveDisallowed => ExpandError::YamlUnsupported {
            line,
            column,
            feature: "directive".into(),
        },
        _ => ExpandError::YamlSyntax {
            line,
            column,
            message: error.info(),
        },
    }
}

/// The 1-based line and column of the parser's 1-based `line` and 0-based
/// `column`.
fn position(
    line: usize,
    column: usize,
) -> (u64, u64) {
    let wide = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    (wide(line), wide(column).saturating_add(1))
}

/// Where a node starts: its 1-based line and column.
#[derive(Debug, Clone, Copy)]
struct At {
    /// 1-based line.
    line: u64,
    /// 1-based column, in characters.
    column: u64,
}

impl At {
    /// The start of `span`.
    fn of(span: &Span) -> Self {
        let (line, column) = position(span.start.line(), span.start.col());
        Self { line, column }
    }

    /// [`ExpandError::YamlUnsupported`] for `feature` here.
    fn unsupported(
        self,
        feature: impl Into<String>,
    ) -> ExpandError {
        ExpandError::YamlUnsupported {
            line: self.line,
            column: self.column,
            feature: feature.into(),
        }
    }
}

/// A sequence or mapping whose end has not been read yet.
#[derive(Debug)]
struct Open {
    /// Where it starts.
    at: At,
    /// The anchor it defines, `0` for none.
    anchor: usize,
    /// The node count before it.
    nodes_before: usize,
    /// Its content so far.
    content: Content,
}

/// The content of an [`Open`] collection.
#[derive(Debug)]
enum Content {
    /// The elements of a sequence.
    Sequence(Vec<Value>),
    /// The entries of a mapping, the keys read so far, and the key waiting
    /// for its value.
    Mapping {
        /// The complete entries.
        entries: Vec<(Value, Value)>,
        /// The keys read so far, to find a repeated one.
        keys: Keys,
        /// The key read last, while its value is not.
        key: Option<Value>,
    },
}

/// The state of [`load`] between events.
#[derive(Debug, Default)]
struct Loader {
    /// Whether a document has started.
    started: bool,
    /// The collections being read, outermost first.
    open: Vec<Open>,
    /// The value and node count of each complete anchored node, by anchor.
    anchored: BTreeMap<usize, (Value, usize)>,
    /// The name of each anchor, by anchor.
    names: BTreeMap<usize, String>,
    /// The names anchors have been given.
    defined: BTreeSet<String>,
    /// The nodes read so far, aliases expanded.
    nodes: usize,
    /// The document's value, once complete.
    root: Option<Value>,
}

impl Loader {
    /// Handles `event`, found at `span`.
    fn event(
        &mut self,
        event: Event<'_>,
        span: Span,
        evaluate: &mut dyn FnMut(&str) -> Result<Value, ExpandError>,
    ) -> Result<(), ExpandError> {
        let at = At::of(&span);
        match event {
            Event::StreamStart { .. } | Event::StreamEnd { .. } | Event::DocumentEnd { .. } => {
                Ok(())
            }
            Event::DocumentStart { .. } => {
                if self.started {
                    return Err(at.unsupported("multiple documents"));
                }
                self.started = true;
                Ok(())
            }
            Event::Scalar {
                value,
                style,
                anchor_id,
                tag,
                ..
            } => {
                let value = scalar(&value, style.kind(), tag.as_deref(), at, evaluate)?;
                self.count(1)?;
                if anchor_id != 0 {
                    self.anchored.insert(anchor_id, (value.clone(), 1));
                }
                self.add(value, at)
            }
            Event::SequenceStart { anchor_id, tag, .. } => {
                self.start(Content::Sequence(Vec::new()), anchor_id, tag.is_some(), at)
            }
            Event::MappingStart { anchor_id, tag, .. } => {
                let content = Content::Mapping {
                    entries: Vec::new(),
                    keys: Keys::default(),
                    key: None,
                };
                self.start(content, anchor_id, tag.is_some(), at)
            }
            Event::SequenceEnd { .. } | Event::MappingEnd { .. } => self.end(),
            Event::Anchor {
                anchor_id, name, ..
            } => self.name(anchor_id, name, at),
            Event::Alias { anchor_id, .. } => self.alias(anchor_id, at),
            _ => Err(at.unsupported("YAML event")),
        }
    }

    /// Counts `nodes` more nodes.
    ///
    /// # Errors
    ///
    /// [`ExpandError::SizeLimit`] carrying [`MAX_YAML_NODES`] beyond it.
    fn count(
        &mut self,
        nodes: usize,
    ) -> Result<(), ExpandError> {
        self.nodes = self.nodes.saturating_add(nodes);
        if self.nodes > MAX_YAML_NODES {
            return Err(ExpandError::SizeLimit {
                limit: MAX_YAML_NODES,
            });
        }
        Ok(())
    }

    /// Opens a collection with `content`, defining `anchor` unless `0`,
    /// which starts at `at` and is tagged if `tagged`.
    fn start(
        &mut self,
        content: Content,
        anchor: usize,
        tagged: bool,
        at: At,
    ) -> Result<(), ExpandError> {
        if tagged {
            return Err(at.unsupported("tag on a sequence or mapping"));
        }
        if self.open.len() >= MAX_YAML_DEPTH {
            return Err(ExpandError::YamlTooDeep {
                limit: MAX_YAML_DEPTH,
            });
        }
        self.count(1)?;
        self.open.push(Open {
            at,
            anchor,
            nodes_before: self.nodes - 1,
            content,
        });
        Ok(())
    }

    /// Closes the innermost collection and adds it to its parent.
    fn end(&mut self) -> Result<(), ExpandError> {
        let Some(open) = self.open.pop() else {
            return Ok(());
        };
        let built = match open.content {
            Content::Sequence(items) => Seq::new(items).map(|seq| Value::List(Rc::new(seq), false)),
            Content::Mapping { entries, .. } => {
                Dict::new(entries, &mut || Ok(())).map(|dict| Value::Dict(Rc::new(dict), false))
            }
        };
        let value = built.map_err(|error| match error {
            // Aliases can nest values deeper than the events do.
            ExprError::TooDeep => ExpandError::YamlTooDeep {
                limit: MAX_YAML_DEPTH,
            },
            other => ExpandError::from((other, "")),
        })?;
        if open.anchor != 0 {
            let nodes = self.nodes - open.nodes_before;
            self.anchored.insert(open.anchor, (value.clone(), nodes));
        }
        self.add(value, open.at)
    }

    /// Records the name `name` of `anchor`, defined at `at`.
    ///
    /// # Errors
    ///
    /// [`ExpandError::YamlDuplicateAnchor`] when an earlier anchor has the
    /// name.
    fn name(
        &mut self,
        anchor: usize,
        name: Cow<'_, str>,
        at: At,
    ) -> Result<(), ExpandError> {
        if !self.defined.insert(name.to_string()) {
            return Err(ExpandError::YamlDuplicateAnchor {
                line: at.line,
                column: at.column,
                anchor: name.into_owned(),
            });
        }
        self.names.insert(anchor, name.into_owned());
        Ok(())
    }

    /// Adds the value of the node `anchor` names, for an alias at `at`.
    ///
    /// # Errors
    ///
    /// [`ExpandError::YamlRecursiveAlias`] when that node is still open,
    /// and the errors of [`count`](Self::count) and [`add`](Self::add).
    fn alias(
        &mut self,
        anchor: usize,
        at: At,
    ) -> Result<(), ExpandError> {
        let Some((value, nodes)) = self.anchored.get(&anchor).cloned() else {
            let alias = self.names.get(&anchor).cloned().unwrap_or_default();
            return Err(ExpandError::YamlRecursiveAlias {
                line: at.line,
                column: at.column,
                alias,
            });
        };
        self.count(nodes)?;
        self.add(value, at)
    }

    /// Adds the complete node `value`, which starts at `at`, to the
    /// innermost open collection, or makes it the document's value.
    ///
    /// # Errors
    ///
    /// [`ExpandError::YamlUnsupported`] for a sequence or mapping as a key,
    /// and [`ExpandError::YamlDuplicateKey`] for a key equal to an earlier
    /// one of the mapping.
    fn add(
        &mut self,
        value: Value,
        at: At,
    ) -> Result<(), ExpandError> {
        let Some(open) = self.open.last_mut() else {
            self.root = Some(value);
            return Ok(());
        };
        match &mut open.content {
            Content::Sequence(items) => items.push(value),
            Content::Mapping {
                entries,
                keys,
                key: key @ None,
            } => {
                if matches!(value, Value::List(..) | Value::Dict(..)) {
                    return Err(at.unsupported("sequence or mapping as a key"));
                }
                // The keys are scalars, so the lookup takes no steps.
                if !keys
                    .insert(&value, entries.len(), &mut || Ok(()))
                    .map_err(|error| ExpandError::from((error, "")))?
                {
                    return Err(ExpandError::YamlDuplicateKey {
                        line: at.line,
                        column: at.column,
                        key: repr(&value).unwrap_or_default(),
                    });
                }
                *key = Some(value);
            }
            Content::Mapping { entries, key, .. } => {
                if let Some(key) = key.take() {
                    entries.push((key, value));
                }
            }
        }
        Ok(())
    }
}

/// The value of the scalar `text` written in `style` with `tag`, at `at`,
/// as [`load`] describes.
fn scalar(
    text: &str,
    style: ScalarKind,
    tag: Option<&Tag>,
    at: At,
    evaluate: &mut dyn FnMut(&str) -> Result<Value, ExpandError>,
) -> Result<Value, ExpandError> {
    let quoted = match style {
        ScalarKind::Plain => false,
        ScalarKind::SingleQuoted | ScalarKind::DoubleQuoted => true,
        ScalarKind::Literal | ScalarKind::Folded => return Err(at.unsupported("block scalar")),
        _ => return Err(at.unsupported("scalar style")),
    };
    if let Some(tag) = tag {
        let name = format!("{}{}", tag.handle(), tag.suffix());
        return match UNITS.iter().find(|(unit, _)| *unit == name) {
            Some(&(unit, factor)) => unit_value(text, unit, factor, at, evaluate),
            None => Err(at.unsupported(format!("tag {}{}", tag.original_handle(), tag.suffix()))),
        };
    }
    if quoted {
        return Ok(Value::Str(text.into()));
    }
    match resolve(text) {
        Ok(value) => Ok(value),
        Err(Rejected::Ambiguous) => Err(ExpandError::YamlAmbiguousScalar {
            line: at.line,
            column: at.column,
            scalar: text.into(),
        }),
        Err(Rejected::Unsupported(feature)) => Err(at.unsupported(feature)),
    }
}

/// The value of the scalar `text` tagged `unit`, whose factor is
/// `factor`, at `at`: the int or float `evaluate` returns for `text`, as a
/// float, times `factor`.
fn unit_value(
    text: &str,
    unit: &str,
    factor: f64,
    at: At,
    evaluate: &mut dyn FnMut(&str) -> Result<Value, ExpandError>,
) -> Result<Value, ExpandError> {
    let overflow = || ExpandError::Overflow { expr: text.into() };
    let number = match evaluate(text)? {
        Value::Int(n) => exact_f64(n).map_err(|_| overflow())?,
        Value::Float(x) => x.get(),
        _ => {
            return Err(ExpandError::YamlUnitValue {
                line: at.line,
                column: at.column,
                tag: unit.into(),
            });
        }
    };
    Finite::new(number * factor)
        .map(Value::Float)
        .ok_or_else(overflow)
}

/// Why a plain scalar has no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rejected {
    /// YAML 1.1 and the YAML 1.2 core schema read it differently.
    Ambiguous,
    /// It is a feature outside the supported subset.
    Unsupported(&'static str),
}

/// The value of the untagged plain scalar `text`, as [`load`] describes.
fn resolve(text: &str) -> Result<Value, Rejected> {
    match (yaml_1_1(text), yaml_1_2(text)) {
        (Reading::Unsupported(feature), _) | (_, Reading::Unsupported(feature)) => {
            Err(Rejected::Unsupported(feature))
        }
        (Reading::NonFinite, Reading::NonFinite) => {
            Err(Rejected::Unsupported("infinite or NaN float"))
        }
        (Reading::Str, Reading::Str) => Ok(Value::Str(text.into())),
        (Reading::Null, Reading::Null) => Ok(Value::None),
        (Reading::Bool(old), Reading::Bool(new)) if old == new => Ok(Value::Bool(new)),
        (Reading::Int(old), Reading::Int(new)) if old.same_value(new) => new
            .value()
            .map(Value::Int)
            .ok_or(Rejected::Unsupported("integer beyond 64 bits")),
        // A float both versions read has no `_` or `:`, so it is the
        // decimal number `text` writes.
        (Reading::Float, Reading::Float) => match text.parse() {
            Ok(x) => Finite::new(x)
                .map(Value::Float)
                .ok_or(Rejected::Unsupported("float beyond the 64-bit range")),
            Err(_) => Err(Rejected::Ambiguous),
        },
        _ => Err(Rejected::Ambiguous),
    }
}

/// What a plain scalar reads as in one YAML version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading<'s> {
    /// A string.
    Str,
    /// Null.
    Null,
    /// A bool.
    Bool(bool),
    /// An integer.
    Int(Integer<'s>),
    /// A finite or infinite float written in decimal.
    Float,
    /// A number the other version never reads alike: a binary or
    /// sexagesimal YAML 1.1 number.
    OtherNumber,
    /// An infinite or NaN float written as such (`.inf`, `.nan`).
    NonFinite,
    /// A YAML 1.1 feature outside the supported subset.
    Unsupported(&'static str),
}

/// An integer as written: its sign, radix and digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Integer<'s> {
    /// Whether it has a `-` sign.
    negative: bool,
    /// Its radix: 8, 10 or 16.
    radix: u32,
    /// Its digits, without sign or radix prefix, perhaps with `_` (YAML
    /// 1.1) and leading zeros.
    digits: &'s str,
}

impl Integer<'_> {
    /// The digits without leading zeros: empty for zero.
    fn significant(&self) -> &str {
        self.digits.trim_start_matches('0')
    }

    /// Whether `self` and `other`, read from the same text, have the same
    /// value: both zero, or the same sign and significant digits in the
    /// same radix, or a single significant digit that both radices read
    /// alike. Digit strings of two or more significant digits differ in
    /// value between radices.
    fn same_value(
        self,
        other: Self,
    ) -> bool {
        let (mine, theirs) = (self.significant(), other.significant());
        if mine.is_empty() && theirs.is_empty() {
            return true;
        }
        let single_digit = mine.len() == 1
            && mine
                .chars()
                .all(|c| c.is_digit(self.radix.min(other.radix)));
        self.negative == other.negative
            && mine == theirs
            && (self.radix == other.radix || single_digit)
    }

    /// The value, or `None` beyond `i64`.
    fn value(self) -> Option<i64> {
        let digits = self.significant();
        if digits.is_empty() {
            return Some(0);
        }
        let sign = if self.negative { "-" } else { "" };
        i64::from_str_radix(&format!("{sign}{digits}"), self.radix).ok()
    }
}

/// `text` without a leading `+` or `-`, whether that sign was `-`, and
/// whether there was a sign.
fn unsigned(text: &str) -> (bool, &str, bool) {
    if let Some(body) = text.strip_prefix('-') {
        (true, body, true)
    } else if let Some(body) = text.strip_prefix('+') {
        (false, body, true)
    } else {
        (false, text, false)
    }
}

/// Whether `text` is not empty and `accepts` every character of it.
fn all(
    text: &str,
    accepts: impl Fn(char) -> bool,
) -> bool {
    !text.is_empty() && text.chars().all(accepts)
}

/// Whether `c` is an ASCII digit or `_`.
fn digit_or_underscore(c: char) -> bool {
    c.is_ascii_digit() || c == '_'
}

/// The reading of the plain scalar `text` in YAML 1.1, as `PyYAML`'s safe
/// loader types it.
fn yaml_1_1(text: &str) -> Reading<'_> {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => return Reading::Null,
        "yes" | "Yes" | "YES" | "true" | "True" | "TRUE" | "on" | "On" | "ON" => {
            return Reading::Bool(true);
        }
        "no" | "No" | "NO" | "false" | "False" | "FALSE" | "off" | "Off" | "OFF" => {
            return Reading::Bool(false);
        }
        ".nan" | ".NaN" | ".NAN" => return Reading::NonFinite,
        "<<" => return Reading::Unsupported("merge key <<"),
        "=" => return Reading::Unsupported("value key ="),
        _ => {}
    }
    if is_timestamp(text) {
        return Reading::Unsupported("timestamp");
    }
    let (negative, body, signed) = unsigned(text);
    if matches!(body, ".inf" | ".Inf" | ".INF") {
        return Reading::NonFinite;
    }
    let integer = |radix, digits| {
        Reading::Int(Integer {
            negative,
            radix,
            digits,
        })
    };
    if let Some(digits) = body.strip_prefix("0b") {
        if all(digits, |c| matches!(c, '0' | '1' | '_')) {
            return Reading::OtherNumber;
        }
    }
    if let Some(digits) = body.strip_prefix("0x") {
        if all(digits, |c| c.is_ascii_hexdigit() || c == '_') {
            return integer(16, digits);
        }
    }
    if let Some(digits) = body.strip_prefix('0') {
        if all(digits, |c| matches!(c, '0'..='7' | '_')) {
            return integer(8, digits);
        }
    }
    if body == "0"
        || (body.starts_with(|c| matches!(c, '1'..='9')) && all(body, digit_or_underscore))
    {
        return integer(10, body);
    }
    if is_decimal_float_1_1(body) || (!signed && is_point_float_1_1(body)) {
        return Reading::Float;
    }
    if is_sexagesimal(body) {
        return Reading::OtherNumber;
    }
    Reading::Str
}

/// The reading of the plain scalar `text` in the YAML 1.2 core schema.
fn yaml_1_2(text: &str) -> Reading<'_> {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => return Reading::Null,
        "true" | "True" | "TRUE" => return Reading::Bool(true),
        "false" | "False" | "FALSE" => return Reading::Bool(false),
        ".nan" | ".NaN" | ".NAN" => return Reading::NonFinite,
        _ => {}
    }
    let (negative, body, signed) = unsigned(text);
    if matches!(body, ".inf" | ".Inf" | ".INF") {
        return Reading::NonFinite;
    }
    if all(body, |c| c.is_ascii_digit()) {
        return Reading::Int(Integer {
            negative,
            radix: 10,
            digits: body,
        });
    }
    if !signed {
        let prefixed = [("0o", 8), ("0x", 16)]
            .into_iter()
            .find_map(|(prefix, radix)| {
                text.strip_prefix(prefix)
                    .filter(|digits| all(digits, |c| c.is_digit(radix)))
                    .map(|digits| (radix, digits))
            });
        if let Some((radix, digits)) = prefixed {
            return Reading::Int(Integer {
                negative: false,
                radix,
                digits,
            });
        }
    }
    if is_float_1_2(body) {
        return Reading::Float;
    }
    Reading::Str
}

/// A position in a scalar being matched against a grammar.
#[derive(Debug, Clone, Copy)]
struct Cursor<'s> {
    /// The text not matched yet.
    rest: &'s str,
}

impl<'s> Cursor<'s> {
    /// A cursor at the start of `text`.
    fn new(text: &'s str) -> Self {
        Self { rest: text }
    }

    /// Consumes the characters satisfying `test`, at most `max`; whether at
    /// least `min` were.
    fn take(
        &mut self,
        min: usize,
        max: usize,
        test: impl Fn(char) -> bool,
    ) -> bool {
        let mut count = 0;
        let mut end = 0;
        for (at, c) in self.rest.char_indices() {
            if count == max || !test(c) {
                break;
            }
            count += 1;
            end = at + c.len_utf8();
        }
        self.rest = self.rest.get(end..).unwrap_or_default();
        count >= min
    }

    /// Consumes between `min` and `max` ASCII digits; whether there were at
    /// least `min`.
    fn digits(
        &mut self,
        min: usize,
        max: usize,
    ) -> bool {
        self.take(min, max, |c| c.is_ascii_digit())
    }

    /// Consumes `c` if it comes next; whether it did.
    fn eat(
        &mut self,
        c: char,
    ) -> bool {
        match self.rest.strip_prefix(c) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// Consumes an exponent, if `e` or `E` comes next: that letter, a sign
    /// (`+` or `-`, which `sign_required` requires) and at least one digit.
    /// Whether no exponent came, or a complete one did.
    fn exponent(
        &mut self,
        sign_required: bool,
    ) -> bool {
        if !(self.eat('e') || self.eat('E')) {
            return true;
        }
        let signed = self.eat('+') || self.eat('-');
        (signed || !sign_required) && self.digits(1, usize::MAX)
    }

    /// Whether all of the text has been consumed.
    fn done(&self) -> bool {
        self.rest.is_empty()
    }
}

/// Whether the unsigned `body` is a YAML 1.1 float with digits before its
/// point: `D(D|_)* . (D|_)*`, then perhaps `[eE][-+]D+`.
fn is_decimal_float_1_1(body: &str) -> bool {
    let mut cursor = Cursor::new(body);
    cursor.digits(1, 1)
        && cursor.take(0, usize::MAX, digit_or_underscore)
        && cursor.eat('.')
        && cursor.take(0, usize::MAX, digit_or_underscore)
        && cursor.exponent(true)
        && cursor.done()
}

/// Whether `text`, without a sign, is a YAML 1.1 float with a leading
/// point: `. D (D|_)*`, then perhaps `[eE][-+]D+`.
fn is_point_float_1_1(text: &str) -> bool {
    let mut cursor = Cursor::new(text);
    cursor.eat('.')
        && cursor.digits(1, 1)
        && cursor.take(0, usize::MAX, digit_or_underscore)
        && cursor.exponent(true)
        && cursor.done()
}

/// Whether the unsigned `body` is a YAML 1.1 sexagesimal number: digits
/// and `_`, then one or more `:` each followed by a number below 60
/// written with one or two digits, then perhaps a point and a fraction.
fn is_sexagesimal(body: &str) -> bool {
    let mut cursor = Cursor::new(body);
    if !(cursor.digits(1, 1) && cursor.take(0, usize::MAX, digit_or_underscore)) {
        return false;
    }
    let mut parts = 0;
    while cursor.eat(':') {
        let width = match cursor.rest.as_bytes() {
            [b'0'..=b'5', b'0'..=b'9', ..] => 2,
            [b'0'..=b'9', ..] => 1,
            _ => return false,
        };
        cursor.digits(width, width);
        parts += 1;
    }
    if parts == 0 {
        return false;
    }
    if cursor.eat('.') {
        cursor.take(0, usize::MAX, digit_or_underscore);
        cursor.done()
    } else {
        // An integer does not start with zero; a float may.
        cursor.done() && !body.starts_with('0')
    }
}

/// Whether the unsigned `body` is a YAML 1.2 core-schema float that is not
/// an integer: `.D+` or `D+(.D*)?`, then perhaps `[eE][-+]?D+`.
fn is_float_1_2(body: &str) -> bool {
    let mut cursor = Cursor::new(body);
    let mantissa = if cursor.eat('.') {
        cursor.digits(1, usize::MAX)
    } else {
        cursor.digits(1, usize::MAX) && (!cursor.eat('.') || cursor.digits(0, usize::MAX))
    };
    mantissa && cursor.exponent(false) && cursor.done()
}

/// Whether `text` is a YAML 1.1 timestamp: a date `YYYY-MM-DD`, or a date
/// with one- or two-digit month and day followed by `T`, `t` or blanks and
/// a time `H:MM:SS`, perhaps with a fraction and a time zone (`Z` or
/// `±H[:MM]`, perhaps after blanks).
fn is_timestamp(text: &str) -> bool {
    let blank = |c| c == ' ' || c == '\t';
    // The date, its month and day of `width` digits at most.
    let date = |cursor: &mut Cursor<'_>, width| {
        cursor.digits(4, 4)
            && cursor.eat('-')
            && cursor.digits(width, 2)
            && cursor.eat('-')
            && cursor.digits(width, 2)
    };
    let mut cursor = Cursor::new(text);
    if date(&mut cursor, 2) && cursor.done() {
        return true;
    }
    let mut cursor = Cursor::new(text);
    let date_time = date(&mut cursor, 1)
        && (cursor.eat('T') || cursor.eat('t') || cursor.take(1, usize::MAX, blank))
        && cursor.digits(1, 2)
        && cursor.eat(':')
        && cursor.digits(2, 2)
        && cursor.eat(':')
        && cursor.digits(2, 2);
    if !date_time {
        return false;
    }
    if cursor.eat('.') {
        cursor.digits(0, usize::MAX);
    }
    if cursor.done() {
        return true;
    }
    cursor.take(0, usize::MAX, blank);
    if cursor.eat('Z') {
        return cursor.done();
    }
    (cursor.eat('+') || cursor.eat('-'))
        && cursor.digits(1, 2)
        && (!cursor.eat(':') || cursor.digits(2, 2))
        && cursor.done()
}

#[cfg(test)]
mod tests;
