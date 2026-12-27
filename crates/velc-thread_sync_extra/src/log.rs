//! Words of a barrier whose values depend on earlier ones, and operations that say
//! so, in the terms of the memory model of C11. All writes to one word are in one
//! order, its `log`. A load may give an old value, but a thread that has seen a write
//! never reads an older one of that word: `Seen` says how far that is.
#![allow(dead_code)]
use super::proof::word::Permission;
#[cfg(verus_keep_ghost)]
use super::proof::word::{changed, unsigned};
use core::sync::atomic::{AtomicU32, Ordering, Ordering::*};
use vstd::prelude::*;

verus! {

/// All values that were written to the word, in their order.
pub uninterp spec fn log(p: Permission) -> Seq<int>;

/// Whoever has this has seen a place in the log of a word, and maybe later ones.
#[verifier::external_body]
pub tracked struct Seen { no_copy: NoCopy }

impl Seen {
    pub uninterp spec fn word(self) -> int;
    pub uninterp spec fn place(self) -> int;
}

/// Some value that is not older than what the thread has seen.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn read(a: &AtomicU32, order: Ordering, Tracked(p): Tracked<&Permission>, Tracked(seen): Tracked<&Seen>)
    -> (r: (u32, Tracked<Seen>))
    requires p.id() == unsigned::id(a), seen.word() == p.id(), order is Relaxed || order is Acquire,
    ensures
        r.1@.word() == p.id(), seen.place() <= r.1@.place() < log(*p).len(), r.0 == log(*p)[r.1@.place()],
    opens_invariants none
    no_unwind
{
    (a.load(order), Tracked::assume_new())
}

/// The thread has seen all writes, and nobody else writes now. So this one is the
/// next.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn write(a: &AtomicU32, new: u32, order: Ordering, Tracked(p): Tracked<&mut Permission>, Tracked(seen): Tracked<&mut Seen>)
    requires
        old(p).id() == unsigned::id(a), old(seen).word() == old(p).id(), old(seen).place() == log(*old(p)).len() - 1,
        order is Relaxed || order is Release,
    ensures
        final(p).id() == old(p).id(), changed(*old(p), *final(p), new as int), log(*final(p)) == log(*old(p)).push(new as int),
        final(seen).word() == old(seen).word(), final(seen).place() == log(*old(p)).len(),
    opens_invariants none
    no_unwind
{
    a.store(new, order);
}

/// One less. The result is what was there.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn subtract(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>) -> (r: u32)
    requires old(p).id() == unsigned::id(a), old(p).value() > 0,
    ensures
        r == old(p).value(), final(p).id() == old(p).id(), changed(*old(p), *final(p), r - 1),
        log(*final(p)) == log(*old(p)).push(r - 1),
    opens_invariants none
    no_unwind
{
    a.fetch_sub(1, AcqRel)
}

}
