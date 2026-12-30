//! Tag assignment: which offsets a path must record so that the ends of every
//! subexpression are known after a match.
//!
//! A tag is an offset that is written when a transition is taken. Its number
//! is its priority: when two paths meet, the first tag that differs decides,
//! by its direction. The first pass counts the tags of every subtree, which
//! the second pass needs to number them before it visits the subtree.
use crate::{
    SPACE,
    ast::{Ast, Kind, NodeId, TAG},
    buffer::{Buf, Range, Stack},
};

vstd::prelude::verus! {

/// How the ends of a subexpression follow from the tags.
#[derive(Clone, Copy)]
pub struct Submatch {
    pub start_tag: u32,
    pub end_tag: u32,
    /// The subexpressions around this one, in `Layout::parents`.
    pub parents: Range,
}

pub struct Layout {
    /// Direction of each tag. One that no rule sets is maximised.
    pub maximize: Buf<bool>,
    pub submatches: Buf<Submatch>,
    pub parents: Buf<u32>,
    pub num_tags: usize,
    /// The tag number that stands for the end of the whole match.
    pub end_tag: u32,
}

}

impl Layout {
    pub fn new() -> Self {
        Self {
            maximize: Buf::new(),
            submatches: Buf::new(),
            parents: Buf::new(),
            num_tags: 0,
            end_tag: 0,
        }
    }

    pub fn direct(&mut self, tag: i32, maximize: bool) {
        if let Some(direction) = self.maximize.get_mut(tag as usize) {
            *direction = maximize;
        }
    }
}

#[derive(Clone, Copy)]
enum Frame {
    Visit(NodeId),
    AfterIter {
        node: NodeId,
        added: i32,
    },
    AfterLeft {
        reserved: Option<i32>,
        next: i32,
    },
    AfterCat(NodeId),
    AfterUnionLeft,
    AfterUnion {
        node: NodeId,
        left: NodeId,
        right: NodeId,
        tags: (i32, i32),
        base: usize,
        added: i32,
    },
    CloseSubmatch(u32),
}

struct Tagger<'a> {
    ast: &'a mut Ast,
    layout: &'a mut Layout,
    /// Whether tags are placed, or only counted.
    placing: bool,
    /// Subexpression ends that wait for the next tag: number and `true` for
    /// the end. Those before `base` are hidden.
    pending: Buf<(u32, bool)>,
    base: usize,
    /// The open subexpressions.
    open: Buf<u32>,
    /// The tag to place next, and the one to use after it.
    tag: i32,
    next: i32,
    count: i32,
    maximize: bool,
}

/// Assigns the tags of the tree at `root` with `submatches` subexpressions.
pub fn assign(ast: &mut Ast, root: NodeId, submatches: i32) -> Result<Layout, i32> {
    let mut layout = Layout::new();
    run(ast, root, &mut layout, false)?;
    let unset = Submatch {
        start_tag: 0,
        end_tag: 0,
        parents: Range::EMPTY,
    };
    layout.submatches = Buf::filled(submatches as usize, unset)?;
    layout.maximize = Buf::filled(layout.num_tags, true)?;
    run(ast, root, &mut layout, true)?;
    Ok(layout)
}

fn run(ast: &mut Ast, root: NodeId, layout: &mut Layout, placing: bool) -> Result<(), i32> {
    let mut tagger = Tagger {
        ast,
        layout,
        placing,
        pending: Buf::new(),
        base: 0,
        open: Buf::new(),
        tag: 0,
        next: 1,
        count: 0,
        maximize: false,
    };
    tagger.walk(root)?;
    if placing {
        tagger.settle(tagger.tag);
    }
    let count = tagger.count;
    layout.num_tags = count as usize;
    layout.end_tag = count as u32;
    Ok(())
}

impl Tagger<'_> {
    fn waiting(&self) -> bool {
        self.pending.len() > self.base
    }

    /// Lets `tag` give all visible pending ends.
    fn settle(&mut self, tag: i32) {
        for &(id, end) in self.pending.get(self.base..).unwrap_or(&[]) {
            if let Some(submatch) = self.layout.submatches.get_mut(id as usize) {
                *(if end {
                    &mut submatch.end_tag
                } else {
                    &mut submatch.start_tag
                }) = tag as u32;
            }
        }
        self.pending.truncate(self.base);
    }

    /// Turns `node` into the catenation of `tag` and its old content.
    #[inline(never)]
    fn place(&mut self, node: NodeId, tag: i32, before: bool) -> Result<(), i32> {
        let old = self.ast.add(self.ast.get(node)?.kind, 0)?;
        let leaf = self.ast.literal(TAG, tag, -1)?;
        self.ast.node(node)?.kind = if before {
            Kind::Cat(leaf, old)
        } else {
            Kind::Cat(old, leaf)
        };
        Ok(())
    }

    /// Uses the next tag in front of `node` for the pending ends.
    #[inline(never)]
    fn tag_before(&mut self, node: NodeId) -> Result<(), i32> {
        if self.placing {
            self.place(node, self.tag, true)?;
            self.layout.direct(self.tag, self.maximize);
            self.settle(self.tag);
        }
        self.pending.truncate(self.base);
        self.tag = self.next;
        self.count += 1;
        self.next += 1;
        Ok(())
    }

    fn walk(&mut self, root: NodeId) -> Result<(), i32> {
        let mut stack = Stack::new();
        stack.push(Frame::Visit(root), 2)?;
        while let Some(frame) = stack.pop() {
            match frame {
                Frame::Visit(node) => self.visit(node, &mut stack)?,
                Frame::CloseSubmatch(id) => {
                    self.pending.push((id, true))?;
                    self.open.pop();
                }
                Frame::AfterIter { node, added } => {
                    if self.placing {
                        self.maximize = true;
                    } else if let Kind::Iter { arg, .. } = self.ast.get(node)?.kind {
                        self.ast.node(node)?.tags = self.ast.get(arg)?.tags + added;
                    }
                }
                Frame::AfterLeft { reserved, next } => {
                    self.next = next;
                    self.tag = reserved.unwrap_or(self.tag);
                }
                Frame::AfterCat(node) => {
                    if let (false, Kind::Cat(left, right)) =
                        (self.placing, self.ast.get(node)?.kind)
                    {
                        self.ast.node(node)?.tags =
                            self.ast.get(left)?.tags + self.ast.get(right)?.tags;
                    }
                }
                // The ends that wait after the left side belong to that side.
                Frame::AfterUnionLeft => self.base = self.pending.len(),
                Frame::AfterUnion {
                    node,
                    left,
                    right,
                    tags,
                    base,
                    added,
                } => {
                    let marks = if self.ast.get(node)?.submatches > 0 {
                        2
                    } else {
                        0
                    };
                    if !self.placing {
                        self.ast.node(node)?.tags =
                            self.ast.get(left)?.tags + self.ast.get(right)?.tags + added + marks;
                    }
                    self.base = base;
                    // A tag after both sides, with the smaller number on the
                    // left, makes the left side win.
                    if marks > 0 && self.placing {
                        self.place(left, tags.0, false)?;
                        self.layout.direct(tags.0, true);
                        self.place(right, tags.1, false)?;
                        self.layout.direct(tags.1, true);
                    }
                    self.count += marks;
                    self.maximize = true;
                }
            }
        }
        Ok(())
    }

    fn visit(&mut self, id: NodeId, stack: &mut Stack<Frame>) -> Result<(), i32> {
        let node = self.ast.get(id)?;
        let submatch = u32::try_from(node.submatch).ok();
        if let Some(number) = submatch {
            self.pending.push((number, false))?;
            if self.placing {
                let start = self.layout.parents.len();
                for &parent in self.open.iter() {
                    self.layout.parents.push(parent)?;
                }
                let parents = Range::between(start, self.layout.parents.len())?;
                self.layout
                    .submatches
                    .get_mut(number as usize)
                    .ok_or(SPACE)?
                    .parents = parents;
            }
            stack.push(Frame::CloseSubmatch(number), 2)?;
        }
        let waiting = self.waiting();
        match node.kind {
            Kind::Literal(leaf) => {
                if leaf.consumes() && waiting {
                    if !self.placing {
                        self.ast.node(id)?.tags = 1;
                    }
                    self.tag_before(id)?;
                }
            }
            Kind::Cat(left, right) => {
                let (before, after) = (self.ast.get(left)?.tags, self.ast.get(right)?.tags);
                stack.push(Frame::AfterCat(id), 2)?;
                stack.push(Frame::Visit(right), 2)?;
                let next = self.next + before;
                let mut reserved = None;
                if before > 0 && after > 0 {
                    // The right side begins with the next tag.
                    reserved = Some(self.next);
                    self.next += 1;
                }
                stack.push(Frame::AfterLeft { reserved, next }, 3)?;
                stack.push(Frame::Visit(left), 2)?;
            }
            Kind::Iter { arg, .. } => {
                let cost = if self.placing { 4 } else { 3 };
                stack.push(
                    Frame::AfterIter {
                        node: id,
                        added: i32::from(waiting),
                    },
                    cost,
                )?;
                stack.push(Frame::Visit(arg), 2)?;
                if waiting {
                    self.tag_before(id)?;
                }
                self.maximize = false;
            }
            Kind::Union(left, right) => {
                let tags = if waiting {
                    (self.next, self.next + 1)
                } else {
                    (self.tag, self.next)
                };
                let added = i32::from(waiting);
                let after = Frame::AfterUnion {
                    node: id,
                    left,
                    right,
                    tags,
                    base: self.base,
                    added,
                };
                stack.push(after, 8)?;
                stack.push(Frame::Visit(right), 2)?;
                stack.push(Frame::AfterUnionLeft, 1)?;
                stack.push(Frame::Visit(left), 2)?;
                if waiting {
                    self.tag_before(id)?;
                }
                if node.submatches > 0 {
                    // Two numbers are kept for the tags after both sides.
                    self.tag = self.next + 1;
                    self.next += 2;
                }
            }
        }
        if let Some(number) = submatch {
            self.open.push(number)?;
        }
        Ok(())
    }
}
