//! What the threads that use one lock do to it, as steps between states.
//!
//! A lock here is free, owned, or owned with a mark that some thread may sleep.
//! A thread sleeps only while the mark is there, a release that removes the
//! mark wakes one thread, and a thread that was woken puts the mark back.
//!
//! The shipped code performs these steps and no others: the `History` in the
//! invariant (`shared.rs`) only grows by a `step`, and no atomic operation or
//! futex call can change the lock without it. `verification/liveness/lock.rs`
//! proves from the same `Model` that a sleeping thread is never forgotten.
//! Nothing here is executed.
use super::history::Model;
use vstd::prelude::*;

verus! {

#[inline(always)]
pub open spec fn free() -> int { 0 }
#[inline(always)]
pub open spec fn owned() -> int { 1 }
/// Owned, and some thread may sleep.
#[inline(always)]
pub open spec fn awaited() -> int { 2 }

pub ghost struct Room {
    pub v: int,
    /// Threads that sleep in the kernel.
    pub asleep: nat,
    /// Releases that still have to wake a thread.
    pub one: nat,
    /// Threads that were woken and did not try to get the lock since.
    pub awake: nat,
    pub held: nat,
    /// How often some thread got the lock.
    pub taken: nat,
}

impl Model for Room {
    /// A new lock.
    #[inline(always)]
    open spec fn start(self) -> bool {
        self == Room { v: free(), asleep: 0, one: 0, awake: 0, held: 0, taken: 0 }
    }
    #[inline(always)]
    open spec fn step(self, next: Self) -> bool { step(self, next) }
}

/// The lock has at most one owner, and a sleeping thread is announced in the
/// word, or somebody will still act for it.
#[inline(always)]
pub open spec fn sound(r: Room) -> bool {
    &&& r.held == if r.v == free() { 0nat } else { 1 }
    &&& r.v == free() || r.v == owned() || r.v == awaited()
    &&& r.asleep > 0 ==> r.v == awaited() || r.one + r.awake > 0
}

/// The first attempt.
#[inline(always)]
pub open spec fn take_step(a: Room, b: Room) -> bool {
    a.v == free() && b == Room { v: owned(), held: a.held + 1, taken: a.taken + 1, ..a }
}

/// A thread that is prepared to sleep, or that slept, leaves the mark: it gets
/// the free lock, or marks the owned one.
#[inline(always)]
pub open spec fn claim_step(a: Room, b: Room, woken: bool) -> bool {
    &&& woken ==> a.awake > 0
    &&& b == Room { v: awaited(), awake: if woken { (a.awake - 1) as nat } else { a.awake },
        held: a.held + if a.v == free() { 1nat } else { 0 },
        taken: a.taken + if a.v == free() { 1nat } else { 0 }, ..a }
}

#[inline(always)]
pub open spec fn release_step(a: Room, b: Room) -> bool {
    a.held > 0 && b == Room { v: free(), held: (a.held - 1) as nat,
        one: a.one + if a.v == awaited() { 1nat } else { 0 }, ..a }
}

/// The kernel compares the word and adds the thread to the queue in one step.
#[inline(always)]
pub open spec fn sleep_step(a: Room, b: Room, woken: bool) -> bool {
    &&& a.v == awaited()
    &&& woken ==> a.awake > 0
    &&& b == Room { asleep: a.asleep + 1, awake: if woken { (a.awake - 1) as nat } else { a.awake }, ..a }
}

/// A signal ends the sleep.
#[inline(always)]
pub open spec fn leave_step(a: Room, b: Room) -> bool {
    a.asleep > 0 && b == Room { asleep: (a.asleep - 1) as nat, ..a }
}

#[inline(always)]
pub open spec fn wake_step(a: Room, b: Room) -> bool {
    a.one > 0 && b == if a.asleep > 0 {
        Room { one: (a.one - 1) as nat, asleep: (a.asleep - 1) as nat, awake: a.awake + 1, ..a }
    } else {
        Room { one: (a.one - 1) as nat, ..a }
    }
}

#[inline(always)]
pub open spec fn step(a: Room, b: Room) -> bool {
    ||| a == b
    ||| take_step(a, b)
    ||| claim_step(a, b, false)
    ||| claim_step(a, b, true)
    ||| release_step(a, b)
    ||| sleep_step(a, b, false)
    ||| sleep_step(a, b, true)
    ||| leave_step(a, b)
    ||| wake_step(a, b)
}

#[inline(always)]
pub proof fn step_is_sound(a: Room, b: Room)
    requires sound(a), step(a, b),
    ensures sound(b),
{
}

/// One ticket per blocking acquire call; anonymous steps include try-acquire.
pub ghost struct Calls {
    pub lock: Room,
    pub issued: nat,
    pub admitted: Set<nat>,
}

#[inline(always)]
pub open spec fn pending(s: Calls, id: nat) -> bool {
    id < s.issued && !s.admitted.contains(id)
}

#[inline(always)]
pub open spec fn starts_call(a: Calls, b: Calls) -> bool {
    b == (Calls { issued: a.issued + 1, ..a })
}

#[inline(always)]
pub open spec fn admits_call(a: Calls, b: Calls, id: nat) -> bool {
    pending(a, id) && step(a.lock, b.lock) && b.lock.taken == a.lock.taken + 1
        && b == (Calls { lock: b.lock, admitted: a.admitted.insert(id), ..a })
}

impl Model for Calls {
    #[inline(always)]
    open spec fn start(self) -> bool {
        self.lock.start() && self.issued == 0 && self.admitted == Set::<nat>::empty()
    }

    #[inline(always)]
    open spec fn step(self, b: Self) -> bool {
        ||| step(self.lock, b.lock) && b == (Calls { lock: b.lock, ..self })
        ||| starts_call(self, b)
        ||| exists|id: nat| #[trigger] admits_call(self, b, id)
    }
}

}
