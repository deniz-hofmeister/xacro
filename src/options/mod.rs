//! The caller-supplied inputs of an expansion.

mod error;

pub use error::OptionsError;

use std::{collections::BTreeMap, path::PathBuf};

/// Inputs an expansion reads besides the document: `$(arg)` values and
/// `$(find)` package directories.
///
/// Apart from the operating system resolving a relative
/// [`process_file`](crate::process_file) path against the working directory,
/// expansion reads nothing from the process: no environment variable and no
/// ROS package index. Every value a document can reach from outside comes
/// from here.
///
/// # Examples
///
/// ```
/// use xacro::XacroOptions;
///
/// let mut options = XacroOptions::without_environment();
/// options.insert_arg("robot_name", "r2");
/// options
///     .insert_package("my_robot_description", "/opt/robots/my_robot_description")
///     .unwrap();
///
/// let expansion = xacro::process_str(
///     r#"<robot name="$(arg robot_name)"/>"#,
///     "/opt/robots",
///     &options,
/// )
/// .unwrap();
/// assert!(expansion.xml().contains(r#"<robot name="r2"/>"#));
/// ```
#[derive(Debug, Clone)]
pub struct XacroOptions {
    /// Values of `$(arg)`, by argument name.
    args: BTreeMap<String, String>,
    /// Text of each package directory, by package name; always an absolute
    /// path that is valid UTF-8.
    packages: BTreeMap<String, String>,
}

impl XacroOptions {
    /// Options with no arguments and no packages, under which `$(env)` and
    /// `$(optenv)` fail with
    /// [`ExpandError::EnvironmentNotProvided`](crate::ExpandError::EnvironmentNotProvided).
    #[must_use]
    pub fn without_environment() -> Self {
        Self {
            args: BTreeMap::new(),
            packages: BTreeMap::new(),
        }
    }

    /// Sets the value `$(arg name)` expands to, replacing any value set
    /// before for the same name.
    ///
    /// An argument no expansion reads produces a
    /// [`Warning::UnusedArgument`](crate::Warning::UnusedArgument).
    pub fn insert_arg(
        &mut self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.args.insert(name.into(), value.into());
    }

    /// Maps `$(find name)` to the directory `share_dir`, replacing any
    /// directory set before for the same name.
    ///
    /// `$(find name)` expands to the text of `share_dir` as given, without
    /// normalisation.
    ///
    /// # Errors
    ///
    /// Returns [`OptionsError::RelativePackagePath`] if `share_dir` is not an
    /// absolute path, and [`OptionsError::NonUtf8PackagePath`] if it is not
    /// valid UTF-8. The options are unchanged on error.
    pub fn insert_package(
        &mut self,
        name: impl Into<String>,
        share_dir: impl Into<PathBuf>,
    ) -> Result<(), OptionsError> {
        let package = name.into();
        let path = share_dir.into();
        if !path.is_absolute() {
            return Err(OptionsError::RelativePackagePath { package, path });
        }
        match path.to_str() {
            Some(text) => {
                self.packages.insert(package, text.into());
                Ok(())
            }
            None => Err(OptionsError::NonUtf8PackagePath { package, path }),
        }
    }

    /// The `$(arg)` values, by argument name.
    pub(crate) fn args(&self) -> &BTreeMap<String, String> {
        &self.args
    }

    /// The directory text `$(find name)` expands to, if `name` is mapped.
    pub(crate) fn package(
        &self,
        name: &str,
    ) -> Option<&str> {
        self.packages.get(name).map(String::as_str)
    }
}

#[cfg(test)]
mod tests;
