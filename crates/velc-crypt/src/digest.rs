//! What the methods with a digest have in common, included by path in their units.
use crate::caller::at;
use crate::common::Line;
use vstd::prelude::*;

verus! {

impl<const N: usize> Line<N> {
    /// Four digits for each three bytes of the digest.
    #[inline(always)]
    pub(crate) fn groups(&mut self, md: &[u8], places: &[[usize; 3]], Ghost(front): Ghost<Seq<u8>>)
        requires
            old(self).open(front), old(self).used + 4 * places.len() <= N,
            forall|i: int, k: int| 0 <= i < places.len() && 0 <= k < 3 ==> #[trigger] places@[i]@[k] < md.len(),
        ensures final(self).open(front), final(self).used == old(self).used + 4 * places.len(),
    {
        let mut i = 0;
        while i < places.len()
            invariant
                i <= places.len(), self.open(front), self.used == old(self).used + 4 * i,
                old(self).used + 4 * places.len() <= N,
                forall|i: int, k: int| 0 <= i < places.len() && 0 <= k < 3 ==> #[trigger] places@[i]@[k] < md.len(),
            decreases places.len() - i,
        {
            let [a, b, c] = places[i];
            let word = ((*at(md, a) as u32) << 16) | ((*at(md, b) as u32) << 8) | *at(md, c) as u32;
            self.digits(word, 4, Ghost(front));
            i += 1;
        }
    }
}

/// The bytes `from` to `to` become zero.
#[inline(always)]
pub(crate) fn clear<const N: usize>(buf: &mut [u8; N], from: usize, to: usize)
    requires from <= to <= N,
    ensures forall|i: int| 0 <= i < N ==> #[trigger] final(buf)@[i] == if from <= i < to { 0 } else { old(buf)@[i] },
{
    let mut i = from;
    while i < to
        invariant
            from <= i <= to <= N,
            forall|j: int| 0 <= j < N ==> #[trigger] buf@[j] == if from <= j < i { 0 } else { old(buf)@[j] },
        decreases to - i,
    {
        buf[i] = 0;
        i += 1;
    }
}

}
