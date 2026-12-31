//! A bounded user-space futex model for the GenMC harness, not a syscall shim.
use core::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering::*, fence};

const QUEUED: i32 = 0;
const WOKEN: i32 = 1;
const MAX_THREADS: usize = 3;
static GATE: AtomicI32 = AtomicI32::new(0);
const PLAN: u32 = parse_plan(env!("VELC_GENMC_PLAN").as_bytes());
const REVERSE: u32 = 1 << 8;
const NO_PRIVATE: u32 = 1 << 9;

struct Slot {
    address: AtomicUsize,
    private: AtomicU32,
    result: AtomicI32,
    visits: AtomicU32,
}

static SLOTS: [Slot; MAX_THREADS] = [const {
    Slot {
        address: AtomicUsize::new(0),
        private: AtomicU32::new(0),
        result: AtomicI32::new(WOKEN),
        visits: AtomicU32::new(0),
    }
}; MAX_THREADS];

unsafe extern "C" {
    fn __VERIFIER_thread_self() -> i64;
    #[cfg(genmc_native_gate)]
    fn __VERIFIER_mutex_lock(gate: *mut i32) -> i32;
    #[cfg(genmc_native_gate)]
    fn __VERIFIER_mutex_unlock(gate: *mut i32) -> i32;
    #[cfg(not(any(genmc_imm, genmc_sem)))]
    fn __VERIFIER_cond_wait(result: *mut i32, attr: *const core::ffi::c_void) -> i32;
    #[cfg(any(genmc_imm, genmc_sem))]
    fn __VERIFIER_loop_begin();
    #[cfg(any(genmc_imm, genmc_sem))]
    fn __VERIFIER_spin_start();
    #[cfg(any(genmc_imm, genmc_sem))]
    fn __VERIFIER_assume_internal(condition: bool, kind: u8);
}

pub fn tid() -> u32 {
    unsafe { __VERIFIER_thread_self() as u32 }
}

const fn parse_plan(bytes: &[u8]) -> u32 {
    let mut index = 0;
    let mut value = 0;
    while index < bytes.len() {
        value = value * 10 + (bytes[index] - b'0') as u32;
        index += 1;
    }
    value
}

fn take_gate() {
    #[cfg(genmc_native_gate)]
    assert_eq!(unsafe { __VERIFIER_mutex_lock(GATE.as_ptr()) }, 0);
    #[cfg(not(genmc_native_gate))]
    while GATE.compare_exchange(0, 1, Acquire, Relaxed).is_err() {}
}
fn drop_gate() {
    #[cfg(genmc_native_gate)]
    assert_eq!(unsafe { __VERIFIER_mutex_unlock(GATE.as_ptr()) }, 0);
    #[cfg(not(genmc_native_gate))]
    GATE.store(0, Release);
}

#[cfg(genmc_sem)]
pub fn assert_not_queued(id: usize) {
    take_gate();
    if SLOTS[id].result.load(Relaxed) == QUEUED {
        crate::fail("sem_post left a waiter queued\0");
    }
    drop_gate();
}

#[inline(never)]
fn wait_word(word: &AtomicU32, value: u32, private: bool, timed: bool, mutex: bool) -> i32 {
    if private && PLAN & NO_PRIVATE != 0 {
        return 38;
    }
    let id = tid() as usize;
    assert!(id < MAX_THREADS);
    let slot = unsafe { SLOTS.get_unchecked(id) };
    // The gate couples compare/enqueue with wake. An identity RMW observes
    // the latest modification of the word, without carrying publication.
    // shortcut: one bucket and a synthetic RMW can add ordering, revisit for kernel-level checks.
    loop {
        take_gate();
        fence(SeqCst);
        if word.fetch_or(0, Relaxed) != value {
            drop_gate();
            return 11;
        }
        #[cfg(genmc_bad_queue)]
        {
            drop_gate();
            take_gate();
        }
        slot.address
            .store(core::ptr::from_ref(word).addr(), Relaxed);
        slot.private.store(u32::from(private), Relaxed);
        slot.result.store(QUEUED, Relaxed);
        drop_gate();

        // The driver enumerates the selected thread and one disturbance per
        // execution. A wake that wins the gate race consumes the queue entry;
        // an interruption or timeout that wins it consumes no wake (F3).
        let disturbance = if (PLAN >> 4) & 3 == id as u32
            && PLAN & 15 != 0
            && slot.visits.fetch_add(1, Relaxed) == 0
        {
            PLAN & 15
        } else {
            0
        };
        if disturbance != 0 {
            let code = match disturbance {
                2 => 4,
                4 if timed => 110,
                5 if timed => 125,
                _ => 0,
            };
            take_gate();
            if slot.result.load(Relaxed) == QUEUED {
                slot.result.store(code + WOKEN, Relaxed);
                drop_gate();
                if disturbance == 3 {
                    continue;
                } // one SA_RESTART recompare
                return code;
            }
            drop_gate();
            if mutex {
                // The normal mutex also permits EINTR/EAGAIN after selection.
                if disturbance == 2 {
                    return 4;
                }
                if disturbance == 6 {
                    return 11;
                }
            }
        }
        return await_result(&slot.result) - WOKEN;
    }
}

#[cfg(not(any(genmc_imm, genmc_sem)))]
fn await_result(result: &AtomicI32) -> i32 {
    unsafe { __VERIFIER_cond_wait(result.as_ptr(), core::ptr::null()) }
}

#[cfg(any(genmc_imm, genmc_sem))]
fn await_result(result: &AtomicI32) -> i32 {
    // IMM and semaphore's pass configuration can return a queued cond_wait.
    const GENMC_ASSUME_SPINLOOP: u8 = 2;
    unsafe {
        __VERIFIER_loop_begin();
        __VERIFIER_spin_start();
        let value = result.load(Relaxed);
        __VERIFIER_assume_internal(value != QUEUED, GENMC_ASSUME_SPINLOOP);
        value
    }
}

pub fn wait_flag(word: &AtomicU32, value: u32, private: bool, timed: bool) -> i32 {
    wait_word(word, value, private, timed, false)
}
pub fn wait_mutex(word: &AtomicU32, value: u32, private: bool, timed: bool) -> i32 {
    wait_word(word, value, private, timed, true)
}
pub fn wait(word: &AtomicU32, value: u32) -> i32 {
    wait_word(word, value, true, false, false)
}
pub fn wait_condition(word: &AtomicU32, value: u32, timed: bool) -> i32 {
    wait_word(word, value, true, timed, false)
}
pub fn wait_signed(word: &AtomicI32, value: i32) -> i32 {
    let word = unsafe { &*core::ptr::from_ref(word).cast::<AtomicU32>() };
    wait(word, value as u32)
}

#[inline(never)]
pub fn wake_flag(address: usize, mut count: usize, private: bool) -> i32 {
    if private && PLAN & NO_PRIVATE != 0 {
        return 38;
    }
    take_gate();
    fence(SeqCst);
    // Do not touch address. Matching a new sleeper at a reused name is legal.
    for i in 0..MAX_THREADS {
        let index = if PLAN & REVERSE == 0 {
            i
        } else {
            MAX_THREADS - 1 - i
        };
        let slot = unsafe { SLOTS.get_unchecked(index) };
        if count != 0
            && slot.result.load(Relaxed) == QUEUED
            && slot.address.load(Relaxed) == address
            && slot.private.load(Relaxed) == u32::from(private)
        {
            slot.result.store(WOKEN, Relaxed);
            count -= 1;
        }
    }
    drop_gate();
    0
}
pub fn wake(address: usize, count: usize) {
    wake_flag(address, count, true);
}
