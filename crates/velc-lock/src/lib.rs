//! The lock of the library's own short critical sections.
//!
//! A waiter spins for a moment and then sleeps, so that a holder which lost
//! its processor gets it back, whatever the priorities are. Every component is
//! one freestanding object, so this file is included by path.
//!
//! Trust boundary: the futex system call. The word itself follows the usual
//! three states, so a wakeup is never lost, only sometimes unnecessary.
#![allow(dead_code)]
use core::sync::atomic::{AtomicI32, Ordering};

const FREE: i32 = 0;
const HELD: i32 = 1;
/// Held, and some thread may sleep.
const AWAITED: i32 = 2;
const SPINS: u32 = 100;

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
        self.0
            .compare_exchange(FREE, HELD, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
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
        for _ in 0..SPINS {
            match self.0.load(Ordering::Relaxed) {
                FREE if self.try_acquire() => return,
                AWAITED => break,
                _ => core::hint::spin_loop(),
            }
        }
        while self.0.swap(AWAITED, Ordering::Acquire) != FREE {
            futex(&self.0, 128, AWAITED); // FUTEX_WAIT_PRIVATE
        }
    }
    /// The owner releases the lock. Its memory may be gone before the wakeup,
    /// which uses only the address.
    #[inline(always)]
    pub(crate) fn release(&self) {
        if self.0.swap(FREE, Ordering::Release) == AWAITED {
            wake(&self.0);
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
