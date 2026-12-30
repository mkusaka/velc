//! Ghost transitions of the address-space gate, recorded by `guests.rs`.
use super::history::Model;
use vstd::prelude::*;

verus! {

pub ghost struct Vm {
    pub inside: nat,
    pub waiting: nat,
    pub asleep: nat,
    pub debt: nat,
    pub zero_reads: nat,
}

#[inline(always)]
pub open spec fn empty() -> Vm {
    Vm { inside: 0, waiting: 0, asleep: 0, debt: 0, zero_reads: 0 }
}

impl Model for Vm {
    #[inline(always)]
    open spec fn start(self) -> bool { self == empty() }
    #[inline(always)]
    open spec fn step(self, b: Self) -> bool { step(self, b) }
}

#[inline(always)]
pub open spec fn sound(a: Vm) -> bool {
    a.asleep > 0 ==> a.inside > 0 || a.debt > 0
}

#[inline(always)]
pub open spec fn enter(a: Vm, b: Vm) -> bool { b == Vm { inside: a.inside + 1, ..a } }

#[inline(always)]
pub open spec fn leave(a: Vm, b: Vm) -> bool {
    a.inside > 0 && b == Vm { inside: (a.inside - 1) as nat,
        debt: a.debt + if a.inside == 1 { 1nat } else { 0 }, ..a }
}

#[inline(always)]
pub open spec fn wake(a: Vm, b: Vm) -> bool {
    a.debt > 0 && b == Vm { debt: (a.debt - 1) as nat, asleep: 0, ..a }
}

#[inline(always)]
pub open spec fn skip_wake(a: Vm, b: Vm) -> bool {
    a.waiting == 0 && a.asleep == 0 && a.debt > 0 && b == Vm { debt: (a.debt - 1) as nat, ..a }
}

#[inline(always)]
pub open spec fn count(a: Vm, b: Vm) -> bool { b == Vm { waiting: a.waiting + 1, ..a } }

#[inline(always)]
pub open spec fn uncount(a: Vm, b: Vm) -> bool {
    a.waiting > 0 && b == Vm { waiting: (a.waiting - 1) as nat, ..a }
}

#[inline(always)]
pub open spec fn sleep(a: Vm, b: Vm) -> bool {
    a.inside > 0 && b == Vm { asleep: a.asleep + 1, ..a }
}

#[inline(always)]
pub open spec fn interrupted(a: Vm, b: Vm) -> bool {
    a.asleep > 0 && b == Vm { asleep: (a.asleep - 1) as nat, ..a }
}

/// `on_empty` proves that this read saw a zero; it need not see the latest word.
#[inline(always)]
pub open spec fn saw_zero(a: Vm, b: Vm) -> bool { b == Vm { zero_reads: a.zero_reads + 1, ..a } }

#[inline(always)]
pub open spec fn step(a: Vm, b: Vm) -> bool {
    ||| a == b
    ||| enter(a, b)
    ||| leave(a, b)
    ||| wake(a, b)
    ||| skip_wake(a, b)
    ||| count(a, b)
    ||| uncount(a, b)
    ||| sleep(a, b)
    ||| interrupted(a, b)
    ||| saw_zero(a, b)
}

#[inline(always)]
pub proof fn step_is_sound(a: Vm, b: Vm)
    requires sound(a), step(a, b),
    ensures sound(b),
{
}

}
