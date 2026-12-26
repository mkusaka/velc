#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::c_void,
    mem::{MaybeUninit, align_of, offset_of, size_of},
    ptr,
};
use vstd::prelude::*;
mod callback;
#[repr(C)]
pub struct SigEvent {
    value: MaybeUninit<usize>,
    signo: i32,
    notify: i32,
    thread: MaybeUninit<i32>,
    rest: [MaybeUninit<u8>; 44],
}
#[repr(C)]
pub struct TimerTime {
    interval_s: i64,
    interval_ns: i64,
    value_s: i64,
    value_ns: i64,
}
#[repr(C)]
pub struct Times {
    user: i64,
    system: i64,
    child_user: i64,
    child_system: i64,
}
const _: () = assert!(
    size_of::<SigEvent>() == 64
        && align_of::<SigEvent>() == 8
        && offset_of!(SigEvent, signo) == 8
        && offset_of!(SigEvent, notify) == 12
        && offset_of!(SigEvent, thread) == 16
        && size_of::<TimerTime>() == 32
        && align_of::<TimerTime>() == 8
        && size_of::<Times>() == 32
        && align_of::<Times>() == 8
);
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
verus! {
fn notification(n:i32)->(r:Result<bool,i32>)
 ensures r==match n{0|1=>Ok(false),4=>Ok(true),_=>Err(22i32)}
{match n{0|1=>Ok(false),4=>Ok(true),_=>Err(22)}}
fn native_handle(h:usize)->(r:Option<usize>)
 ensures r==if h<=0x7fffffff{Some(h)}else{None}
{if h<=0x7fffffff{Some(h)}else{None}}
fn native_error(r:usize)->(e:i32)
 ensures e==if usize::MAX as int-4094<=r as int {(usize::MAX as int-r as int+1) as i32}else{0i32}
{if r>=usize::MAX-4094{(usize::MAX-r+1) as i32}else{0}}
fn status_policy(r:usize,raw:bool)->(v:(i32,i32))
 requires r<=i32::MAX as usize || r>=usize::MAX-4094
 ensures v.1==if raw || r<=i32::MAX as usize {0i32}else{(usize::MAX as int-r as int+1) as i32},
 v.0 as int==if r<=i32::MAX as usize{r as int}else if raw{r as int-usize::MAX as int-1}else{-1int}
{
 let e=native_error(r);
 if e==0{(r as i32,0)}else if raw{(-e,0)}else{(-1,e)}
}
}
#[inline(always)]
fn syscall(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let mut out = n;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")out,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(out),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                0,
                0,
            ) as _;
        }
    }
    out
}
#[inline]
fn errno(e: i32) {
    unsafe {
        __errno_location().write(e);
    }
}
#[inline]
fn finish(r: usize, raw: bool) -> i32 {
    let (v, e) = status_policy(r, raw);
    if e != 0 {
        errno(e);
    }
    v
}
/// # Safety
/// Event, if nonnull, names a valid initialized native sigevent. With
/// SIGEV_THREAD its attributes are null or valid. The output
/// must be writable on success. Notification values containing pointers are
/// passed as bytes to Linux, never dereferenced here.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn timer_create(
    clk: i32,
    event: *const SigEvent,
    out: *mut *mut c_void,
) -> i32 {
    let mut kernel = SigEvent {
        value: MaybeUninit::new(0),
        signo: 0,
        notify: 0,
        thread: MaybeUninit::new(0),
        rest: [MaybeUninit::new(0); 44],
    };
    let p = if event.is_null() {
        0
    } else {
        let n = unsafe { (&raw const (*event).notify).read() };
        if n == 2 {
            return unsafe { callback::create(clk, event, out) };
        }
        let thread = match notification(n) {
            Ok(thread) => thread,
            Err(e) => {
                errno(e);
                return -1;
            }
        };
        kernel.notify = n;
        unsafe {
            if n != 1 {
                ptr::copy_nonoverlapping(&raw const (*event).value, &raw mut kernel.value, 1);
                kernel.signo = (&raw const (*event).signo).read();
            }
            if thread {
                ptr::copy_nonoverlapping(&raw const (*event).thread, &raw mut kernel.thread, 1);
            }
        }
        &raw const kernel as usize
    };
    let mut id = 0i32;
    let r = finish(
        syscall(222, clk as isize as usize, p, &raw mut id as usize, 0),
        false,
    );
    if r == 0 {
        unsafe {
            out.write(id as usize as *mut c_void);
        }
    }
    r
}
/// # Safety
/// `t` is a live timer; the kernel checks numbers that never were one.
/// Value is a readable native itimerspec; optional old points to writable
/// native itimerspec storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn timer_settime(
    t: *mut c_void,
    flags: i32,
    value: *const TimerTime,
    old: *mut TimerTime,
) -> i32 {
    let Some(id) = native_handle(unsafe { callback::kernel_handle(t) }) else {
        errno(22);
        return -1;
    };
    finish(
        syscall(
            223,
            id,
            flags as isize as usize,
            value as usize,
            old as usize,
        ),
        false,
    )
}
/// # Safety
/// `t` is a live timer; the kernel checks numbers that never were one.
/// Value is writable native itimerspec storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn timer_gettime(t: *mut c_void, value: *mut TimerTime) -> i32 {
    let Some(id) = native_handle(unsafe { callback::kernel_handle(t) }) else {
        errno(22);
        return -1;
    };
    finish(syscall(224, id, value as usize, 0, 0), false)
}
/// # Safety
/// `t` is a live timer; the kernel checks numbers that never were one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn timer_getoverrun(t: *mut c_void) -> i32 {
    let Some(id) = native_handle(unsafe { callback::kernel_handle(t) }) else {
        errno(22);
        return -1;
    };
    finish(syscall(225, id, 0, 0, 0), false)
}
/// # Safety
/// `t` is a live timer; the kernel checks numbers that never were one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn timer_delete(t: *mut c_void) -> i32 {
    if unsafe { callback::delete(t) } {
        return 0;
    }
    let Some(id) = native_handle(t as usize) else {
        return -22;
    };
    // Pinned musl deliberately exposes the raw kernel return on this entry.
    finish(syscall(226, id, 0, 0, 0), true)
}
/// # Safety
/// Non-null out is writable native tms storage. A null pointer requests only
/// elapsed ticks on this Linux ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn times(out: *mut Times) -> i64 {
    syscall(100, out as usize, 0, 0, 0) as i64
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/postimer.rs"]
mod bounded;
