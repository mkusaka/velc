//! A trial, no part of the library: rights to memory that go from thread to thread with
//! the view of `velc-lock/src/seen.rs`.
//!
//! An invariant of the verifier hands what is in it to any thread that opens it. On a
//! weak machine that is too much for the right to plain memory: the thread may find the
//! old bytes. So the right goes in as an `At`, with a mark of what its thread had done,
//! and only a thread that has seen the mark gets it out again. The mark is one more word
//! for `sees`. It goes to another thread as all others do, by a release and an acquire
//! (`carries`), so a relaxed order anywhere on the way leaves the right locked.
//!
//! What is new and trusted is `mark` in `at.rs` alone. The verifier does not notice who puts a bare
//! right into an invariant; that `At` is used is for the reader to check.
#![no_std]
use core::sync::atomic::{AtomicU32, Ordering::*};
use vstd::{
    cell::pcell::{PCell, PointsTo},
    invariant::{AtomicInvariant, InvariantPredicate, open_atomic_invariant},
    prelude::*,
    resource::{Loc, ghost_var::*},
};

#[path = "../../../crates/velc-lock/src/proof.rs"]
mod proof;
use proof::word::{Permission, log, unsigned};
#[path = "../../../crates/velc-lock/src/seen.rs"]
mod seen;
mod at;
use at::At;
use seen::{carries, comer, everywhere, exchange_weak, moored, read, swap};

verus! {

// ---------------------------------------------------------------------------------------
// A plain lock word with the data behind it.

pub ghost struct LockNames { pub word: int, pub cell: vstd::cell::CellId }

pub tracked struct LockState { pub word: Permission, pub data: Option<At<PointsTo<u64>>> }

/// The right is there while the lock is free, and the word passes its mark on.
pub open spec fn put(word: Permission, data: Option<At<PointsTo<u64>>>, cell: vstd::cell::CellId) -> bool {
    data is Some && data->0.right().id() == cell && carries(word, data->0.stamp()) >= 1
}

pub struct LockRule;

impl InvariantPredicate<LockNames, LockState> for LockRule {
    open spec fn inv(k: LockNames, s: LockState) -> bool {
        s.word.id() == k.word && (s.word.value() == 0 ==> put(s.word, s.data, k.cell))
    }
}

pub type LockGhost = AtomicInvariant<LockNames, LockState, LockRule>;

pub struct Guarded { word: AtomicU32, data: PCell<u64>, inv: Tracked<LockGhost> }

impl Guarded {
    #[verifier::type_invariant]
    spec fn wf(self) -> bool {
        self.inv@.constant() == (LockNames { word: unsigned::id(&self.word), cell: self.data.id() })
    }
}

/// Waits for the lock, adds to what is behind it, and gives the lock back.
#[verifier::exec_allows_no_decreases_clause]
pub fn add(g: &Guarded, n: u64) -> u64 {
    proof { use_type_invariant(g); }
    // SAFETY: a thread comes from outside.
    let Tracked(comer) = unsafe { comer() };
    let tracked mut eyes = comer.body.eyes;
    let tracked mut found: Option<At<PointsTo<u64>>> = None;
    loop
        invariant_except_break moored(eyes),
        invariant g.wf(),
        ensures found is Some, found->0.right().id() == g.data.id(), eyes.sees(found->0.stamp()) >= 1,
    {
        let got;
        open_atomic_invariant!(g.inv.borrow() => s => {
            got = exchange_weak(&g.word, 0, 1, Acquire, Tracked(&mut s.word), Tracked(&mut eyes));
            proof { if got is Ok { found = Some(s.data.tracked_take()); } }
        });
        if got.is_ok() { break; }
    }
    let tracked mut right = found.tracked_unwrap().open(&eyes);
    let sum = g.data.read(Tracked(&right)).wrapping_add(n);
    g.data.write(Tracked(&mut right), sum);
    let tracked back = At::new(right, &mut eyes);
    open_atomic_invariant!(g.inv.borrow() => s => {
        let _ = swap(&g.word, 0, Release, Tracked(&mut s.word), Tracked(&mut eyes));
        proof { s.data = Some(back); }
    });
    sum
}

// ---------------------------------------------------------------------------------------
// The start gate of a thread: the parent fills a record and opens the gate, once; the child
// waits and takes the record.

pub ghost struct GateNames { pub word: int, pub cell: vstd::cell::CellId, pub value: u64, pub parent: Loc, pub child: Loc }

pub tracked struct GateState {
    pub word: Permission,
    pub record: Option<At<PointsTo<u64>>>,
    /// The parent opened it, and the child took the record.
    pub opened: GhostVarAuth<bool>,
    pub taken: GhostVarAuth<bool>,
}

pub struct GateRule;

impl InvariantPredicate<GateNames, GateState> for GateRule {
    open spec fn inv(k: GateNames, s: GateState) -> bool {
        &&& s.word.id() == k.word && s.opened.id() == k.parent && s.taken.id() == k.child
        &&& log(s.word) == if s.opened@ { seq![0int, 1int] } else { seq![0int] }
        &&& s.opened@ && !s.taken@ ==> put(s.word, s.record, k.cell) && s.record->0.right().value() == k.value
        &&& s.taken@ ==> s.opened@
    }
}

pub type GateGhost = AtomicInvariant<GateNames, GateState, GateRule>;

/// Every thread may use these, so none of them has the `Eyes` of one.
proof fn for_all_threads() {
    everywhere::<LockGhost>();
    everywhere::<GateGhost>();
}

/// The parent writes the record and opens the gate.
pub fn start(word: &AtomicU32, record: &PCell<u64>, value: u64, Tracked(inv): Tracked<&GateGhost>,
    Tracked(right): Tracked<PointsTo<u64>>, Tracked(parent): Tracked<GhostVar<bool>>)
    requires
        inv.constant().word == unsigned::id(word), inv.constant().cell == record.id(), inv.constant().value == value,
        right.id() == record.id(), parent.id() == inv.constant().parent, !parent@,
{
    let tracked mut right = right;
    let tracked mut parent = parent;
    // SAFETY: a thread comes from outside.
    let Tracked(comer) = unsafe { comer() };
    let tracked mut eyes = comer.body.eyes;
    record.write(Tracked(&mut right), value);
    let tracked given = At::new(right, &mut eyes);
    open_atomic_invariant!(inv => s => {
        proof { s.opened.agree(&parent); }
        let _ = swap(word, 1, Release, Tracked(&mut s.word), Tracked(&mut eyes));
        proof {
            s.opened.update(&mut parent, true);
            s.record = Some(given);
            assert(log(s.word) =~= seq![0int, 1int]);
        }
    });
}

/// The child waits for the gate, and finds the record as the parent wrote it.
#[verifier::exec_allows_no_decreases_clause]
pub fn begin(word: &AtomicU32, record: &PCell<u64>, Tracked(inv): Tracked<&GateGhost>, Tracked(child): Tracked<GhostVar<bool>>) -> (r: u64)
    requires
        inv.constant().word == unsigned::id(word), inv.constant().cell == record.id(), child.id() == inv.constant().child, !child@,
    ensures r == inv.constant().value,
{
    let tracked mut child = child;
    // SAFETY: a thread comes from outside.
    let Tracked(comer) = unsafe { comer() };
    let tracked mut eyes = comer.body.eyes;
    let tracked mut found: Option<At<PointsTo<u64>>> = None;
    loop
        invariant_except_break !child@,
        invariant inv.constant().word == unsigned::id(word), child.id() == inv.constant().child,
        ensures
            found is Some, found->0.right().id() == inv.constant().cell, found->0.right().value() == inv.constant().value,
            eyes.sees(found->0.stamp()) >= 1,
    {
        let now;
        open_atomic_invariant!(inv => s => {
            let (value, _) = read(word, Acquire, Tracked(&s.word), Tracked(&mut eyes));
            now = value;
            proof {
                s.taken.agree(&child);
                if value != 0 {
                    found = Some(s.record.tracked_take());
                    s.taken.update(&mut child, true);
                }
            }
        });
        if now != 0 { break; }
    }
    let tracked right = found.tracked_unwrap().open(&eyes);
    record.read(Tracked(&right))
}

}
