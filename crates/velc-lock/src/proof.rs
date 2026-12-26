//! What the locks of several components need for their proofs. A component
//! includes this file by path; only `word` is executed.
//!
//! The ghost state of a lock is made from nothing in two places only: `live`,
//! which is the promise that the word is a lock used as `steps.rs` says, and
//! `owned_by_caller`, the promise of a caller who releases it. The functions
//! that call the kernel are in the components.
#![allow(dead_code)]
use core::sync::atomic::{AtomicI32, AtomicU32};
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
pub(crate) mod crowd;
#[cfg(verus_keep_ghost)]
pub(crate) mod crowd_steps;
pub(crate) mod futex;
#[cfg(verus_keep_ghost)]
pub(crate) mod history;
#[cfg(verus_keep_ghost)]
pub(crate) mod ledger;
#[cfg(verus_keep_ghost)]
pub(crate) mod shared;
#[cfg(verus_keep_ghost)]
pub(crate) mod steps;
pub(crate) mod word;
/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub(crate) mod shared {
    pub struct Shared;
    pub struct SharedCrowd;
    pub struct Share;
    pub struct Meaning;
    pub struct Crowd;
    pub struct Past<M>(M);
}
// Not every component needs all.
#[allow(unused_imports)]
pub(crate) use futex::{crowd_parking, dozing, kernel_calls, parking};
#[cfg(verus_keep_ghost)]
use word::{signed, unsigned};
#[cfg(verus_keep_ghost)]
pub(crate) use {
    crowd::*, crowd_steps::*, futex::*, history::*, ledger::*, shared::*, steps::*,
    vstd::open_atomic_invariant_in_proof, word::Permission,
};
#[cfg(not(verus_keep_ghost))]
#[allow(unused_imports)]
pub(crate) use {
    futex::Queue,
    shared::{Crowd, Meaning, Past, Share, Shared, SharedCrowd},
};

verus! {

/// Words with the values 0, 1 and 2 of `steps.rs`.
pub open spec fn plain() -> spec_fn(int) -> int { |v: int| v }

pub open spec fn of_crowd(a: &AtomicU32, inv: &SharedCrowd, view: spec_fn(int) -> Meaning, flag: int) -> bool {
    &&& inv.constant().word == unsigned::id(a)
    &&& inv.constant().view == view && inv.constant().flag == flag
}

pub open spec fn owns(share: Share, inv: &SharedCrowd, c: Counts) -> bool { share.has(inv.constant().book, c) }

/// A thread that comes to such a lock has and owes nothing.
#[inline(always)]
pub fn arrive_in_crowd(Tracked(inv): Tracked<&SharedCrowd>) -> (r: Tracked<Share>)
    ensures owns(r@, inv, nothing()),
{
    Tracked(no_share(inv.constant().book))
}

/// The promise of a caller that it has a part of the lock.
#[verifier::external_body]
#[inline(always)]
pub fn part_of_caller(Tracked(inv): Tracked<&SharedCrowd>) -> (r: Tracked<Share>)
    ensures owns(r@, inv, reader()) || owns(r@, inv, writer()),
{
    Tracked::assume_new()
}

/// The same for the thread that has the lock alone.
#[verifier::external_body]
#[inline(always)]
pub fn whole_of_caller(Tracked(inv): Tracked<&SharedCrowd>) -> (r: Tracked<Share>)
    ensures owns(r@, inv, writer()),
{
    Tracked::assume_new()
}

/// Words that are 0 or name an owner, and have the mark in the highest bit.
pub open spec fn marked() -> spec_fn(int) -> int {
    |v: int| if v == 0 { free() } else if v >= 0x8000_0000 { awaited() } else { owned() }
}

pub open spec fn of_signed(a: &AtomicI32, inv: &Shared) -> bool {
    &&& inv.constant().word == signed::id(a)
    &&& inv.constant().view == plain() && inv.constant().flag == 128
}

pub open spec fn of_unsigned(a: &AtomicU32, inv: &Shared, view: spec_fn(int) -> int, flag: int) -> bool {
    &&& inv.constant().word == unsigned::id(a)
    &&& inv.constant().view == view && inv.constant().flag == flag
}

pub open spec fn has(share: Share, inv: &Shared, c: Counts) -> bool { share.has(inv.constant().book, c) }

pub open spec fn may_owe(share: Share, inv: &Shared) -> bool { duty(share, inv.constant()) }

/// A thread that comes to a lock has and owes nothing.
#[inline(always)]
pub fn arrive(Tracked(inv): Tracked<&Shared>) -> (r: Tracked<Share>)
    ensures has(r@, inv, nothing()),
{
    Tracked(no_share(inv.constant().book))
}

/// The answer to a caller who does not see the ghost state: it is told that it
/// owns the lock if and only if its share `id` says so.
#[inline(always)]
pub fn told(got: bool, _id: Ghost<int>, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: bool)
    requires share.id() == _id@, has(share, inv, if got { owner() } else { nothing() }),
    ensures r == got,
{
    got
}

#[verifier::external_body]
#[inline(always)]
pub fn live_signed(_a: &AtomicI32) -> (r: Tracked<&Shared>)
    ensures of_signed(_a, r@),
{
    Tracked::assume_new()
}

#[inline(always)]
pub fn live_plain(a: &AtomicU32, _op: usize) -> (r: Tracked<&Shared>)
    requires _op == 0 || _op == 128,
    ensures of_unsigned(a, r@, plain(), _op as int),
{
    live_unsigned(a, Ghost(plain()), Ghost(_op as int))
}

#[inline(always)]
pub fn live_marked(a: &AtomicU32) -> (r: Tracked<&Shared>)
    ensures of_unsigned(a, r@, marked(), 128),
{
    live_unsigned(a, Ghost(marked()), Ghost(128))
}

#[verifier::external_body]
#[inline(always)]
pub fn live_unsigned(_a: &AtomicU32, _view: Ghost<spec_fn(int) -> int>, _flag: Ghost<int>) -> (r: Tracked<&Shared>)
    requires _flag@ == 0 || _flag@ == 128,
    ensures of_unsigned(_a, r@, _view@, _flag@),
{
    Tracked::assume_new()
}

#[verifier::external_body]
#[inline(always)]
pub fn owned_by_caller(Tracked(inv): Tracked<&Shared>) -> (r: Tracked<Share>)
    ensures has(r@, inv, owner()),
{
    Tracked::assume_new()
}

}
