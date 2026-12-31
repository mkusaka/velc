//! The lock of the library's own short critical sections.
//!
//! A waiter spins for a moment and then sleeps, so that a holder which lost
//! its processor gets it back, whatever the priorities are.
//!
//! The verified functions work for every interleaving: at most one thread owns
//! the lock, and no thread sleeps unless the owner or a wakeup on its way will
//! act for it (`steps.rs`). They do nothing to the lock but these steps, and a
//! thread cannot forget what it owes (`shared.rs`). Trust boundary: the atomic
//! word (`word.rs`) and the futex system call (`futex.rs`). Whoever releases a lock
//! has to show the `Key` that it got with it. The key includes the storage slot
//! received from the preceding release (or from initialization).
#![allow(dead_code)]
use crate::pocket::{Pocket, Ticket as StorageTicket};
use core::mem::ManuallyDrop;
use core::sync::atomic::{AtomicI32, Ordering};
use vstd::{invariant::open_atomic_invariant, prelude::*};

// With a path, its modules are beside it wherever this file is included.
#[path = "proof.rs"]
pub mod proof;
#[cfg(verus_keep_ghost)]
use proof::view::Transfer;
use proof::{word::signed, *};
#[cfg(verus_keep_ghost)]
use vstd::{invariant::InvariantPredicate, resource::Loc as SlotId};
#[cfg(not(verus_keep_ghost))]
struct SlotId;

kernel_calls! {
    signed, AtomicI32, i32;
    wait(a, op, value, _time) if true => {
        futex(a, op, value);
        0
    }
    wake(a: &AtomicI32 => signed::id, _op, _n) if _op == 129 && _n == 1 => { wake(a) }
}
dozing! { signed, AtomicI32, i32; Signed; s => s.lock.word, s.lock.queue }

verus! {
const FREE: i32 = 0;
const HELD: i32 = 1;
/// Held, and some thread may sleep.
const AWAITED: i32 = 2;
const SPINS: u32 = 100;

#[verifier::external_body]
#[inline(always)]
fn pause() {
    core::hint::spin_loop();
}

#[inline(always)]
spec fn place(k: SignedNames) -> (int, u32) { (k.lock.word, k.lock.flag) }
#[inline(always)]
spec fn sleeps_at(k: SignedNames, value: int) -> bool { (k.lock.view)(value) == awaited() }
#[inline(always)]
spec fn awaits(share: Share, k: SignedNames) -> bool { duty(share, k.lock) }
#[inline(always)]
spec fn dozes(share: Share, k: SignedNames) -> bool { share.has(k.lock.book, nothing()) }

#[inline(always)]
proof fn on_sleep(tracked s: &mut SignedState, tracked share: Share, k: SignedNames, before: SignedState) -> (tracked out: Share)
    requires
        SignedRule::inv(k, before), same_but_queue(before.lock, old(s).lock),
        old(s).available == before.available, old(s).calls == before.calls,
        awaits(share, k), (k.lock.view)(before.lock.word.value()) == awaited(), understood(k.lock.flag),
        old(s).lock.queue@ == (Line { asleep: before.lock.queue@.asleep + 1, ..before.lock.queue@ }),
    ensures SignedRule::inv(k, *final(s)), out.id() == share.id(), dozes(out, k),
{
    let tracked out = proof::on_sleep(&mut s.lock, share, k.lock, before.lock);
    s.calls.record(None, k.calls, before.lock.history.now(), s.lock.history.now());
    out
}

#[inline(always)]
proof fn on_return(tracked s: &mut SignedState, tracked share: Share, k: SignedNames, before: SignedState, end: End) -> (tracked out: Share)
    requires
        SignedRule::inv(k, before), same_but_queue(before.lock, old(s).lock),
        old(s).available == before.available, old(s).calls == before.calls,
        dozes(share, k), ended(before.lock.queue@, old(s).lock.queue@, end),
    ensures SignedRule::inv(k, *final(s)), out.id() == share.id(), awaits(out, k),
{
    let tracked out = proof::on_return(&mut s.lock, share, k.lock, before.lock, end);
    s.calls.record(None, k.calls, before.lock.history.now(), s.lock.history.now());
    out
}

#[inline(always)]
spec fn ready(right: Storage, inv: &Signed) -> bool { right.id() == inv.constant().slot && right@ }

proof fn for_all_threads() { crate::seen::everywhere::<Signed>(); }

type AttemptRights = (Share, Option<Storage>, Option<CallSeat>);

#[inline(always)]
fn attempt(a: &AtomicI32, Tracked(inv): Tracked<&Signed>, Tracked(share): Tracked<Share>,
    Tracked(call): Tracked<Option<CallSeat>>) -> (r: (bool, Tracked<AttemptRights>))
    requires of_signed(a, inv), signed_has(share, inv, nothing()), call is Some ==> call->0.id() == inv.constant().calls,
    ensures r.1@.0.id() == share.id(), signed_has(r.1@.0, inv, if r.0 { owner() } else { nothing() }),
        r.0 ==> r.1@.1 is Some && ready(r.1@.1->0, inv),
        r.1@.2 == if r.0 { None } else { call },
{
    let tracked mut share = share;
    let tracked mut call = call;
    let tracked mut right = None;
    let tracked mut transfer = Transfer::<Storage>::prepare(None);
    let got;
    open_atomic_invariant!(inv => c => {
        let ghost before = c.lock;
        got = signed::exchange::<Storage>(a, FREE, HELD, Ordering::Acquire, Tracked(&mut c.lock.word), Tracked(&mut transfer));
        proof {
            if got is Ok {
                right = Some(transfer.open(c.available.tracked_take()));
                share = on_take(&mut c.lock, share, inv.constant().lock, before);
                let tracked mut done = None;
                vstd::modes::tracked_swap(&mut call, &mut done);
                c.calls.record(done, inv.constant().calls, before.history.now(), c.lock.history.now());
            }
        }
    });
    (got.is_ok(), Tracked((share, right, call)))
}

/// Returns as the owner.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn queue(a: &AtomicI32, Tracked(inv): Tracked<&Signed>, Tracked(share): Tracked<Share>, Tracked(call): Tracked<CallSeat>)
    -> (r: Tracked<(Share, Storage)>)
    requires of_signed(a, inv), signed_has(share, inv, nothing()), call.id() == inv.constant().calls,
    ensures r@.0.id() == share.id(), signed_has(r@.0, inv, owner()), ready(r@.1, inv),
{
    let tracked mut mine = share;
    let tracked mut call = Some(call);
    let mut spins = SPINS;
    while spins != 0
        invariant of_signed(a, inv), mine.id() == share.id(), signed_has(mine, inv, nothing()),
            call is Some, call->0.id() == inv.constant().calls,
        decreases spins,
    {
        spins -= 1;
        match signed::glance(a) {
            FREE => {
                let (got, Tracked(rest)) = attempt(a, Tracked(inv), Tracked(mine), Tracked(call));
                let tracked (share, right, waiting) = rest;
                proof { mine = share; call = waiting; }
                if got {
                    return Tracked((mine, right.tracked_unwrap()));
                }
            }
            AWAITED => break,
            _ => {}
        }
        pause();
    }
    loop
        invariant of_signed(a, inv), mine.id() == share.id(), awaits(mine, inv.constant()),
            call is Some, call->0.id() == inv.constant().calls,
    {
        let old;
        let tracked mut right = None;
        let tracked mut transfer = Transfer::<Storage>::prepare(None);
        open_atomic_invariant!(inv => c => {
            let ghost before = c.lock;
            old = signed::swap::<Storage>(a, AWAITED, Ordering::Acquire, Tracked(&mut c.lock.word), Tracked(&mut transfer));
            proof {
                if old == FREE { right = Some(transfer.open(c.available.tracked_take())); }
                mine = on_claim(&mut c.lock, mine, inv.constant().lock, before);
                let tracked done = if old == FREE { Some(call.tracked_take()) } else { None };
                c.calls.record(done, inv.constant().calls, before.history.now(), c.lock.history.now());
            }
        });
        if old == FREE {
            return Tracked((mine, right.tracked_unwrap()));
        }
        let (_, Tracked(after)) = park(a, 128, AWAITED, core::ptr::null::<u8>(), Tracked(inv), Tracked(mine));
        proof { mine = after; }
    }
}

#[inline(always)]
fn unpark(a: &AtomicI32, op: usize, Tracked(inv): Tracked<&Signed>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_signed(a, inv), op == 129, signed_has(share, inv, owing()),
    ensures r@.id() == share.id(), signed_has(r@, inv, nothing()),
{
    let tracked mut share = share;
    open_atomic_invariant!(inv => c => {
        let ghost before = c.lock;
        kernel_wake(a, op, 1, Tracked(&mut c.lock.queue));
        proof {
            share = on_wake(&mut c.lock, share, inv.constant().lock, before);
            c.calls.record(None, inv.constant().calls, before.history.now(), c.lock.history.now());
        }
    });
    Tracked(share)
}

/// The owner releases the lock and publishes the storage slot at that write.
#[inline(always)]
fn give_back(a: &AtomicI32, Tracked(inv): Tracked<&Signed>, Tracked(held): Tracked<(Share, Storage)>)
    -> (r: Tracked<Share>)
    requires of_signed(a, inv), signed_has(held.0, inv, owner()), ready(held.1, inv),
    ensures r@.id() == held.0.id(), signed_has(r@, inv, nothing()),
{
    let tracked (mut share, right) = held;
    let tracked mut transfer = Transfer::prepare(Some(right));
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c.lock;
        old = signed::swap::<Storage>(a, FREE, Ordering::Release, Tracked(&mut c.lock.word), Tracked(&mut transfer));
        proof {
            c.available = Some(transfer.sent_right());
            share = on_release(&mut c.lock, share, inv.constant().lock, before);
            c.calls.record(None, inv.constant().calls, before.history.now(), c.lock.history.now());
        }
    });
    if old == AWAITED {
        unpark(a, 129, Tracked(inv), Tracked(share))
    } else {
        Tracked(share)
    }
}

/// The lock, for code whose proofs do not know its ghost state. What a thread
/// owes at the end of each call is asserted there.
#[repr(C)]
pub struct Lock(AtomicI32, Ghost<Option<SlotId>>);

/// The existing invariant of this live lock, now also naming its storage slot.
#[verifier::external_body]
#[inline(always)]
fn live_signed(_lock: &Lock) -> (r: Tracked<&'static Signed>)
    ensures of_signed(&_lock.0, r@), _lock.storage_slot() is Some ==> r@.constant().slot == _lock.storage_slot()->0,
{
    Tracked::assume_new()
}

tracked struct Opened { inv: &'static Signed, share: Share, storage: Storage }

/// What the owner of a lock has, and nobody else: it cannot be copied. It has no
/// value at run time.
#[must_use]
pub struct Key(Tracked<Opened>);

impl Key {
    #[inline(always)]
    pub closed spec fn opens(self, lock: &Lock) -> bool {
        &&& of_signed(&lock.0, self.0@.inv) && signed_has(self.0@.share, self.0@.inv, owner())
        &&& self.0@.storage.id() == self.0@.inv.constant().slot
        &&& lock.storage_slot() is Some ==> self.0@.storage.id() == lock.storage_slot()->0
    }

    #[inline(always)]
    pub closed spec fn slot_ready(self) -> bool { self.0@.storage@ }

    #[inline(always)]
    pub fn take_storage<R>(&mut self, Ghost(lock): Ghost<&Lock>, Tracked(pocket): Tracked<&Pocket<R>>)
        -> (r: Tracked<StorageTicket<R>>)
        requires old(self).opens(lock), old(self).slot_ready(), lock.storage_slot() == Some(pocket.pocket_name()),
        ensures final(self).opens(lock), !final(self).slot_ready(),
            r@.ticket_name() == pocket.pocket_name(), (pocket.pocket_rule())(r@.stored_right()),
    {
        let tracked credit = vstd::invariant::create_open_invariant_credit();
        Tracked(pocket.take(&mut self.0.borrow_mut().storage, credit))
    }

    #[inline(always)]
    pub fn put_storage<R>(&mut self, Ghost(lock): Ghost<&Lock>, Tracked(pocket): Tracked<&Pocket<R>>,
        Tracked(ticket): Tracked<StorageTicket<R>>)
        requires old(self).opens(lock), !old(self).slot_ready(), lock.storage_slot() == Some(pocket.pocket_name()),
            ticket.ticket_name() == pocket.pocket_name(), (pocket.pocket_rule())(ticket.stored_right()),
        ensures final(self).opens(lock), final(self).slot_ready(),
    {
        let tracked credit = vstd::invariant::create_open_invariant_credit();
        proof { pocket.put(&mut self.0.borrow_mut().storage, ticket, credit); }
    }
}

/// No method, since the two compilers would give its symbol different names.
#[cold]
#[inline(never)]
fn wait(a: &AtomicI32, Tracked(inv): Tracked<&Signed>, Tracked(share): Tracked<Share>, Tracked(call): Tracked<CallSeat>)
    -> (r: Tracked<(Share, Storage)>)
    requires of_signed(a, inv), signed_has(share, inv, nothing()), call.id() == inv.constant().calls,
    ensures r@.0.id() == share.id(), signed_has(r@.0, inv, owner()), ready(r@.1, inv),
{
    queue(a, Tracked(inv), Tracked(share), Tracked(call))
}

impl Lock {
    /// No `Default`: a static needs a constant, and nobody asks for the other.
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self(AtomicI32::new(FREE), Ghost(None))
    }

    #[inline(always)]
    pub const fn with_storage(Tracked(slot): Tracked<Storage>) -> (r: Self)
        requires slot@,
        ensures r.storage_slot() == Some(slot.id()),
    {
        Self(AtomicI32::new(FREE), Ghost(Some(slot.id())))
    }

    #[inline(always)]
    pub closed spec fn storage_slot(self) -> Option<SlotId> { self.1@ }

    #[inline(always)]
    pub fn try_acquire(&self) -> (r: Option<Key>)
        ensures r matches Some(key) ==> key.opens(self) && key.slot_ready(),
    {
        let Tracked(inv) = live_signed(self);
        let tracked share = no_share(inv.constant().lock.book);
        let ghost id = share.id();
        let (got, Tracked(result)) = attempt(&self.0, Tracked(inv), Tracked(share), Tracked(None));
        let tracked (rest, right, _) = result;
        if got {
            Some(Key(Tracked(Opened { inv, share: rest, storage: right.tracked_unwrap() })))
        } else {
            assert(rest.id() == id && signed_has(rest, inv, nothing()));
            None
        }
    }

    #[inline(always)]
    pub fn acquire(&self) -> (r: Key)
        ensures r.opens(self), r.slot_ready(),
    {
        let Tracked(inv) = live_signed(self);
        let tracked share = no_share(inv.constant().lock.book);
        let ghost id = share.id();
        let tracked mut call = None;
        let tracked credit = vstd::invariant::create_open_invariant_credit();
        proof {
            open_atomic_invariant_in_proof!(credit => inv => c => {
                call = Some(c.calls.register(inv.constant().calls, c.lock.history.now()));
            });
        }
        let (got, Tracked(result)) = attempt(&self.0, Tracked(inv), Tracked(share), Tracked(call));
        let tracked (rest, right, waiting) = result;
        let Tracked(open) = if got { Tracked((rest, right.tracked_unwrap())) }
            else { wait(&self.0, Tracked(inv), Tracked(rest), Tracked(waiting.tracked_unwrap())) };
        let tracked (share, storage) = open;
        assert(share.id() == id && signed_has(share, inv, owner()));
        Key(Tracked(Opened { inv, share, storage }))
    }

    /// The owner releases the lock. Its memory may be gone before the wakeup,
    /// which uses only the address.
    #[inline(always)]
    pub fn release(&self, key: Key)
        requires key.opens(self), key.slot_ready(),
    {
        let Key(Tracked(opened)) = key;
        let tracked Opened { inv, share, storage } = opened;
        let ghost id = share.id();
        let Tracked(_share) = give_back(&self.0, Tracked(inv), Tracked((share, storage)));
        assert(_share.id() == id && signed_has(_share, inv, nothing()));
    }
}

}

const _: () = {
    assert!(size_of::<Lock>() == size_of::<AtomicI32>());
    assert!(align_of::<Lock>() == align_of::<AtomicI32>());
};

impl Lock {
    /// The lock in a word that several components know by its address.
    #[inline(always)]
    pub fn from_word(word: &AtomicI32) -> &Self {
        // SAFETY: the first field is the entire word and the ghost field is empty.
        unsafe { &*core::ptr::from_ref(word).cast::<Self>() }
    }
    /// Get the lock and keep it beyond this call, as before a fork.
    #[inline(always)]
    pub fn close(&self) {
        let _ = ManuallyDrop::new(self.acquire());
    }
    /// Release what `close` got. Its key ended with that call, so this is the only
    /// place that makes one.
    ///
    /// # Safety
    /// The thread, or in the child of a fork its copy, called `close` on this lock
    /// and did not open it since.
    #[inline(always)]
    pub unsafe fn reopen(&self) {
        self.release(Key(Tracked::assume_new()));
    }
    /// Owns the lock until the guard goes out of scope.
    #[inline(always)]
    pub fn guard(&self) -> Guard<'_> {
        Guard {
            lock: self,
            key: ManuallyDrop::new(self.acquire()),
        }
    }
    #[inline(always)]
    pub fn held(&self) -> bool {
        self.0.load(Ordering::Relaxed) != FREE
    }
}

verus! {

pub struct Guard<'a> {
    lock: &'a Lock,
    key: ManuallyDrop<Key>,
}

impl Lock {
    /// A guard whose key can briefly lend its slot to checked code.
    #[inline(always)]
    pub fn checked_guard(&self) -> (r: Guard<'_>)
        ensures r.guard_word() == self, r.guard_key().opens(self), r.guard_key().slot_ready(),
    {
        Guard::pack(self, self.acquire())
    }
}

impl<'a> Guard<'a> {
    #[inline(always)]
    pub closed spec fn guard_word(self) -> &'a Lock { self.lock }
    #[inline(always)]
    pub uninterp spec fn guard_key(self) -> Key;

    #[verifier::external_body]
    #[inline(always)]
    fn pack(lock: &'a Lock, key: Key) -> (r: Self)
        ensures r.guard_word() == lock, r.guard_key() == key,
    {
        Self { lock, key: ManuallyDrop::new(key) }
    }

    /// # Safety
    /// Do not move or replace this key. Restore this guard's original key,
    /// with its slot ready, before the guard can be dropped on any path.
    #[verifier::external_body]
    #[inline(always)]
    pub unsafe fn borrow_guard_key(&mut self) -> (r: &mut Key)
        ensures *r == old(self).guard_key(), *final(r) == final(self).guard_key(),
            final(self).guard_word() == old(self).guard_word(),
    {
        &mut self.key
    }
}

}

impl Drop for Guard<'_> {
    #[inline(always)]
    fn drop(&mut self) {
        // SAFETY: nothing uses the key afterwards.
        self.lock
            .release(unsafe { ManuallyDrop::take(&mut self.key) });
    }
}

// Plain `inline` keeps the name local: `release` is inlined into destructors,
// which rustc treats as reachable from other crates.
#[cold]
#[inline]
fn wake(word: *const AtomicI32) {
    futex(word, 129, 1); // FUTEX_WAKE_PRIVATE
}

#[inline(always)]
fn futex(word: *const AtomicI32, operation: usize, value: i32) {
    // SAFETY: the kernel only compares the word. There is no timeout.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("syscall", inlateout("rax") 202usize => _, in("rdi") word, in("rsi") operation,
            in("rdx") value as usize, in("r10") 0usize, lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        core::arch::asm!("svc 0", in("x8") 98usize, inlateout("x0") word => _, in("x1") operation,
            in("x2") value as usize, in("x3") 0usize, options(nostack));
    }
}
