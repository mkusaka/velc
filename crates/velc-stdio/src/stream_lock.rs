#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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

const WAITERS: u32 = 1 << 31;
const ID_MASK: u32 = WAITERS - 1;
verus! {
#[inline(always)]
fn take_depth(depth:u32,recursive:bool)->(r:Option<u32>)
 ensures r.is_none()==(recursive&&depth==u32::MAX),
 r.is_some() ==> r.unwrap()==if recursive{depth as int+1}else{1int}
{if recursive{if depth==u32::MAX{None}else{Some(depth+1)}}else{Some(1)}}
#[inline(always)]
fn remaining_depth(depth:u32)->(r:u32)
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
fn attempt(a: &AtomicU32, id: u32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: (bool, Tracked<Share>))
    requires of_unsigned(a, inv, marked(), 128), 0 < id < 0x8000_0000, has(share, inv, nothing()),
    ensures r.1@.id() == share.id(), has(r.1@, inv, if r.0 { owner() } else { nothing() }),
{
    let tracked mut share = share;
    let got;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        got = unsigned::exchange(a, 0, id, Ordering::Acquire, Tracked(&mut c.word));
        proof {
            if got is Ok {
                share = on_take(&mut c, share, inv.constant(), before);
            }
        }
    });
    (got.is_ok(), Tracked(share))
}

/// Waits until `id` owns the lock. A contended acquirer keeps the mark when it
/// gets the lock, so waking just one thread does not strand the others.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn contend(a: &AtomicU32, id: u32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked(), 128), has(share, inv, nothing()),
    ensures r@.id() == share.id(), has(r@, inv, owner()),
{
    let pending = mark_waiter(id);
    proof { high_bit(pending); }
    let tracked mut mine = share;
    loop
        invariant
            of_unsigned(a, inv, marked(), 128), pending >= 0x8000_0000, mine.id() == share.id(), may_owe(mine, inv),
    {
        let got;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            got = unsigned::exchange(a, 0, pending, Ordering::Acquire, Tracked(&mut c.word));
            proof {
                if got is Ok {
                    mine = on_claim(&mut c, mine, inv.constant(), before);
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
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                set = unsigned::exchange(a, previous, wait, Ordering::Relaxed, Tracked(&mut c.word));
                proof {
                    if set is Ok {
                        mine = on_claim(&mut c, mine, inv.constant(), before);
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
fn give_back(a: &AtomicU32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked(), 128), has(share, inv, owner()),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(a, 0, Ordering::Release, Tracked(&mut c.word));
        proof {
            share = on_release(&mut c, share, inv.constant(), before);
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
fn abandon(a: &AtomicU32, Tracked(inv): Tracked<&Shared>)
    requires of_unsigned(a, inv, marked(), 128),
{
    let Tracked(share) = arrive(Tracked(inv));
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        let _old = unsigned::swap(a, ENDED, Ordering::Relaxed, Tracked(&mut c.word));
        proof { let tracked _share = on_claim(&mut c, share, inv.constant(), before); }
    });
}

pub(super) struct Lock {
    owner: AtomicU32,
    depth: AtomicU32,
}

/// The actual successful exchange, not a second share inferred at release.
#[allow(dead_code)] // Both reads are erased with the proof.
tracked struct Opened<'a> { inv: &'a Shared, share: Share }
struct Key<'a>(Tracked<Opened<'a>>);

impl Key<'_> {
    spec fn opens(self, lock: &Lock) -> bool {
        of_unsigned(&lock.owner, self.0@.inv, marked(), 128) && has(self.0@.share, self.0@.inv, owner())
    }
}

impl Lock {
    /// Gets the free lock. The word had the value `seen` a moment ago.
    #[inline(always)]
    fn try_own(&self, id: u32, seen: u32) -> (r: Option<Key<'_>>)
        requires 0 < id < 0x8000_0000,
        ensures r matches Some(key) ==> key.opens(self),
    {
        if seen != 0 {
            return None;
        }
        let Tracked(inv) = live_marked(&self.owner);
        let Tracked(share) = arrive(Tracked(inv));
        let ghost me = share.id();
        let (got, Tracked(rest)) = attempt(&self.owner, id, Tracked(inv), Tracked(share));
        assert(rest.id() == me);
        if got {
            Some(Key(Tracked(Opened { inv, share: rest })))
        } else {
            assert(has(rest, inv, nothing()));
            None
        }
    }

    /// Returns as the owner.
    #[inline(always)]
    fn own(&self, id: u32, seen: u32) -> (r: Key<'_>)
        requires 0 < id < 0x8000_0000,
        ensures r.opens(self),
    {
        let Tracked(inv) = live_marked(&self.owner);
        let Tracked(share) = arrive(Tracked(inv));
        let ghost me = share.id();
        let (got, Tracked(rest)) =
            if seen == 0 { attempt(&self.owner, id, Tracked(inv), Tracked(share)) } else { (false, Tracked(share)) };
        let Tracked(_share) = if got { Tracked(rest) } else { self.contended(id, Tracked(inv), Tracked(rest)) };
        assert(_share.id() == me && has(_share, inv, owner()));
        Key(Tracked(Opened { inv, share: _share }))
    }

    #[verifier::assume_unsupported_attributes]
    #[unsafe(export_name = "__velc_stream_contended")]
    fn contended(&self, id: u32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
        requires of_unsigned(&self.owner, inv, marked(), 128), has(share, inv, nothing()),
        ensures r@.id() == share.id(), has(r@, inv, owner()),
    {
        contend(&self.owner, id, Tracked(inv), Tracked(share))
    }

    #[inline(always)]
    fn return_key(&self, key: Key<'_>)
        requires key.opens(self),
    {
        let Key(Tracked(opened)) = key;
        let tracked Opened { inv, share } = opened;
        self.free(Tracked(inv), Tracked(share));
    }

    /// The owner gives the lock back.
    #[inline(always)]
    fn free(&self, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
        requires of_unsigned(&self.owner, inv, marked(), 128), has(share, inv, owner()),
    {
        let Tracked(_share) = give_back(&self.owner, Tracked(inv), Tracked(share));
        assert(_share.id() == share.id() && has(_share, inv, nothing()));
    }
}
}
use velc_lock::threads::MODE;
/// Sticky across close and fork: the child must also respect inherited locks.
static SHARED: AtomicBool = AtomicBool::new(false);
/// Before publishing a backend that can run the program, even via realloc.
#[inline(always)]
pub(super) fn end_elision() {
    SHARED.store(true, Ordering::Release);
}
/// Elide only for operations that cannot call the program or start a peer.
/// See the operation list in docs/assumptions.md, B8.
#[inline(always)]
pub(super) fn alone() -> bool {
    !MODE.threaded() && !SHARED.load(Ordering::Relaxed)
}
#[inline(always)]
fn note_threads() {
    if !SHARED.load(Ordering::Relaxed) && MODE.threaded() {
        end_elision();
    }
}
impl Lock {
    pub(super) const fn new() -> Self {
        Self {
            owner: AtomicU32::new(0),
            depth: AtomicU32::new(0),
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
        self.try_own(id, previous)?;
        self.depth.store(1, Ordering::Relaxed);
        Some(true)
    }
    /// Both answer whether the thread did not have the lock before.
    #[inline(always)]
    pub(super) fn manual(&self) -> bool {
        note_threads();
        let id = tid();
        let new = self.acquire(id).is_some();
        if !new {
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
    // A recursive acquisition borrows the outer ownership; it gets no new key.
    #[inline(always)]
    fn acquire(&self, id: u32) -> Option<Key<'_>> {
        let previous = self.owner.load(Ordering::Relaxed);
        if owner_id(previous) == id {
            return None;
        }
        let key = self.own(id, previous);
        self.depth.store(1, Ordering::Relaxed);
        Some(key)
    }
    #[inline(always)]
    pub(super) fn hold(&self) -> Guard<'_> {
        Guard {
            lock: self,
            key: if alone() { None } else { self.enter() },
            thread_bound: PhantomData,
        }
    }
    /// A replacement allocator may start the first peer during this operation.
    #[inline(always)]
    pub(super) fn hold_for_allocation(&self) -> Guard<'_> {
        Guard {
            lock: self,
            key: self.enter(),
            thread_bound: PhantomData,
        }
    }
    #[inline(never)]
    #[unsafe(export_name = "__velc_stream_enter")]
    fn enter(&self) -> Option<Key<'_>> {
        note_threads();
        self.acquire(tid())
    }
    #[inline(always)]
    fn release_current(&self) -> bool {
        let depth = self.depth.load(Ordering::Relaxed);
        if depth == 0 {
            return false;
        }
        let left = remaining_depth(depth);
        self.depth.store(left, Ordering::Relaxed);
        left == 0
    }
    #[inline(never)]
    #[unsafe(export_name = "__velc_stream_leave")]
    fn leave(&self, key: Key<'_>) {
        if self.release_current() {
            self.return_key(key);
        }
    }
    /// Forget owners that exist only in the parent of a fork.
    pub(super) fn reset(&self) {
        self.depth.store(0, Ordering::Relaxed);
        self.owner.store(0, Ordering::Release);
    }
    #[unsafe(export_name = "__velc_stream_release")]
    pub(super) fn release(&self) {
        if owner_id(self.owner.load(Ordering::Relaxed)) == tid() && self.release_current() {
            // C3: manual ownership survives the call that acquired it.
            self.free(live_marked(&self.owner), Tracked::assume_new());
        }
    }
}
pub(super) struct Guard<'a> {
    lock: &'a Lock,
    key: Option<Key<'a>>,
    // Like a standard mutex guard, it cannot be moved to another thread.
    thread_bound: PhantomData<*mut ()>,
}
impl Drop for Guard<'_> {
    #[inline(always)]
    fn drop(&mut self) {
        if let Some(key) = self.key.take() {
            self.lock.leave(key);
        }
    }
}
#[inline(always)]
fn tid() -> u32 {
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
    if cached != 0 && cached <= ID_MASK {
        cached
    } else {
        kernel_tid()
    }
}
#[unsafe(export_name = "__velc_stream_kernel_tid")]
fn kernel_tid() -> u32 {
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
