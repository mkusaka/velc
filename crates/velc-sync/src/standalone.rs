//! Static Linux x86-64 reader/writer lock. Uses the musl 1.2.6 LP64
//! lock-word layout, a bounded spin and absolute-deadline futex parking.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
// The public entry points all require valid, aligned C lock/attribute
// objects; callers must not destroy an object while another user holds it.
// A non-null timed-lock argument must be a readable absolute timespec.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::arch::global_asm;
use core::ptr;
use core::sync::atomic::{AtomicU32, Ordering};
mod state;

#[repr(C, align(8))]
pub struct RwLock {
    word: AtomicU32,
    waiters: AtomicU32,
    shared: u32,
    reserved: [u32; 11],
}
use state::Attribute;
#[repr(C)]
pub struct Deadline {
    sec: i64,
    nsec: i64,
}
const _: () = {
    assert!(size_of::<RwLock>() == 56 && align_of::<RwLock>() == 8);
    assert!(core::mem::offset_of!(RwLock, waiters) == 4);
    assert!(core::mem::offset_of!(RwLock, shared) == 8);
    assert!(size_of::<Attribute>() == 8 && align_of::<Attribute>() == 4);
    assert!(size_of::<Deadline>() == 16);
};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_init(a: *mut Attribute) -> i32 {
    unsafe { a.write(state::fresh_attribute()) };
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_setpshared(a: *mut Attribute, mode: i32) -> i32 {
    unsafe { state::configure(&mut *a, mode) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_getpshared(a: *const Attribute, out: *mut i32) -> i32 {
    unsafe { out.write(state::shared_value(&*a)) };
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_init(rw: *mut RwLock, a: *const Attribute) -> i32 {
    let mode = if a.is_null() {
        0
    } else {
        unsafe { state::shared_value(&*a) }
    };
    let Some(shared) = state::sharing(mode) else {
        return state::INVALID;
    };
    unsafe {
        rw.write(RwLock {
            word: AtomicU32::new(0),
            waiters: AtomicU32::new(0),
            shared,
            reserved: [0; 11],
        })
    };
    0
}
/// Raw futex boundary. The waiter compares the complete low count and
/// high sleeper bit in the kernel. Wake all on the last release; timed-out
/// waiters may leave an extra sleeper bit that simply causes a harmless wake.
#[inline(always)]
fn futex(word: *const AtomicU32, op: usize, arg: u32, until: *const Deadline) -> isize {
    let result: isize;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax") 202isize=>result, in("rdi") word,
        in("rsi") op,in("rdx") arg as usize,in("r10") until,
        in("r8") 0usize,in("r9") u32::MAX as usize,
        lateout("rcx") _, lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            result = crate::arch::syscall(
                crate::arch::Word::word(202isize),
                crate::arch::Word::word(word),
                crate::arch::Word::word(op),
                crate::arch::Word::word(arg as usize),
                crate::arch::Word::word(until),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(u32::MAX as usize),
            ) as _;
        }
    }
    result
}

#[inline]
unsafe fn take(ptr: *mut RwLock, writer: bool, blocking: bool, until: *const Deadline) -> i32 {
    let rw = unsafe { &*ptr };
    let mut spins = 0u32;
    loop {
        let observed = rw.word.load(Ordering::Relaxed);
        let sleep = match state::choose(observed, writer, blocking) {
            state::Intent::Acquire(next) => {
                if rw
                    .word
                    .compare_exchange_weak(observed, next, Ordering::Acquire, Ordering::Relaxed)
                    .is_ok()
                {
                    return 0;
                }
                continue;
            }
            state::Intent::Return(code) => return code,
            state::Intent::Sleep(marked) => marked,
        };
        if spins < 32 && rw.waiters.load(Ordering::Relaxed) == 0 {
            spins += 1;
            core::hint::spin_loop();
            continue;
        }
        if !until.is_null() {
            let t = unsafe { &*until };
            let err = state::deadline(t.sec, t.nsec);
            if err != 0 {
                return err;
            }
        }
        rw.waiters.fetch_add(1, Ordering::Relaxed);
        let result = if rw
            .word
            .compare_exchange(observed, sleep, Ordering::AcqRel, Ordering::Relaxed)
            .is_ok()
        {
            // Release racing before the wait changes the word and makes
            // FUTEX_WAIT_BITSET return EAGAIN instead of losing the wakeup.
            state::waited(futex(
                &rw.word,
                state::command(rw.shared, false),
                sleep,
                until,
            ))
        } else {
            0
        };
        rw.waiters.fetch_sub(1, Ordering::Relaxed);
        if result != 0 {
            return result;
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_unlock(ptr: *mut RwLock) -> i32 {
    let rw = unsafe { &*ptr };
    let word = ptr::addr_of!(rw.word);
    let cmd = state::command(rw.shared, true);
    loop {
        let old = rw.word.load(Ordering::Relaxed);
        let Some((next, wake)) = state::leave(old) else {
            return state::INVALID;
        };
        if rw
            .word
            .compare_exchange_weak(old, next, Ordering::Release, Ordering::Relaxed)
            .is_ok()
        {
            if wake {
                let _ = futex(word, cmd, i32::MAX as u32, ptr::null());
            }
            return 0;
        }
    }
}

macro_rules! basic {
    ($name:ident,$write:expr,$blocking:expr) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(lock: *mut RwLock) -> i32 {
            unsafe { take(lock, $write, $blocking, ptr::null()) }
        }
    };
}
basic!(__pthread_rwlock_tryrdlock, false, false);
basic!(__pthread_rwlock_trywrlock, true, false);
basic!(__pthread_rwlock_rdlock, false, true);
basic!(__pthread_rwlock_wrlock, true, true);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_timedrdlock(
    rw: *mut RwLock,
    until: *const Deadline,
) -> i32 {
    unsafe { take(rw, false, true, until) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_timedwrlock(
    rw: *mut RwLock,
    until: *const Deadline,
) -> i32 {
    unsafe { take(rw, true, true, until) }
}
global_asm!(
    ".macro weak_rw name",
    ".hidden __pthread_rwlock_\\name",
    ".weak pthread_rwlock_\\name",
    ".set pthread_rwlock_\\name, __pthread_rwlock_\\name",
    ".endm",
    "weak_rw rdlock",
    "weak_rw wrlock",
    "weak_rw tryrdlock",
    "weak_rw trywrlock",
    "weak_rw timedrdlock",
    "weak_rw timedwrlock",
    "weak_rw unlock"
);

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
