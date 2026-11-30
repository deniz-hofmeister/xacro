//! `xacro:include`: expanding other files in place.

use super::{Ctx, ExpandError, MAX_NODES};
use crate::{
    dom::{
        Node, NodeId,
        read::{self, Declared},
    },
    expr::{self, Value},
    literal, path,
    scope::{TableId, is_valid_name},
    text,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// The qualified name of the element.
const ELEMENT: &str = "xacro:include";

/// The files an include expands, and where.
#[derive(Debug)]
struct Plan {
    /// The resolved path text of each file, in order.
    files: Vec<String>,
    /// Whether a file that does not exist is skipped.
    optional: bool,
    /// The table the files' content is expanded in: the include's, or the
    /// namespace it creates.
    table: TableId,
}

impl Ctx<'_> {
    /// Handles the `xacro:include` element `tag`, which would follow the
    /// current children of `parent` and is followed by more when
    /// `has_next`: replaces it by the content of the files it names.
    ///
    /// `filename` is evaluated as text and resolved against the directory
    /// of the file being expanded, the call site's inside a macro, `.` for
    /// string input, by joining the text without normalising it (an
    /// absolute `filename` stays as it is). The resulting text is the file's
    /// entry in [`Location::files`](crate::Location::files). For
    /// [`process_str`](crate::process_str), relative text is read below its
    /// `base_dir`; absolute text, and any text for
    /// [`process_file`](crate::process_file), is read as it is. A
    /// `filename` holding `*`, `?` or `[` is a glob pattern, as
    /// [`path::glob`] matches it, and includes every match in sorted order.
    ///
    /// `ns`, when not empty, is evaluated and must be a valid name: the
    /// content is then expanded in a new namespace of that name, defined in
    /// the current table, whose properties fall back to the current table
    /// and whose macros fall back to none; otherwise the content is
    /// expanded in the current table. `optional` is read as written, as a
    /// boolean: when true, a file that does not exist is skipped, and so is
    /// a glob without a match.
    ///
    /// Each file is parsed, its root element's attributes are evaluated,
    /// its root's children are expanded as one more level of content, the
    /// root's namespace declarations (`xmlns:p`) move to `parent`, and the
    /// children take `tag`'s place, after the comments directly before
    /// `tag` are removed; everything else in the file is dropped.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] without `filename`, and
    ///   [`ExpandError::UnknownAttribute`] for any attribute but
    ///   `filename`, `ns` and `optional`, namespace declarations included,
    ///   since the content replaces the element;
    /// - [`ExpandError::UnexpectedContent`] for element, CDATA, processing
    ///   instruction or non-whitespace text children;
    /// - [`ExpandError::NotBoolean`] for an `optional` that is not a
    ///   boolean;
    /// - [`ExpandError::InvalidNamespaceName`] for an `ns` that is not a
    ///   string forming a valid name, and [`ExpandError::NameCollision`]
    ///   when the current table defines a property or a macro of that
    ///   name;
    /// - [`ExpandError::NonUtf8Path`] for a relative `filename` in a file
    ///   whose path is not valid UTF-8;
    /// - [`ExpandError::GlobNoMatch`] for a glob without a match unless
    ///   `optional`;
    /// - [`ExpandError::Io`] for a file that cannot be read, unless it does
    ///   not exist and the include is `optional`, and for a directory a glob
    ///   cannot list;
    /// - [`ExpandError::SizeLimit`] carrying [`MAX_NODES`] when the
    ///   document would hold more nodes, and [`ExpandError::XacroRoot`] for
    ///   a file whose root element is a xacro element;
    /// - [`ExpandError::NamespaceConflict`] for a root namespace declaration
    ///   whose prefix is bound differently where `parent` is;
    /// - the errors of evaluating the attributes and of reading and
    ///   expanding each file, which are never skipped.
    pub(super) fn include(
        &mut self,
        parent: NodeId,
        tag: NodeId,
        has_next: bool,
    ) -> Result<(), ExpandError> {
        // Nested includes nest this once per level, so the work before and
        // after the expansion lives in functions of their own, and a failed
        // step's result is passed on by `match`.
        match self.plan_include(tag) {
            Ok(plan) => self.expand_files(parent, plan, has_next),
            Err(error) => Err(error),
        }
    }

    /// Reads and expands the files of `plan` and puts their content in
    /// place of the include, which would follow the current children of
    /// `parent` and is followed by more when `has_next`.
    ///
    /// # Errors
    ///
    /// Those of [`include`](Self::include) from reading the files on.
    fn expand_files(
        &mut self,
        parent: NodeId,
        plan: Plan,
        has_next: bool,
    ) -> Result<(), ExpandError> {
        let mut roots = Vec::with_capacity(plan.files.len());
        for file in plan.files {
            let (root, caller) = match self.open_included(file, plan.optional, plan.table) {
                Ok(Some(opened)) => opened,
                Ok(None) => continue,
                Err(error) => return Err(error),
            };
            self.included_roots.push(root);
            if let failed @ Err(_) = self.eval_children(root) {
                return failed;
            }
            self.included_roots.pop();
            self.symbols.set_current(caller);
            self.files.pop();
            roots.push(root);
        }
        self.place_included(parent, roots, has_next)
    }

    /// The innermost file being expanded; `None` for string input.
    pub(super) fn top_file(&self) -> Option<&Path> {
        self.files.last().and_then(Option::as_deref)
    }

    /// Checks the include `tag` and evaluates its attributes: the files it
    /// names, whether it is optional and the table its content is expanded
    /// in.
    ///
    /// # Errors
    ///
    /// Those of [`include`](Self::include) up to [`ExpandError::Io`] for a
    /// directory a glob cannot list.
    fn plan_include(
        &mut self,
        tag: NodeId,
    ) -> Result<Plan, ExpandError> {
        let attrs = match self.doc.node(tag) {
            Some(Node::Element { attrs, .. }) => attrs.clone(),
            _ => Vec::new(),
        };
        let (spec, ns, optional) = check_attributes(&attrs)?;
        if self.has_content(tag) {
            return Err(ExpandError::UnexpectedContent {
                element: ELEMENT.into(),
            });
        }
        let optional = match optional {
            None => false,
            Some(raw) => literal::boolean(&Value::Str(raw.into())).map_err(|error| (error, raw))?,
        };
        let table = match ns {
            Some(raw) if !raw.is_empty() => self.namespace(raw)?,
            _ => self.symbols.current(),
        };
        let spec = text::eval_string(self, spec)?;
        let files = self.include_files(&spec, optional)?;
        Ok(Plan {
            files,
            optional,
            table,
        })
    }

    /// Creates the namespace the `ns` attribute `raw` evaluates to in the
    /// current table and returns it.
    ///
    /// # Errors
    ///
    /// The errors of evaluating `raw`, [`ExpandError::InvalidNamespaceName`]
    /// unless it evaluates to a string that is a valid name, and
    /// [`ExpandError::NameCollision`] when the current table defines a
    /// property or a macro of that name.
    fn namespace(
        &mut self,
        raw: &str,
    ) -> Result<TableId, ExpandError> {
        let name = match text::eval_text(self, raw)? {
            Value::Str(name) if is_valid_name(&name) => name.to_string(),
            Value::Str(name) => {
                return Err(ExpandError::InvalidNamespaceName {
                    ns: name.to_string(),
                });
            }
            other => {
                return Err(ExpandError::InvalidNamespaceName {
                    ns: expr::text(&other).unwrap_or_else(|_| raw.into()),
                });
            }
        };
        let current = self.symbols.current();
        if self.symbols.holds_property_or_macro(current, &name) {
            return Err(ExpandError::NameCollision { name });
        }
        Ok(self.symbols.add_namespace(current, &name))
    }

    /// The resolved path text of each file the evaluated `filename` `spec`
    /// names: the matches of a glob, sorted, or the one file.
    ///
    /// # Errors
    ///
    /// [`ExpandError::NonUtf8Path`], [`ExpandError::GlobNoMatch`] and
    /// [`ExpandError::Io`] as [`include`](Self::include) describes them.
    fn include_files(
        &self,
        spec: &str,
        optional: bool,
    ) -> Result<Vec<String>, ExpandError> {
        let resolved = path::resolve(spec, self.top_file())?;
        if !path::has_wildcard(spec) {
            return Ok(vec![resolved]);
        }
        let dir = if spec.starts_with('/') {
            String::new()
        } else {
            path::base_of(self.top_file())?
        };
        let files = path::glob(&dir, spec, &|text| self.open_path(text))?;
        if files.is_empty() && !optional {
            return Err(ExpandError::GlobNoMatch { pattern: resolved });
        }
        Ok(files)
    }

    /// The path to read for the resolved path text `text`: below the base
    /// directory for string input, else `text` as it is.
    pub(super) fn open_path(
        &self,
        text: &str,
    ) -> PathBuf {
        match &self.base_dir {
            Some(base) => base.join(text),
            None => PathBuf::from(text),
        }
    }

    /// Puts the children of the included `roots`, in order, in place of the
    /// include, which would follow the current children of `parent` and is
    /// followed by more when `has_next`, after removing the comments
    /// directly before it.
    ///
    /// # Errors
    ///
    /// [`ExpandError::NamespaceConflict`] for a root namespace declaration
    /// whose prefix is bound differently where `parent` is.
    fn place_included(
        &mut self,
        parent: NodeId,
        roots: Vec<NodeId>,
        has_next: bool,
    ) -> Result<(), ExpandError> {
        let placed = self
            .marker
            .remove_previous_comments(&mut self.doc, parent, has_next);
        for root in roots {
            self.splice(parent, root, placed)?;
        }
        Ok(())
    }

    /// Reads and parses the file with the resolved path text `file` into
    /// the document, pushes it on the file stack, makes `table` current and
    /// evaluates the attributes of the file's root element; returns the
    /// root and the table that was current. `None` when the file does not
    /// exist and the include is `optional`.
    ///
    /// # Errors
    ///
    /// [`ExpandError::Io`] for a file that cannot be read, the errors of
    /// parsing it, [`ExpandError::SizeLimit`] carrying [`MAX_NODES`],
    /// [`ExpandError::XacroRoot`], and the errors of evaluating the
    /// attributes. Once the file is pushed, an error leaves it on the
    /// stack, so that it locates the error.
    fn open_included(
        &mut self,
        file: String,
        optional: bool,
        table: TableId,
    ) -> Result<Option<(NodeId, TableId)>, ExpandError> {
        let path = self.open_path(&file);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if optional && error.kind() == io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => {
                return Err(ExpandError::Io {
                    path,
                    kind: error.kind(),
                });
            }
        };
        self.files.push(Some(PathBuf::from(file)));
        let root = self.doc.adopt(read::parse(&bytes, Declared::AnyEncoding)?);
        if self.doc.len() > MAX_NODES {
            return Err(ExpandError::SizeLimit { limit: MAX_NODES });
        }
        if let Some(Node::Element { qname, .. }) = self.doc.node(root) {
            if qname.starts_with("xacro:") {
                return Err(ExpandError::XacroRoot {
                    name: qname.clone(),
                });
            }
        }
        let caller = self.symbols.set_current(table);
        self.eval_attributes(root)?;
        Ok(Some((root, caller)))
    }
}

/// The `filename`, `ns` and `optional` of a `xacro:include` with the
/// attributes `attrs`, as written.
///
/// # Errors
///
/// [`ExpandError::MissingAttribute`] without `filename`, and
/// [`ExpandError::UnknownAttribute`] for any other attribute.
fn check_attributes(
    attrs: &[(String, String)]
) -> Result<(&str, Option<&str>, Option<&str>), ExpandError> {
    let attr = |name: &str| {
        attrs
            .iter()
            .find(|(attribute, _)| attribute == name)
            .map(|(_, value)| value.as_str())
    };
    let Some(spec) = attr("filename") else {
        return Err(ExpandError::MissingAttribute {
            element: ELEMENT.into(),
            attribute: "filename".into(),
        });
    };
    if let Some((attribute, _)) = attrs
        .iter()
        .find(|(attribute, _)| !["filename", "ns", "optional"].contains(&attribute.as_str()))
    {
        return Err(ExpandError::UnknownAttribute {
            element: ELEMENT.into(),
            attribute: attribute.clone(),
        });
    }
    Ok((spec, attr("ns"), attr("optional")))
}
