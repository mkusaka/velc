//! The lock of the library's own short critical sections.
//!
//! A waiter spins for a moment and then sleeps, so that a holder which lost
//! its processor gets it back, whatever the priorities are. Every component is
//! one freestanding object, so this file is included by path.
//!
//! The verified functions work for every interleaving: at most one thread owns
//! the lock, and no thread sleeps unless the owner or a wakeup on its way will
//! act for it (`steps.rs`). Trust boundary: the atomic word (`word.rs`), the
//! futex system call, and that only the owner calls `release`. What the lock
//! protects is not part of the proof.
#![allow(dead_code)]
use core::sync::atomic::{AtomicI32, Ordering};
use vstd::{invariant::open_atomic_invariant, prelude::*};

// With a path, its modules are beside it wherever this file is included.
#[path = "proof.rs"]
mod proof;
use proof::{word::signed, *};

verus! {
const FREE: i32 = 0;
const HELD: i32 = 1;
/// Held, and some thread may sleep.
const AWAITED: i32 = 2;
const SPINS: u32 = 100;

/// Sleeps while the word is AWAITED, as one `sleep_step`. Afterwards a
/// `wake_step` may have woken the thread.
#[verifier::external_body]
#[inline(always)]
fn park(a: &AtomicI32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_signed(a, inv), may_owe(share, inv),
    ensures may_owe(r@, inv),
{
    futex(a, 128, AWAITED); // FUTEX_WAIT_PRIVATE
    Tracked::assume_new()
}

/// Wakes one thread, as a `wake_step`. Only the address is used: the memory
/// may be gone since the lock was released.
#[verifier::external_body]
#[inline(always)]
fn unpark(a: &AtomicI32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_signed(a, inv), has(share, inv, owing()),
    ensures has(r@, inv, nothing()),
{
    wake(a);
    Tracked::assume_new()
}

#[verifier::external_body]
#[inline(always)]
fn pause() {
    core::hint::spin_loop();
}

#[inline(always)]
fn attempt(a: &AtomicI32, Tracked(inv): Tracked<&Shared>) -> (r: (bool, Tracked<Share>))
    requires of_signed(a, inv),
    ensures has(r.1@, inv, if r.0 { owner() } else { nothing() }),
{
    let tracked mut share = no_share(inv.constant().book);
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
fn queue(a: &AtomicI32, Tracked(inv): Tracked<&Shared>) -> (r: Tracked<Share>)
    requires of_signed(a, inv),
    ensures has(r@, inv, owner()),
{
    let mut spins = SPINS;
    while spins != 0
        invariant of_signed(a, inv),
        decreases spins,
    {
        spins -= 1;
        match signed::glance(a) {
            FREE => {
                let (got, share) = attempt(a, Tracked(inv));
                if got {
                    return share;
                }
            }
            AWAITED => break,
            _ => {}
        }
        pause();
    }
    let tracked mut share = no_share(inv.constant().book);
    loop
        invariant of_signed(a, inv), may_owe(share, inv),
    {
        let old;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            old = signed::swap(a, AWAITED, Ordering::Acquire, Tracked(&mut c.word));
            proof {
                share = on_claim(&mut c, share, inv.constant(), before);
            }
        });
        if old == FREE {
            return Tracked(share);
        }
        let Tracked(after) = park(a, Tracked(inv), Tracked(share));
        proof { share = after; }
    }
}

/// The owner releases the lock.
#[inline(always)]
fn give_back(a: &AtomicI32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_signed(a, inv), has(share, inv, owner()),
    ensures has(r@, inv, nothing()),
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
        unpark(a, Tracked(inv), Tracked(share))
    } else {
        Tracked(share)
    }
}

#[inline(always)]
fn release_owned(a: &AtomicI32) {
    let Tracked(inv) = live_signed(a);
    let share = owned_by_caller(Tracked(inv));
    give_back(a, Tracked(inv), share);
}

#[inline(always)]
fn try_owned(a: &AtomicI32) -> bool {
    attempt(a, live_signed(a)).0
}

#[inline(always)]
fn wait_owned(a: &AtomicI32) {
    queue(a, live_signed(a));
}
}

#[repr(transparent)]
pub(crate) struct Lock(AtomicI32);

impl Lock {
    pub(crate) const fn new() -> Self {
        Self(AtomicI32::new(FREE))
    }
    /// The lock in a word that several components know by its address.
    #[inline(always)]
    pub(crate) fn from_word(word: &AtomicI32) -> &Self {
        // SAFETY: the representation is transparent.
        unsafe { &*core::ptr::from_ref(word).cast::<Self>() }
    }
    #[inline(always)]
    pub(crate) fn try_acquire(&self) -> bool {
        try_owned(&self.0)
    }
    #[inline(always)]
    pub(crate) fn acquire(&self) {
        if !self.try_acquire() {
            self.wait();
        }
    }
    #[cold]
    #[inline(never)]
    fn wait(&self) {
        wait_owned(&self.0);
    }
    /// The owner releases the lock. Its memory may be gone before the wakeup,
    /// which uses only the address.
    #[inline(always)]
    pub(crate) fn release(&self) {
        release_owned(&self.0);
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
