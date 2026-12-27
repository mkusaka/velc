//! The text of a hash and the answer to a bad setting, included by path in the units of the
//! methods.
use crate::caller::at_mut;
use vstd::prelude::*;

verus! {

/// One of `./0-9A-Za-z`. No digit is zero, `$`, `:` or a newline.
pub(crate) open spec fn digit(c: u8) -> bool {
    c == 46 || c == 47 || 48 <= c <= 57 || 65 <= c <= 90 || 97 <= c <= 122
}

/// The digit for a value: `.` is 0 and `z` is 63.
pub(crate) open spec fn letter(v: int) -> int {
    if v < 12 { v + 46 } else if v < 38 { v + 53 } else { v + 59 }
}

/// The low six bits as a digit.
#[inline(always)]
pub(crate) fn encode(word: u32) -> (r: u8)
    ensures digit(r), r == letter((word & 63) as int),
{
    proof { assert(word & 63 < 64) by (bit_vector); }
    let c = (word & 63) as u8 + b'.';
    if c <= b'9' { c } else if c <= b'Z' - 7 { c + 7 } else { c + 13 }
}

/// `front`, then `count` digits and the zero.
pub(crate) open spec fn result(text: Seq<u8>, front: Seq<u8>, count: int) -> bool {
    &&& text.len() == front.len() + count + 1
    &&& text.take(front.len() as int) == front
    &&& forall|i: int| front.len() <= i < front.len() + count ==> digit(#[trigger] text[i])
    &&& text.last() == 0
}

/// A text that is being written.
pub(crate) struct Line<const N: usize> {
    pub(crate) bytes: [u8; N],
    pub(crate) used: usize,
}

impl<const N: usize> Line<N> {
    pub(crate) open spec fn wf(self) -> bool {
        self.used <= N
    }

    pub(crate) open spec fn text(self) -> Seq<u8> {
        self.bytes@.take(self.used as int)
    }

    #[inline(always)]
    pub(crate) fn new() -> (r: Self)
        ensures r.wf(), r.used == 0, r.text() == Seq::<u8>::empty(),
    {
        let r = Self { bytes: [0; N], used: 0 };
        proof { assert(r.text() =~= Seq::<u8>::empty()); }
        r
    }

    #[inline(always)]
    pub(crate) fn push(&mut self, c: u8)
        requires old(self).wf(), old(self).used < N,
        ensures
            final(self).wf(), final(self).used == old(self).used + 1,
            final(self).text() == old(self).text().push(c),
    {
        *at_mut(&mut self.bytes, self.used) = c;
        self.used += 1;
        proof { assert(self.text() =~= old(self).text().push(c)); }
    }

    #[inline(always)]
    pub(crate) fn append(&mut self, s: &[u8])
        requires old(self).wf(), old(self).used + s.len() <= N,
        ensures
            final(self).wf(), final(self).used == old(self).used + s.len(),
            final(self).text() == old(self).text() + s@,
    {
        proof { assert(self.text() + s@.take(0) =~= self.text()); }
        let mut i = 0;
        while i < s.len()
            invariant
                i <= s.len(), self.wf(), self.used == old(self).used + i, old(self).used + s.len() <= N,
                self.text() == old(self).text() + s@.take(i as int),
            decreases s.len() - i,
        {
            self.push(s[i]);
            proof { assert(self.text() =~= old(self).text() + s@.take(i + 1)); }
            i += 1;
        }
        proof { assert(s@.take(s.len() as int) =~= s@); }
    }

    /// Goes on with `count` digits for the low bits of a word, the lowest first.
    #[inline(always)]
    pub(crate) fn digits(&mut self, word: u32, count: usize, Ghost(front): Ghost<Seq<u8>>)
        requires old(self).open(front), count <= 5, old(self).used + count <= N,
        ensures final(self).open(front), final(self).used == old(self).used + count,
    {
        let mut word = word;
        for _i in 0..count
            invariant
                self.open(front), self.used == old(self).used + _i, old(self).used + count <= N,
        {
            self.push(encode(word));
            word >>= 6;
            proof { assert(self.text().take(front.len() as int) =~= front); }
        }
    }

    /// `front` and some digits.
    pub(crate) open spec fn open(self, front: Seq<u8>) -> bool {
        &&& self.wf()
        &&& front.len() <= self.used
        &&& self.text().take(front.len() as int) == front
        &&& forall|i: int| front.len() <= i < self.used ==> digit(#[trigger] self.text()[i])
    }

    /// The zero behind the digits.
    #[inline(always)]
    pub(crate) fn close(&mut self, Ghost(front): Ghost<Seq<u8>>)
        requires old(self).open(front), old(self).used < N,
        ensures final(self).wf(), result(final(self).text(), front, old(self).used - front.len()),
    {
        self.push(0);
        proof { assert(self.text().take(front.len() as int) =~= front); }
    }
}

/// The string `*`, which is no hash: the answer to a key or a setting that is refused. The
/// method for all other settings gives `x` for one that begins with `*`, so that the answer
/// never is the setting.
#[verifier::external_body]
#[inline(always)]
pub(crate) fn failed(star: bool) -> (r: *mut u8)
    ensures r@.addr != 0,
{
    if star { c"x" } else { c"*" }.as_ptr().cast_mut().cast()
}

}
