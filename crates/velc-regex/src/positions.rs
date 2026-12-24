//! The attributes that turn the tree into an automaton: whether a subtree can
//! match nothing, and the positions that can begin and end its matches.
use crate::{
    ast::{ASSERTION, Ast, BACKREF, CHAR_MAX, Kind, Literal, NodeId, TAG},
    buffer::{Buf, Range, Stack},
};

#[derive(Clone, Copy)]
pub struct Position {
    pub state: i32,
    pub min: i32,
    pub max: i32,
    /// Tags and assertions of the empty path between here and the edge of the
    /// subtree. The tags are in `Positions::tags`.
    pub tags: Range,
    pub assertions: u32,
    pub class: usize,
    pub excluded: Range,
    /// The back reference to match, or zero.
    pub backref: u32,
}

pub struct Positions {
    pub all: Buf<Position>,
    pub tags: Buf<u32>,
    empty: EmptyPath,
}

/// The preferred way through a subtree that matches nothing.
struct EmptyPath {
    stack: Stack<NodeId>,
    tags: Buf<u32>,
    assertions: u32,
}

impl EmptyPath {
    fn find(&mut self, ast: &Ast, root: NodeId, used: usize) -> Result<(), i32> {
        self.tags.truncate(0);
        self.assertions = 0;
        self.stack.rebase(used);
        self.stack.push(root, 1)?;
        while let Some(node) = self.stack.pop() {
            match ast.get(node)?.kind {
                Kind::Literal(leaf) if leaf.min == TAG => {
                    let tag = leaf.max as u32;
                    if !self.tags.iter().any(|&seen| seen == tag) {
                        self.tags.push(tag)?;
                    }
                }
                Kind::Literal(leaf) => {
                    if leaf.min == ASSERTION {
                        self.assertions |= leaf.max as u32;
                    }
                }
                Kind::Union(left, right) => {
                    let side = if ast.get(left)?.nullable { left } else { right };
                    self.stack.push(side, 1)?;
                }
                Kind::Cat(left, right) => {
                    self.stack.push(left, 1)?;
                    self.stack.push(right, 1)?;
                }
                // An empty match is preferred over no iteration at all.
                Kind::Iter { arg, .. } => {
                    if ast.get(arg)?.nullable {
                        self.stack.push(arg, 1)?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Frame {
    Visit(NodeId),
    After(NodeId),
}

impl Positions {
    pub fn new() -> Self {
        let empty = EmptyPath {
            stack: Stack::new(),
            tags: Buf::new(),
            assertions: 0,
        };
        Self {
            all: Buf::new(),
            tags: Buf::new(),
            empty,
        }
    }

    fn one(&mut self, position: Position) -> Result<Range, i32> {
        self.all.push(position)?;
        Range::between(self.all.len() - 1, self.all.len())
    }

    /// The sets of a leaf that reads the subject. What it reads is only needed
    /// where a transition leaves it, in the second set.
    fn leaf(&mut self, leaf: &Literal) -> Result<(Range, Range), i32> {
        let backref = leaf.min == BACKREF;
        let (min, max) = if backref {
            (0, CHAR_MAX)
        } else {
            (leaf.min, leaf.max)
        };
        let first = Position {
            state: leaf.position,
            min,
            max,
            tags: Range::EMPTY,
            assertions: 0,
            class: 0,
            excluded: Range::EMPTY,
            backref: 0,
        };
        let last = Position {
            class: leaf.class,
            excluded: leaf.excluded,
            backref: if backref { leaf.max as u32 } else { 0 },
            ..first
        };
        Ok((self.one(first)?, self.one(last)?))
    }

    /// Appends a copy of `set` and, with `extend`, the empty path to each.
    fn copy(&mut self, set: Range, extend: bool) -> Result<(), i32> {
        let start = self.tags.len();
        if extend {
            for &tag in self.empty.tags.iter() {
                self.tags.push(tag)?;
            }
        }
        let added = Range::between(start, self.tags.len())?;
        for i in set.indices() {
            let Some(&(mut position)) = self.all.get(i) else {
                break;
            };
            if extend {
                position.assertions |= self.empty.assertions;
            }
            if position.tags.len == 0 {
                position.tags = added;
            } else if added.len != 0 {
                let start = self.tags.len();
                for i in position.tags.indices().chain(added.indices()) {
                    if let Some(&tag) = self.tags.get(i) {
                        self.tags.push(tag)?;
                    }
                }
                position.tags = Range::between(start, self.tags.len())?;
            }
            self.all.push(position)?;
        }
        Ok(())
    }

    /// The union of two sets; the empty path is added to `near` if `extend`.
    fn union(&mut self, near: Range, far: Range, extend: bool) -> Result<Range, i32> {
        let start = self.all.len();
        self.copy(near, extend)?;
        self.copy(far, false)?;
        Range::between(start, self.all.len())
    }

    /// Computes the attributes of all nodes below `root`.
    pub fn compute(&mut self, ast: &mut Ast, root: NodeId) -> Result<(), i32> {
        let mut stack = Stack::new();
        stack.push(Frame::Visit(root), 2)?;
        while let Some(frame) = stack.pop() {
            let (id, visited) = match frame {
                Frame::Visit(id) => (id, false),
                Frame::After(id) => (id, true),
            };
            let kind = ast.get(id)?.kind;
            if !visited && !matches!(kind, Kind::Literal(_)) {
                stack.push(Frame::After(id), 2)?;
            }
            let (nullable, first, last) = match kind {
                Kind::Literal(leaf) if leaf.consumes() => {
                    let (first, last) = self.leaf(&leaf)?;
                    (false, first, last)
                }
                Kind::Literal(_) => (true, Range::EMPTY, Range::EMPTY),
                Kind::Cat(left, right) | Kind::Union(left, right) if !visited => {
                    stack.push(Frame::Visit(right), 2)?;
                    stack.push(Frame::Visit(left), 2)?;
                    continue;
                }
                Kind::Iter { arg, .. } if !visited => {
                    stack.push(Frame::Visit(arg), 2)?;
                    continue;
                }
                Kind::Iter { arg, min, .. } => {
                    let arg = ast.get(arg)?;
                    (min == 0 || arg.nullable, arg.first, arg.last)
                }
                Kind::Union(left, right) => {
                    let (left, right) = (ast.get(left)?, ast.get(right)?);
                    let first = self.union(left.first, right.first, false)?;
                    let last = self.union(left.last, right.last, false)?;
                    (left.nullable || right.nullable, first, last)
                }
                Kind::Cat(left_id, right_id) => {
                    let (left, right) = (ast.get(left_id)?, ast.get(right_id)?);
                    let (mut first, mut last) = (left.first, right.last);
                    if left.nullable {
                        self.empty.find(ast, left_id, stack.used())?;
                        first = self.union(right.first, left.first, true)?;
                    }
                    if right.nullable {
                        self.empty.find(ast, right_id, stack.used())?;
                        last = self.union(left.last, right.last, true)?;
                    }
                    (left.nullable && right.nullable, first, last)
                }
            };
            let node = ast.node(id)?;
            (node.nullable, node.first, node.last) = (nullable, first, last);
        }
        Ok(())
    }
}
