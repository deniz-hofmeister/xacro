//! The arena document the expansion edits in place.

pub(crate) mod read;
pub(crate) mod write;

/// Handle of a node in its [`Document`]'s arena.
///
/// Only the [`Document`] that created a handle hands it out, so a handle is
/// always valid for that document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NodeId(usize);

/// One node of a document.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Node {
    /// An element.
    Element {
        /// Qualified name as written, `prefix:local` or `local`.
        qname: String,
        /// Attributes by qualified name, in insertion order; namespace
        /// declarations are attributes named `xmlns` or `xmlns:prefix`.
        attrs: Vec<(String, String)>,
        /// Child nodes in document order.
        children: Vec<NodeId>,
    },
    /// Character data, with references resolved.
    Text(String),
    /// A comment's content, without `<!--` and `-->`.
    Comment(String),
    /// A CDATA section's content, without `<![CDATA[` and `]]>`.
    CData(String),
    /// A processing instruction.
    Pi {
        /// The target name.
        target: String,
        /// The data after the target; empty when there is none.
        data: String,
    },
}

/// A parsed document: its nodes in an arena, plus the nodes before, at and
/// after the root element.
#[derive(Debug)]
pub(crate) struct Document {
    /// Every node ever created for this document.
    nodes: Vec<Node>,
    /// Comments and processing instructions before the root element.
    prolog: Vec<NodeId>,
    /// The root element.
    root: NodeId,
    /// Comments and processing instructions after the root element.
    epilog: Vec<NodeId>,
}

impl Document {
    /// The root element.
    pub(crate) fn root(&self) -> NodeId {
        self.root
    }

    /// The node behind `id`.
    pub(crate) fn node(
        &self,
        id: NodeId,
    ) -> Option<&Node> {
        self.nodes.get(id.0)
    }

    /// The node behind `id`, for editing.
    pub(crate) fn node_mut(
        &mut self,
        id: NodeId,
    ) -> Option<&mut Node> {
        self.nodes.get_mut(id.0)
    }

    /// Adds `node` to the arena, attached nowhere.
    pub(crate) fn create(
        &mut self,
        node: Node,
    ) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    /// The children of `parent`; empty unless it is an element.
    pub(crate) fn children(
        &self,
        parent: NodeId,
    ) -> &[NodeId] {
        match self.node(parent) {
            Some(Node::Element { children, .. }) => children,
            _ => &[],
        }
    }

    /// The children of `parent`, for editing; `None` unless it is an
    /// element.
    pub(crate) fn children_mut(
        &mut self,
        parent: NodeId,
    ) -> Option<&mut Vec<NodeId>> {
        match self.node_mut(parent) {
            Some(Node::Element { children, .. }) => Some(children),
            _ => None,
        }
    }
}
