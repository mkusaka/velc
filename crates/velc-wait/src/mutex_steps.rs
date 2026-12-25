//! What the threads that use one normal mutex do to it, as steps between
//! states. Nothing here is executed.
//!
//! Two words take part. `held` names the owner and has a mark if a thread is
//! about to sleep. `waiters` counts the threads that sleep or are about to. A
//! woken thread takes the mutex without the mark although others may sleep on,
//! so the owner has to look at the count before it releases the mutex, and the
//! release wakes a thread if either word asks for it.
//!
//! The words are treated as if each read gave the latest value. For the read
//! of the count that needs an argument, because `held` is only changed with
//! acquire and release. A thread that sleeps counted itself before it marked
//! `held` with a release exchange. If that mark is still there, the swap of
//! the owner sees it. Otherwise a swap removed it, and the exchange by which
//! the owner got the mutex reads that swap or a later one: only exchanges
//! changed the word since the mark, so they belong to its release sequence, and
//! the owner's acquire makes the count visible to its later read.
//! `verification/orders.py` searches the executions of few threads for a
//! counterexample.
use super::proof::{Book, kept, totals, word::Permission};
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    prelude::*,
    resource::Loc,
};

verus! {

pub ghost struct Mutex {
    pub owned: bool,
    pub mark: bool,
    /// The threads that are counted: in the kernel, and on their way there or back.
    pub asleep: nat,
    pub up: nat,
    /// The owner saw that nobody was counted.
    pub sure: bool,
    /// Releases that still have to wake a thread.
    pub one: nat,
    /// Threads that were woken and did not look at the mutex since.
    pub awake: nat,
    /// How often some thread got the mutex.
    pub taken: nat,
}

pub open spec fn sound(m: Mutex) -> bool {
    &&& m.mark ==> m.owned
    &&& m.sure ==> m.owned
    &&& m.asleep > 0 ==> m.mark || m.one + m.awake > 0 || (m.owned && !m.sure)
}

pub open spec fn minus(n: nat, woken: bool) -> nat { if woken { (n - 1) as nat } else { n } }

pub open spec fn take_step(a: Mutex, b: Mutex, woken: bool) -> bool {
    &&& !a.owned
    &&& woken ==> a.awake > 0
    &&& b == Mutex { owned: true, mark: false, sure: false, awake: minus(a.awake, woken), taken: a.taken + 1, ..a }
}

pub open spec fn mark_step(a: Mutex, b: Mutex, woken: bool) -> bool {
    &&& a.owned
    &&& woken ==> a.awake > 0
    &&& b == Mutex { mark: true, awake: minus(a.awake, woken), ..a }
}

pub open spec fn count_step(a: Mutex, b: Mutex) -> bool { b == Mutex { up: a.up + 1, ..a } }

pub open spec fn uncount_step(a: Mutex, b: Mutex) -> bool {
    a.up > 0 && b == Mutex { up: (a.up - 1) as nat, ..a }
}

/// The owner reads that nobody is counted.
pub open spec fn sure_step(a: Mutex, b: Mutex) -> bool {
    a.owned && a.asleep + a.up == 0 && b == Mutex { sure: true, ..a }
}

pub open spec fn release_step(a: Mutex, b: Mutex) -> bool {
    a.owned && b == Mutex { owned: false, mark: false, sure: false,
        one: a.one + if a.mark || !a.sure { 1nat } else { 0 }, ..a }
}

/// The kernel compares the word and adds the thread to the queue in one step.
pub open spec fn sleep_step(a: Mutex, b: Mutex) -> bool {
    a.mark && a.up > 0 && b == Mutex { asleep: a.asleep + 1, up: (a.up - 1) as nat, ..a }
}

/// A deadline or a signal ends the sleep.
pub open spec fn leave_step(a: Mutex, b: Mutex) -> bool {
    a.asleep > 0 && b == Mutex { asleep: (a.asleep - 1) as nat, up: a.up + 1, ..a }
}

pub open spec fn wake_step(a: Mutex, b: Mutex) -> bool {
    a.one > 0 && b == if a.asleep > 0 {
        Mutex { one: (a.one - 1) as nat, asleep: (a.asleep - 1) as nat, up: a.up + 1, awake: a.awake + 1, ..a }
    } else {
        Mutex { one: (a.one - 1) as nat, ..a }
    }
}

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

/// This covers the kernel's steps too, so trusting them adds no contradiction.
pub proof fn step_is_sound(a: Mutex, b: Mutex)
    requires sound(a), step(a, b),
    ensures sound(b),
{
}

pub ghost struct Names { pub held: int, pub waiters: int, pub book: Loc }

pub tracked struct State {
    pub held: Permission,
    pub waiters: Permission,
    pub book: Book,
    pub ghost asleep: nat,
    pub ghost taken: nat,
}

pub open spec fn state(s: State) -> Mutex {
    let t = totals(s.book);
    Mutex { owned: s.held.value() != 0, mark: s.held.value() >= 0x8000_0000, asleep: s.asleep, up: t.up,
        sure: t.sure > 0, one: t.one, awake: t.awake, taken: s.taken }
}

pub struct Rule;

impl InvariantPredicate<Names, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: Names, s: State) -> bool {
        let t = totals(s.book);
        &&& s.held.id() == k.held
        &&& s.waiters.id() == k.waiters
        &&& kept(s.book, k.book)
        &&& s.waiters.value() == s.asleep + t.up
        // An owner has one of two shares: before and after it saw the count 0.
        &&& t.sole + t.sure == if s.held.value() == 0 { 0nat } else { 1 }
        &&& sound(state(s))
    }
}

pub type Shared = AtomicInvariant<Names, State, Rule>;

}
