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

    /// Moves the nodes of `other` into this document's arena, attached
    /// nowhere, and returns its root element; the comments and processing
    /// instructions around `other`'s root are dropped.
    pub(crate) fn adopt(
        &mut self,
        other: Self,
    ) -> NodeId {
        let offset = self.nodes.len();
        let shift = |id: NodeId| NodeId(id.0 + offset);
        self.nodes.extend(other.nodes.into_iter().map(|mut node| {
            if let Node::Element { children, .. } = &mut node {
                for child in children {
                    *child = shift(*child);
                }
            }
            node
        }));
        shift(other.root)
    }

    /// The number of nodes ever created for this document.
    pub(crate) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Adds a deep copy of the node `id` to the arena, attached nowhere,
    /// and returns it with the number of bytes of text (names, attribute
    /// values, character data) the copy holds.
    ///
    /// The copy is built with an explicit stack, so any nesting is copied
    /// without recursion.
    pub(crate) fn copy(
        &mut self,
        id: NodeId,
    ) -> (NodeId, usize) {
        let mut bytes = 0;
        let copy = self.copy_one(id, &mut bytes);
        let mut stack = vec![copy];
        while let Some(parent) = stack.pop() {
            let originals = self.children(parent).to_vec();
            let copies: Vec<NodeId> = originals
                .into_iter()
                .map(|child| self.copy_one(child, &mut bytes))
                .collect();
            stack.extend(copies.iter().copied());
            if let Some(children) = self.children_mut(parent) {
                *children = copies;
            }
        }
        (copy, bytes)
    }

    /// Adds a copy of the node `id` that shares its children with `id`, and
    /// adds the bytes of its text to `bytes`.
    fn copy_one(
        &mut self,
        id: NodeId,
        bytes: &mut usize,
    ) -> NodeId {
        let node = match self.node(id) {
            Some(Node::Element {
                qname,
                attrs,
                children,
            }) => {
                *bytes += qname.len()
                    + attrs
                        .iter()
                        .map(|(name, value)| name.len() + value.len())
                        .sum::<usize>();
                Node::Element {
                    qname: qname.clone(),
                    attrs: attrs.clone(),
                    children: children.clone(),
                }
            }
            Some(Node::Text(text)) => {
                *bytes += text.len();
                Node::Text(text.clone())
            }
            Some(Node::Comment(text)) => {
                *bytes += text.len();
                Node::Comment(text.clone())
            }
            Some(Node::CData(text)) => {
                *bytes += text.len();
                Node::CData(text.clone())
            }
            Some(Node::Pi { target, data }) => {
                *bytes += target.len() + data.len();
                Node::Pi {
                    target: target.clone(),
                    data: data.clone(),
                }
            }
            None => Node::Text(String::new()),
        };
        self.create(node)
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
