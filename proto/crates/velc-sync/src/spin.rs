//! Ghost state of a spin lock. No thread sleeps on it, so it needs none of the steps of
//! `velc-lock`: who has the lock has the only `Holder`. The lock is given back with a
//! plain store, so the holder also has the place of the write that took it, and nobody
//! else writes before it does. Nothing here is executed.
use super::{
    proof::word::{Permission, log, unsigned},
    seen::{Eyes, everywhere},
};
use core::sync::atomic::AtomicU32;
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    prelude::*,
    resource::{Loc, ghost_var::*},
};

verus! {

pub ghost struct SpinNames {
    pub word: int,
    pub place: Loc,
}

pub tracked struct SpinState {
    pub word: Permission,
    /// The write that took the lock.
    pub place: GhostVarAuth<int>,
    /// The other half, while the lock is free.
    pub spare: Option<GhostVar<int>>,
}

/// What the thread has that has the lock. Its eyes have seen its own write (`has_spin`).
pub tracked struct Holder { pub place: GhostVar<int> }

pub struct SpinRule;

impl InvariantPredicate<SpinNames, SpinState> for SpinRule {
    #[inline(always)]
    open spec fn inv(k: SpinNames, s: SpinState) -> bool {
        &&& s.word.id() == k.word && s.place.id() == k.place
        &&& if s.word.value() == 0 { s.spare is Some && s.spare->0.id() == k.place }
            else { s.place@ == log(s.word).len() - 1 }
    }
}

pub type Spin = AtomicInvariant<SpinNames, SpinState, SpinRule>;

/// All threads find this, so nothing in it is knowledge of one thread.
proof fn for_all_threads() { everywhere::<Spin>(); }

#[inline(always)]
pub open spec fn spins(a: &AtomicU32, inv: &Spin) -> bool { inv.constant().word == unsigned::id(a) }

pub(crate) open spec fn has_spin(h: Holder, eyes: Eyes, inv: &Spin) -> bool {
    h.place.id() == inv.constant().place && eyes.sees(inv.constant().word) >= h.place@
}

/// A new lock: nobody has it.
#[inline(always)]
pub proof fn open_spin(tracked word: Permission) -> (tracked out: Spin)
    requires word.value() == 0,
    ensures out.constant().word == word.id(),
{
    let tracked (place, spare) = GhostVarAuth::new(0int);
    let k = SpinNames { word: word.id(), place: place.id() };
    AtomicInvariant::new(k, SpinState { word, place, spare: Some(spare) }, 0)
}

/// The thread got the free lock.
#[inline(always)]
pub proof fn on_got(tracked s: &mut SpinState, k: SpinNames, before: SpinState) -> (tracked out: GhostVar<int>)
    requires
        SpinRule::inv(k, before), *old(s) == (SpinState { word: old(s).word, ..before }), old(s).word.id() == k.word,
        before.word.value() == 0, old(s).word.value() != 0,
    ensures SpinRule::inv(k, *final(s)), out.id() == k.place, out@ == log(final(s).word).len() - 1, final(s).word == old(s).word,
{
    let tracked mut mine = s.spare.tracked_take();
    s.place.update(&mut mine, log(s.word).len() - 1);
    mine
}

/// Its write is the last one.
#[inline(always)]
pub proof fn on_hold(tracked s: &mut SpinState, tracked place: &mut GhostVar<int>, k: SpinNames)
    requires SpinRule::inv(k, *old(s)), old(place).id() == k.place,
    ensures *final(s) == *old(s), *final(place) == *old(place), final(place)@ == log(final(s).word).len() - 1,
{
    s.place.agree(place);
    if s.word.value() == 0 {
        // There is one other half.
        let tracked other = s.spare.tracked_take();
        s.place.agree(&other);
        s.place.update(place, other@ + 1);
        s.place.agree(&other);
        assert(false);
    }
}

/// The holder made the lock free.
#[inline(always)]
pub proof fn on_free(tracked s: &mut SpinState, tracked place: GhostVar<int>, k: SpinNames)
    requires old(s).word.id() == k.word, old(s).place.id() == k.place, old(s).word.value() == 0, place.id() == k.place,
    ensures SpinRule::inv(k, *final(s)),
{
    s.spare = Some(place);
}

}
