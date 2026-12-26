#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

use core::arch::{asm, global_asm};
use core::ffi::{c_char, c_void};
use core::mem::{MaybeUninit, align_of, offset_of, size_of};
use core::ptr::{addr_of, addr_of_mut};
use core::sync::atomic::{AtomicU32, Ordering::*};
use vstd::prelude::*;

const KILL: usize = 9;
const SETMASK: usize = 2;
const UNBLOCK: usize = 1;
const SIGMASK_SIZE: usize = 8;

// Musl LP64 userspace layout, distinct from the Linux x86-64 syscall ABI.
#[repr(C)]
pub struct SigAction {
    handler: *const c_void,
    mask: [u64; 16],
    flags: u32,
    restorer: *const c_void,
}

#[repr(C)]
struct KernelAction {
    handler: *const c_void,
    flags: u64,
    restorer: *const c_void,
    mask: u64,
}

#[repr(C)]
pub struct AltStack {
    ptr: *mut c_void,
    flags: u32,
    len: usize,
}

const _: () = {
    assert!(size_of::<SigAction>() == 152 && align_of::<SigAction>() == 8);
    assert!(offset_of!(SigAction, handler) == 0 && offset_of!(SigAction, mask) == 8);
    assert!(offset_of!(SigAction, flags) == 136 && offset_of!(SigAction, restorer) == 144);
    assert!(size_of::<KernelAction>() == 32 && align_of::<KernelAction>() == 8);
    assert!(offset_of!(KernelAction, handler) == 0 && offset_of!(KernelAction, flags) == 8);
    assert!(offset_of!(KernelAction, restorer) == 16 && offset_of!(KernelAction, mask) == 24);
    assert!(size_of::<AltStack>() == 24 && align_of::<AltStack>() == 8);
    assert!(offset_of!(AltStack, ptr) == 0 && offset_of!(AltStack, flags) == 8);
    assert!(offset_of!(AltStack, len) == 16);
};

verus! {
const ABRT: usize = 6;
const RESTART: u32 = 0x1000_0000;
const RESTORER: u32 = 0x0400_0000;
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn supported_sig(sig: i32) -> (result: bool)
    ensures result <==> (1 <= sig <= 64 && !(32 <= sig <= 34)),
{
    (1 <= sig && sig <= 31) || (35 <= sig && sig <= 64)
}

#[inline(always)]
fn errno(raw: usize) -> (result: i32)
    ensures
        if raw >= usize::MAX - 4094 {
            1 <= result <= 4095 && raw as int + result as int == usize::MAX as int + 1
        } else { result == 0 },
{
    if raw >= usize::MAX - 4094 { (usize::MAX - raw + 1) as i32 } else { 0 }
}

#[inline(always)]
fn kernel_flags(flags: u32) -> (result: u64)
    ensures
        result == ((flags | RESTORER) as i32) as u64,
        result & (RESTORER as u64) == RESTORER as u64,
        result & (4u64) == (flags & 4u32) as u64,
{
    assert((flags | RESTORER) & RESTORER == RESTORER) by(bit_vector)
        requires RESTORER == 0x0400_0000;
    assert((flags | RESTORER) & 4u32 == flags & 4u32) by(bit_vector)
        requires RESTORER == 0x0400_0000;
    let r = ((flags | RESTORER) as i32) as u64;
    assert(r & (RESTORER as u64) == RESTORER as u64) by(bit_vector)
        requires r == ((flags | RESTORER) as i32) as u64, RESTORER == 0x0400_0000;
    assert(r & (4u64) == (flags & 4u32) as u64) by(bit_vector)
        requires r == ((flags | RESTORER) as i32) as u64, RESTORER == 0x0400_0000;
    r
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn min_alt_stack(frame: usize) -> (result: usize)
    ensures result == ((if frame < 1024 { 1024 } else { frame } as int + 1024) % 0x1_0000_0000int) as usize,
{
    // musl's sysconf stores this sum in an unsigned C int before returning.
    let floor = if frame < 1024 { 1024 } else { frame };
    let lo = floor as u32;
    assert(lo as int == floor as int % 0x1_0000_0000int) by (bit_vector)
        requires lo == floor as u32;
    let result = lo.wrapping_add(1024);
    assert(result as int == (lo as int + 1024) % 0x1_0000_0000int);
    proof {
        vstd::arithmetic::div_mod::lemma_add_mod_noop(floor as int, 1024, 0x1_0000_0000);
    }
    result as usize
}
// The traditional AArch64 minimum is 6144, of which 1024 is working space.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn min_alt_stack(frame: usize) -> (result: usize)
    ensures result == ((if frame < 5120 { 5120 } else { frame } as int + 1024) % 0x1_0000_0000int) as usize,
{
    // musl's sysconf stores this sum in an unsigned C int before returning.
    let floor = if frame < 5120 { 5120 } else { frame };
    let lo = floor as u32;
    assert(lo as int == floor as int % 0x1_0000_0000int) by (bit_vector)
        requires lo == floor as u32;
    let result = lo.wrapping_add(1024);
    assert(result as int == (lo as int + 1024) % 0x1_0000_0000int);
    proof {
        vstd::arithmetic::div_mod::lemma_add_mod_noop(floor as int, 1024, 0x1_0000_0000);
    }
    result as usize
}

#[inline(always)]
fn userspace_flags(flags: u64) -> (result: u32)
    ensures result as int == flags as int % 0x1_0000_0000int,
{
    let low = flags as u32;
    assert(low as int == flags as int % 0x1_0000_0000int) by (bit_vector)
        requires low == flags as u32;
    low
}

#[inline(always)]
fn stack_error(flags: u32, len: usize, min: usize) -> (result: i32)
    ensures
        result == if (flags & 2) == 0 && len < min { 12i32 }
                  else if (flags & 1) != 0 { 22 } else { 0 },
{
    if (flags & 2) == 0 && len < min { 12 }
    else if flags & 1 != 0 { 22 }
    else { 0 }
}

#[inline(always)]
fn mask_for_abort() -> (mask: u64)
    ensures mask == 32, mask == 1u64 << (ABRT - 1),
{
    assert(1u64 << (ABRT - 1) == 32) by(bit_vector) requires ABRT == 6;
    1u64 << (ABRT - 1)
}
#[inline(always)]
fn legacy_bit(sig: i32) -> (r: Option<u64>)
    ensures r.is_some() <==> (1 <= sig <= 64 && !(32 <= sig <= 34)),
        r.is_some() ==> r.unwrap() == 1u64 << ((sig - 1) as u32) && r.unwrap() != 0,
{
    if !supported_sig(sig) { return None; }
    let shift = (sig - 1) as u32;
    let bit = 1u64 << shift;
    assert(bit != 0) by(bit_vector) requires shift < 64, bit == 1u64 << shift;
    Some(bit)
}

#[inline(always)]
fn restart_edit(flags: u32, interrupt: i32) -> (r: u32)
    ensures r & !0x1000_0000u32 == flags & !0x1000_0000u32,
            r & 0x1000_0000u32 == if interrupt == 0 { 0x1000_0000u32 } else { 0 },
{
    let r = if interrupt == 0 { flags | RESTART } else { flags & !RESTART };
    assert(r & !0x1000_0000u32 == flags & !0x1000_0000u32) by(bit_vector)
       requires RESTART == 0x1000_0000u32, r == if interrupt == 0 { flags | RESTART } else { flags & !RESTART };
    assert(r & 0x1000_0000u32 == if interrupt == 0 { 0x1000_0000u32 } else { 0 }) by(bit_vector)
       requires RESTART == 0x1000_0000u32, r == if interrupt == 0 { flags | RESTART } else { flags & !RESTART };
    r
}

#[inline(always)]
fn mask_operation(hold: bool) -> (r: i32)
    ensures r == if hold { 0i32 } else { 1i32 },
{ if hold { 0 } else { 1 } }

#[inline(always)]
fn pause_word(old: u64, bit: u64) -> (r: u64)
    ensures r == old & !bit, r & bit == 0,
{
    let r = old & !bit;
    assert(r & bit == 0) by(bit_vector) requires r == old & !bit;
    r
}

#[inline(always)]
fn previous_hold(old: u64, bit: u64) -> (r: bool)
    ensures r <==> (old & bit != 0),
{ (old & bit) != 0 }

}

unsafe extern "C" {
    fn sigprocmask(how: i32, set: *const [u64; 16], old: *mut [u64; 16]) -> i32;
    fn sigsuspend(set: *const [u64; 16]) -> i32;
    fn __errno_location() -> *mut i32;
    fn __getauxval(key: usize) -> usize;
    fn __velc_sigreturn();
    fn fprintf(file: *mut c_void, fmt: *const c_char, ...) -> i32;
    static mut stderr: *mut c_void;
    /// 2 when threads may exist.
    static __velc_xid_mode: AtomicU32;
}

// Restorer stack pointer is supplied by the kernel. Do not use a Rust stack
// frame; rt_sigreturn reads the signal frame defined by the Linux kernel.
global_asm!(
    ".p2align 4",
    ".hidden __velc_sigreturn",
    ".hidden __velc_abort_fork_gate, __velc_xid_mode",
    ".type __velc_sigreturn,@function",
    "__velc_sigreturn:",
    #[cfg(target_arch = "x86_64")]
    "mov eax, 15",
    #[cfg(target_arch = "x86_64")]
    "syscall",
    #[cfg(target_arch = "x86_64")]
    "ud2",
    #[cfg(target_arch = "aarch64")]
    "mov x8, #139",
    #[cfg(target_arch = "aarch64")]
    "svc 0",
    #[cfg(target_arch = "aarch64")]
    "brk #1",
    ".size __velc_sigreturn,.-__velc_sigreturn",
    ".hidden __sigaction",
    ".weak sigaction",
    ".set sigaction, __sigaction",
    ".weak bsd_signal",
    ".set bsd_signal, signal",
    ".weak __sysv_signal",
    ".set __sysv_signal, signal",
);

#[inline(always)]
unsafe fn sys(num: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let ret;
    // SAFETY: each caller supplies the syscall-specific argument contract.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax") num => ret, in("rdi") a, in("rsi") b,
             in("rdx") c, in("r10") d, lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            ret = crate::arch::syscall(
                crate::arch::Word::word(num),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                0,
                0,
            ) as _;
        }
    }
    ret
}

/// Serializes `abort` with changes to the action of SIGABRT and with fork.
/// `abort` never releases it. 0 is free, 1 is held, 2 is held with waiters.
static ABORT_LOCK: AtomicU32 = AtomicU32::new(0);

/// Every signal of the calling thread must stay blocked until the release.
fn abort_lock() {
    if ABORT_LOCK.compare_exchange(0, 1, Acquire, Relaxed).is_ok() {
        return;
    }
    while ABORT_LOCK.swap(2, Acquire) != 0 {
        // SAFETY: a private futex wait on the lock word.
        unsafe { sys(202, ABORT_LOCK.as_ptr() as usize, 128, 2, 0) };
    }
}

fn abort_unlock() {
    if ABORT_LOCK.swap(0, Release) == 2 {
        // SAFETY: a private futex wake on the lock word.
        unsafe { sys(202, ABORT_LOCK.as_ptr() as usize, 129, 1, 0) };
    }
}

/// Called around the copy of the process with every signal blocked.
#[unsafe(no_mangle)]
extern "C" fn __velc_abort_fork_gate(before: bool) {
    if before { abort_lock() } else { abort_unlock() }
}

/// Blocks every signal, the library's own ones included.
fn block_all() -> u64 {
    let (all, mut old) = (u64::MAX, 0u64);
    // SAFETY: both masks are live kernel signal sets.
    unsafe {
        sys(
            14,
            0,
            &raw const all as usize,
            &raw mut old as usize,
            SIGMASK_SIZE,
        )
    };
    old
}

fn fail(code: i32) -> i32 {
    // SAFETY: static CRT owns and initializes the calling thread's errno slot.
    unsafe {
        __errno_location().write(code);
    }
    -1
}

/// Signals that may have a handler, for posix_spawn. Bits are never cleared.
#[unsafe(no_mangle)]
static __velc_handled_signals: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);
/// Whether a handler without SA_RESTART was ever installed. Until then a wait
/// that ends with EINTR goes on. Never cleared, also when the handler is gone.
#[unsafe(no_mangle)]
static __velc_interrupts: AtomicU32 = AtomicU32::new(0);
core::arch::global_asm!(".hidden __velc_handled_signals, __velc_interrupts");

/// The signals of cancellation and of setuid.
const THREAD_SIGNALS: u64 = 3 << 32;

/// A program can start with the signals of the library blocked. They open with
/// its first handler, which must not see them in its context, or, in
/// pthread_create, with its first thread.
fn open_thread_signals() {
    static DONE: AtomicU32 = AtomicU32::new(0);
    // SAFETY: a static of the runtime.
    let threads = unsafe { &__velc_xid_mode }.load(Relaxed) == 2;
    if !threads && DONE.load(Relaxed) == 0 {
        let set = THREAD_SIGNALS;
        // SAFETY: the mask is a live kernel signal set.
        unsafe {
            sys(
                14,
                UNBLOCK,
                (&raw const set).expose_provenance(),
                0,
                SIGMASK_SIZE,
            )
        };
        DONE.store(1, Relaxed);
    }
}

/// # Safety
/// Nonnull supplied structures must satisfy the C sigaction contract, including
/// allocated ranges and no overlap; callback disposition is a valid C address.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __sigaction(sig: i32, act: *const SigAction, old: *mut SigAction) -> i32 {
    if !supported_sig(sig) {
        return fail(22);
    }
    let mut input = MaybeUninit::<KernelAction>::uninit();
    let mut output = MaybeUninit::<KernelAction>::uninit();
    if !act.is_null() {
        // Only consult initialized public fields. C callers need not fill the
        // restorer nor signal-mask padding.
        unsafe {
            input.write(KernelAction {
                handler: addr_of!((*act).handler).read(),
                flags: kernel_flags(addr_of!((*act).flags).read()),
                restorer: __velc_sigreturn as *const c_void,
                mask: addr_of!((*act).mask).cast::<u64>().read(),
            });
            if addr_of!((*act).handler).cast::<usize>().read() > 1 {
                let bit = 1u64 << (sig as u32 - 1);
                if __velc_handled_signals.load(core::sync::atomic::Ordering::Relaxed) & bit == 0 {
                    __velc_handled_signals.fetch_or(bit, core::sync::atomic::Ordering::SeqCst);
                }
                open_thread_signals();
                if addr_of!((*act).flags).read() & RESTART == 0 {
                    __velc_interrupts.store(1, core::sync::atomic::Ordering::SeqCst);
                }
            }
        }
    }
    // `abort` may be ending the process: its default action must stay, and
    // nobody may observe it.
    let saved = (sig as usize == ABRT).then(|| {
        let saved = block_all();
        abort_lock();
        saved
    });
    let ret = unsafe {
        sys(
            13,
            sig as usize,
            if act.is_null() {
                0
            } else {
                input.as_ptr() as usize
            },
            if old.is_null() {
                0
            } else {
                output.as_mut_ptr() as usize
            },
            SIGMASK_SIZE,
        )
    };
    if let Some(saved) = saved {
        abort_unlock();
        // SAFETY: the mask is a live kernel signal set.
        unsafe { sys(14, SETMASK, &raw const saved as usize, 0, SIGMASK_SIZE) };
    }
    let code = errno(ret);
    if code != 0 {
        return fail(code);
    }
    if !old.is_null() {
        // Match musl: excess userspace mask words and restorer stay untouched.
        // Kernel initialized all of the 32-byte output structure on success.
        unsafe {
            let prior = output.assume_init();
            addr_of_mut!((*old).handler).write(prior.handler);
            addr_of_mut!((*old).flags).write(userspace_flags(prior.flags));
            addr_of_mut!((*old).mask).cast::<u64>().write(prior.mask);
        }
    }
    0
}

/// # Safety
/// Callback is a suitable C function or valid signal disposition sentinel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn signal(sig: i32, handler: *const c_void) -> *const c_void {
    let a = SigAction {
        handler,
        mask: [0; 16],
        flags: RESTART,
        restorer: core::ptr::null(),
    };
    let mut old = MaybeUninit::<SigAction>::uninit();
    if unsafe { __sigaction(sig, &a, old.as_mut_ptr()) } != 0 {
        // Signal's sentinel is a C address token and is never dereferenced.
        return usize::MAX as *const c_void;
    }
    unsafe { addr_of!((*old.as_ptr()).handler).read() }
}

const SIG_HOLD_PTR: *const c_void = core::ptr::without_provenance(2);
const SIG_ERR_PTR: *const c_void = core::ptr::without_provenance(usize::MAX);
const SIG_IGN_PTR: *const c_void = core::ptr::without_provenance(1);

fn legacy_mask(bit: u64) -> [u64; 16] {
    let mut mask = [0; 16];
    mask[0] = bit;
    mask
}

fn change_legacy_mask(sig: i32, hold: bool) -> i32 {
    let Some(bit) = legacy_bit(sig) else {
        return fail(22);
    };
    unsafe {
        sigprocmask(
            mask_operation(hold),
            &legacy_mask(bit),
            core::ptr::null_mut(),
        )
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sighold(sig: i32) -> i32 {
    change_legacy_mask(sig, true)
}

#[unsafe(no_mangle)]
pub extern "C" fn sigrelse(sig: i32) -> i32 {
    change_legacy_mask(sig, false)
}

fn legacy_action(handler: *const c_void) -> SigAction {
    SigAction {
        handler,
        mask: [0; 16],
        flags: 0,
        restorer: core::ptr::null(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sigignore(sig: i32) -> i32 {
    unsafe { __sigaction(sig, &legacy_action(SIG_IGN_PTR), core::ptr::null_mut()) }
}

#[unsafe(no_mangle)]
pub extern "C" fn siginterrupt(sig: i32, interrupt: i32) -> i32 {
    let mut action = legacy_action(core::ptr::null());
    if unsafe { __sigaction(sig, core::ptr::null(), &mut action) } != 0 {
        return -1;
    }
    action.flags = restart_edit(action.flags, interrupt);
    unsafe { __sigaction(sig, &action, core::ptr::null_mut()) }
}

#[unsafe(no_mangle)]
pub extern "C" fn sigpause(sig: i32) -> i32 {
    let Some(bit) = legacy_bit(sig) else {
        return fail(22);
    };
    let mut mask = [0; 16];
    if unsafe { sigprocmask(0, core::ptr::null(), &mut mask) } != 0 {
        return -1;
    }
    mask[0] = pause_word(mask[0], bit);
    unsafe { sigsuspend(&mask) }
}

/// # Safety
/// Callback is a suitable C function or valid disposition sentinel; it may
/// start executing when its signal becomes unblocked on this thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigset(sig: i32, handler: *const c_void) -> *const c_void {
    let Some(bit) = legacy_bit(sig) else {
        fail(22);
        return SIG_ERR_PTR;
    };
    let mut previous = legacy_action(core::ptr::null());
    let action = legacy_action(handler);
    let hold = handler == SIG_HOLD_PTR;
    let update = if hold { core::ptr::null() } else { &action };
    if unsafe { __sigaction(sig, update, &mut previous) } != 0 {
        return SIG_ERR_PTR;
    }
    let mut old_mask = [0; 16];
    if unsafe { sigprocmask(mask_operation(hold), &legacy_mask(bit), &mut old_mask) } != 0 {
        return SIG_ERR_PTR;
    }
    if previous_hold(old_mask[0], bit) {
        SIG_HOLD_PTR
    } else {
        previous.handler
    }
}

/// # Safety
/// Nonnull supplied structures must satisfy the C sigaltstack contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigaltstack(input: *const AltStack, output: *mut AltStack) -> i32 {
    if !input.is_null() {
        let (flags, bytes) = unsafe {
            (
                addr_of!((*input).flags).read(),
                addr_of!((*input).len).read(),
            )
        };
        let min = min_alt_stack(unsafe { __getauxval(51) });
        let code = stack_error(flags, bytes, min);
        if code != 0 {
            return fail(code);
        }
    }
    let code = errno(unsafe { sys(131, input as usize, output as usize, 0, 0) });
    if code != 0 { fail(code) } else { 0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn abort() -> ! {
    // A handler may return, or SIGABRT may be ignored or masked. Then keep
    // `sigaction` out, install the default action and deliver it.
    unsafe {
        let tid = sys(186, 0, 0, 0, 0);
        let mut old = 0_u64;
        let app = !((1_u64 << 31) | (1_u64 << 32) | (1_u64 << 33));
        let _ = sys(
            14,
            0,
            (&app as *const u64) as usize,
            (&mut old as *mut u64) as usize,
            SIGMASK_SIZE,
        );
        let _ = sys(200, tid, ABRT, 0, 0);
        let _ = sys(14, SETMASK, (&old as *const u64) as usize, 0, SIGMASK_SIZE);
        let _ = block_all();
        abort_lock();
        let default = KernelAction {
            handler: core::ptr::null(),
            flags: 0,
            restorer: core::ptr::null(),
            mask: 0,
        };
        let _ = sys(
            13,
            ABRT,
            (&default as *const KernelAction) as usize,
            0,
            SIGMASK_SIZE,
        );
        let _ = sys(200, tid, ABRT, 0, 0);
        let bit = mask_for_abort();
        let _ = sys(14, UNBLOCK, (&bit as *const u64) as usize, 0, SIGMASK_SIZE);
        // Only the first process of a namespace gets here: the kernel does not
        // apply default actions to it, but it does not survive a fault.
        #[cfg(target_arch = "x86_64")]
        asm!("hlt", options(nostack));
        #[cfg(target_arch = "aarch64")]
        asm!("strb wzr, [{0}]", in(reg) 0usize, options(nostack));
        let _ = sys(200, tid, KILL, 0, 0);
        let _ = sys(231, 127, 0, 0, 0);
        #[cfg(target_arch = "x86_64")]
        asm!("ud2", options(noreturn, nostack));
        #[cfg(target_arch = "aarch64")]
        asm!("udf #0", options(noreturn, nostack));
    }
}

/// # Safety
/// The three string pointers must be valid nul-terminated C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __assert_fail(
    expr: *const c_char,
    file: *const c_char,
    line: i32,
    func: *const c_char,
) -> ! {
    // Evaluate the same supported stdio formatting path used by static velc.
    unsafe {
        let _ = fprintf(
            addr_of!(stderr).read(),
            c"Assertion failed: %s (%s: %s: %d)\n".as_ptr(),
            expr,
            file,
            func,
            line,
        );
    }
    abort()
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
