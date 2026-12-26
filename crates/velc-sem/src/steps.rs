//! What the threads that use one semaphore do to it, as steps between states.
//!
//! The shipped code performs these steps and no others: the history in
//! `shared.rs` only grows by a `step`, and no atomic operation or futex call can
//! change the semaphore without it. `verification/liveness/sem.rs` proves from
//! the same `start` and `step` that a sleeping thread is never forgotten.
//! Nothing here is executed.
use vstd::prelude::*;

verus! {

/// The bit that says that a thread may sleep.
pub open spec fn mark() -> u32 { 0x80000000 }

pub open spec fn tokens(v: u32) -> nat { (v & 0x7fffffff) as nat }

/// A semaphore with everything that is still to happen because of it.
pub ghost struct Room {
    pub v: u32,
    /// Threads that sleep in the kernel.
    pub asleep: nat,
    /// Posts that still have to wake one thread, or all of them.
    pub one: nat,
    pub all: nat,
    /// Threads that a post woke and that did not look at the value since.
    pub awake: nat,
    pub posted: nat,
    pub taken: nat,
}

/// No token appears or gets lost, and if a thread sleeps although there are
/// tokens, somebody else will still act for each of them.
pub open spec fn sound(r: Room, initial: nat) -> bool {
    &&& tokens(r.v) + r.taken == initial + r.posted
    &&& r.asleep > 0 ==> r.all > 0 || (r.v >= mark() && tokens(r.v) <= r.one + r.awake)
}

/// What `sem_init` makes.
pub open spec fn start(r: Room, initial: nat) -> bool {
    tokens(r.v) == initial && r.v < mark()
        && r == (Room { v: r.v, asleep: 0, one: 0, all: 0, awake: 0, posted: 0, taken: 0 })
}

/// All states of a semaphore so far, each one step after the last.
pub open spec fn history(h: Seq<Room>, initial: nat) -> bool {
    &&& h.len() > 0
    &&& start(h[0], initial)
    &&& forall|i: int| 0 <= i < h.len() - 1 ==> step(#[trigger] h[i], h[i + 1])
}

pub open spec fn take_step(a: Room, b: Room, woken: bool) -> bool {
    &&& tokens(a.v) > 0
    &&& woken ==> a.awake > 0
    &&& b == Room { v: (a.v - 1) as u32, taken: a.taken + 1,
        awake: if woken { (a.awake - 1) as nat } else { a.awake }, ..a }
}

/// A woken thread finds no token.
pub open spec fn miss_step(a: Room, b: Room) -> bool {
    a.awake > 0 && tokens(a.v) == 0 && b == Room { awake: (a.awake - 1) as nat, ..a }
}

pub open spec fn post_step(a: Room, b: Room, wake: u32) -> bool {
    &&& tokens(b.v) == tokens(a.v) + 1
    &&& wake == 0 || wake == 1 || wake == 0x7fffffff
    &&& a.v >= mark() ==> wake != 0
    &&& a.v >= mark() && wake == 1 ==> b.v >= mark()
    &&& b == Room { v: b.v, posted: a.posted + 1, one: a.one + if wake == 1 { 1nat } else { 0 },
        all: a.all + if wake > 1 { 1nat } else { 0 }, ..a }
}

/// A thread that wants to sleep marks the empty semaphore.
pub open spec fn mark_step(a: Room, b: Room) -> bool {
    a.v == 0 && b == Room { v: mark(), ..a }
}

/// The kernel compares the word and adds the thread to the queue in one step.
pub open spec fn sleep_step(a: Room, b: Room) -> bool {
    a.v == mark() && b == Room { asleep: a.asleep + 1, ..a }
}

/// A sleeping thread leaves by itself: deadline, signal, cancellation.
pub open spec fn leave_step(a: Room, b: Room) -> bool {
    a.asleep > 0 && b == Room { asleep: (a.asleep - 1) as nat, ..a }
}

pub open spec fn wake_one_step(a: Room, b: Room) -> bool {
    &&& a.one > 0
    &&& b == if a.asleep > 0 {
        Room { one: (a.one - 1) as nat, asleep: (a.asleep - 1) as nat, awake: a.awake + 1, ..a }
    } else {
        Room { one: (a.one - 1) as nat, ..a }
    }
}

pub open spec fn wake_all_step(a: Room, b: Room) -> bool {
    a.all > 0 && b == Room { all: (a.all - 1) as nat, asleep: 0, awake: a.awake + a.asleep, ..a }
}

pub open spec fn step(a: Room, b: Room) -> bool {
    ||| a == b
    ||| take_step(a, b, false)
    ||| take_step(a, b, true)
    ||| miss_step(a, b)
    ||| exists|wake: u32| post_step(a, b, wake)
    ||| mark_step(a, b)
    ||| sleep_step(a, b)
    ||| leave_step(a, b)
    ||| wake_one_step(a, b)
    ||| wake_all_step(a, b)
}

pub proof fn step_is_sound(a: Room, b: Room, initial: nat)
    requires sound(a, initial), step(a, b),
    ensures sound(b, initial),
{
    let v = a.v;
    assert(v & 0x7fffffff > 0 ==> v >= 1
        && (v - 1) as u32 & 0x7fffffff == (v & 0x7fffffff) - 1
        && (v >= 0x80000000 ==> (v - 1) as u32 >= 0x80000000)) by (bit_vector);
    assert(0u32 & 0x7fffffff == 0 && 0x80000000u32 & 0x7fffffff == 0) by (bit_vector);
}

}
