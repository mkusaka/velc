//! The lock of a private condition: at most one owner, who has the list and the
//! nodes in it, and no thread sleeps unless the owner or a wakeup on its way will
//! act for it. Only a thread with a right to use the condition may come to it.
use super::{
    Turns, enter, lock_handoff, mark,
    proof::{Queue, Share, dozing, kernel_calls, word::unsigned},
    queue::Edge,
    unlock_wakes, wait_word, wake_at,
};
#[cfg(verus_keep_ghost)]
use super::{
    gate_state::*,
    proof::{
        futex::*,
        ledger::*,
        marked, open_atomic_invariant_in_proof,
        shared::{owing, owner},
        word::Permission,
    },
};
use core::ptr;
use core::sync::atomic::{AtomicU32, Ordering::*};
use vstd::{invariant::open_atomic_invariant, prelude::*};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
mod ghosts {
    pub struct Gate;
    pub struct Content;
    pub struct GateNames;
    pub struct Right;
}
#[cfg(not(verus_keep_ghost))]
pub(super) use ghosts::*;

kernel_calls! {
    unsigned, AtomicU32, u32;
    wait(a, _op, value, _time) if _op == 128 || _op == 393 => { wait_word(a, value, ptr::null(), 0, false) }
    wake(a: &AtomicU32 => unsigned::id, op, n) if true => { wake_at(a.as_ptr().expose_provenance(), n, op == 1) }
}
dozing! { unsigned, AtomicU32, u32; Gate; c => c.lock.word, c.lock.queue }

verus! {

/// The promise of a caller of C: this is a live condition that `pthread_cond_init` or
/// its static initializer made, and it lives during the call. Only the entries for C
/// may say so: verified code gets the right once and cannot make another one.
#[verifier::external_body]
#[inline(always)]
pub(super) fn live(_a: &AtomicU32, _head: Edge, _tail: Edge) -> (r: (Tracked<&'static Gate>, Tracked<Right>))
    requires _head != _tail,
    ensures of(r.0@, _a, _head, _tail), may_use(r.1@, r.0@),
{
    (Tracked::assume_new(), Tracked::assume_new())
}

/// A thread that comes to the gate has and owes nothing.
#[inline(always)]
pub(super) fn arrive(Tracked(inv): Tracked<&'static Gate>) -> (r: Tracked<Share>)
    ensures has(r@, inv, nothing()),
{
    Tracked(no_share(inv.constant().lock.book))
}

proof fn small(want: u32)
    ensures want & 0x7fffffff == 1u32 & 0x7fffffff ==> want == 1 || want == 0x80000001,
{
    assert(1u32 & 0x7fffffff == 1) by (bit_vector);
    assert(want & 0x7fffffff == 1 ==> want == 1 || want == 0x80000001) by (bit_vector);
}

pub(super) struct Entrance<'a> {
    pub gate: &'a AtomicU32,
    pub inv: Tracked<&'static Gate>,
    pub id: Ghost<int>,
}

impl Turns for Entrance<'_> {
    /// Whether the thread tried before, and its share.
    type Kept = (bool, Tracked<Share>);
    type Got = Tracked<(Share, Content)>;

    #[inline(always)]
    open(super) spec fn waits(self, kept: (bool, Tracked<Share>)) -> bool {
        let k = self.inv@.constant();
        &&& of(self.inv@, self.gate, k.head, k.tail)
        &&& kept.1@.id() == self.id@ && awaits(kept.1@, k) && (!kept.0 ==> has(kept.1@, self.inv@, nothing()))
    }

    #[inline(always)]
    open(super) spec fn ends(self, got: Tracked<(Share, Content)>) -> bool {
        got@.0.id() == self.id@ && has(got@.0, self.inv@, owner()) && got@.1.wf(self.inv@.constant())
    }

    #[inline(always)]
    fn turn(&self, kept: (bool, Tracked<Share>)) -> (r: Result<Tracked<(Share, Content)>, (bool, Tracked<Share>)>) {
        let (resumed, Tracked(share)) = kept;
        let _id = self.id;
        let Tracked(inv) = self.inv;
        let tracked mut mine = Some(share);
        let tracked mut content = None;
        let want = lock_handoff(1, resumed);
        proof { small(want); }
        // The proof hears of the order in which the exchange is made.
        let order = Acquire;
        let got;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            got = unsigned::exchange(self.gate, 0, want, order, Tracked(&mut c.lock.word));
            proof {
                if got is Ok {
                    let tracked (m, all) = on_enter(&mut c, mine.tracked_take(), inv.constant(), before, !resumed, order);
                    mine = Some(m);
                    content = Some(all);
                }
            }
        });
        let seen = match got {
            Ok(_) => return Ok(Tracked((mine.tracked_unwrap(), content.tracked_unwrap()))),
            Err(seen) => seen,
        };
        let expected = mark(seen);
        let set;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            set = unsigned::exchange(self.gate, seen, expected, Release, Tracked(&mut c.lock.word));
            proof {
                if set is Ok {
                    mine = Some(on_mark(&mut c, mine.tracked_take(), inv.constant(), before));
                }
            }
        });
        if set.is_ok() {
            let (_, after) = park(self.gate, 128, expected, ptr::null::<u8>(), Tracked(inv), Tracked(mine.tracked_unwrap()));
            Err((true, after))
        } else {
            Err((true, Tracked(mine.tracked_unwrap())))
        }
    }
}

/// Returns as the owner of the gate, and of what it protects.
pub(super) fn lock(gate: &AtomicU32, Tracked(inv): Tracked<&'static Gate>, Tracked(_right): Tracked<&Right>,
    Tracked(share): Tracked<Share>) -> (r: Tracked<(Share, Content)>)
    requires
        of(inv, gate, inv.constant().head, inv.constant().tail), may_use(*_right, inv), has(share, inv, nothing()),
    ensures r@.0.id() == share.id(), has(r@.0, inv, owner()), r@.1.wf(inv.constant()),
{
    enter(&Entrance { gate, inv: Tracked(inv), id: Ghost(share.id()) }, (false, Tracked(share)))
}

/// Wakes one thread. The memory of the condition may be gone already.
#[inline(always)]
fn unpark(gate: &AtomicU32, Tracked(inv): Tracked<&'static Gate>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of(inv, gate, inv.constant().head, inv.constant().tail), has(share, inv, owing()),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    let tracked mut share = share;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        kernel_wake(gate, 129, 1, Tracked(&mut c.lock.queue));
        proof { share = on_wake(&mut c, share, inv.constant(), before); }
    });
    Tracked(share)
}

/// The owner leaves, with the list in order.
pub(super) fn unlock(gate: &AtomicU32, Tracked(inv): Tracked<&'static Gate>, Tracked(share): Tracked<Share>,
    Tracked(content): Tracked<Content>) -> (r: Tracked<Share>)
    requires
        of(inv, gate, inv.constant().head, inv.constant().tail), has(share, inv, owner()), content.wf(inv.constant()),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let order = Release;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(gate, 0, order, Tracked(&mut c.lock.word));
        proof { share = on_exit(&mut c, share, content, inv.constant(), before, order); }
    });
    if unlock_wakes(old) { unpark(gate, Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

}
