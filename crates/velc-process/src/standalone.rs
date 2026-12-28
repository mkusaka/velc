#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod atfork;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_char, c_void};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::prelude::*;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
    fn __velc_after_fork();
    fn __velc_abort_fork_gate(before: bool);
    fn __velc_syslog_fork_gate(before: bool);
    fn __velc_alloc_fork_gate(before: bool);
    fn __velc_exit_fork_gate(before: bool);
    fn __pthread_key_atfork(phase: i32);
    fn __velc_random_fork_gate(before: bool);
    fn __velc_namedsem_fork_gate(before: bool);
    fn __velc_gettext_fork_gate(phase: i32);
    fn __velc_stdio_fork_gate(phase: i32);
    fn __velc_timezone_fork_gate(phase: i32);
    fn __velc_mntent_fork_gate(phase: i32);
    fn __velc_locale_fork_gate(phase: i32);
    /// The dynamic linker's locks. Static programs have none.
    fn __velc_ldso_atfork(phase: i32);
    static mut __environ: *const *const c_char;
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}
// Keep fork-only applications independent of the members that own a gate.
macro_rules! default_gates {
    ($($name:literal)*) => {$(core::arch::global_asm!(
        concat!(".pushsection .text.", $name, ",\"ax\",@progbits"),
        concat!(".weak ", $name),
        concat!(".hidden ", $name),
        concat!(".type ", $name, ",@function"),
        concat!($name, ":"),
        "ret",
        concat!(".size ", $name, ",.-", $name),
        ".popsection",
    );)*};
}
default_gates! {
    "__velc_abort_fork_gate"
    "__velc_alloc_fork_gate"
    "__velc_syslog_fork_gate"
    "__velc_gettext_fork_gate"
    "__velc_stdio_fork_gate"
    "__velc_timezone_fork_gate"
    "__velc_mntent_fork_gate"
    "__velc_locale_fork_gate"
    "__velc_ldso_atfork"
}
verus! {
fn error(r:usize)->(e:i32)
 ensures if r>=usize::MAX-4094 {1<=e<=4095 && r as int+e as int==usize::MAX as int+1} else{e==0},
{if r>=usize::MAX-4094 {(usize::MAX-r+1) as i32}else{0}}
fn pid_arg(pid:i32)->(r:u64)
 ensures r as int==if pid>=0 {pid as int}else{pid as int+u64::MAX as int+1},
{if pid>=0 {pid as u64}else{u64::MAX-(-(pid as i64+1)) as u64}}
fn fork_result(raw:usize)->(r:(i32,i32))
 requires raw<=(i32::MAX as usize) || raw>=usize::MAX-4094,
 ensures if raw>=usize::MAX-4094 {r.0 == -1 && 1<=r.1<=4095 && raw as int+r.1 as int==usize::MAX as int+1}
 else {r.0 as int==raw as int && r.1==0},
{let e=error(raw);if e==0{(raw as i32,0)}else{(-1,e)}}
}
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    let out;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")n=>out,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                crate::arch::Word::word(e),
                0,
            ) as _;
        }
    }
    out
}
fn ret(v: usize) -> i32 {
    let e = error(v);
    if e != 0 {
        unsafe { __errno_location().write(e) };
        -1
    } else {
        v as i32
    }
}
/// Every signal but the ones the library sends to its own threads.
const APP_SIGNALS: u64 = 0xffff_fffc_7fff_ffff;
fn block(set: u64) -> Result<u64, usize> {
    let mut old = 0u64;
    let r = raw(14, 0, &raw const set as usize, &raw mut old as usize, 8, 0);
    if error(r) != 0 { Err(r) } else { Ok(old) }
}
fn restore(old: u64) {
    let _ = raw(14, 2, &raw const old as usize, 0, 8, 0);
}
/// Copy the process. The child describes itself before a signal can arrive.
fn duplicate() -> usize {
    let old = match block(u64::MAX) {
        Ok(old) => old,
        Err(failure) => return failure,
    };
    // SAFETY: every signal is blocked until the lock is released below.
    unsafe { __velc_abort_fork_gate(true) };
    let result = raw(57, 0, 0, 0, 0, 0);
    if result == 0 {
        // SAFETY: the only thread of the new process, every signal blocked.
        unsafe { __velc_after_fork() };
    }
    // SAFETY: as above.
    unsafe { __velc_abort_fork_gate(false) };
    restore(old);
    result
}
fn publish(result: usize) -> i32 {
    let (pid, e) = fork_result(result);
    if e != 0 {
        // SAFETY: the calling thread's errno slot.
        unsafe { __errno_location().write(e) };
    }
    pid
}
#[unsafe(no_mangle)]
pub extern "C" fn _Fork() -> i32 {
    publish(duplicate())
}
#[unsafe(no_mangle)]
pub extern "C" fn fork() -> i32 {
    let handlers = atfork::snapshot();
    atfork::run(handlers, -1);
    // No application handler may run while the gates below are closed.
    let old = match block(APP_SIGNALS) {
        Ok(old) => old,
        Err(failure) => {
            atfork::run(handlers, 0);
            return publish(failure);
        }
    };
    // A gate is a lock that another thread could hold at the time of the
    // copy. Owning all of them makes the child's state whole and unlocked.
    // The allocator comes last because the other owners call it.
    // SAFETY: each gate is released exactly once below, in reverse order.
    unsafe {
        __velc_ldso_atfork(-1);
        atfork::close();
        __pthread_key_atfork(-1);
        __velc_exit_fork_gate(true);
        __velc_gettext_fork_gate(-1);
        __velc_random_fork_gate(true);
        __velc_namedsem_fork_gate(true);
        __velc_stdio_fork_gate(-1);
        __velc_syslog_fork_gate(true);
        __velc_timezone_fork_gate(-1);
        __velc_mntent_fork_gate(-1);
        __velc_locale_fork_gate(-1);
        __velc_alloc_fork_gate(true);
    }
    let result = duplicate();
    let phase = i32::from(result == 0);
    // SAFETY: as above.
    unsafe {
        __velc_alloc_fork_gate(false);
        __velc_locale_fork_gate(phase);
        __velc_mntent_fork_gate(phase);
        __velc_timezone_fork_gate(phase);
        __velc_syslog_fork_gate(false);
        __velc_stdio_fork_gate(phase);
        __velc_namedsem_fork_gate(false);
        __velc_random_fork_gate(false);
        __velc_gettext_fork_gate(phase);
        __velc_exit_fork_gate(false);
        __pthread_key_atfork(phase);
        atfork::reopen();
        __velc_ldso_atfork(phase);
    }
    restore(old);
    atfork::run(handlers, phase);
    publish(result)
}
/// # Safety
/// Optional status and resource outputs must be writable native objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wait4(
    pid: i32,
    status: *mut i32,
    options: i32,
    usage: *mut c_void,
) -> i32 {
    // As in musl 1.2.6 only the calls of POSIX are cancellation points.
    ret(raw(
        61,
        pid_arg(pid) as usize,
        status as usize,
        options as usize,
        usage as usize,
        0,
    ))
}
/// # Safety
/// Optional status points to a writable native int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32 {
    ret(point(
        61,
        pid_arg(pid) as usize,
        status as usize,
        options as usize,
        0,
        0,
        0,
    ))
}
/// # Safety
/// Optional status points to a writable native int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wait(status: *mut i32) -> i32 {
    unsafe { waitpid(-1, status, 0) }
}
/// # Safety
/// info supplies native kernel siginfo_t storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn waitid(kind: i32, id: u32, info: *mut c_void, options: i32) -> i32 {
    ret(point(
        247,
        kind as usize,
        id as usize,
        info as usize,
        options as usize,
        0,
        0,
    ))
}
/// # Safety
/// Path and null-terminated argument/environment arrays satisfy execve.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn execve(
    path: *const c_char,
    args: *const *const c_char,
    env: *const *const c_char,
) -> i32 {
    ret(raw(59, path as usize, args as usize, env as usize, 0, 0))
}
/// # Safety
/// Path and null-terminated argument array are valid; runtime owns environ.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn execv(path: *const c_char, args: *const *const c_char) -> i32 {
    unsafe { execve(path, args, __environ) }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/process.rs"]
mod bounded;
