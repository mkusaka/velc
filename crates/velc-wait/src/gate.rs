//! The lock of a private condition: at most one owner, who has the list and the
//! nodes in it, and no thread sleeps unless the owner or a wakeup on its way will
//! act for it. Only a thread with a right to use the condition may come to it.
use super::{
    Cond, Turns, enter, lock_handoff, mark,
    proof::{CallSeat, Queue, Share, dozing, kernel_calls},
    queue::Edge,
    seen::{self, Eyes},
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
        word::{Permission, unsigned},
    },
    seen::{moored, wider},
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

/// The promise of a caller of C, once for each call: this is a live private condition
/// that `pthread_cond_init` or its static initializer made, and it lives until the
/// right ends that `live` gives for this. Verified code cannot make one.
#[verifier::external_body]
#[allow(dead_code)]
pub(super) tracked struct Promise { no_copy: NoCopy }

impl Promise {
    pub uninterp spec fn names(self) -> Cond;
}

/// The ends of the list and the ghost state of the condition that the caller promised.
/// The promise is used up, so there is one right for each call.
///
/// # Safety
/// The promise is true.
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn live(c: &Cond, _promise: Tracked<Promise>) -> (r: (Edge, Edge, Tracked<&'static Gate>, Tracked<Right>))
    requires _promise@.names() == *c, c.shared == 0,
    ensures
        r.0 == c.head.place(), r.1 == c.tail.place(), of(r.2@, &c.gate, r.0, r.1), may_use(r.3@, r.2@),
        r.0@.addr != 0, r.0@.addr % 8 == 0, r.1@.addr == r.0@.addr + 16,
{
    (c.head.get(), c.tail.get(), Tracked::assume_new(), Tracked::assume_new())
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
    #[allow(dead_code)] // Only the proof reads it.
    pub call: Ghost<nat>,
    #[allow(dead_code)] // Only the proof reads it.
    pub ticket: Tracked<&'a mut Option<CallSeat>>,
    /// Here and not in `Kept`: with another type there rustc makes other code for a wait.
    #[allow(dead_code)] // Only the proof reads it.
    pub eyes: Tracked<&'a mut Eyes>,
    /// What it had seen at the beginning.
    #[allow(dead_code)]
    pub start: Ghost<Eyes>,
}

impl Turns for Entrance<'_> {
    /// Whether the thread tried before, and its share.
    type Kept = (bool, Tracked<Share>);
    type Got = Tracked<(Share, Content)>;
    /// The last one says that `eyes` stays the same reference.
    type Fixed = (GateNames, int, nat, Eyes, Eyes);

    #[verifier::prophetic]
    #[inline(always)]
    open(super) spec fn fixed(self) -> Self::Fixed {
        (self.inv@.constant(), self.id@, self.call@, self.start@, *final(self.eyes@))
    }

    #[inline(always)]
    open(super) spec fn waits(self, kept: Self::Kept) -> bool {
        let k = self.inv@.constant();
        &&& of(self.inv@, self.gate, k.head, k.tail)
        &&& kept.1@.id() == self.id@ && awaits(kept.1@, k) && (!kept.0 ==> has(kept.1@, self.inv@, nothing()))
        &&& *self.ticket@ is Some && self.ticket@->0.id() == k.lock.calls && self.ticket@->0.key() == self.call@
        &&& moored(*self.eyes@) && wider(self.start@, *self.eyes@)
    }

    #[inline(always)]
    open(super) spec fn ends(self, got: Self::Got) -> bool {
        got@.0.id() == self.id@ && has(got@.0, self.inv@, owner()) && got@.1.wf(self.inv@.constant())
            && *self.ticket@ is None && moored(*self.eyes@) && wider(self.start@, *self.eyes@)
    }

    #[inline(always)]
    fn turn(&mut self, kept: Self::Kept) -> (r: Result<Self::Got, Self::Kept>) {
        hide(super::proof::history::history);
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
            got = seen::exchange(self.gate, 0, want, order, Tracked(&mut c.lock.word), Tracked(&mut *self.eyes.borrow_mut()));
            proof {
                if got is Ok {
                    let tracked ticket = self.ticket.borrow_mut().tracked_take();
                    let tracked (m, all) = on_enter(&mut c, mine.tracked_take(), ticket, inv.constant(), before, !resumed, order);
                    assert(c.lock.calls.trace.now().admitted.contains(self.call@));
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
            set = seen::exchange(self.gate, seen, expected, Release, Tracked(&mut c.lock.word), Tracked(&mut *self.eyes.borrow_mut()));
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
    Tracked(share): Tracked<Share>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<(Share, Content)>)
    requires
        of(inv, gate, inv.constant().head, inv.constant().tail), may_use(*_right, inv), has(share, inv, nothing()),
        moored(*old(eyes)),
    ensures r@.0.id() == share.id(), has(r@.0, inv, owner()), r@.1.wf(inv.constant()), moored(*final(eyes)),
        wider(*old(eyes), *final(eyes)),
{
    let tracked credit = vstd::invariant::create_open_invariant_credit();
    let tracked mut ticket = None;
    proof {
        open_atomic_invariant_in_proof!(credit => inv => c => {
            ticket = Some(c.lock.calls.register(inv.constant().lock.calls, c.lock.history.now()));
        });
    }
    let mut way = Entrance { gate, inv: Tracked(inv), id: Ghost(share.id()), call: Ghost(ticket->0.key()),
        ticket: Tracked(&mut ticket), start: Ghost(*eyes), eyes: Tracked(eyes) };
    enter(&mut way, (false, Tracked(share)))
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
    Tracked(content): Tracked<Content>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Share>)
    requires
        of(inv, gate, inv.constant().head, inv.constant().tail), has(share, inv, owner()), content.wf(inv.constant()), moored(*old(eyes)),
    ensures r@.id() == share.id(), has(r@, inv, nothing()), moored(*final(eyes)), wider(*old(eyes), *final(eyes)),
{
    let tracked mut share = share;
    let order = Release;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = seen::swap(gate, 0, order, Tracked(&mut c.lock.word), Tracked(eyes));
        proof { share = on_exit(&mut c, share, content, inv.constant(), before, order); }
    });
    if unlock_wakes(old) { unpark(gate, Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

}
