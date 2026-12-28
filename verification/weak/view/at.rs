//! A right that only a thread can use that has seen what its last user did.
use super::seen::{Eyes, wider};
use vstd::prelude::*;

verus! {

/// A word that no program has, written now by this thread. Who has seen that write comes
/// after all that the thread did before.
/// C11 5.1.2.4: "happens before" of steps of one thread, and by a release and an acquire.
/// A wrong version, with a mark that a relaxed order passes on, is refuted by "message
/// passing" of `litmus.py`, in C11 and on AArch64.
#[verifier::external_body]
proof fn mark(tracked eyes: &mut Eyes) -> (stamp: int)
    ensures wider(*old(eyes), *final(eyes)), final(eyes).sees(stamp) >= 1, forall|w: int| final(eyes).adrift(w) == old(eyes).adrift(w),
{ unimplemented!() }

/// A right, and the mark of the last thread that used it.
pub tracked struct At<T> { right: T, ghost stamp: int }

impl<T> At<T> {
    pub closed spec fn stamp(self) -> int { self.stamp }
    pub closed spec fn right(self) -> T { self.right }

    pub proof fn new(tracked right: T, tracked eyes: &mut Eyes) -> (tracked out: Self)
        ensures
            out.right() == right, wider(*old(eyes), *final(eyes)), final(eyes).sees(out.stamp()) >= 1,
            forall|w: int| final(eyes).adrift(w) == old(eyes).adrift(w),
    {
        let stamp = mark(eyes);
        At { right, stamp }
    }

    pub proof fn open(tracked self, tracked eyes: &Eyes) -> (tracked out: T)
        requires eyes.sees(self.stamp()) >= 1,
        ensures out == self.right(),
    {
        self.right
    }
}

}
