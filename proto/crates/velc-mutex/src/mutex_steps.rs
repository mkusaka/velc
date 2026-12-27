//! What the threads that use one normal mutex do to it, as steps between
//! states.
//!
//! The shipped code performs these steps and no others: the `History` in the
//! invariant (`mutex_state.rs`) only grows by a `step`. `verification/liveness/mutex.rs`
//! proves from the same `Model` that a sleeping thread is never forgotten.
//! Nothing here is executed.
//!
//! Two words take part. `held` names the owner and has a mark if a thread is
//! about to sleep. `waiters` counts the threads that sleep or are about to. A
//! woken thread takes the mutex without the mark although others may sleep on,
//! so the owner has to look at the count before it releases the mutex, and the
//! release wakes a thread if either word asks for it.
//!
//! The count that the owner reads may be old: threads may have counted themselves
//! since. What holds is that a thread that sleeps left the mark, or is in every
//! count that the owner can read. A thread that sleeps counted itself before it
//! marked `held` with a release exchange. If that mark is still there, the swap of
//! the owner sees it. Otherwise a swap removed it, and the exchange by which the
//! owner got the mutex reads that swap or a later one: only exchanges changed the
//! word since the mark, so they belong to its release sequence, and the owner's
//! acquire makes the count visible to its later read. `mutex_state.rs` proves this
//! from the operations of `seen.rs`, and `verification/orders.py` searches the
//! executions of few threads for a counterexample.
use velc_lock::proof::history::Model;
use vstd::prelude::*;

verus! {

pub ghost struct Mutex {
    pub owned: bool,
    pub mark: bool,
    /// The threads that are counted: in the kernel, and on their way there or back.
    pub asleep: nat,
    pub up: nat,
    /// The owner read the count 0 and will not wake a thread for it.
    pub sure: bool,
    /// Releases that still have to wake a thread.
    pub one: nat,
    /// Threads that were woken and did not look at the mutex since.
    pub awake: nat,
    /// How often some thread got the mutex.
    pub taken: nat,
}

impl Model for Mutex {
    /// A new mutex.
    #[inline(always)]
    open spec fn start(self) -> bool {
        self == Mutex { owned: false, mark: false, asleep: 0, up: 0, sure: false, one: 0, awake: 0, taken: 0 }
    }
    #[inline(always)]
    open spec fn step(self, next: Self) -> bool { step(self, next) }
}

#[inline(always)]
pub open spec fn sound(m: Mutex) -> bool {
    &&& m.mark ==> m.owned
    &&& m.sure ==> m.owned
    &&& m.asleep > 0 ==> m.mark || m.one + m.awake > 0 || (m.owned && !m.sure)
}

#[inline(always)]
pub open spec fn minus(n: nat, woken: bool) -> nat { if woken { (n - 1) as nat } else { n } }

#[inline(always)]
pub open spec fn take_step(a: Mutex, b: Mutex, woken: bool) -> bool {
    &&& !a.owned
    &&& woken ==> a.awake > 0
    &&& b == Mutex { owned: true, mark: false, sure: false, awake: minus(a.awake, woken), taken: a.taken + 1, ..a }
}

#[inline(always)]
pub open spec fn mark_step(a: Mutex, b: Mutex, woken: bool) -> bool {
    &&& a.owned
    &&& woken ==> a.awake > 0
    &&& b == Mutex { mark: true, awake: minus(a.awake, woken), ..a }
}

#[inline(always)]
pub open spec fn count_step(a: Mutex, b: Mutex) -> bool { b == Mutex { up: a.up + 1, ..a } }

#[inline(always)]
pub open spec fn uncount_step(a: Mutex, b: Mutex) -> bool {
    a.up > 0 && b == Mutex { up: (a.up - 1) as nat, ..a }
}

/// The owner reads that nobody is counted. Whoever sleeps then left the mark.
#[inline(always)]
pub open spec fn sure_step(a: Mutex, b: Mutex) -> bool {
    a.owned && (a.asleep > 0 ==> a.mark) && b == Mutex { sure: true, ..a }
}

#[inline(always)]
pub open spec fn release_step(a: Mutex, b: Mutex) -> bool {
    a.owned && b == Mutex { owned: false, mark: false, sure: false,
        one: a.one + if a.mark || !a.sure { 1nat } else { 0 }, ..a }
}

/// The kernel compares the word and adds the thread to the queue in one step.
#[inline(always)]
pub open spec fn sleep_step(a: Mutex, b: Mutex) -> bool {
    a.mark && a.up > 0 && b == Mutex { asleep: a.asleep + 1, up: (a.up - 1) as nat, ..a }
}

/// A deadline or a signal ends the sleep.
#[inline(always)]
pub open spec fn leave_step(a: Mutex, b: Mutex) -> bool {
    a.asleep > 0 && b == Mutex { asleep: (a.asleep - 1) as nat, up: a.up + 1, ..a }
}

#[inline(always)]
pub open spec fn wake_step(a: Mutex, b: Mutex) -> bool {
    a.one > 0 && b == if a.asleep > 0 {
        Mutex { one: (a.one - 1) as nat, asleep: (a.asleep - 1) as nat, up: a.up + 1, awake: a.awake + 1, ..a }
    } else {
        Mutex { one: (a.one - 1) as nat, ..a }
    }
}

#[inline(always)]
pub open spec fn step(a: Mutex, b: Mutex) -> bool {
    ||| a == b
    ||| take_step(a, b, false)
    ||| take_step(a, b, true)
    ||| mark_step(a, b, false)
    ||| mark_step(a, b, true)
    ||| count_step(a, b)
    ||| uncount_step(a, b)
    ||| sure_step(a, b)
    ||| release_step(a, b)
    ||| sleep_step(a, b)
    ||| leave_step(a, b)
    ||| wake_step(a, b)
}

#[inline(always)]
pub proof fn step_is_sound(a: Mutex, b: Mutex)
    requires sound(a), step(a, b),
    ensures sound(b),
{
}

}
