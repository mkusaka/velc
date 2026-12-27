//! The path of the walk. Every write is in the buffer, and there is always a string in it.
use super::caller::{Room, at, at_mut};
use vstd::prelude::*;

verus! {
pub const MAX: usize = 4096;
const SIZE: usize = 4097;

pub struct Path {
    bytes: [u8; SIZE],
    /// Where a zero is.
    #[allow(dead_code)]
    zero: Ghost<int>,
}

impl Path {
    /// There is a zero at `len`, so C finds a string that ends there or before.
    pub closed spec fn wf(self) -> bool {
        0 <= self.zero@ <= MAX && self.bytes@[self.zero@] == 0
    }

    pub closed spec fn len(self) -> int {
        self.zero@
    }

    pub fn new(text: &[u8]) -> (r: Self)
        requires text.len() <= MAX,
        ensures r.wf(), r.len() == text.len(),
    {
        let mut r = Self { bytes: [0; SIZE], zero: Ghost(0) };
        Room::over(&mut r.bytes).copy(text);
        r.end(text.len());
        r
    }

    /// Ends the string here.
    #[inline(always)]
    pub fn end(&mut self, len: usize)
        requires len <= MAX,
        ensures final(self).wf(), final(self).len() == len,
    {
        *at_mut(&mut self.bytes, len) = 0;
        proof { self.zero@ = len as int; }
    }

    /// Whether the string goes on with a slash here.
    #[inline(always)]
    pub fn slash(&self, i: usize) -> bool
        requires i <= MAX,
    {
        *at(&self.bytes, i) == 47
    }

    /// A slash and a name behind it. The contract says where the string ends, not its text.
    pub fn append(&mut self, sep: usize, name: &[u8])
        requires sep + 1 + name.len() <= MAX,
        ensures final(self).wf(), final(self).len() == sep + 1 + name.len(),
    {
        *at_mut(&mut self.bytes, sep) = 47;
        Room::over(&mut self.bytes).copy_at(sep + 1, name);
        self.end(sep + 1 + name.len());
    }

    /// Ends the string at `i` for a while and returns what was there.
    #[inline(always)]
    pub fn cut(&mut self, i: usize) -> (r: u8)
        requires old(self).wf(), i <= MAX,
        ensures final(self).wf(), final(self).cuts(*old(self), i as int, r),
    {
        let c = *at(&self.bytes, i);
        *at_mut(&mut self.bytes, i) = 0;
        proof { self.zero@ = i as int; }
        c
    }

    /// This is `before` with a zero at `i`, where `c` was.
    pub closed spec fn cuts(self, before: Self, i: int, c: u8) -> bool {
        &&& 0 <= i <= MAX && before.bytes@[i] == c
        &&& self.bytes@ == before.bytes@.update(i, 0)
    }

    /// Undoes `cut`.
    #[inline(always)]
    pub fn mend(&mut self, i: usize, c: u8, Ghost(before): Ghost<Self>)
        requires before.wf(), old(self).cuts(before, i as int, c),
        ensures final(self).wf(), final(self).len() == before.len(),
    {
        *at_mut(&mut self.bytes, i) = c;
        proof {
            self.zero@ = before.zero@;
            assert(self.bytes@ =~= before.bytes@);
        }
    }
}

/// Where the last component begins. Slashes at the end belong to it.
pub fn root_base(b: &[u8]) -> (r: usize)
    ensures r <= b.len(),
{
    let mut i = b.len();
    while i > 0 && *at(b, i - 1) == 47
        invariant i <= b.len(),
        decreases i,
    {
        i -= 1;
    }
    while i > 0 && *at(b, i - 1) != 47
        invariant i <= b.len(),
        decreases i,
    {
        i -= 1;
    }
    i
}

/// `.` and `..`.
#[inline(always)]
pub fn is_dot(b: &[u8]) -> bool {
    b.len() == 1 && b[0] == 46 || b.len() == 2 && b[0] == 46 && b[1] == 46
}

}
impl Path {
    /// The string, for C.
    #[inline(always)]
    pub fn start(&self) -> *const u8 {
        self.bytes.as_ptr()
    }
}
