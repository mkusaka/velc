//! What a thread has seen of the words of a mutex, and the operations that say so.
//!
//! The atomic operations of `velc-lock/src/word.rs` promise nothing about a load. The
//! owner of a mutex has to conclude something from one, so more is said here, in
//! the terms of the memory model of C11:
//!
//! - All writes to one word are in one order, its `log`.
//! - A thread that has seen a write never reads an older one of that word. `Eyes`
//!   has, for each word, the last write that a thread has seen for certain.
//! - What a thread has seen when it writes with a release, a thread has seen that
//!   reads this write with an acquire. A read-modify-write in between passes it
//!   on. `carries` is what the present value of a word passes on so.
//!
//! No operation promises that a load gives the latest value: another thread may have
//! written since. `Eyes` belong to one call of one thread. They must not be in an
//! invariant, because another thread would get them without an acquire.
#![allow(dead_code)]
use super::proof::word::Permission;
#[cfg(verus_keep_ghost)]
use super::proof::word::{changed, unsigned};
use core::sync::atomic::{AtomicU32, Ordering, Ordering::*};
use vstd::prelude::*;

verus! {

#[verifier::external_body]
pub(super) tracked struct Eyes { no_copy: NoCopy }

impl Eyes {
    /// The place in the `log` of this word. The first write has the number 0.
    pub uninterp spec fn sees(self, word: int) -> int;
}

/// All values that were written to the word, in their order.
pub uninterp spec fn log(p: Permission) -> Seq<int>;

/// What a thread has seen of `word` once it got the present value with an acquire.
pub uninterp spec fn carries(p: Permission, word: int) -> int;

pub open spec fn wider(a: Eyes, b: Eyes) -> bool { forall|w: int| #[trigger] b.sees(w) >= a.sees(w) }

/// Nothing gets lost by a read-modify-write.
pub open spec fn richer(a: Permission, b: Permission) -> bool {
    forall|w: int| #[trigger] carries(b, w) >= carries(a, w)
}

pub open spec fn gives(order: Ordering) -> bool { order is Release || order is AcqRel || order is SeqCst }
pub open spec fn gets(order: Ordering) -> bool { order is Acquire || order is AcqRel || order is SeqCst }

/// What a read-modify-write with this order does to both.
pub open spec fn passes(a: Permission, b: Permission, before: Eyes, after: Eyes, order: Ordering) -> bool {
    &&& richer(a, b) && wider(before, after)
    &&& gives(order) ==> forall|w: int| #[trigger] carries(b, w) >= before.sees(w)
    &&& gets(order) ==> forall|w: int| #[trigger] after.sees(w) >= carries(b, w)
}

#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub(super) fn exchange(a: &AtomicU32, from: u32, to: u32, order: Ordering, Tracked(p): Tracked<&mut Permission>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: Result<u32, u32>)
    requires old(p).id() == unsigned::id(a),
    ensures
        final(p).id() == old(p).id(), wider(*old(eyes), *final(eyes)),
        r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int)
            && passes(*old(p), *final(p), *old(eyes), *final(eyes), order),
        r is Err ==> *final(p) == *old(p) && r->Err_0 != from,
    opens_invariants none
    no_unwind
{
    a.compare_exchange(from, to, order, Relaxed)
}

#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub(super) fn swap(a: &AtomicU32, new: u32, order: Ordering, Tracked(p): Tracked<&mut Permission>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires old(p).id() == unsigned::id(a),
    ensures
        final(p).id() == old(p).id(), r == old(p).value(), changed(*old(p), *final(p), new as int),
        passes(*old(p), *final(p), *old(eyes), *final(eyes), order),
    opens_invariants none
    no_unwind
{
    a.swap(new, order)
}

/// One more. The thread has seen its own write.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub(super) fn add_one(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires old(p).id() == unsigned::id(a), old(p).value() < u32::MAX,
    ensures
        final(p).id() == old(p).id(), changed(*old(p), *final(p), old(p).value() + 1),
        log(*final(p)) == log(*old(p)).push(old(p).value() + 1),
        wider(*old(eyes), *final(eyes)), final(eyes).sees(old(p).id()) >= log(*old(p)).len(),
    opens_invariants none
    no_unwind
{
    a.fetch_add(1, SeqCst);
}

#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub(super) fn subtract_one(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>)
    requires old(p).id() == unsigned::id(a), old(p).value() > 0,
    ensures
        final(p).id() == old(p).id(), final(p).value() == old(p).value() - 1,
        log(*final(p)) == log(*old(p)).push(old(p).value() - 1),
    opens_invariants none
    no_unwind
{
    a.fetch_sub(1, SeqCst);
}

/// Some value that is not older than what the thread has seen.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub(super) fn read_count(a: &AtomicU32, Tracked(p): Tracked<&Permission>, Tracked(eyes): Tracked<&Eyes>) -> (r: u32)
    requires p.id() == unsigned::id(a),
    ensures exists|j: int| eyes.sees(p.id()) <= j < log(*p).len() && 0 <= j && r == #[trigger] log(*p)[j],
    opens_invariants none
    no_unwind
{
    a.load(SeqCst)
}

}
