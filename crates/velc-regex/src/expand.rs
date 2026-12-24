//! Expansion of bounded repeats into copies of the repeated subtree.
use crate::{
    SPACE,
    ast::{Ast, EMPTY, Kind, NodeId, TAG},
    buffer::Stack,
    tags::Layout,
};

/// What a copy does with the tags of the original.
#[derive(Clone, Copy, PartialEq)]
enum Tags {
    Keep,
    Remove,
    /// Keeps them and maximises the first one.
    MaximizeFirst,
}

/// The link that a finished copy is stored in.
#[derive(Clone, Copy)]
enum Link {
    Root,
    Left(NodeId),
    Right(NodeId),
    Arg(NodeId),
}

#[derive(Clone, Copy)]
enum Frame {
    Visit(NodeId),
    AfterIter(NodeId, i32),
}

struct Expander<'a> {
    ast: &'a mut Ast,
    layout: &'a mut Layout,
    copies: Stack<(NodeId, Link)>,
    /// Added to the positions of the leaves.
    shift: i32,
    max_position: i32,
}

impl Expander<'_> {
    /// Copies the tree at `root`. The leaves get positions of their own.
    fn copy(&mut self, root: NodeId, tags: Tags, used: usize) -> Result<NodeId, i32> {
        let mut first_tag = tags == Tags::MaximizeFirst;
        let (mut copied, mut result) = (0, None);
        self.copies.rebase(used);
        self.copies.push((root, Link::Root), 2)?;
        while let Some((node, link)) = self.copies.pop() {
            let mut kind = self.ast.get(node)?.kind;
            if let Kind::Literal(leaf) = &mut kind {
                if leaf.consumes() {
                    leaf.position += self.shift;
                    copied += 1;
                } else if leaf.min == TAG && tags == Tags::Remove {
                    (leaf.min, leaf.max, leaf.position) = (EMPTY, -1, -1);
                } else if leaf.min == TAG && first_tag {
                    self.layout.direct(leaf.max, true);
                    first_tag = false;
                }
                self.max_position = self.max_position.max(leaf.position);
            }
            let copy = self.ast.add(kind, 0)?;
            match link {
                Link::Root => result = Some(copy),
                Link::Left(parent) => {
                    if let Kind::Cat(left, _) | Kind::Union(left, _) =
                        &mut self.ast.node(parent)?.kind
                    {
                        *left = copy;
                    }
                }
                Link::Right(parent) => {
                    if let Kind::Cat(_, right) | Kind::Union(_, right) =
                        &mut self.ast.node(parent)?.kind
                    {
                        *right = copy;
                    }
                }
                Link::Arg(parent) => {
                    if let Kind::Iter { arg, .. } = &mut self.ast.node(parent)?.kind {
                        *arg = copy;
                    }
                }
            }
            match kind {
                Kind::Literal(_) => {}
                Kind::Cat(left, right) | Kind::Union(left, right) => {
                    self.copies.push((right, Link::Right(copy)), 4)?;
                    self.copies.push((left, Link::Left(copy)), 2)?;
                }
                Kind::Iter { arg, .. } => self.copies.push((arg, Link::Arg(copy)), 2)?,
            }
        }
        self.shift += copied;
        result.ok_or(SPACE)
    }

    /// `min` copies of `arg` followed by the optional ones.
    fn repeat(&mut self, arg: NodeId, min: i32, max: i32, used: usize) -> Result<NodeId, i32> {
        let (mut required, mut optional) = (None, None);
        let mut shift = self.shift;
        for i in 0..min {
            // Only the last copy records submatches.
            let tags = if i + 1 < min {
                Tags::Remove
            } else {
                Tags::MaximizeFirst
            };
            shift = self.shift;
            let copy = self.copy(arg, tags, used)?;
            required = Some(self.ast.cat(required, copy)?);
        }
        if max < 0 {
            shift = self.shift;
            let copy = self.copy(arg, Tags::Keep, used)?;
            optional = Some(self.ast.iter(copy, 0, -1)?);
        } else {
            // Nested as (|x(|x(|x))).
            for _ in min..max {
                shift = self.shift;
                let copy = self.copy(arg, Tags::Keep, used)?;
                let more = match optional {
                    Some(rest) => self.ast.cat(Some(copy), rest)?,
                    None => copy,
                };
                let empty = self.ast.empty()?;
                optional = Some(self.ast.union(Some(empty), more)?);
            }
        }
        // The last copy uses the positions that the original would have had.
        self.shift = shift;
        match optional {
            Some(optional) => self.ast.cat(required, optional),
            None => required.ok_or(SPACE),
        }
    }
}

/// Expands every iteration with a limit above one. `position` is the number of
/// positions in use, before and after.
pub fn expand(
    ast: &mut Ast,
    layout: &mut Layout,
    root: NodeId,
    position: &mut i32,
) -> Result<(), i32> {
    let mut e = Expander {
        ast,
        layout,
        copies: Stack::new(),
        shift: 0,
        max_position: 0,
    };
    let mut total = 0;
    let mut depth = 0;
    let mut stack = Stack::new();
    stack.push(Frame::Visit(root), 2)?;
    while let Some(frame) = stack.pop() {
        match frame {
            Frame::Visit(id) => match e.ast.get(id)?.kind {
                Kind::Literal(mut leaf) => {
                    if leaf.consumes() {
                        leaf.position += e.shift;
                        e.max_position = e.max_position.max(leaf.position);
                        e.ast.node(id)?.kind = Kind::Literal(leaf);
                    }
                }
                Kind::Cat(left, right) | Kind::Union(left, right) => {
                    stack.push(Frame::Visit(right), 2)?;
                    stack.push(Frame::Visit(left), 2)?;
                }
                Kind::Iter { arg, min, max } => {
                    stack.push(Frame::AfterIter(id, e.shift), 3)?;
                    stack.push(Frame::Visit(arg), 2)?;
                    if min > 1 || max > 1 {
                        // The copies are shifted, not the original.
                        e.shift = 0;
                    }
                    depth += 1;
                }
            },
            Frame::AfterIter(id, before) => {
                e.shift = before;
                if let Kind::Iter { arg, min, max } = e.ast.get(id)?.kind
                    && (min > 1 || max > 1)
                {
                    let copies = e.repeat(arg, min, max, stack.used())?;
                    e.ast.node(id)?.kind = e.ast.get(copies)?.kind;
                }
                depth -= 1;
                total += e.shift - before;
                if depth == 0 {
                    e.shift = total;
                }
            }
        }
    }
    *position = (*position + total).max(e.max_position);
    Ok(())
}
