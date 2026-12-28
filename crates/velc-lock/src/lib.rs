//! The lock of the library's own short critical sections.
//!
//! A waiter spins for a moment and then sleeps, so that a holder which lost
//! its processor gets it back, whatever the priorities are. Every component is
//! one freestanding object, so this file is included by path.
//!
//! The verified functions work for every interleaving: at most one thread owns
//! the lock, and no thread sleeps unless the owner or a wakeup on its way will
//! act for it (`steps.rs`). They do nothing to the lock but these steps, and a
//! thread cannot forget what it owes (`shared.rs`). Trust boundary: the atomic
//! word (`word.rs`) and the futex system call (`futex.rs`). Whoever releases a lock
//! has to show the `Key` that it got with it. What the lock protects is not part of
//! the proof.
#![allow(dead_code)]
use core::mem::ManuallyDrop;
use core::sync::atomic::{AtomicI32, Ordering};
use vstd::{invariant::open_atomic_invariant, prelude::*};

// With a path, its modules are beside it wherever this file is included.
#[path = "proof.rs"]
pub(crate) mod proof;
use proof::{word::signed, *};

kernel_calls! {
    signed, AtomicI32, i32;
    wait(a, op, value, _time) if true => {
        futex(a, op, value);
        0
    }
    wake(a: &AtomicI32 => signed::id, _op, _n) if _op == 129 && _n == 1 => { wake(a) }
}
parking! { signed, AtomicI32, i32; wake(op) if op == 129 }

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
fn attempt(a: &AtomicI32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: (bool, Tracked<Share>))
    requires of_signed(a, inv), has(share, inv, nothing()),
    ensures r.1@.id() == share.id(), has(r.1@, inv, if r.0 { owner() } else { nothing() }),
{
    let tracked mut share = share;
    let got;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        got = signed::exchange(a, FREE, HELD, Ordering::Acquire, Tracked(&mut c.word));
        proof {
            if got is Ok {
                share = on_take(&mut c, share, inv.constant(), before);
            }
        }
    });
    (got.is_ok(), Tracked(share))
}

/// Returns as the owner.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn queue(a: &AtomicI32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_signed(a, inv), has(share, inv, nothing()),
    ensures r@.id() == share.id(), has(r@, inv, owner()),
{
    let tracked mut mine = share;
    let mut spins = SPINS;
    while spins != 0
        invariant of_signed(a, inv), mine.id() == share.id(), has(mine, inv, nothing()),
        decreases spins,
    {
        spins -= 1;
        match signed::glance(a) {
            FREE => {
                let (got, Tracked(rest)) = attempt(a, Tracked(inv), Tracked(mine));
                proof { mine = rest; }
                if got {
                    return Tracked(mine);
                }
            }
            AWAITED => break,
            _ => {}
        }
        pause();
    }
    loop
        invariant of_signed(a, inv), mine.id() == share.id(), may_owe(mine, inv),
    {
        let old;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            old = signed::swap(a, AWAITED, Ordering::Acquire, Tracked(&mut c.word));
            proof {
                mine = on_claim(&mut c, mine, inv.constant(), before);
            }
        });
        if old == FREE {
            return Tracked(mine);
        }
        let Tracked(after) = park(a, 128, AWAITED, Tracked(inv), Tracked(mine));
        proof { mine = after; }
    }
}

/// The owner releases the lock.
#[inline(always)]
fn give_back(a: &AtomicI32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_signed(a, inv), has(share, inv, owner()),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = signed::swap(a, FREE, Ordering::Release, Tracked(&mut c.word));
        proof {
            share = on_release(&mut c, share, inv.constant(), before);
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
#[repr(transparent)]
pub(crate) struct Lock(AtomicI32);

tracked struct Opened { inv: &'static Shared, share: Share }

/// What the owner of a lock has, and nobody else: it cannot be copied. It has no
/// value at run time.
#[must_use]
pub(crate) struct Key(Tracked<Opened>);

impl Key {
    #[inline(always)]
    pub(crate) closed spec fn opens(self, lock: &Lock) -> bool {
        of_signed(&lock.0, self.0@.inv) && has(self.0@.share, self.0@.inv, owner())
    }
}

/// No method, since the two compilers would give its symbol different names.
#[cold]
#[inline(never)]
fn wait(a: &AtomicI32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_signed(a, inv), has(share, inv, nothing()),
    ensures r@.id() == share.id(), has(r@, inv, owner()),
{
    queue(a, Tracked(inv), Tracked(share))
}

impl Lock {
    pub(crate) const fn new() -> Self {
        Self(AtomicI32::new(FREE))
    }

    #[inline(always)]
    pub(crate) fn try_acquire(&self) -> (r: Option<Key>)
        ensures r matches Some(key) ==> key.opens(self),
    {
        let Tracked(inv) = live_signed(&self.0);
        let Tracked(share) = arrive(Tracked(inv));
        let ghost id = share.id();
        let (got, Tracked(_rest)) = attempt(&self.0, Tracked(inv), Tracked(share));
        if got {
            Some(Key(Tracked(Opened { inv, share: _rest })))
        } else {
            assert(_rest.id() == id && has(_rest, inv, nothing()));
            None
        }
    }

    #[inline(always)]
    pub(crate) fn acquire(&self) -> (r: Key)
        ensures r.opens(self),
    {
        let Tracked(inv) = live_signed(&self.0);
        let Tracked(share) = arrive(Tracked(inv));
        let ghost id = share.id();
        let (got, Tracked(rest)) = attempt(&self.0, Tracked(inv), Tracked(share));
        let Tracked(_share) = if got { Tracked(rest) } else { wait(&self.0, Tracked(inv), Tracked(rest)) };
        assert(_share.id() == id && has(_share, inv, owner()));
        Key(Tracked(Opened { inv, share: _share }))
    }

    /// The owner releases the lock. Its memory may be gone before the wakeup,
    /// which uses only the address.
    #[inline(always)]
    pub(crate) fn release(&self, key: Key)
        requires key.opens(self),
    {
        let Key(Tracked(opened)) = key;
        let tracked Opened { inv, share } = opened;
        let ghost id = share.id();
        let Tracked(_share) = give_back(&self.0, Tracked(inv), Tracked(share));
        assert(_share.id() == id && has(_share, inv, nothing()));
    }
}

}

impl Lock {
    /// The lock in a word that several components know by its address.
    #[inline(always)]
    pub(crate) fn from_word(word: &AtomicI32) -> &Self {
        // SAFETY: the representation is transparent.
        unsafe { &*core::ptr::from_ref(word).cast::<Self>() }
    }
    /// Get the lock and keep it beyond this call, as before a fork.
    #[inline(always)]
    pub(crate) fn close(&self) {
        let _ = ManuallyDrop::new(self.acquire());
    }
    /// Release what `close` got. Its key ended with that call, so this is the only
    /// place that makes one.
    ///
    /// # Safety
    /// The thread, or in the child of a fork its copy, called `close` on this lock
    /// and did not open it since.
    #[inline(always)]
    pub(crate) unsafe fn reopen(&self) {
        self.release(Key(Tracked::assume_new()));
    }
    /// Owns the lock until the guard goes out of scope.
    #[inline(always)]
    pub(crate) fn guard(&self) -> Guard<'_> {
        Guard {
            lock: self,
            key: ManuallyDrop::new(self.acquire()),
        }
    }
    pub(crate) fn held(&self) -> bool {
        self.0.load(Ordering::Relaxed) != FREE
    }
    /// Open the lock in a child of fork, where its owner may not exist.
    #[inline(always)]
    pub(crate) fn reset(&self) {
        self.0.store(FREE, Ordering::Release);
    }
}

pub(crate) struct Guard<'a> {
    lock: &'a Lock,
    key: ManuallyDrop<Key>,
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
