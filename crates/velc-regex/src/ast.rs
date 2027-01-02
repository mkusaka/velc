//! The syntax tree. Nodes live in one array and refer to each other by index.
use crate::{SPACE, buffer::Buf, buffer::Range};

/// The largest code point TRE matches.
pub const CHAR_MAX: i32 = 0x10ffff;

/// Values of `Literal::min` for leaves that are not characters. `max` is then
/// the assertion bits, the tag or the number of the back reference.
pub const EMPTY: i32 = -1;
pub const ASSERTION: i32 = -2;
pub const TAG: i32 = -3;
pub const BACKREF: i32 = -4;

pub type NodeId = u32;

#[derive(Clone, Copy)]
pub struct Literal {
    pub min: i32,
    pub max: i32,
    /// The state of the automaton for this leaf, or -1.
    pub position: i32,
    /// The character class that must also match, or zero.
    pub class: usize,
    /// Classes that must not match, in `Ast::classes`.
    pub excluded: Range,
}

impl Literal {
    pub const fn new(min: i32, max: i32, position: i32) -> Self {
        Self {
            min,
            max,
            position,
            class: 0,
            excluded: Range::EMPTY,
        }
    }

    /// Whether the leaf reads the subject: a character or a back reference.
    pub fn consumes(&self) -> bool {
        self.min >= 0 || self.min == BACKREF
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Literal(Literal),
    Cat(NodeId, NodeId),
    Union(NodeId, NodeId),
    /// `max` is -1 without an upper limit.
    Iter {
        arg: NodeId,
        min: i32,
        max: i32,
    },
}

#[derive(Clone, Copy)]
pub struct Node {
    pub kind: Kind,
    pub nullable: bool,
    /// The number of the subexpression that this node is, or -1.
    pub submatch: i32,
    /// Subexpressions in this subtree.
    pub submatches: u32,
    /// Tags that the subtree will get.
    pub tags: i32,
    /// Positions that can begin and end a match, in `Positions::all`.
    pub first: Range,
    pub last: Range,
}

pub struct Ast {
    nodes: Buf<Node>,
    pub classes: Buf<usize>,
}

impl Ast {
    pub fn new() -> Self {
        Self {
            nodes: Buf::new(),
            classes: Buf::new(),
        }
    }

    pub fn get(&self, id: NodeId) -> Result<Node, i32> {
        self.nodes.get(id as usize).copied().ok_or(SPACE)
    }

    pub fn node(&mut self, id: NodeId) -> Result<&mut Node, i32> {
        self.nodes.get_mut(id as usize).ok_or(SPACE)
    }

    /// Adds a node that is no subexpression and has no attributes yet.
    #[cfg_attr(target_arch = "x86_64", inline(never))]
    pub fn add(&mut self, kind: Kind, submatches: u32) -> Result<NodeId, i32> {
        let id = u32::try_from(self.nodes.len()).map_err(|_| SPACE)?;
        self.nodes.push(Node {
            kind,
            nullable: false,
            submatch: -1,
            submatches,
            tags: 0,
            first: Range::EMPTY,
            last: Range::EMPTY,
        })?;
        Ok(id)
    }

    // Share the node allocation paths across parsing, tagging and expansion.
    #[inline(never)]
    pub fn literal(&mut self, min: i32, max: i32, position: i32) -> Result<NodeId, i32> {
        self.add(Kind::Literal(Literal::new(min, max, position)), 0)
    }

    pub fn empty(&mut self) -> Result<NodeId, i32> {
        self.literal(EMPTY, -1, -1)
    }

    #[inline(never)]
    pub fn iter(&mut self, arg: NodeId, min: i32, max: i32) -> Result<NodeId, i32> {
        let submatches = self.get(arg)?.submatches;
        self.add(Kind::Iter { arg, min, max }, submatches)
    }

    #[cfg_attr(target_arch = "aarch64", inline(never))]
    pub fn cat(&mut self, left: Option<NodeId>, right: NodeId) -> Result<NodeId, i32> {
        self.join(left, right, false)
    }

    pub fn union(&mut self, left: Option<NodeId>, right: NodeId) -> Result<NodeId, i32> {
        self.join(left, right, true)
    }

    #[cfg_attr(target_arch = "x86_64", inline(never))]
    #[cfg_attr(target_arch = "aarch64", inline(always))]
    fn join(&mut self, left: Option<NodeId>, right: NodeId, union: bool) -> Result<NodeId, i32> {
        let Some(left) = left else {
            return Ok(right);
        };
        let submatches = self.get(left)?.submatches + self.get(right)?.submatches;
        let kind = if union {
            Kind::Union(left, right)
        } else {
            Kind::Cat(left, right)
        };
        self.add(kind, submatches)
    }
}
