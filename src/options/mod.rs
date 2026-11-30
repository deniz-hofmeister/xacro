//! The caller-supplied inputs of an expansion.

mod error;

pub use error::OptionsError;

use std::{collections::BTreeMap, path::PathBuf};

/// Inputs an expansion reads besides the document: `$(arg)` values,
/// `$(find)` package directories and, optionally, the environment variables
/// `$(env)` and `$(optenv)` read.
///
/// Apart from the operating system resolving a relative
/// [`process_file`](crate::process_file) path against the working directory,
/// expansion reads nothing from the process: not its environment and no ROS
/// package index. Every value a document can reach from outside comes from
/// here.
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
    /// The variables `$(env)` and `$(optenv)` read, by name; `None` when
    /// they are not provided.
    environment: Option<BTreeMap<String, String>>,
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
            environment: None,
        }
    }

    /// Options with no arguments and no packages, under which `$(env)` and
    /// `$(optenv)` read exactly the variables `vars`; of two variables with
    /// the same name, the later one counts.
    ///
    /// The process environment is never read: pass `std::env::vars()` to
    /// mirror it (that iterator panics on a variable that is not valid
    /// Unicode).
    ///
    /// # Examples
    ///
    /// ```
    /// use xacro::XacroOptions;
    ///
    /// let options = XacroOptions::with_environment([("ROBOT", "r2")]);
    /// let expansion = xacro::process_str(
    ///     r#"<robot name="$(env ROBOT)" model="$(optenv MODEL default model)"/>"#,
    ///     "/",
    ///     &options,
    /// )
    /// .unwrap();
    /// assert!(
    ///     expansion
    ///         .xml()
    ///         .contains(r#"<robot model="default model" name="r2"/>"#)
    /// );
    /// ```
    #[must_use]
    pub fn with_environment<K: Into<String>, V: Into<String>>(
        vars: impl IntoIterator<Item = (K, V)>
    ) -> Self {
        let environment = vars
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        Self {
            environment: Some(environment),
            ..Self::without_environment()
        }
    }

    /// Sets the value `$(arg name)` and `xacro.arg(name)` read, replacing
    /// any value set before for the same name; it takes precedence over the
    /// `default` of a `xacro:arg` declaring the name.
    ///
    /// An argument that no `xacro:arg` declares and no expansion reads
    /// produces a [`Warning::UnusedArgument`](crate::Warning::UnusedArgument).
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

    /// The variables `$(env)` and `$(optenv)` read, if provided.
    pub(crate) fn environment(&self) -> Option<&BTreeMap<String, String>> {
        self.environment.as_ref()
    }
}

#[cfg(test)]
mod tests;
