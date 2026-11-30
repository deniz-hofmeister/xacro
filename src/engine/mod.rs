//! The single in-order pass that expands a document.

mod diagnostic;
mod error;

pub use diagnostic::{Diagnostic, Expansion, Warning};
pub use error::{ExpandError, Location, MacroFrame, XacroError};

use crate::{
    XacroOptions,
    dom::{
        Document, Node, NodeId,
        read::{self, Declared},
        write,
    },
    text,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Expands the file at `path`; see [`process_file`](crate::process_file).
pub(crate) fn expand_file(
    path: &Path,
    options: &XacroOptions,
) -> Result<Expansion, XacroError> {
    let files = vec![Some(path.to_path_buf())];
    let bytes = fs::read(path).map_err(|error| {
        fail(
            &files,
            ExpandError::Io {
                path: path.to_path_buf(),
                kind: error.kind(),
            },
        )
    })?;
    let doc = read::parse(&bytes, Declared::AnyEncoding).map_err(|error| fail(&files, error))?;
    Ctx::new(options, None, files, doc).run()
}

/// Expands `source`; see [`process_str`](crate::process_str).
pub(crate) fn expand_str(
    source: &str,
    base_dir: &Path,
    options: &XacroOptions,
) -> Result<Expansion, XacroError> {
    let files = vec![None];
    if !base_dir.is_absolute() {
        let error = ExpandError::RelativeBaseDir {
            path: base_dir.to_path_buf(),
        };
        return Err(fail(&files, error));
    }
    let doc =
        read::parse(source.as_bytes(), Declared::Utf8Only).map_err(|error| fail(&files, error))?;
    Ctx::new(options, Some(base_dir.to_path_buf()), files, doc).run()
}

/// `error` located in `files`, outside any macro call.
fn fail(
    files: &[Option<PathBuf>],
    error: ExpandError,
) -> XacroError {
    XacroError {
        location: Box::new(Location {
            files: files.to_vec(),
            macros: Vec::new(),
        }),
        error,
    }
}

/// An argument's value and whether the document read it.
#[derive(Debug)]
pub(crate) struct ArgState {
    /// The value `$(arg)` expands to.
    pub(crate) value: String,
    /// Whether `$(arg)` read the value.
    pub(crate) used: bool,
}

/// The state of one expansion.
#[derive(Debug)]
pub(crate) struct Ctx<'o> {
    /// The caller's options.
    pub(crate) options: &'o XacroOptions,
    /// The directory `$(cwd)` names; absolute, and present only for
    /// [`process_str`](crate::process_str).
    pub(crate) base_dir: Option<PathBuf>,
    /// The document being expanded in place.
    doc: Document,
    /// The arguments `$(arg)` can read, seeded from the options.
    pub(crate) args: BTreeMap<String, ArgState>,
    /// Files being expanded, outermost first.
    files: Vec<Option<PathBuf>>,
    /// Diagnostics in the order they occurred.
    diagnostics: Vec<Diagnostic>,
}

impl<'o> Ctx<'o> {
    /// A context about to expand `doc`, read from the innermost of `files`.
    fn new(
        options: &'o XacroOptions,
        base_dir: Option<PathBuf>,
        files: Vec<Option<PathBuf>>,
        doc: Document,
    ) -> Self {
        let args = options
            .args()
            .iter()
            .map(|(name, value)| {
                let state = ArgState {
                    value: value.clone(),
                    used: false,
                };
                (name.clone(), state)
            })
            .collect();
        Self {
            options,
            base_dir,
            doc,
            args,
            files,
            diagnostics: Vec::new(),
        }
    }

    /// Expands the document and writes it.
    fn run(mut self) -> Result<Expansion, XacroError> {
        match self.expand() {
            Ok(()) => Ok(Expansion::new(write::write(&self.doc), self.diagnostics)),
            Err(error) => Err(fail(&self.files, error)),
        }
    }

    /// Expands the document in place, then reports unused arguments.
    fn expand(&mut self) -> Result<(), ExpandError> {
        let root = self.doc.root();
        if let Some(Node::Element { qname, .. }) = self.doc.node(root) {
            if qname.starts_with("xacro:") {
                return Err(ExpandError::XacroRoot {
                    name: qname.clone(),
                });
            }
        }
        self.eval_all(root)?;
        let unused: Vec<String> = self
            .args
            .iter()
            .filter(|(_, state)| !state.used)
            .map(|(name, _)| name.clone())
            .collect();
        for name in unused {
            let location = self.location();
            self.diagnostics.push(Diagnostic {
                location,
                warning: Warning::UnusedArgument { name },
            });
        }
        Ok(())
    }

    /// Where expansion currently is.
    fn location(&self) -> Location {
        Location {
            files: self.files.clone(),
            macros: Vec::new(),
        }
    }

    /// Evaluates the element `id`: its attributes first, then its children
    /// in document order.
    ///
    /// A `xacro:` attribute is an error, except `xacro:targetNamespace` on an
    /// element other than the root, which is dropped. Every other attribute
    /// value is evaluated, and `xmlns:xacro` is removed afterwards. A child
    /// element whose name has the `xacro:` prefix names a macro, of which
    /// none is defined; any other child element is evaluated recursively,
    /// and text children are evaluated.
    fn eval_all(
        &mut self,
        id: NodeId,
    ) -> Result<(), ExpandError> {
        let is_root = id == self.doc.root();
        let Some(Node::Element {
            qname,
            attrs,
            children,
        }) = self.doc.node_mut(id)
        else {
            return Ok(());
        };
        let element = qname.clone();
        let children = children.clone();
        let mut attrs = std::mem::take(attrs);

        if let Some((attribute, _)) = attrs.iter().find(|(name, _)| {
            name.starts_with("xacro:") && (is_root || name != "xacro:targetNamespace")
        }) {
            return Err(ExpandError::UnknownAttribute {
                element,
                attribute: attribute.clone(),
            });
        }
        attrs.retain(|(name, _)| !name.starts_with("xacro:"));
        for (_, value) in &mut attrs {
            *value = text::eval_string(self, value)?;
        }
        attrs.retain(|(name, _)| name != "xmlns:xacro");
        if let Some(Node::Element { attrs: slot, .. }) = self.doc.node_mut(id) {
            *slot = attrs;
        }

        for child in children {
            match self.doc.node_mut(child) {
                Some(Node::Element { qname, .. }) => {
                    if let Some(name) = qname.strip_prefix("xacro:") {
                        return Err(ExpandError::UndefinedMacro { name: name.into() });
                    }
                    self.eval_all(child)?;
                }
                Some(Node::Text(data)) => {
                    let data = std::mem::take(data);
                    let evaluated = text::eval_string(self, &data)?;
                    if let Some(Node::Text(slot)) = self.doc.node_mut(child) {
                        *slot = evaluated;
                    }
                }
                Some(Node::Comment(_) | Node::CData(_) | Node::Pi { .. }) | None => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
