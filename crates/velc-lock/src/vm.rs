//! Threads that still use shared memory although another one may have been told
//! that they are done with it, as in musl's vmlock. A process may unmap a shared
//! barrier as soon as one of its threads returns from it, and other threads may
//! be in there. They count themselves here first, and what ends a mapping waits
//! until nobody is counted. Objects of one process need none of this.
use core::sync::atomic::{AtomicI32, Ordering::SeqCst};

unsafe extern "C" {
    /// The threads that are counted, and the threads that wait for them. In
    /// velc-rt, because a fork has to clear it.
    static __velc_vm_lock: [AtomicI32; 2];
}
core::arch::global_asm!(".hidden __velc_vm_lock");

#[inline(always)]
fn words() -> &'static [AtomicI32; 2] {
    // SAFETY: a static of the runtime.
    unsafe { &__velc_vm_lock }
}

/// The mappings of this process stay until `leave`. The thread must not wait for
/// one that unmaps before that.
#[inline(always)]
#[allow(dead_code)] // Some units only wait.
pub(crate) fn enter() {
    words()[0].fetch_add(1, SeqCst);
}

#[inline(always)]
#[allow(dead_code)]
pub(crate) fn leave() {
    let [inside, waiting] = words();
    // Reading by a change orders this with the announcement of `wait_for` without
    // a total order: if it comes later, the kernel sees the zero.
    if inside.fetch_sub(1, SeqCst) == 1 && waiting.fetch_add(0, SeqCst) != 0 {
        futex(inside, 129, i32::MAX);
    }
}

/// Returns when no thread is inside that came before the call.
#[inline(always)]
#[allow(dead_code)] // Some units only enter.
pub(crate) fn wait() {
    if words()[0].load(SeqCst) != 0 {
        wait_for();
    }
}

#[cold]
#[inline]
#[allow(dead_code)]
fn wait_for() {
    let [inside, waiting] = words();
    loop {
        let n = inside.load(SeqCst);
        if n == 0 {
            return;
        }
        waiting.fetch_add(1, SeqCst);
        futex(inside, 128, n);
        waiting.fetch_sub(1, SeqCst);
    }
}

#[inline(always)]
fn futex(word: &AtomicI32, operation: usize, value: i32) {
    // SAFETY: the word is static. There is no timeout.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("syscall", inlateout("rax") 202usize => _, in("rdi") word, in("rsi") operation,
            in("rdx") value as usize, in("r10") 0usize, lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        core::arch::asm!("svc 0", in("x8") 98usize, inlateout("x0") word => _, in("x1") operation,
            in("x2") value as usize, in("x3") 0usize, options(nostack));
    }
}
