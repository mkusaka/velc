//! What threads do to a word on which one thread waits for others, as steps
//! between states.
//!
//! A condition needs two kinds of these doors. The word `ready` of a waiter
//! opens when the thread that signaled it is done with its node. The count of a
//! signal opens when the last thread that was leaving is done with the condition.
//! Either way `left` threads still have to do their part, the last one of them
//! owes a wakeup, and only the thread that waits may end the door, whose memory is
//! on its stack.
//!
//! The shipped code performs these steps and no others: the `History` in the
//! invariant (`cond_state.rs`) only grows by a `step`. `verification/liveness/door.rs`
//! proves from the same `Model` that the thread does not sleep for ever.
//! Nothing here is executed.
use super::history::Model;
use vstd::prelude::*;

verus! {

pub ghost struct Door {
    /// Threads that did not do their part yet.
    pub left: nat,
    /// Whether the thread that waits sleeps in the kernel.
    pub asleep: nat,
    /// Woken, but not yet returned by the kernel.
    pub woken: nat,
    /// This door counts leavers for a signal, rather than serving a waiter.
    pub count: bool,
    /// The signal still has its right to count more leavers.
    pub collecting: bool,
    /// Wakeups still owed.
    pub one: nat,
    /// The thread took its memory back.
    pub over: bool,
}

impl Model for Door {
    /// A waiter starts sealed; a signal starts with its own part still counted.
    #[inline(always)]
    open spec fn start(self) -> bool {
        self == Door { left: 1, asleep: 0, woken: 0, count: self.count, collecting: self.count, one: 0, over: false }
    }
    #[inline(always)]
    open spec fn step(self, next: Self) -> bool { step(self, next) }
}

pub open spec fn sound(d: Door) -> bool {
    &&& d.asleep + d.woken <= 1
    &&& d.collecting ==> d.count
    &&& d.asleep > 0 ==> !d.over && (d.left > 0 || d.one > 0)
    &&& d.woken > 0 ==> !d.over
    &&& d.over ==> d.left == 0 && !d.collecting
}

/// The thread that waits lets another one take part, before it did its own part.
pub open spec fn more_step(a: Door, b: Door) -> bool {
    a.left > 0 && a.asleep == 0 && b == Door { left: a.left + 1, ..a } && a.collecting
}

/// A thread did its part, and the last one owes a wakeup.
pub open spec fn part_step(a: Door, b: Door) -> bool {
    a.left > 0 && b == Door { left: (a.left - 1) as nat, one: a.one + if a.left == 1 { 1nat } else { 0 }, ..a }
}

/// The signal drops its own part and can no longer count more leavers.
pub open spec fn own_step(a: Door, b: Door) -> bool {
    a.collecting && a.left > 0 && a.asleep == 0 && b == Door { left: (a.left - 1) as nat, collecting: false, ..a }
}

/// The kernel compares the word and adds the thread to the queue in one step.
pub open spec fn sleep_step(a: Door, b: Door) -> bool {
    a.left > 0 && a.asleep == 0 && b == Door { asleep: 1, ..a } && a.woken == 0 && !a.collecting
}

/// The kernel returns an interrupted sleeper or a woken caller.
pub open spec fn leave_step(a: Door, b: Door) -> bool {
    ||| a.asleep > 0 && b == Door { asleep: (a.asleep - 1) as nat, ..a }
    ||| a.woken > 0 && b == Door { woken: (a.woken - 1) as nat, ..a }
}

pub open spec fn wake_step(a: Door, b: Door) -> bool {
    a.one > 0 && b == Door { one: (a.one - 1) as nat, asleep: 0, woken: a.woken + a.asleep, ..a }
}

/// All did their part, or the only one that did not is the thread itself.
pub open spec fn end_step(a: Door, b: Door) -> bool {
    !a.over && a.asleep == 0 && a.woken == 0 && a.left <= 1
        && (a.left == 0 || a.collecting || !a.count)
        && b == Door { left: 0, over: true, collecting: false, ..a }
}

pub open spec fn step(a: Door, b: Door) -> bool {
    ||| a == b
    ||| more_step(a, b)
    ||| part_step(a, b)
    ||| own_step(a, b)
    ||| sleep_step(a, b)
    ||| leave_step(a, b)
    ||| wake_step(a, b)
    ||| end_step(a, b)
}

pub proof fn step_is_sound(a: Door, b: Door)
    requires sound(a), step(a, b),
    ensures sound(b), a.over ==> b.over,
{
}

/// The projection of one notification after it has chosen its waiters. The
/// selection does not change during drainage, ringing, or the waiters' return.
pub ghost struct Notification {
    pub counter: Door,
    pub ready: Seq<Door>,
}

pub open spec fn selected(n: nat, s: Notification) -> bool {
    &&& s.counter.count && sound(s.counter)
    &&& s.ready.len() == n
    &&& forall|i: int| 0 <= i < n ==> {
        let d = #[trigger] s.ready[i];
        !d.count && !d.collecting && d.left <= 1 && sound(d)
    }
}

/// Individual events still use `step`. The count receipt held by `ring_all`
/// orders the opening of each selected door after that count was reclaimed.
pub open spec fn notify_step(n: nat, a: Notification, b: Notification) -> bool {
    &&& selected(n, a) && selected(n, b) && step(a.counter, b.counter)
    &&& forall|i: int| 0 <= i < n ==> {
        let (d, e) = (#[trigger] a.ready[i], b.ready[i]);
        &&& step(d, e)
        &&& d.left > 0 && e.left == 0 ==> a.counter.over && part_step(d, e)
    }
}

}
