//! What a thread knows of a mutex from its word, and how far it is with giving it back.
//!
//! The word of a mutex that is robust or inherits priorities, or that is recursive or checks
//! errors, has the number of its owner. A thread that finds its own number there is the
//! owner, and stays it until it gives the mutex back itself. `Look` is the evidence: it comes
//! from a load by this thread, says what the load found, and is used up with the
//! mutex. A call has one `Hand` and so one `Look` at a time, and gets its `Hand` back only
//! if it began nothing that it did not end. Nobody but this file can make or change a `Look`.
#[cfg(verus_keep_ghost)]
use super::proof::word::unsigned;
use super::{Mutex, seen::Hand, tid};
use core::sync::atomic::{Ordering, Ordering::*};
use vstd::prelude::*;

verus! {

/// How far the thread is.
#[allow(dead_code)] // Only the proof uses it.
pub(super) ghost enum Stage {
    Looked,
    /// It is out of the list of the thread, and the pending one for Linux.
    Announced,
    /// It is out of the list, and is given back in the way of a mutex that is not robust.
    Out,
    Given,
}

#[allow(dead_code)] // As above.
pub(super) ghost struct Found {
    /// The word that the thread looked at, and what it found there.
    pub word: int,
    pub old: u32,
    /// The mappings of other processes have it too.
    pub shared: bool,
    /// How often the owner locked it again, if the thread has asked.
    pub depth: Option<u32>,
    pub stage: Stage,
    /// The next owner finds that nobody can get the mutex any more.
    pub marked: bool,
    pub woke: bool,
}

#[allow(dead_code)] // As above.
pub(super) tracked struct Look { hand: Hand, ghost found: Found }

impl Look {
    pub(super) closed spec fn found(self) -> Found { self.found }
    /// The number of the thread.
    pub(super) closed spec fn me(self) -> u32 { self.hand.number() }

    /// The thread is done with the mutex.
    pub(super) proof fn rest(tracked self) -> (tracked hand: Hand)
        requires !(self.found().stage is Announced),
        ensures hand.number() == self.me(),
    {
        self.hand
    }
}

/// Only the stage and the like of it changed.
pub(super) open spec fn became(a: Look, b: Look, now: Found) -> bool { b.me() == a.me() && b.found() == now }

pub(super) open spec fn about(l: Look, m: &Mutex) -> bool {
    l.found().word == unsigned::id(&m.held) && l.found().shared == (m.kind & 128 != 0)
}

/// The thread is the owner.
pub(super) open spec fn owns(l: Look, m: &Mutex) -> bool { about(l, m) && l.found().old & 0x3fff_ffff == l.me() }

/// It gave back each lock of a recursive mutex but the first.
pub(super) open spec fn may_go(l: Look, m: &Mutex) -> bool {
    owns(l, m) && l.found().stage is Looked && (m.kind & 3 == 1 ==> l.found().depth == Some(0u32))
}

/// The word that a robust mutex gets from its owner: free, or free for ever if the
/// owner did not repair the state that a dead one had left.
pub(super) open spec fn left_word(old: u32) -> u32 { if old & 0x4000_0000u32 != 0 { 0x7fff_ffffu32 } else { 0 } }

#[verifier::external_body]
#[inline(always)]
pub(super) fn look(m: &Mutex, order: Ordering, Tracked(hand): Tracked<Hand>) -> (r: (u32, Tracked<Look>))
    requires order is Relaxed || order is Acquire || order is SeqCst,
    ensures
        r.1@.me() == hand.number(),
        r.1@.found() == (Found {
            word: unsigned::id(&m.held), old: r.0, shared: m.kind & 128 != 0, depth: None, stage: Stage::Looked, marked: false, woke: false,
        }),
{
    (m.held.load(order), Tracked::assume_new())
}

/// The number of this thread, which is that of the `Look`: one never goes to another
/// thread. Linux gives no more than 2^22.
#[verifier::external_body]
#[inline(always)]
pub(super) fn me(Tracked(l): Tracked<&Look>) -> (r: u32)
    ensures r == l.me(), 0 < r < 0x4000_0000,
{
    tid()
}

/// How often the owner locked a recursive mutex again. Only the owner changes that.
#[verifier::external_body]
#[inline(always)]
pub(super) fn depth(m: &Mutex, order: Ordering, Tracked(l): Tracked<&mut Look>) -> (r: u32)
    requires owns(*old(l), m), order is Relaxed || order is Acquire || order is SeqCst,
    ensures became(*old(l), *final(l), Found { depth: Some(r), ..old(l).found() }),
{
    m.recurse.load(order)
}

/// The word that the owner of a robust mutex leaves. The result is what was there.
#[inline(always)]
pub(super) fn give(m: &Mutex, new: u32, Tracked(l): Tracked<&mut Look>) -> u32
    requires about(*old(l), m), old(l).found().stage is Announced, new == left_word(old(l).found().old),
    ensures became(*old(l), *final(l), Found { stage: Stage::Given, ..old(l).found() }),
{
    let was = m.held.swap(new, SeqCst);
    proof { l.found.stage = Stage::Given; }
    was
}

/// The same without a system call, if no thread waits and the word is as it was found.
#[inline(always)]
pub(super) fn leave_free(m: &Mutex, from: u32, new: u32, Tracked(l): Tracked<&mut Look>) -> (r: bool)
    requires
        about(*old(l), m), old(l).found().stage is Announced, from == old(l).found().old, from < 0x8000_0000, new == left_word(from),
    ensures
        became(*old(l), *final(l), Found { stage: if r { Stage::Given } else { Stage::Announced }, ..old(l).found() }),
{
    let done = m.held.compare_exchange(from, new, SeqCst, SeqCst).is_ok();
    proof { if done { l.found.stage = Stage::Given; } }
    done
}

/// The same for a mutex that inherits priorities and is not robust.
#[inline(always)]
pub(super) fn leave_plain(m: &Mutex, from: u32, Tracked(l): Tracked<&mut Look>) -> (r: bool)
    requires owns(*old(l), m), old(l).found().stage is Out, from == old(l).me(), m.kind & 4 == 0,
    ensures became(*old(l), *final(l), Found { stage: if r { Stage::Given } else { Stage::Out }, ..old(l).found() }),
{
    let done = m.held.compare_exchange(from, 0, Release, Relaxed).is_ok();
    proof { if done { l.found.stage = Stage::Given; } }
    done
}

/// Nobody can get the mutex any more.
#[inline(always)]
pub(super) fn spoil(m: &Mutex, Tracked(l): Tracked<&mut Look>)
    requires about(*old(l), m), old(l).found().stage is Announced,
    ensures became(*old(l), *final(l), Found { marked: true, ..old(l).found() }),
{
    m.waiters.store(u32::MAX, SeqCst);
    proof { l.found.marked = true; }
}

}
