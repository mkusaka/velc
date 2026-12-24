#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod atfork;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::{c_char, c_void},
    ptr,
};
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
    fn __velc_syslog_fork_gate(before: bool);
    fn __velc_alloc_fork_gate(before: bool);
    fn __velc_exit_fork_gate(before: bool);
    fn __pthread_key_atfork(phase: i32);
    fn __velc_random_fork_gate(before: bool);
    fn __velc_namedsem_fork_gate(before: bool);
    static mut __environ: *const *const c_char;
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}
// Keep fork-only applications independent of the stdio member.
core::arch::global_asm!(
    ".pushsection .text.__velc_syslog_fork_default,\"ax\",@progbits",
    ".weak __velc_syslog_fork_gate",
    ".hidden __velc_syslog_fork_gate",
    ".type __velc_syslog_fork_gate,@function",
    "__velc_syslog_fork_gate:",
    "ret",
    ".size __velc_syslog_fork_gate,.-__velc_syslog_fork_gate",
    ".popsection",
);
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
fn spawn(with_keys: bool) -> i32 {
    let handlers = if with_keys {
        atfork::snapshot()
    } else {
        atfork::Snapshot::empty()
    };
    if with_keys {
        atfork::run(handlers, -1);
    }
    let set = u64::MAX;
    let mut previous = 0u64;
    let m = raw(
        14,
        0,
        &raw const set as usize,
        &raw mut previous as usize,
        8,
        0,
    );
    if error(m) != 0 {
        if with_keys {
            atfork::run(handlers, 0);
        }
        return ret(m);
    }
    if with_keys {
        unsafe {
            atfork::lock();
            __pthread_key_atfork(-1);
            __velc_namedsem_fork_gate(true);
            __velc_random_fork_gate(true);
            __velc_exit_fork_gate(true);
            __velc_syslog_fork_gate(true);
            __velc_alloc_fork_gate(true);
        }
    }
    let result = raw(57, 0, 0, 0, 0, 0);
    if result == 0 {
        unsafe {
            __velc_after_fork();
        }
    }
    if with_keys {
        unsafe {
            __velc_alloc_fork_gate(false);
            __velc_syslog_fork_gate(false);
            __velc_exit_fork_gate(false);
            __velc_random_fork_gate(false);
            __velc_namedsem_fork_gate(false);
            __pthread_key_atfork(i32::from(result == 0));
            atfork::unlock();
        }
    }
    let _ = raw(14, 2, &raw const previous as usize, 0, 8, 0);
    if with_keys {
        atfork::run(handlers, i32::from(result == 0));
    }
    let (pid, e) = fork_result(result);
    if e != 0 {
        unsafe { __errno_location().write(e) };
    }
    pid
}
#[unsafe(no_mangle)]
pub extern "C" fn _Fork() -> i32 {
    spawn(false)
}
#[unsafe(no_mangle)]
pub extern "C" fn fork() -> i32 {
    spawn(true)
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
    ret(point(
        61,
        pid_arg(pid) as usize,
        status as usize,
        options as usize,
        usage as usize,
        0,
        0,
    ))
}
/// # Safety
/// Optional status points to a writable native int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32 {
    unsafe { wait4(pid, status, options, ptr::null_mut()) }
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

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
