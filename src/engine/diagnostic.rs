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
    /// never read by the document.
    #[non_exhaustive]
    UnusedArgument {
        /// The argument name.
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
        }
    }
}
