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
//! word (`word.rs`), the futex system call (`futex.rs`), and that only the owner
//! calls `release`. What the lock protects is not part of the proof.
#![allow(dead_code)]
use core::sync::atomic::{AtomicI32, Ordering};
use vstd::{invariant::open_atomic_invariant, prelude::*};

// With a path, its modules are beside it wherever this file is included.
#[path = "proof.rs"]
mod proof;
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
    #[inline(always)]
    pub(crate) fn try_acquire(&self) -> bool {
        let Tracked(inv) = live_signed(&self.0);
        let Tracked(share) = arrive(Tracked(inv));
        let ghost id = share.id();
        let (got, rest) = attempt(&self.0, Tracked(inv), Tracked(share));
        told(got, Ghost(id), Tracked(inv), rest)
    }

    #[inline(always)]
    pub(crate) fn acquire(&self) {
        let Tracked(inv) = live_signed(&self.0);
        let Tracked(share) = arrive(Tracked(inv));
        let ghost id = share.id();
        let (got, Tracked(rest)) = attempt(&self.0, Tracked(inv), Tracked(share));
        let Tracked(_share) = if got { Tracked(rest) } else { wait(&self.0, Tracked(inv), Tracked(rest)) };
        assert(_share.id() == id && has(_share, inv, owner()));
    }

    /// The owner releases the lock. Its memory may be gone before the wakeup,
    /// which uses only the address.
    #[inline(always)]
    pub(crate) fn release(&self) {
        let Tracked(inv) = live_signed(&self.0);
        let Tracked(share) = owned_by_caller(Tracked(inv));
        let Tracked(_share) = give_back(&self.0, Tracked(inv), Tracked(share));
        assert(_share.id() == share.id() && has(_share, inv, nothing()));
    }
}

}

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
