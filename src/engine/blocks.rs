//! `xacro:insert_block`.

use super::{Ctx, ExpandError};
use crate::{
    dom::{Node, NodeId},
    scope::Entry,
};

/// The block an `xacro:insert_block` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    /// `*name`: an element a call passed, inserted as it is.
    Single(NodeId),
    /// `**name` from a call: an element whose children, as they are, are
    /// inserted.
    List(NodeId),
    /// `**name` from a `xacro:property`: an element whose children are
    /// expanded and inserted.
    Property(NodeId),
}

impl Block {
    /// The element the block holds.
    fn node(self) -> NodeId {
        match self {
            Self::Single(node) | Self::List(node) | Self::Property(node) => node,
        }
    }
}

impl Ctx<'_> {
    /// Handles the `xacro:insert_block` element `tag`, which would follow
    /// the current children of `parent`, by inserting a copy of the block
    /// its `name`, read as written, names in the tables from the current
    /// one outwards.
    ///
    /// A single block (`*name`, a block parameter) is inserted as the
    /// element the call passed. A block list (`**name`) is replaced by its
    /// children: those of the element a call passed, already expanded in
    /// the caller, as they are; those of a `xacro:property` without a value
    /// expanded first, in the current table. The namespace declarations of
    /// a block list's element move on to `parent`.
    ///
    /// # Errors
    ///
    /// - [`ExpandError::MissingAttribute`] without `name`, and
    ///   [`ExpandError::UnknownAttribute`] for any other attribute;
    /// - [`ExpandError::UnexpectedContent`] for element, CDATA, processing
    ///   instruction or non-whitespace text children;
    /// - [`ExpandError::AmbiguousBlock`] when both `*name` and `**name` are
    ///   defined, and [`ExpandError::UndefinedBlock`] when neither is;
    /// - [`ExpandError::AttributeOnWrapper`] for an attribute other than a
    ///   namespace declaration on the element of a block list from a call,
    ///   which only the children leave;
    /// - [`ExpandError::NamespaceConflict`] for a lifted namespace
    ///   declaration whose prefix is bound differently where `parent` is;
    /// - the errors of copying the block and of expanding a property
    ///   block.
    pub(super) fn insert_block(
        &mut self,
        parent: NodeId,
        tag: NodeId,
    ) -> Result<(), ExpandError> {
        match self.find_block(tag) {
            Ok(block) => self.insert(parent, block),
            Err(error) => Err(error),
        }
    }

    /// Inserts a copy of `block` after the children of `parent`, as
    /// [`insert_block`](Self::insert_block) describes.
    ///
    /// # Errors
    ///
    /// Those of [`insert_block`](Self::insert_block) from the copying on.
    fn insert(
        &mut self,
        parent: NodeId,
        block: Block,
    ) -> Result<(), ExpandError> {
        let copy = self.copy(block.node())?;
        match block {
            Block::Single(_) => {
                self.append(parent, copy);
                Ok(())
            }
            Block::List(_) => {
                let lost = match self.doc.node(copy) {
                    Some(Node::Element { attrs, .. }) => attrs
                        .iter()
                        .find(|(name, _)| name != "xmlns" && !name.starts_with("xmlns:")),
                    _ => None,
                };
                if let Some((name, _)) = lost {
                    return Err(ExpandError::AttributeOnWrapper { name: name.clone() });
                }
                self.splice(parent, copy, false)
            }
            Block::Property(_) => self.expand_block(parent, copy),
        }
    }

    /// Expands the children of `copy`, a copy of a property block, and
    /// moves them to the end of `parent`'s children.
    ///
    /// # Errors
    ///
    /// Those of expanding the children and of
    /// [`splice`](Self::splice).
    fn expand_block(
        &mut self,
        parent: NodeId,
        copy: NodeId,
    ) -> Result<(), ExpandError> {
        match self.eval_children(copy) {
            Ok(()) => self.splice(parent, copy, false),
            failed => failed,
        }
    }

    /// The block the `xacro:insert_block` element `tag` names.
    ///
    /// # Errors
    ///
    /// Those of [`insert_block`](Self::insert_block) but the copying and
    /// expanding.
    fn find_block(
        &self,
        tag: NodeId,
    ) -> Result<Block, ExpandError> {
        const ELEMENT: &str = "xacro:insert_block";
        let (attrs, children) = match self.doc.node(tag) {
            Some(Node::Element {
                attrs, children, ..
            }) => (attrs.as_slice(), children.as_slice()),
            _ => (&[][..], &[][..]),
        };
        let Some((_, name)) = attrs.iter().find(|(attribute, _)| attribute == "name") else {
            return Err(ExpandError::MissingAttribute {
                element: ELEMENT.into(),
                attribute: "name".into(),
            });
        };
        if let Some((attribute, _)) = attrs.iter().find(|(attribute, _)| attribute != "name") {
            return Err(ExpandError::UnknownAttribute {
                element: ELEMENT.into(),
                attribute: attribute.clone(),
            });
        }
        let content = children.iter().any(|&child| match self.doc.node(child) {
            Some(Node::Text(text)) => !text.trim().is_empty(),
            Some(Node::Comment(_)) | None => false,
            Some(Node::Element { .. } | Node::CData(_) | Node::Pi { .. }) => true,
        });
        if content {
            return Err(ExpandError::UnexpectedContent {
                element: ELEMENT.into(),
            });
        }
        let single = self.symbols.lookup(&format!("*{name}"));
        let list = self.symbols.lookup(&format!("**{name}"));
        match (single, list) {
            (Some(Entry::Block(block)), None) => Ok(Block::Single(*block)),
            (None, Some(Entry::Block(block))) => Ok(Block::List(*block)),
            (None, Some(Entry::PropertyBlock(block))) => Ok(Block::Property(*block)),
            (Some(_), Some(_)) => Err(ExpandError::AmbiguousBlock { name: name.clone() }),
            _ => Err(ExpandError::UndefinedBlock { name: name.clone() }),
        }
    }
}
