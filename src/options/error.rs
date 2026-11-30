//! Errors of building [`XacroOptions`](crate::XacroOptions).

use std::path::PathBuf;
use thiserror::Error;

/// Why [`XacroOptions::insert_package`](crate::XacroOptions::insert_package)
/// rejected a package directory.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum OptionsError {
    /// The package directory is a relative path.
    ///
    /// `$(find)` text is spliced into include paths and output verbatim, so
    /// a relative directory would resolve differently depending on where it
    /// ends up.
    #[error("package {package} path {} is not absolute", .path.display())]
    #[non_exhaustive]
    RelativePackagePath {
        /// The package name.
        package: String,
        /// The rejected directory.
        path: PathBuf,
    },
    /// The package directory is not valid UTF-8, so it cannot become text.
    #[error("package {package} path {} is not valid UTF-8", .path.display())]
    #[non_exhaustive]
    NonUtf8PackagePath {
        /// The package name.
        package: String,
        /// The rejected directory.
        path: PathBuf,
    },
}
