//! What a thread has seen of the words of an object, and the operations that say so.
//!
//! The atomic operations of `word.rs` promise nothing about a load. A proof that has to
//! conclude something from one, or from a plain store, needs more, in the terms of the
//! memory model of C11:
//!
//! - All writes to one word are in one order, its `log`.
//! - A thread that has seen a write never reads an older one of that word, and its own
//!   next write comes later. `Eyes` has, for each word, the last write that a thread
//!   has seen for certain. Its own writes are among them.
//! - What a thread has seen when it writes with a release, a thread has seen that
//!   reads this write with an acquire. A read-modify-write in between passes it
//!   on. `carries` is what the present value of a word passes on so.
//!
//! The steps of all threads on words of one proof are taken in one order, and so are the
//! steps of the kernel that compares a word before it puts a thread to sleep, or looks who
//! sleeps. The machine has such an order if each thread keeps to one rule: a write releases,
//! or it is an exchange with an acquire that finds a 0, while no other word is `adrift`. A
//! word is adrift after a load without an acquire, until the thread writes with a release.
//! What a thread knows of a value makes no difference: it may know it before the load is done.
//!
//! The 0 is for the kernel. The store of an exchange that does not release may be seen
//! after later steps of its thread, although its load is done before them. The kernel, which
//! only loads, could find the old value and put a thread to sleep that nobody wakes.
//! `kernel_wait` forbids waiting on 0 on such a word. The barrier phase explicitly opts in
//! to waiting on 0 only after proving `Permission.relaxed()` is empty: all phase writes release.
//!
//! So a write asks for `ready`, which the verifier has to prove. An exchange that fails says
//! nothing about the other threads, so it can be anywhere in the order.
//! `docs/weak-memory.md` says what this rests on.
//!
//! No operation promises that a load gives the latest value: another thread may have
//! written since. `Eyes` are of one thread: they are not `Send`, so what has them is
//! none of the invariants that threads share (`everywhere`), and no thread gets those of
//! another. Knowledge goes from thread to thread only by `carries`, so with a release
//! and an acquire of a word.
#![allow(dead_code)]
use super::proof::word::Permission;
#[cfg(verus_keep_ghost)]
pub use super::proof::word::{gets, gives};
#[cfg(verus_keep_ghost)]
use super::proof::{
    view::{Write, last},
    word::{changed, log, noted, unsigned},
};
use core::sync::atomic::{AtomicU32, Ordering, Ordering::*};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::resource::{Loc, map::GhostPointsTo};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Present;

verus! {

/// What one atomic operation read and wrote, and what the thread had seen before it.
/// `read` is there after an acquire and `publication` after a release.
#[cfg(verus_keep_ghost)]
pub ghost struct RmwReceipt { pub before: Eyes, pub read: Option<Write>, pub publication: Option<Write> }

#[cfg(verus_keep_ghost)]
#[inline(always)]
pub open spec fn rmw_receipt(eyes: Eyes, before: Permission, after: Permission, order: Ordering) -> RmwReceipt {
    RmwReceipt {
        before: eyes,
        read: if gets(order) { Some(last(before)) } else { None },
        publication: if gives(order) { Some(last(after)) } else { None },
    }
}

/// The markers are the reason that these do not go to another thread, and that `bare`
/// refuses what has them.
#[verifier::external_body]
pub tracked struct Eyes {
    no_copy: NoCopy,
    thread: core::marker::PhantomData<*mut ()>,
    mark: core::marker::PhantomPinned,
}

impl Eyes {
    /// The place in the `log` of this word. The first write has the number 0.
    #[inline(always)]
    pub uninterp spec fn sees(self, word: int) -> int;

    /// The thread read this word without an acquire and made no write with a release since, so
    /// a later write to another word may come first. Only what the thread did since it has
    /// these `Eyes` is in here.
    #[inline(always)]
    pub uninterp spec fn adrift(self, word: int) -> bool;

    /// The receipt of the last operation, if that is an `exchange` that succeeded or a
    /// `swap`. The others say nothing about it.
    #[inline(always)]
    pub uninterp spec fn receipt(self) -> RmwReceipt;
}

/// Only for a type whose values every thread may use. An invariant is one if its
/// content may go from thread to thread.
#[inline(always)]
pub proof fn everywhere<T: Sync>() {}

/// The same question for the content of an invariant that has raw pointers. These are
/// not `Send` either, but every type is `Unpin` that has no `Eyes` in it.
#[inline(always)]
pub proof fn bare<T: Unpin>() {}

/// Where the threads of the system are, by their number.
#[inline(always)]
pub uninterp spec fn threads() -> Loc;
/// The same threads once more, for the count of `vm.rs`: a thread can be there while it
/// is in the list of a condition.
#[inline(always)]
pub uninterp spec fn callers() -> Loc;

/// A thread in a call of this library. Only `comer` makes one; a handler
/// that interrupts a call and makes another one counts as one more thread. Linux has less than 2^22 threads.
#[cfg(verus_keep_ghost)]
pub type Present = GhostPointsTo<int, ()>;

#[cfg(verus_keep_ghost)]
#[inline(always)]
pub open spec fn present(p: Present) -> bool { p.id() == threads() && 0 < p.key() < 0x4000_0000 }

#[cfg(verus_keep_ghost)]
#[inline(always)]
pub open spec fn calls(p: Present) -> bool { p.id() == callers() && 0 < p.key() < 0x4000_0000 }

/// The right of one call of one thread to give back what the thread owns (`owner.rs` of
/// `velc-wait`). The marker is the reason that it does not go to another thread.
#[verifier::external_body]
pub tracked struct Hand { no_copy: NoCopy, thread: core::marker::PhantomData<*mut ()> }

impl Hand {
    /// The number of the thread, as Linux gives it.
    #[inline(always)]
    pub uninterp spec fn number(self) -> u32;
}

/// What a thread needs in a call that waits for no other thread on an object. The first is
/// at the count of `vm.rs` while the thread is there, the last in a `Look` while the thread
/// gives something back.
pub tracked struct Body { pub call: Option<Present>, pub eyes: Eyes, pub hand: Option<Hand> }

/// What a thread has when it comes from C.
pub tracked struct Comer { pub who: Present, pub body: Body }

#[inline(always)]
pub open spec fn fit(b: Body) -> bool { b.call is Some && calls(b.call->0) && moored(b.eyes) }
#[inline(always)]
pub open spec fn able(b: Body) -> bool { fit(b) && b.hand is Some }
#[inline(always)]
pub open spec fn came(c: Comer) -> bool { present(c.who) && able(c.body) }

/// The one source of `Present`, `Eyes` and `Hand`, for an entry from C.
///
/// Nothing is said about what the thread has seen. That no word is adrift is so because
/// every call ends like that: the functions that take `Eyes` say so.
///
/// # Safety
/// This runs in a call from C, and nothing of an earlier `Comer` of the thread is in use:
/// so once in a call, or again when the last one was used up.
#[verifier::external_body]
#[inline(always)]
#[allow(dead_code)]
pub unsafe fn comer() -> (r: Tracked<Comer>)
    ensures came(r@),
{
    Tracked::assume_new()
}

/// What a thread has seen of `word` once it got the present value with an acquire.
#[inline(always)]
pub uninterp spec fn carries(p: Permission, word: int) -> int;

#[inline(always)]
pub open spec fn wider(a: Eyes, b: Eyes) -> bool { forall|w: int| #[trigger] b.sees(w) >= a.sees(w) }

/// No word is adrift.
#[inline(always)]
pub open spec fn moored(e: Eyes) -> bool { forall|w: int| !#[trigger] e.adrift(w) }
/// None but this one. The steps on one word keep their order anyway.
#[inline(always)]
pub open spec fn moored_but(e: Eyes, word: int) -> bool { forall|w: int| #[trigger] e.adrift(w) ==> w == word }

/// The thread may write to this word, which had the value `from`, with this order. A release
/// comes after all that the thread did. The load of an exchange with an acquire comes after
/// its last release, and no thread sleeps while the word is 0, so nobody finds the
/// store late.
#[inline(always)]
pub open spec fn ready(e: Eyes, word: int, from: int, order: Ordering) -> bool {
    gives(order) || gets(order) && from == 0 && moored_but(e, word)
}

/// No word gets adrift.
#[inline(always)]
pub open spec fn no_looser(a: Eyes, b: Eyes) -> bool { forall|w: int| #[trigger] b.adrift(w) ==> a.adrift(w) }

/// Nothing gets lost by a read-modify-write.
#[inline(always)]
pub open spec fn richer(a: Permission, b: Permission) -> bool {
    forall|w: int| #[trigger] carries(b, w) >= carries(a, w)
}

/// What a read-modify-write with this order does to both. The thread has seen its own
/// write.
#[inline(always)]
pub open spec fn passes(a: Permission, b: Permission, before: Eyes, after: Eyes, order: Ordering) -> bool {
    &&& richer(a, b) && noted(a, b, order) && wider(before, after) && after.sees(a.id()) >= log(a).len()
    &&& gives(order) ==> forall|w: int| #[trigger] carries(b, w) >= before.sees(w)
    &&& gets(order) ==> forall|w: int| #[trigger] after.sees(w) >= carries(b, w)
    &&& forall|w: int| #[trigger] after.adrift(w) ==> !gives(order) && w != a.id() && before.adrift(w)
}

#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn exchange(a: &AtomicU32, from: u32, to: u32, order: Ordering, Tracked(p): Tracked<&mut Permission>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: Result<u32, u32>)
    requires old(p).id() == unsigned::id(a), ready(*old(eyes), unsigned::id(a), from as int, order),
    ensures
        final(p).id() == old(p).id(), wider(*old(eyes), *final(eyes)),
        r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int)
            && passes(*old(p), *final(p), *old(eyes), *final(eyes), order)
            && final(eyes).receipt() == rmw_receipt(*old(eyes), *old(p), *final(p), order),
        r is Err ==> *final(p) == *old(p) && r->Err_0 != from && no_looser(*old(eyes), *final(eyes)),
    opens_invariants none
    no_unwind
{
    a.compare_exchange(from, to, order, Relaxed)
}

/// This one may fail without a reason.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn exchange_weak(a: &AtomicU32, from: u32, to: u32, order: Ordering, Tracked(p): Tracked<&mut Permission>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: Result<u32, u32>)
    requires old(p).id() == unsigned::id(a), ready(*old(eyes), unsigned::id(a), from as int, order),
    ensures
        final(p).id() == old(p).id(), wider(*old(eyes), *final(eyes)),
        r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int)
            && passes(*old(p), *final(p), *old(eyes), *final(eyes), order),
        r is Err ==> *final(p) == *old(p) && no_looser(*old(eyes), *final(eyes)),
    opens_invariants none
    no_unwind
{
    a.compare_exchange_weak(from, to, order, Relaxed)
}

#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn swap(a: &AtomicU32, new: u32, order: Ordering, Tracked(p): Tracked<&mut Permission>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires old(p).id() == unsigned::id(a), gives(order),
    ensures
        final(p).id() == old(p).id(), r == old(p).value(), changed(*old(p), *final(p), new as int),
        passes(*old(p), *final(p), *old(eyes), *final(eyes), order),
        final(eyes).receipt() == rmw_receipt(*old(eyes), *old(p), *final(p), order),
    opens_invariants none
    no_unwind
{
    a.swap(new, order)
}

/// One more.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn add_one(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires old(p).id() == unsigned::id(a), old(p).value() < u32::MAX,
    ensures
        final(p).id() == old(p).id(), changed(*old(p), *final(p), old(p).value() + 1),
        passes(*old(p), *final(p), *old(eyes), *final(eyes), SeqCst),
    opens_invariants none
    no_unwind
{
    a.fetch_add(1, SeqCst);
}

/// One less. The result is what was there.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn subtract_one(a: &AtomicU32, order: Ordering, Tracked(p): Tracked<&mut Permission>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires old(p).id() == unsigned::id(a), old(p).value() > 0, gives(order),
    ensures
        r == old(p).value(), final(p).id() == old(p).id(), changed(*old(p), *final(p), r - 1),
        passes(*old(p), *final(p), *old(eyes), *final(eyes), order),
    opens_invariants none
    no_unwind
{
    a.fetch_sub(1, order)
}

/// The value, by a change to the same one: in the one order of the changes nothing is
/// between, and the thread gets and gives as with any other change.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn latest(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires old(p).id() == unsigned::id(a),
    ensures
        r == old(p).value(), final(p).id() == old(p).id(), changed(*old(p), *final(p), r as int),
        passes(*old(p), *final(p), *old(eyes), *final(eyes), SeqCst),
    opens_invariants none
    no_unwind
{
    a.fetch_add(0, SeqCst)
}

/// Some value that is not older than what the thread has seen, and its place in the
/// log. If it is the present one, an acquire gets what that passes on.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn read(a: &AtomicU32, order: Ordering, Tracked(p): Tracked<&Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: (u32, Ghost<int>))
    requires p.id() == unsigned::id(a), order is Relaxed || gets(order) && !(order is AcqRel),
    ensures
        old(eyes).sees(p.id()) <= r.1@ < log(*p).len(), 0 <= r.1@, r.0 == log(*p)[r.1@],
        wider(*old(eyes), *final(eyes)), final(eyes).sees(p.id()) >= r.1@,
        gets(order) && r.1@ == log(*p).len() - 1 ==> forall|w: int| #[trigger] final(eyes).sees(w) >= carries(*p, w),
        forall|w: int| #[trigger] final(eyes).adrift(w) ==>
            old(eyes).adrift(w) || w == p.id() && order is Relaxed,
    opens_invariants none
    no_unwind
{
    (a.load(order), Ghost::assume_new())
}

/// The thread has seen the last write. That its own is the next one is so in an order of
/// the steps of all threads that has the writes to each word in their order. There is one
/// if all threads keep to `ready`, and only then: that the thread has seen the last write
/// is proved for such an order and no reason for it. It has to release: an acquire of
/// the same word would not make up for a relaxed one.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub fn write(a: &AtomicU32, new: u32, order: Ordering, Tracked(p): Tracked<&mut Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires
        old(p).id() == unsigned::id(a), old(eyes).sees(old(p).id()) >= log(*old(p)).len() - 1,
        order is Release,
    ensures
        final(p).id() == old(p).id(), changed(*old(p), *final(p), new as int),
        noted(*old(p), *final(p), order),
        wider(*old(eyes), *final(eyes)), final(eyes).sees(old(p).id()) >= log(*old(p)).len(),
        moored(*final(eyes)),
    opens_invariants none
    no_unwind
{
    a.store(new, order);
}

}
