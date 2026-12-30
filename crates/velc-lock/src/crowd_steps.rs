//! What threads do to a lock whose release wakes everybody, as steps between
//! states: a reader-writer lock, or the control of `pthread_once`.
//!
//! The shipped code performs these steps and no others: the `History` in the
//! invariant (`crowd.rs`) only grows by a `crowd_step`.
//! `verification/liveness/crowd.rs` proves from the same `Model` that a sleeping
//! thread is never forgotten. Nothing here is executed.
use super::history::*;
use vstd::prelude::*;

verus! {

/// What a value of the word says.
pub ghost struct Meaning {
    /// The threads that share the lock, and those that have it alone.
    pub held: nat,
    pub sole: nat,
    /// Some thread may sleep.
    pub mark: bool,
    /// Nobody gets it any more, because the work is done.
    pub done: bool,
}

/// The once control is 0 (idle), 1 (running), 3 (running with waiters), or 2 (done).
#[inline(always)]
pub open spec fn once_meaning() -> spec_fn(int) -> Meaning {
    |v: int| Meaning { held: 0, sole: if v == 1 || v == 3 { 1 } else { 0 }, mark: v == 3, done: v == 2 }
}

/// The reader-writer lock marks sleepers in the high bit.
#[inline(always)]
pub open spec fn rw_meaning() -> spec_fn(int) -> Meaning {
    |v: int| {
        let n = if v >= 0x8000_0000 { v - 0x8000_0000 } else { v };
        Meaning {
            held: if n == 0x7fff_ffff { 0 } else { n as nat },
            sole: if n == 0x7fff_ffff { 1 } else { 0 },
            mark: v >= 0x8000_0000,
            done: false,
        }
    }
}

#[inline(always)]
pub open spec fn has_owner(m: Meaning) -> bool { m.held > 0 || m.sole > 0 }

pub ghost struct Crowd {
    pub now: Meaning,
    /// Threads that sleep in the kernel.
    pub asleep: nat,
    /// Wakeups of all threads that are still owed.
    pub all: nat,
}

#[inline(always)]
pub open spec fn word_state(view: spec_fn(int) -> Meaning, m: Meaning) -> bool {
    exists|v: int| #[trigger] view(v) == m
}

/// A history of this client uses only meanings of that client's word.
#[inline(always)]
pub open spec fn word_history(view: spec_fn(int) -> Meaning, h: Seq<Crowd>) -> bool {
    forall|i: int| 0 <= i < h.len() ==> word_state(view, (#[trigger] h[i]).now)
}

#[inline(always)]
pub open spec fn unused() -> Meaning { Meaning { held: 0, sole: 0, mark: false, done: false } }

impl Model for Crowd {
    /// A new lock.
    #[inline(always)]
    open spec fn start(self) -> bool { self == Crowd { now: unused(), asleep: 0, all: 0 } }
    #[inline(always)]
    open spec fn step(self, next: Self) -> bool { crowd_step(self, next) }
}

/// Nobody shares the lock with a thread that has it alone, a mark has an owner
/// who will remove it, and a sleeping thread is announced in the word or about
/// to be woken.
#[inline(always)]
pub open spec fn calm(r: Crowd) -> bool {
    &&& r.now.sole <= 1
    &&& r.now.sole == 1 ==> r.now.held == 0
    &&& r.now.mark ==> has_owner(r.now)
    &&& r.now.done ==> !has_owner(r.now)
    &&& r.asleep > 0 ==> r.now.mark || r.all > 0
}

/// A thread gets its part, a shared one or the whole lock.
#[inline(always)]
pub open spec fn enter_step(a: Crowd, b: Crowd, alone: bool) -> bool {
    &&& !a.now.done && a.now.sole == 0
    &&& alone ==> a.now.held == 0
    &&& b == Crowd { now: if alone { Meaning { sole: 1, ..a.now } } else { Meaning { held: a.now.held + 1, ..a.now } }, ..a }
}

/// A thread gives its part back. The last one removes the mark and then owes a
/// wakeup of all. `done` says that nobody needs the lock again.
#[inline(always)]
pub open spec fn leave_step(a: Crowd, b: Crowd, alone: bool, done: bool) -> bool {
    let left = if alone { 0nat } else { (a.now.held - 1) as nat };
    let mark = a.now.mark && left > 0;
    &&& if alone { a.now.sole == 1 } else { a.now.held > 0 }
    &&& done ==> alone
    &&& b == Crowd { now: Meaning { held: left, sole: 0, mark, done }, all: a.all + if a.now.mark && !mark { 1nat } else { 0 }, ..a }
}

/// A thread that is going to sleep announces it to the owners.
#[inline(always)]
pub open spec fn announce_step(a: Crowd, b: Crowd) -> bool {
    has_owner(a.now) && b == Crowd { now: Meaning { mark: true, ..a.now }, ..a }
}

/// The kernel compares the word and adds the thread to the queue in one step.
#[inline(always)]
pub open spec fn crowd_sleep_step(a: Crowd, b: Crowd) -> bool {
    a.now.mark && b == Crowd { asleep: a.asleep + 1, ..a }
}

/// A deadline or a signal ends the sleep.
#[inline(always)]
pub open spec fn crowd_leave_step(a: Crowd, b: Crowd) -> bool {
    a.asleep > 0 && b == Crowd { asleep: (a.asleep - 1) as nat, ..a }
}

#[inline(always)]
pub open spec fn crowd_wake_step(a: Crowd, b: Crowd) -> bool {
    a.all > 0 && b == Crowd { all: (a.all - 1) as nat, asleep: 0, ..a }
}

/// A wakeup of all that nobody owes. It changes nothing for the lock.
#[inline(always)]
pub open spec fn crowd_stir_step(a: Crowd, b: Crowd) -> bool { b == Crowd { asleep: 0, ..a } }

#[inline(always)]
pub open spec fn crowd_step(a: Crowd, b: Crowd) -> bool {
    ||| a == b
    ||| enter_step(a, b, false)
    ||| enter_step(a, b, true)
    ||| leave_step(a, b, false, false)
    ||| leave_step(a, b, true, false)
    ||| leave_step(a, b, true, true)
    ||| announce_step(a, b)
    ||| crowd_sleep_step(a, b)
    ||| crowd_leave_step(a, b)
    ||| crowd_wake_step(a, b)
    ||| crowd_stir_step(a, b)
}

#[inline(always)]
pub proof fn crowd_stays_calm(a: Crowd, b: Crowd)
    requires calm(a), crowd_step(a, b),
    ensures calm(b),
{
}

/// Work that was done once stays done, and nobody begins it again.
#[inline(always)]
pub proof fn done_for_ever(h: Seq<Crowd>, i: int, j: int)
    requires history(h), 0 <= i <= j < h.len(), h[i].now.done, calm(h[i]),
    ensures h[j].now.done, h[j].now.sole == 0, calm(h[j]),
    decreases j - i,
{
    if i < j {
        done_for_ever(h, i, j - 1);
        assert(h[j - 1].step(h[j - 1 + 1]));
        crowd_stays_calm(h[j - 1], h[j]);
    }
}

}
