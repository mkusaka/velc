#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::{c_char, c_void},
    mem::MaybeUninit,
    ptr,
};
use vstd::prelude::*;
#[repr(C)]
struct Stat {
    dev: u64,
    ino: u64,
    tail: [MaybeUninit<u64>; 16],
}
unsafe extern "C" {
    fn stat(p: *const c_char, out: *mut Stat) -> i32;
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
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}
#[cfg(target_arch = "x86_64")]
global_asm!(".globl semctl",".type semctl,@function","semctl:","jmp {f}",
 ".size semctl, .-semctl",f=sym semctl_native);
#[cfg(target_arch = "aarch64")]
global_asm!(".globl semctl",".type semctl,%function","semctl:","b {f}",
 ".size semctl, .-semctl",f=sym semctl_native);
verus! {
fn error(r:usize)->(e:i32)
 ensures if r>=usize::MAX-4094 {1<=e<=4095 && r as int+e as int==usize::MAX as int+1}else{e==0}
{if r>=usize::MAX-4094 {(usize::MAX-r+1) as i32}else{0}}
#[allow(clippy::manual_range_contains)]
fn sem_uses_arg(c:i32)->(r:bool)
 ensures r==(1<=c<=3 || c==13 || 16<=c<=20)
{(c>=1 && c<=3)||c==13||(c>=16 && c<=20)}
fn sem_count(n:i32)->(r:bool)
 ensures r==(n<=65535)
{n<=65535}
fn shm_size(n:usize)->(r:usize)
 ensures r==if n>isize::MAX as usize {usize::MAX}else{n}
{if n>isize::MAX as usize {usize::MAX}else{n}}
fn message_type(t:i64)->(r:u64)
 ensures r as int==if t>=0 {t as int}else{t as int+18446744073709551616int}
{if t>=0{t as u64}else{u64::MAX-(-(t+1)) as u64}}
fn key_bits(ino:u64,dev:u64,id:u32)->(r:u32)
 ensures r&0xffff==(ino&0xffff) as u32,
 (r>>16)&0xff==(dev&0xff) as u32, r>>24==id&0xff
{
 assert((ino&0xffff)<=0xffff) by(bit_vector);
 assert((dev&0xff)<=0xff) by(bit_vector);
 assert((id&0xff)<=0xff) by(bit_vector);
 let i=(ino&0xffff) as u32;
 let d=(dev&0xff) as u32;
 let k=id&0xff;
 assert((ino&0xffff)<=0xffff) by(bit_vector);
 assert((dev&0xff)<=0xff) by(bit_vector);
 let r=i|(d<<16)|(k<<24);
 assert(r&0xffff==i && (r>>16)&0xff==d && r>>24==k) by(bit_vector)
 requires r==i|(d<<16)|(k<<24),i<=0xffff,d<=0xff,k<=0xff;
 r
}
}
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")n=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,
  lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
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
    r
}
fn fail(e: i32) -> isize {
    unsafe { __errno_location().write(e) };
    -1
}
fn ret(r: usize) -> isize {
    let e = error(r);
    if e != 0 { fail(e) } else { r as isize }
}
#[unsafe(no_mangle)]
pub extern "C" fn msgget(k: i32, fl: i32) -> i32 {
    ret(raw(68, k as usize, fl as usize, 0, 0, 0)) as i32
}
#[unsafe(no_mangle)]
/// # Safety
/// For applicable commands pointer is a valid native msqid_ds or command-specific buffer.
pub unsafe extern "C" fn msgctl(id: i32, c: i32, p: *mut c_void) -> i32 {
    ret(raw(71, id as usize, c as usize, p as usize, 0, 0)) as i32
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer denotes a native readable long type followed by n readable payload bytes.
pub unsafe extern "C" fn msgsnd(id: i32, p: *const c_void, n: usize, fl: i32) -> i32 {
    ret(point(69, id as usize, p as usize, n, fl as usize, 0, 0)) as i32
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer denotes writable space for a native long and up to n payload bytes.
pub unsafe extern "C" fn msgrcv(id: i32, p: *mut c_void, n: usize, t: i64, fl: i32) -> isize {
    ret(point(
        70,
        id as usize,
        p as usize,
        n,
        message_type(t) as usize,
        fl as usize,
        0,
    ))
}
#[unsafe(no_mangle)]
pub extern "C" fn semget(k: i32, n: i32, fl: i32) -> i32 {
    if !sem_count(n) {
        return fail(22) as i32;
    }
    ret(raw(64, k as usize, n as usize, fl as usize, 0, 0)) as i32
}
// The SysV x86-64 C variadic integral union arrives in RCX. Commands without
// an argument never use its possibly unspecified value, and no stack varargs
// or floating-point registers are inspected.
extern "C" fn semctl_native(id: i32, n: i32, c: i32, arg: usize) -> i32 {
    ret(raw(
        66,
        id as usize,
        n as usize,
        c as usize,
        if sem_uses_arg(c) { arg } else { 0 },
        0,
    )) as i32
}
#[unsafe(no_mangle)]
/// # Safety
/// The operation vector is readable for n elements with native sembuf layout.
pub unsafe extern "C" fn semop(id: i32, p: *mut c_void, n: usize) -> i32 {
    ret(raw(65, id as usize, p as usize, n, 0, 0)) as i32
}
#[unsafe(no_mangle)]
/// # Safety
/// The vector is valid for n native operations; non-null deadline is readable timespec.
pub unsafe extern "C" fn semtimedop(id: i32, p: *mut c_void, n: usize, t: *const c_void) -> i32 {
    ret(raw(220, id as usize, p as usize, n, t as usize, 0)) as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn shmget(k: i32, n: usize, fl: i32) -> i32 {
    ret(raw(29, k as usize, shm_size(n), fl as usize, 0, 0)) as i32
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller owns the requested mapping address/domain.
pub unsafe extern "C" fn shmat(id: i32, p: *const c_void, fl: i32) -> *mut c_void {
    let n = ret(raw(30, id as usize, p as usize, fl as usize, 0, 0));
    ptr::with_exposed_provenance_mut(n as usize)
}
#[unsafe(no_mangle)]
/// # Safety
/// Address is the exact attached mapping base; caller owns its lifetime.
pub unsafe extern "C" fn shmdt(p: *const c_void) -> i32 {
    ret(raw(67, p as usize, 0, 0, 0, 0)) as i32
}
#[unsafe(no_mangle)]
/// # Safety
/// For applicable commands pointer is a valid shmid_ds or command-specific buffer.
pub unsafe extern "C" fn shmctl(id: i32, c: i32, p: *mut c_void) -> i32 {
    ret(raw(31, id as usize, c as usize, p as usize, 0, 0)) as i32
}
#[unsafe(no_mangle)]
/// # Safety
/// Path points to a live NUL-terminated C string.
pub unsafe extern "C" fn ftok(p: *const c_char, id: i32) -> i32 {
    let mut out = MaybeUninit::<Stat>::uninit();
    if unsafe { stat(p, out.as_mut_ptr()) } < 0 {
        return -1;
    }
    let st = unsafe { out.assume_init_ref() };
    key_bits(st.ino, st.dev, id as u32) as i32
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/ipc.rs"]
mod bounded;
