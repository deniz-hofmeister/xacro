//! The result of a successful expansion and the warnings it produced.

use super::Location;
use std::fmt;

/// The expanded document and the diagnostics expansion produced.
#[derive(Debug, Clone, PartialEq)]
pub struct Expansion {
    /// The expanded document as XML text.
    xml: String,
    /// Diagnostics in the order they occurred.
    diagnostics: Vec<Diagnostic>,
}

impl Expansion {
    /// Bundles an expanded document with its diagnostics.
    pub(crate) fn new(
        xml: String,
        diagnostics: Vec<Diagnostic>,
    ) -> Self {
        Self { xml, diagnostics }
    }

    /// The expanded document as XML text.
    #[must_use]
    pub fn xml(&self) -> &str {
        &self.xml
    }

    /// Consumes the expansion, returning the XML text.
    #[must_use]
    pub fn into_xml(self) -> String {
        self.xml
    }

    /// Diagnostics in the order they occurred; expansion never prints.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
}

/// A warning and where expansion was when it arose.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// The files and macro calls in progress when the warning arose.
    pub location: Location,
    /// What the warning is about.
    pub warning: Warning,
}

/// Something worth reporting that did not stop the expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Warning {
    /// An argument set with
    /// [`XacroOptions::insert_arg`](crate::XacroOptions::insert_arg) was
    /// neither declared by a `xacro:arg` nor read by the document.
    #[non_exhaustive]
    UnusedArgument {
        /// The argument name.
        name: String,
    },
    /// A property or macro parameter takes the name of a built-in global,
    /// which it hides from then on.
    #[non_exhaustive]
    RedefinedGlobal {
        /// The name.
        name: String,
    },
    /// The document called `xacro.message`.
    #[non_exhaustive]
    Message {
        /// The arguments' text, joined by single spaces.
        text: String,
    },
    /// The document called `xacro.warning`.
    #[non_exhaustive]
    UserWarning {
        /// The arguments' text, joined by single spaces.
        text: String,
    },
    /// The document asked for the location of expansion, which the
    /// diagnostic's [`location`](Diagnostic::location) holds: it called
    /// `xacro.print_location`, or `xacro.warning`, whose
    /// [`UserWarning`](Self::UserWarning) this diagnostic follows.
    PrintLocation,
    /// The document called a deprecated function.
    #[non_exhaustive]
    DeprecatedCall {
        /// The function's name as called.
        name: String,
    },
}

impl fmt::Display for Warning {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            Self::UnusedArgument { name } => write!(f, "argument {name} is never used"),
            Self::RedefinedGlobal { name } => write!(f, "redefining global symbol {name}"),
            Self::Message { text } => write!(f, "xacro.message: {text}"),
            Self::UserWarning { text } => write!(f, "xacro.warning: {text}"),
            Self::PrintLocation => f.write_str("location of expansion requested"),
            Self::DeprecatedCall { name } => write!(f, "{name} is deprecated"),
        }
    }
}
