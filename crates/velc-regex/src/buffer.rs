//! Parts of the arrays of the engine, and its work stacks. Every allocation of
//! the engine goes through `Buf`.
use crate::{SPACE, bounds::window};
pub use velc_base::buffer::Buf;
use vstd::prelude::*;

verus! {

/// A part of a `Buf`, kept by index because the buffer may move.
#[derive(Clone, Copy)]
pub struct Range {
    pub start: u32,
    pub len: u32,
}

impl Range {
    pub const EMPTY: Range = Range { start: 0, len: 0 };

    /// The part between two buffer lengths.
    pub fn between(start: usize, end: usize) -> (r: Result<Range, i32>)
        ensures match r {
            Ok(range) => range.start == start && range.start + range.len == end,
            Err(e) => e == SPACE && (start > end || end > u32::MAX),
        },
    {
        match (u32::try_from(start), u32::try_from(end)) {
            (Ok(start), Ok(end)) if start <= end => Ok(Range { start, len: end - start }),
            _ => Err(SPACE),
        }
    }

    /// The elements of the part, or none if it is not inside of `all`.
    pub fn of<T>(self, all: &[T]) -> (r: &[T])
        ensures r@ == if self.start + self.len <= all@.len() {
            all@.subrange(self.start as int, self.start + self.len)
        } else {
            Seq::empty()
        },
    {
        let start = self.start as usize;
        match window(start, self.len as usize, all.len()) {
            Some(end) => all.get(start..end).unwrap_or(&[]),
            None => &[],
        }
    }
}

/// A work stack that is full where TRE's one is. TRE keeps the fields of a
/// frame as separate items; `cost` is their number.
pub struct Stack<T: Copy> {
    frames: Buf<(T, u32)>,
    used: usize,
}

pub const STACK_ITEMS: usize = 1_024_000;

/// The items of all frames.
spec fn total<T>(frames: Seq<(T, u32)>) -> int
    decreases frames.len(),
{
    if frames.len() == 0 { 0 } else { total(frames.drop_last()) + frames.last().1 }
}

proof fn no_debt<T>(frames: Seq<(T, u32)>)
    ensures total(frames) >= 0,
    decreases frames.len(),
{
    if frames.len() > 0 { no_debt(frames.drop_last()); }
}

impl<T: Copy> Stack<T> {
    /// Every frame is counted, so `pop` never takes away too much.
    #[verifier::type_invariant]
    spec fn counted(self) -> bool {
        total(self.frames@) <= self.used
    }

    /// The frames from the bottom to the top.
    pub closed spec fn frames(self) -> Seq<(T, u32)> {
        self.frames@
    }

    pub closed spec fn items(self) -> int {
        self.used as int
    }

    pub fn new() -> (stack: Self)
        ensures stack.frames() == Seq::<(T, u32)>::empty(), stack.items() == 0,
    {
        Self::above(0)
    }

    /// A stack that continues one which already holds `used` items.
    pub fn above(used: usize) -> (stack: Self)
        ensures stack.frames() == Seq::<(T, u32)>::empty(), stack.items() == used,
    {
        Self { frames: Buf::new(), used }
    }

    /// Reuses an empty stack above `used` items of another one.
    pub fn rebase(&mut self, used: usize)
        ensures final(self).frames() == Seq::<(T, u32)>::empty(), final(self).items() == used,
    {
        self.frames.truncate(0);
        self.used = used;
    }

    pub fn used(&self) -> (r: usize)
        ensures r == self.items(),
    {
        self.used
    }

    pub fn push(&mut self, frame: T, cost: u32) -> (r: Result<(), i32>)
        ensures
            old(self).items() + cost > STACK_ITEMS ==> r is Err,
            r is Ok ==> final(self).frames() == old(self).frames().push((frame, cost))
                && final(self).items() == old(self).items() + cost,
            r matches Err(e) ==> e == SPACE && final(self).frames() == old(self).frames()
                && final(self).items() == old(self).items(),
    {
        proof { use_type_invariant(&*self); }
        if cost as usize > STACK_ITEMS || self.used > STACK_ITEMS - cost as usize {
            return Err(SPACE);
        }
        let before = self.used;
        // Counted first, so that no frame is ever missing from the count.
        self.used = before + cost as usize;
        proof { assert(self.frames@.push((frame, cost)).drop_last() =~= self.frames@); }
        let r = self.frames.push((frame, cost));
        if r.is_err() {
            self.used = before;
        }
        r
    }

    pub fn pop(&mut self) -> (r: Option<T>)
        ensures match r {
            Some(frame) => {
                let top = old(self).frames().last();
                &&& old(self).frames().len() > 0 && frame == top.0
                &&& final(self).frames() == old(self).frames().drop_last()
                &&& final(self).items() == old(self).items() - top.1
            },
            None => old(self).frames().len() == 0 && final(self).frames() == old(self).frames()
                && final(self).items() == old(self).items(),
        },
    {
        proof {
            use_type_invariant(&*self);
            if self.frames@.len() > 0 { no_debt(self.frames@.drop_last()); }
        }
        let (frame, cost) = self.frames.pop()?;
        self.used -= cost as usize;
        Some(frame)
    }
}

}

impl Range {
    pub fn indices(self) -> core::ops::Range<usize> {
        let start = self.start as usize;
        start..start + self.len as usize
    }
}
