//! What the locks of several components need for their proofs. Only `word` is
//! executed.
//!
//! The ghost state of a lock is made from nothing in one place only: `live`,
//! which is the promise that the word is a lock used as `steps.rs` says. A share
//! of an owner comes from the function that gets the lock. If a caller from C has
//! the lock, its entry takes the share from the caller: ordinary Rust makes it
//! there, once for each call, and hands it to a verified function whose contract
//! says what was promised. Verified code cannot call such an entry. The functions
//! that call the kernel are in the components.
#![allow(dead_code)]
#[cfg(verus_keep_ghost)]
use core::sync::atomic::AtomicI32;
use core::sync::atomic::AtomicU32;
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
pub mod crowd;
#[cfg(verus_keep_ghost)]
pub mod crowd_steps;
pub mod futex;
#[cfg(verus_keep_ghost)]
pub mod history;
#[cfg(verus_keep_ghost)]
pub mod ledger;
#[cfg(verus_keep_ghost)]
pub mod shared;
#[cfg(verus_keep_ghost)]
pub mod steps;
pub mod view;
pub mod word;
/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub mod shared {
    pub struct Shared;
    pub struct SharedCrowd;
    pub struct Share;
    pub struct Meaning;
    pub struct Crowd;
    pub struct Past<M>(M);
}
// Not every component needs all.
#[allow(unused_imports)]
pub use futex::{crowd_parking, dozing, kernel_calls, parking};
#[cfg(verus_keep_ghost)]
use view::{At, last};
#[cfg(verus_keep_ghost)]
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    resource::{Loc, ghost_var::GhostVar},
};
#[cfg(verus_keep_ghost)]
use word::{signed, unsigned};
// Two of these have steps of the same name, which nobody calls through here.
#[allow(ambiguous_glob_reexports)]
#[cfg(verus_keep_ghost)]
pub use {
    crowd::*, crowd_steps::*, futex::*, history::*, ledger::*, shared::*, steps::*,
    vstd::open_atomic_invariant_in_proof, word::Permission,
};
#[cfg(not(verus_keep_ghost))]
#[allow(unused_imports)]
pub use {
    futex::Queue,
    shared::{Crowd, Meaning, Past, Share, Shared, SharedCrowd},
};

verus! {

/// Words with the values 0, 1 and 2 of `steps.rs`.
#[inline(always)]
pub open spec fn plain() -> spec_fn(int) -> int { |v: int| v }

#[inline(always)]
pub open spec fn of_crowd(a: &AtomicU32, inv: &SharedCrowd, view: spec_fn(int) -> Meaning, flag: int) -> bool {
    &&& inv.constant().word == unsigned::id(a)
    &&& inv.constant().view == view && inv.constant().flag == flag
}

#[inline(always)]
pub open spec fn owns(share: Share, inv: &SharedCrowd, c: Counts) -> bool { share.has(inv.constant().book, c) }

/// A thread that comes to such a lock has and owes nothing.
#[inline(always)]
pub fn arrive_in_crowd(Tracked(inv): Tracked<&SharedCrowd>) -> (r: Tracked<Share>)
    ensures owns(r@, inv, nothing()),
{
    Tracked(no_share(inv.constant().book))
}

/// Words that are 0 or name an owner, and have the mark in the highest bit.
#[inline(always)]
pub open spec fn marked() -> spec_fn(int) -> int {
    |v: int| if v == 0 { free() } else if v >= 0x8000_0000 { awaited() } else { owned() }
}

} // verus!

#[cfg(not(verus_keep_ghost))]
pub struct Signed;
#[cfg(not(verus_keep_ghost))]
pub struct Storage;

#[cfg(verus_keep_ghost)]
verus! {

/// The protected storage is represented by its unique slot token. Clients can
/// link a typed resource to this token without putting its type in `Lock`.
pub type Storage = GhostVar<bool>;
pub ghost struct SignedNames { pub lock: Names, pub slot: Loc }

pub tracked struct SignedState {
    pub lock: State,
    pub available: Option<At<Storage>>,
}

pub struct SignedRule;

impl InvariantPredicate<SignedNames, SignedState> for SignedRule {
    #[inline(always)]
    open spec fn inv(k: SignedNames, s: SignedState) -> bool {
        &&& Rule::inv(k.lock, s.lock)
        &&& (s.lock.word.value() == free() <==> s.available is Some)
        &&& s.available is Some ==> s.available->0.right().id() == k.slot
            && s.available->0.right()@ && s.available->0.write() == last(s.lock.word)
    }
}

pub type Signed = AtomicInvariant<SignedNames, SignedState, SignedRule>;

#[inline(always)]
pub open spec fn of_signed(a: &AtomicI32, inv: &Signed) -> bool {
    let k = inv.constant().lock;
    &&& k.word == signed::id(a) && k.view == plain() && k.flag == 128
}

#[inline(always)]
pub open spec fn signed_has(share: Share, inv: &Signed, c: Counts) -> bool { share.has(inv.constant().lock.book, c) }

#[inline(always)]
pub open spec fn holds_slot(slot: Storage, inv: &Signed) -> bool { slot.id() == inv.constant().slot && slot@ }

} // verus!

verus! {

#[inline(always)]
pub open spec fn of_unsigned(a: &AtomicU32, inv: &Signed, view: spec_fn(int) -> int, flag: int) -> bool {
    let k = inv.constant().lock;
    &&& k.word == unsigned::id(a)
    &&& k.view == view && k.flag == flag
}

#[inline(always)]
pub open spec fn has(share: Share, inv: &Shared, c: Counts) -> bool { share.has(inv.constant().book, c) }

#[inline(always)]
pub open spec fn may_owe(share: Share, inv: &Signed) -> bool { duty(share, inv.constant().lock) }

/// A thread that comes to a lock has and owes nothing.
#[inline(always)]
pub fn arrive(Tracked(inv): Tracked<&Signed>) -> (r: Tracked<Share>)
    ensures signed_has(r@, inv, nothing()),
{
    Tracked(no_share(inv.constant().lock.book))
}

/// The answer to a caller who does not see the ghost state: it is told that it
/// owns the lock if and only if its share `id` says so.
#[inline(always)]
pub fn told(got: bool, _id: Ghost<int>, Tracked(inv): Tracked<&Signed>, Tracked(share): Tracked<Share>) -> (r: bool)
    requires share.id() == _id@, signed_has(share, inv, if got { owner() } else { nothing() }),
    ensures r == got,
{
    got
}

/// There is one meaning for the words of this type, so two threads that come to the same
/// one share one state.
#[verifier::external_body]
#[inline(always)]
pub fn live_marked(_a: &AtomicU32) -> (r: Tracked<&Signed>)
    ensures of_unsigned(_a, r@, marked(), 128),
{
    Tracked::assume_new()
}

}
