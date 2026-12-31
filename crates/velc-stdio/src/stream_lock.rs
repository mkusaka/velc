#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
#[cfg(verus_keep_ghost)]
use velc_lock::proof::{signed_has as has, view::Transfer};
use velc_lock::proof::{word::unsigned, *};
use vstd::{invariant::open_atomic_invariant, prelude::*};

kernel_calls! {
    unsigned, AtomicU32, u32;
    wait(a, op, value, _time) if true => {
        futex(a, op as i32, value);
        0
    }
    wake(a: &AtomicU32 => unsigned::id, op, n) if true => { futex(a, op as i32, n) }
}
parking! { unsigned, AtomicU32, u32; wake(op) if true }

// One C-owner witness at the release boundary; erase it as the original share.
#[cfg(verus_keep_ghost)]
type ReleaseRight = (Share, Storage);
#[cfg(not(verus_keep_ghost))]
type ReleaseRight = Share;

verus! {
const ID_MASK: u32 = 0x7fff_ffff;
#[inline(always)]
fn take_depth(depth:u64,recursive:bool)->(r:Option<u64>)
 ensures r.is_none()==(recursive&&depth==u64::MAX),
 r.is_some() ==> r.unwrap()==if recursive{depth as int+1}else{1int}
{if recursive{if depth==u64::MAX{None}else{Some(depth+1)}}else{Some(1)}}
#[inline(always)]
fn remaining_depth(depth:u64)->(r:u64)
 requires depth>0
 ensures r+1==depth
{depth-1}
#[inline(always)]
fn owner_id(word:u32)->(r:u32)
 ensures r==word&0x7fff_ffff, r<=0x7fff_ffff,
{assert((word&0x7fff_ffffu32)<=0x7fff_ffffu32) by(bit_vector);word&0x7fff_ffff}
#[inline(always)]
fn mark_waiter(word:u32)->(r:u32)
 ensures r==word|0x8000_0000,r&0x7fff_ffff==word&0x7fff_ffff,r&0x8000_0000!=0,
{
 assert(((word|0x8000_0000u32)&0x7fff_ffffu32)==word&0x7fff_ffffu32) by(bit_vector);
 assert((word|0x8000_0000u32)&0x8000_0000u32!=0) by(bit_vector);
 word|0x8000_0000
}
#[inline(always)]
fn wake_needed(word:u32)->(r:bool)
 ensures r==(word&0x8000_0000!=0),
{word&0x8000_0000!=0}

proof fn high_bit(word:u32)
 ensures (word&0x8000_0000!=0)==(word>=0x8000_0000),
{assert((word&0x8000_0000u32!=0)==(word>=0x8000_0000u32)) by(bit_vector);}

/// Gets the free lock for `id`.
#[inline(always)]
fn attempt(a: &AtomicU32, id: u32, Tracked(inv): Tracked<&Marked>, Tracked(share): Tracked<Share>,
    Tracked(call): Tracked<Option<CallSeat>>, #[cfg(verus_keep_ghost)] Tracked(slot): Tracked<&mut Option<Storage>>) -> (r: (bool, Tracked<(Share, Option<CallSeat>)>))
    requires of_unsigned(a, inv, marked(), 128), 0 < id < 0x8000_0000, has(share, inv, nothing()),
        call is Some ==> call->0.id() == inv.constant().lock.calls,
        *old(slot) is None,
    ensures r.1@.0.id() == share.id(), has(r.1@.0, inv, if r.0 { owner() } else { nothing() }),
        r.1@.1 == if r.0 { None } else { call },
        if r.0 { *final(slot) is Some && holds_slot(final(slot)->0, inv) } else { *final(slot) is None },
{
    let tracked mut share = share;
    let tracked mut call = call;
    let tracked mut transfer = Transfer::<Storage>::prepare(None);
    let got;
    open_atomic_invariant!(inv => c => {
        let ghost before = c.lock;
        got = unsigned::exchange(a, 0, id, Ordering::Acquire, Tracked(&mut c.lock.word), #[cfg(verus_keep_ghost)] { Tracked(&mut transfer) });
        proof {
            if got is Ok {
                *slot = Some(transfer.open(c.available.tracked_take()));
                let tracked mut done = None;
                vstd::modes::tracked_swap(&mut call, &mut done);
                share = on_take(&mut c.lock, share, inv.constant().lock, before, done);
            }
        }
    });
    (got.is_ok(), Tracked((share, call)))
}

/// Waits until `id` owns the lock. A contended acquirer keeps the mark when it
/// gets the lock, so waking just one thread does not strand the others.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn contend(a: &AtomicU32, id: u32, Tracked(inv): Tracked<&Marked>, Tracked(share): Tracked<Share>,
    Tracked(call): Tracked<CallSeat>, #[cfg(verus_keep_ghost)] Tracked(slot): Tracked<&mut Option<Storage>>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked(), 128), has(share, inv, nothing()), call.id() == inv.constant().lock.calls,
        *old(slot) is None,
    ensures r@.id() == share.id(), has(r@, inv, owner()), *final(slot) is Some && holds_slot(final(slot)->0, inv),
{
    let pending = mark_waiter(id);
    proof { high_bit(pending); }
    let tracked mut mine = share;
    let tracked mut call = Some(call);
    loop
        invariant
            of_unsigned(a, inv, marked(), 128), pending >= 0x8000_0000, mine.id() == share.id(), may_owe(mine, inv),
            call is Some, call->0.id() == inv.constant().lock.calls, *slot is None,
    {
        let got;
        let tracked mut transfer = Transfer::<Storage>::prepare(None);
        open_atomic_invariant!(inv => c => {
            let ghost before = c.lock;
            got = unsigned::exchange(a, 0, pending, Ordering::Acquire, Tracked(&mut c.lock.word), #[cfg(verus_keep_ghost)] { Tracked(&mut transfer) });
            proof {
                if got is Ok {
                    *slot = Some(transfer.open(c.available.tracked_take()));
                    let key = call->0.key();
                    mine = on_claim(&mut c.lock, mine, inv.constant().lock, before, Some(call.tracked_take()));
                    assert(c.lock.calls.trace.now().admitted.contains(key));
                }
            }
        });
        let previous = match got {
            Ok(_) => return Tracked(mine),
            Err(owner) => owner,
        };
        let wait = mark_waiter(previous);
        proof { high_bit(wait); }
        let mut ready = wait == previous;
        if !ready {
            let set;
            let tracked mut transfer = Transfer::<Storage>::prepare(None);
            open_atomic_invariant!(inv => c => {
                let ghost before = c.lock;
                set = unsigned::exchange(a, previous, wait, Ordering::Relaxed, Tracked(&mut c.lock.word), #[cfg(verus_keep_ghost)] { Tracked(&mut transfer) });
                proof {
                    if set is Ok {
                        mine = on_claim(&mut c.lock, mine, inv.constant().lock, before, None);
                    }
                }
            });
            ready = set.is_ok();
        }
        if ready {
            let Tracked(after) = park(a, 128, wait, Tracked(inv), Tracked(mine));
            proof { mine = after; }
        }
    }
}

/// The owner releases the lock.
#[inline(always)]
fn give_back(a: &AtomicU32, Tracked(inv): Tracked<&Marked>, Tracked(share): Tracked<Share>,
    #[cfg(verus_keep_ghost)] Tracked(slot): Tracked<Storage>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked(), 128), has(share, inv, owner()), holds_slot(slot, inv),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let tracked mut transfer = Transfer::<Storage>::prepare(Some(slot));
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c.lock;
        old = unsigned::swap(a, 0, Ordering::Release, Tracked(&mut c.lock.word), #[cfg(verus_keep_ghost)] { Tracked(&mut transfer) });
        proof {
            c.available = Some(transfer.sent_right());
            share = on_release(&mut c.lock, share, inv.constant().lock, before);
        }
    });
    proof { high_bit(old); }
    if wake_needed(old) {
        unpark(a, 129, Tracked(inv), Tracked(share))
    } else {
        Tracked(share)
    }
}

/// The owner ended. No thread has this number, so nobody gets the lock any more. The mark
/// is there because a thread that waits for the lock leaves it.
const ENDED: u32 = 0xc000_0000;

/// The owner ends and never gives the lock back. Nobody has to wake those who wait.
#[inline(always)]
fn abandon(a: &AtomicU32, Tracked(inv): Tracked<&Marked>)
    requires of_unsigned(a, inv, marked(), 128),
{
    let Tracked(share) = arrive(Tracked(inv));
    let tracked mut transfer = Transfer::<Storage>::prepare(None);
    open_atomic_invariant!(inv => c => {
        let ghost before = c.lock;
        let _old = unsigned::swap(a, ENDED, Ordering::Relaxed, Tracked(&mut c.lock.word), #[cfg(verus_keep_ghost)] { Tracked(&mut transfer) });
        proof {
            // Terminal value: no later acquire can take a slot from this word.
            c.available = None;
            let tracked _share = on_claim(&mut c.lock, share, inv.constant().lock, before, None);
        }
    });
}

// Keep the futex word at the address passed into the hot lock path.
#[repr(C)]
pub(super) struct Lock {
    owner: AtomicU32,
    depth: AtomicU64,
}

/// The share and slot from the successful exchange, not inferred from a load.
#[allow(dead_code)] // Read by proofs.
pub(super) tracked struct Fresh<'a> {
    inv: &'a Marked,
    share: Share,
    slot: Storage,
    ghost tid: u32,
}

impl Fresh<'_> {
    pub(super) closed spec fn number(self) -> u32 { self.tid }

    pub(super) closed spec fn opens(self, lock: &Lock) -> bool {
        of_unsigned(&lock.owner, self.inv, marked(), 128) && has(self.share, self.inv, owner()) && holds_slot(self.slot, self.inv)
    }
}

impl Lock {
    /// Gets the free lock. The word had the value `seen` a moment ago.
    #[inline(always)]
    fn try_own(&self, id: u32, seen: u32) -> bool
        requires 0 < id < 0x8000_0000,
    {
        if seen != 0 {
            return false;
        }
        let Tracked(inv) = live_marked(&self.owner);
        let Tracked(share) = arrive(Tracked(inv));
        let ghost me = share.id();
        let tracked mut slot = None;
        let (got, Tracked(rest)) = attempt(&self.owner, id, Tracked(inv), Tracked(share), Tracked(None), #[cfg(verus_keep_ghost)] { Tracked(&mut slot) });
        let tracked (rest, _) = rest;
        told(got, Ghost(me), Tracked(inv), Tracked(rest))
    }

    /// Returns as the owner.
    #[inline(always)]
    fn own(&self, id: u32, seen: u32) -> (r: Tracked<Fresh<'_>>)
        requires 0 < id < 0x8000_0000,
        ensures r@.opens(self), r@.number() == id,
    {
        let Tracked(inv) = live_marked(&self.owner);
        let Tracked(share) = arrive(Tracked(inv));
        let ghost me = share.id();
        let tracked mut call = None;
        let tracked credit = vstd::invariant::create_open_invariant_credit();
        proof {
            open_atomic_invariant_in_proof!(credit => inv => c => {
                call = Some(c.lock.calls.register(inv.constant().lock.calls, c.lock.history.now()));
            });
        }
        let tracked mut slot = None;
        let (got, Tracked(rest)) = if seen == 0 { attempt(&self.owner, id, Tracked(inv), Tracked(share), Tracked(call), #[cfg(verus_keep_ghost)] { Tracked(&mut slot) }) }
            else { (false, Tracked((share, call))) };
        let tracked (rest, waiting) = rest;
        let Tracked(share) = if got { Tracked(rest) }
            else { self.contended(id, Tracked(inv), Tracked(rest), Tracked(waiting.tracked_unwrap()), #[cfg(verus_keep_ghost)] { Tracked(&mut slot) }) };
        assert(share.id() == me && has(share, inv, owner()));
        Tracked(Fresh { inv, share, slot: slot.tracked_unwrap(), tid: id })
    }

    #[verifier::assume_unsupported_attributes]
    #[unsafe(export_name = "__velc_stream_contended")]
    fn contended(&self, id: u32, Tracked(inv): Tracked<&Marked>, Tracked(share): Tracked<Share>,
        Tracked(call): Tracked<CallSeat>, #[cfg(verus_keep_ghost)] Tracked(slot): Tracked<&mut Option<Storage>>) -> (r: Tracked<Share>)
        requires of_unsigned(&self.owner, inv, marked(), 128), has(share, inv, nothing()), call.id() == inv.constant().lock.calls,
            *old(slot) is None,
        ensures r@.id() == share.id(), has(r@, inv, owner()), *final(slot) is Some && holds_slot(final(slot)->0, inv),
    {
        contend(&self.owner, id, Tracked(inv), Tracked(share), Tracked(call), #[cfg(verus_keep_ghost)] { Tracked(slot) })
    }

    /// The owner gives the lock back.
    #[inline(always)]
    fn free(&self, Tracked(inv): Tracked<&Marked>, Tracked(held): Tracked<ReleaseRight>)
        requires of_unsigned(&self.owner, inv, marked(), 128), has(held.0, inv, owner()), holds_slot(held.1, inv),
    {
        let tracked (share, slot) = held;
        let Tracked(_share) = give_back(&self.owner, Tracked(inv), Tracked(share), #[cfg(verus_keep_ghost)] { Tracked(slot) });
        assert(_share.id() == held.0.id() && has(_share, inv, nothing()));
    }
}
}
const _: () = assert!(core::mem::offset_of!(Lock, owner) == 0);

use velc_lock::threads::{MODE, ModeSample};

use velc_lock::seen::Hand;

verus! {
#[inline(always)]
fn no_hand<'a>() -> Tracked<Option<&'a Hand>> { Tracked(None) }

impl Lock {
    // The recursive path only recognizes a prior acquisition, so it returns no share.
    #[inline(always)]
    fn acquire(&self, Tracked(hand): Tracked<Option<&Hand>>) -> (r: (bool, Tracked<Option<Fresh<'_>>>))
        ensures
            r.0 == r.1@.is_some(),
            r.1@ matches Some(key) ==> key.opens(self) && (hand matches Some(h) ==> key.number() == h.number()),
    {
        let id = tid_for(Tracked(hand));
        let previous = self.owner.load(Ordering::Relaxed);
        if owner_id(previous) == id {
            return (false, Tracked(None));
        }
        let Tracked(key) = self.own(id, previous);
        self.depth.store(1, Ordering::Relaxed);
        (true, Tracked(Some(key)))
    }

    #[inline(never)]
    #[verifier::assume_unsupported_attributes]
    #[unsafe(export_name = "__velc_stream_enter")]
    fn enter(&self, Tracked(hand): Tracked<Option<&Hand>>) -> (r: (bool, Tracked<Option<Fresh<'_>>>))
        ensures
            r.0 == r.1@.is_some(),
            r.1@ matches Some(key) ==> key.opens(self) && (hand matches Some(h) ==> key.number() == h.number()),
    {
        note_threads();
        self.acquire(Tracked(hand))
    }

    /// Drop one level, reporting whether this was the last observed level.
    #[inline(always)]
    fn lower_depth(&self) -> (r: (bool, Ghost<u64>))
        ensures r.0 == (r.1@ == 1),
    {
        let depth = self.depth.load(Ordering::Relaxed);
        if depth == 0 {
            return (false, Ghost(depth));
        }
        let left = remaining_depth(depth);
        self.depth.store(left, Ordering::Relaxed);
        (left == 0, Ghost(depth))
    }

    /// An automatic holder gives back the share it got, never a C caller's share.
    #[inline(never)]
    #[verifier::assume_unsupported_attributes]
    #[unsafe(export_name = "__velc_stream_leave")]
    fn leave(&self, Tracked(key): Tracked<Option<Fresh<'_>>>)
        requires key matches Some(k) && k.opens(self),
    {
        let (last, Ghost(depth)) = self.lower_depth();
        if last {
            assert(depth == 1);
            let tracked k = key.tracked_unwrap();
            self.free(Tracked(k.inv), Tracked((k.share, k.slot)));
        }
    }
}

/// Sticky across close and fork: the child must also respect inherited locks.
exec static SHARED: AtomicBool = AtomicBool::new(false);
/// Before publishing a cookie, whose callbacks may start the first thread.
#[inline(always)]
pub(super) fn end_elision() {
    SHARED.store(true, Ordering::Release);
}
/// Both observations needed for eliding a FILE lock. This is not a loan of
/// the FILE: exclusion must last across the operation, as in B8 and B13.
#[allow(dead_code)] // Used only by the verifier.
pub(super) tracked struct Elision {
    mode: ModeSample,
    ghost shared: bool,
}

impl Elision {
    pub(super) closed spec fn permits(self) -> bool { self.mode.unthreaded() && !self.shared }
}

#[inline(always)]
pub(super) fn elision() -> (r: (bool, Tracked<Option<Elision>>))
    ensures r.0 == r.1@.is_some(), r.1@ matches Some(e) ==> e.permits(),
{
    let (threaded, Tracked(mode)) = MODE.sample();
    if threaded {
        return (false, Tracked(None));
    }
    let shared = SHARED.load(Ordering::Relaxed);
    if shared {
        return (false, Tracked(None));
    }
    let tracked witness = Elision { mode, shared };
    (true, Tracked(Some(witness)))
}

#[inline(always)]
pub(super) fn alone() -> bool {
    elision().0
}
#[inline(always)]
fn note_threads() {
    if !SHARED.load(Ordering::Relaxed) && MODE.threaded() {
        end_elision();
    }
}
}
impl Lock {
    pub(super) const fn new() -> Self {
        Self {
            owner: AtomicU32::new(0),
            depth: AtomicU64::new(0),
        }
    }
    #[inline(always)]
    fn increment(&self) -> bool {
        let Some(depth) = take_depth(self.depth.load(Ordering::Relaxed), true) else {
            return false;
        };
        self.depth.store(depth, Ordering::Relaxed);
        true
    }
    #[inline(always)]
    pub(super) fn try_manual(&self) -> Option<bool> {
        note_threads();
        let id = tid();
        let previous = self.owner.load(Ordering::Relaxed);
        if owner_id(previous) == id {
            return self.increment().then_some(false);
        }
        if !self.try_own(id, previous) {
            return None;
        }
        self.depth.store(1, Ordering::Relaxed);
        Some(true)
    }
    /// Both answer whether the thread did not have the lock before.
    #[inline(always)]
    pub(super) fn manual(&self) -> bool {
        note_threads();
        let new = self.acquire(no_hand()).0;
        if !new {
            // At u64::MAX the owner spins; it cannot unlock from inside this call.
            while !self.increment() {
                core::hint::spin_loop();
            }
        }
        new
    }
    /// Whether `release` gives the lock back.
    #[inline(always)]
    pub(super) fn last(&self) -> bool {
        owner_id(self.owner.load(Ordering::Relaxed)) == tid()
            && self.depth.load(Ordering::Relaxed) == 1
    }
    /// The thread that has the lock ends.
    pub(super) fn end(&self) {
        abandon(&self.owner, live_marked(&self.owner));
    }
    #[inline(always)]
    fn release_current(&self) {
        if self.lower_depth().0 {
            // Only the thread whose number is in the word gets here, with the last
            // of its uses. Under C3 the caller still holds the share and slot
            // from its acquisition, which may have been in a separate call.
            self.free(live_marked(&self.owner), Tracked::assume_new());
        }
    }
    /// Forget owners that exist only in the parent of a fork.
    pub(super) fn reset(&self) {
        self.depth.store(0, Ordering::Relaxed);
        self.owner.store(0, Ordering::Release);
    }
    #[unsafe(export_name = "__velc_stream_release")]
    pub(super) fn release(&self) {
        if owner_id(self.owner.load(Ordering::Relaxed)) == tid() {
            self.release_current();
        }
    }
}
verus! {
pub(super) struct Guard<'a> {
    lock: &'a Lock,
    acquired: bool,
    #[allow(dead_code)] // Read by proofs.
    key: Tracked<Option<Fresh<'a>>>,
    #[allow(dead_code)] // Read by proofs.
    active: Ghost<bool>,
    // Like a standard mutex guard, it cannot be moved to another thread.
    thread_bound: PhantomData<*mut ()>,
}

impl Guard<'_> {
    pub(super) closed spec fn valid(self) -> bool { self.fits_stream_lock(self.lock) }

    pub(super) closed spec fn admission(self, name: int) -> bool {
        self.valid() && self.active@ && self.lock.name() == name
    }

    pub(super) closed spec fn fits_stream_lock(self, lock: &Lock) -> bool {
        &&& self.lock == lock
        &&& self.acquired == self.key@.is_some()
        &&& self.key@ matches Some(key) ==> key.opens(lock)
    }

    #[inline(always)]
    pub(super) fn finish(&mut self)
        requires old(self).valid(),
        ensures final(self).valid(), forall|name: int| !#[trigger] final(self).admission(name),
    {
        if self.acquired {
            let tracked key = self.key.borrow_mut().tracked_take();
            self.acquired = false;
            self.lock.leave(Tracked(Some(key)));
        }
        self.active = Ghost(false);
    }
}

impl Lock {
    pub(super) closed spec fn name(&self) -> int { unsigned::id(&self.owner) }
    #[inline(always)]
    pub(super) fn hold(&self) -> (r: Guard<'_>)
        ensures r.admission(self.name()), r.valid(),
    {
        self.hold_for(Tracked(None))
    }

    #[inline(always)]
    pub(super) fn hold_for(&self, Tracked(hand): Tracked<Option<&Hand>>) -> (r: Guard<'_>)
        ensures r.admission(self.name()), r.valid(),
    {
        let (acquired, key) = if alone() {
            (false, Tracked(None))
        } else {
            self.enter(Tracked(hand))
        };
        Guard { lock: self, acquired, key, active: Ghost(true), thread_bound: PhantomData }
    }
}
}

impl Drop for Guard<'_> {
    #[inline(always)]
    fn drop(&mut self) {
        self.finish();
    }
}
verus! {
// The owner field must not be zero or contain the waiters' bit.
#[inline(always)]
fn tid() -> (r: u32)
    ensures 0 < r <= ID_MASK,
{
    tid_for(Tracked(None))
}

#[inline(always)]
fn tid_for(Tracked(hand): Tracked<Option<&Hand>>) -> (r: u32)
    ensures 0 < r <= ID_MASK, hand matches Some(h) ==> r == h.number(),
{
    let cached = cached_tid(Tracked(hand));
    if cached != 0 && cached <= ID_MASK {
        cached
    } else {
        kernel_tid(Tracked(hand))
    }
}

#[verifier::external_body]
#[inline(always)]
fn cached_tid(Tracked(hand): Tracked<Option<&Hand>>) -> (r: u32)
    ensures hand matches Some(h) ==> (0 < r <= ID_MASK ==> r == h.number()),
{
    let cached: u32;
    // Same x86-64 TCB as velc runtime/thread: offset 48 is installed before
    // managed startup, CLONE_PARENT_SETTID, and refreshed on fork. My slot
    // is valid for this thread's FS lifetime, never stored process-wide.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {0:e}, fs:[48]",out(reg)cached,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            cached = crate::arch::thread_record()
                .add(48)
                .cast::<u32>()
                .read_volatile() as _;
        }
    }
    cached
}

// Linux gettid supplies the live task's number (F8).
#[verifier::external_body]
#[verifier::assume_unsupported_attributes]
#[unsafe(export_name = "__velc_stream_kernel_tid")]
fn kernel_tid(Tracked(hand): Tracked<Option<&Hand>>) -> (r: u32)
    ensures 0 < r < 0x4000_0000, hand matches Some(h) ==> r == h.number(),
{
    // Last-thread pthread_exit clears its cached slot before ordinary exit
    // invokes stdio, while the Linux task is still alive.
    let ret: u64;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") 186u64=>ret,lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            ret = crate::arch::syscall(crate::arch::Word::word(186u64), 0, 0, 0, 0, 0, 0) as _;
        }
    }
    ret as u32
}
}
#[inline(always)]
fn futex(word: &AtomicU32, op: i32, value: u32) {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") 202u64=>_,in("rdi") word.as_ptr(),in("rsi") i64::from(op),in("rdx") u64::from(value),in("r10") 0u64,lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            let _ = crate::arch::syscall(
                crate::arch::Word::word(202u64),
                crate::arch::Word::word(word.as_ptr()),
                crate::arch::Word::word(i64::from(op)),
                crate::arch::Word::word(u64::from(value)),
                crate::arch::Word::word(0u64),
                0,
                0,
            );
        }
    }
}
core::arch::global_asm!(
    ".hidden __velc_stream_release, __velc_stream_contended, __velc_stream_kernel_tid",
    ".hidden __velc_stream_enter, __velc_stream_leave"
);
