//! `xacro.load_yaml`: reading a YAML file into a value.

use super::{Ctx, ExpandError, Warning};
use crate::{
    expr::{self, Env, Value},
    path,
    scope::TableId,
    yaml,
};
use std::{fs, path::PathBuf};

impl Ctx<'_> {
    /// The value of the YAML file `spec` names, as
    /// [`yaml::load`] reads it.
    ///
    /// `spec` is resolved as `xacro:include` resolves `filename`, against
    /// the directory of the file being expanded, and the file is read as
    /// an include reads it. While it loads, it is the innermost file being
    /// expanded, so a relative path a unit tag's expression resolves is
    /// relative to it, and an error is located in it. A unit tag's
    /// expression sees the global names only, no property. The text of the
    /// file and a value slot for each node count against
    /// [`MAX_PRODUCED_BYTES`](super::MAX_PRODUCED_BYTES).
    ///
    /// # Errors
    ///
    /// [`ExpandError::NonUtf8Path`] for a relative `spec` in a file whose
    /// path is not valid UTF-8, [`ExpandError::Io`] for a file that cannot
    /// be read, [`ExpandError::InvalidUtf8`] for a file that is not UTF-8,
    /// the errors of [`yaml::load`], those of evaluating a unit tag's
    /// expression, where [`ExpandError::UnsupportedConstruct`] reports a
    /// call of `xacro.load_yaml` or `load_yaml`, and
    /// [`ExpandError::SizeLimit`] when the produced text would exceed its
    /// budget. An error leaves the file on the file stack, so that it
    /// locates the error.
    pub(super) fn load_yaml_file(
        &mut self,
        spec: &str,
    ) -> Result<Value, ExpandError> {
        let file = path::resolve(spec, self.top_file())?;
        let path = self.open_path(&file);
        let bytes = fs::read(&path).map_err(|error| ExpandError::Io {
            path: path.clone(),
            kind: error.kind(),
        })?;
        self.files.push(Some(PathBuf::from(file)));
        let Ok(text) = String::from_utf8(bytes) else {
            return Err(ExpandError::InvalidUtf8 { path });
        };
        self.produced(text.len())?;
        let (value, nodes) = yaml::load(&text, &mut |expression| {
            expr::evaluate(
                expression,
                &mut Globals {
                    ctx: self,
                    expression,
                },
            )
        })?;
        self.produced(nodes.saturating_mul(size_of::<Value>()))?;
        self.files.pop();
        Ok(value)
    }
}

/// What the expression of a YAML unit tag sees: the global names, without
/// the document's properties, and the expansion for everything else.
struct Globals<'c, 'o> {
    /// The expansion loading the file.
    ctx: &'c mut Ctx<'o>,
    /// The expression being evaluated.
    expression: &'c str,
}

impl Env for Globals<'_, '_> {
    /// No property: every name is left to the global names.
    fn resolve(
        &mut self,
        _: &str,
        _: usize,
    ) -> Result<Option<Value>, ExpandError> {
        Ok(None)
    }

    /// No property: no namespace can be reached without one.
    fn resolve_in(
        &mut self,
        _: TableId,
        _: &str,
        _: usize,
    ) -> Result<Option<Value>, ExpandError> {
        Ok(None)
    }

    fn abs_filename(
        &mut self,
        spec: &str,
    ) -> Result<String, ExpandError> {
        self.ctx.abs_filename(spec)
    }

    fn produced(
        &mut self,
        bytes: usize,
    ) -> Result<(), ExpandError> {
        self.ctx.produced(bytes)
    }

    fn report(
        &mut self,
        warning: Warning,
    ) -> Result<(), ExpandError> {
        self.ctx.report(warning)
    }

    fn arg(
        &mut self,
        name: &str,
    ) -> Result<String, ExpandError> {
        self.ctx.arg(name)
    }

    /// Refused, so that loading YAML never recurses: a unit tag's value
    /// is a number, which loading a file hardly yields.
    ///
    /// # Errors
    ///
    /// [`ExpandError::UnsupportedConstruct`], always.
    fn load_yaml(
        &mut self,
        _: &str,
    ) -> Result<Value, ExpandError> {
        Err(ExpandError::UnsupportedConstruct {
            expr: self.expression.into(),
            construct: "xacro.load_yaml in a YAML unit tag".into(),
        })
    }
}
