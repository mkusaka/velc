//! Projection of the round desk, its observed words, and its phase futex.
use super::history::Model;
use vstd::prelude::*;

verus! {

pub ghost struct Cycle {
    pub parties: nat,
    pub shared: bool,
    pub epoch: nat,
    pub arrived: nat,
    pub leaving: nat,
    pub entering: nat,
    pub pending: nat,
    pub phase_sleepers: nat,
    pub phase_woken: nat,
}

pub open spec fn new_cycle(parties: nat, shared: bool) -> Cycle {
    Cycle { parties, shared, epoch: 0, arrived: 0, leaving: 0, entering: 0, pending: 0,
        phase_sleepers: 0, phase_woken: 0 }
}

impl Model for Cycle {
    #[inline(always)]
    open spec fn start(self) -> bool { self.parties > 0 && self == new_cycle(self.parties, self.shared) }
    #[inline(always)]
    open spec fn step(self, b: Self) -> bool { step(self, b) }
}

pub open spec fn arrive(a: Cycle, b: Cycle) -> bool {
    a.leaving == 0 && a.pending == 0 && a.arrived < a.parties
        && b == Cycle { arrived: a.arrived + 1, ..a }
}

pub open spec fn fill(a: Cycle, b: Cycle) -> bool {
    a.parties > 0 && a.arrived == a.parties && a.leaving == 0 && a.pending == 0
        && b == Cycle { arrived: 0, leaving: a.parties, pending: 1, ..a }
}

pub open spec fn prepare(a: Cycle, b: Cycle) -> bool {
    a.pending == 1 && b == Cycle { entering: if a.shared { a.parties } else { 0 }, pending: 2, ..a }
}

pub open spec fn publish(a: Cycle, b: Cycle) -> bool {
    a.pending == 2 && b == Cycle { epoch: a.epoch + 1, pending: 0, ..a }
}

pub open spec fn pin(a: Cycle, b: Cycle) -> bool {
    a.shared && a.pending == 0 && a.entering > 0
        && b == Cycle { entering: (a.entering - 1) as nat, ..a }
}

pub open spec fn depart(a: Cycle, b: Cycle) -> bool {
    a.pending == 0 && a.leaving > 0 && b == Cycle { leaving: (a.leaving - 1) as nat, ..a }
}

/// A participant can park only until the phase of its round is published.
pub open spec fn phase_sleep(a: Cycle, b: Cycle) -> bool {
    (a.leaving == 0 || a.pending > 0) && b == Cycle { phase_sleepers: a.phase_sleepers + 1, ..a }
}

pub open spec fn phase_interrupt(a: Cycle, b: Cycle) -> bool {
    a.phase_sleepers > 0 && b == Cycle { phase_sleepers: (a.phase_sleepers - 1) as nat, ..a }
}

pub open spec fn phase_wake(a: Cycle, b: Cycle) -> bool {
    a.phase_woken < a.epoch && b == Cycle { phase_sleepers: 0, phase_woken: a.epoch, ..a }
}

pub open spec fn step(a: Cycle, b: Cycle) -> bool {
    ||| b == a
    ||| arrive(a, b)
    ||| fill(a, b)
    ||| prepare(a, b)
    ||| publish(a, b)
    ||| pin(a, b)
    ||| depart(a, b)
    ||| phase_sleep(a, b)
    ||| phase_interrupt(a, b)
    ||| phase_wake(a, b)
}

}
