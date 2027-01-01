#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{arch::global_asm, ffi::c_void};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::prelude::*;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
global_asm!(
    ".hidden __madvise",
    ".weak madvise",
    ".set madvise,__madvise"
);
verus! {
#[derive(Clone,Copy)]
enum Op{Sync,Core,Advice,Lock,Unlock,Lock2,LockAll,UnlockAll,RemapFile}
fn number(op:Op)->(n:u64)
 ensures n==match op{Op::Sync=>26u64,Op::Core=>27u64,Op::Advice=>28u64,Op::Lock=>149u64,Op::Unlock=>150u64,Op::Lock2=>325u64,Op::LockAll=>151u64,Op::UnlockAll=>152u64,Op::RemapFile=>216u64}
{match op{Op::Sync=>26,Op::Core=>27,Op::Advice=>28,Op::Lock=>149,Op::Unlock=>150,Op::Lock2=>325,Op::LockAll=>151,Op::UnlockAll=>152,Op::RemapFile=>216}}
fn signed_word(n:i32)->(w:u64)
 ensures w as int==if n>=0{n as int}else{u64::MAX as int+n as int+1}
{if n>=0{n as u64}else{u64::MAX-((-1i64-n as i64) as u64)}}
fn remap_words(prot:i32,offset:usize,flags:i32)->(r:(u64,usize,u64))
 ensures
 r.0 as int==if prot>=0{prot as int}else{u64::MAX as int+prot as int+1},
 r.1==offset,
 r.2 as int==if flags>=0{flags as int}else{u64::MAX as int+flags as int+1}
{(signed_word(prot),offset,signed_word(flags))}
fn advise_kernel(advice:i32)->(yes:bool)
 ensures yes==(advice!=4)
{advice!=4}
fn lock_route(flags:u32)->(r:(Op,u64))
 ensures r.0==if flags==0{Op::Lock}else{Op::Lock2},r.1==flags as u64
{(if flags==0{Op::Lock}else{Op::Lock2},flags as u64)}
fn native_error(w:u64)->(e:i32)
 ensures e==if u64::MAX as int-4094<=w as int{(u64::MAX as int-w as int+1) as i32}else{0i32}
{if w>=u64::MAX-4094{(u64::MAX-w+1) as i32}else{0}}
fn policy(w:u64,posix:bool)->(r:(i32,i32))
 requires w==0 || w>=u64::MAX-4094
 ensures
 if w==0{r==(0i32,0i32)}
 else if posix{r.0 as int==u64::MAX as int-w as int+1 && r.1==0}
 else{r.0==-1 && r.1 as int==u64::MAX as int-w as int+1}
{
 let e=native_error(w);
 if e==0{(0,0)}else if posix{(e,0)}else{(-1,e)}
}
}
#[inline]
fn call(op: Op, start: usize, len: usize, x: u64, posix: bool) -> i32 {
    let mut r = number(op);
    if matches!(op, Op::Sync) {
        // SAFETY: the caller authorizes the writeback of its own mapping.
        r = unsafe { velc_thread::cancel::syscall_cp(r as usize, start, len, x as usize, 0, 0, 0) }
            as u64;
    } else {
        issue(&mut r, start, len, x);
    }
    let (v, e) = policy(r, posix);
    if e != 0 {
        unsafe {
            __errno_location().write(e);
        }
    }
    v
}
#[inline(always)]
fn issue(r: &mut u64, start: usize, len: usize, x: u64) {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")*r,in("rdi")start,in("rsi")len,in("rdx")x,
 lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            *r = crate::arch::syscall(
                crate::arch::Word::word(*r),
                crate::arch::Word::word(start),
                crate::arch::Word::word(len),
                crate::arch::Word::word(x),
                0,
                0,
                0,
            ) as _;
        }
    }
}
/// # Safety
/// The caller owns the mapping and authorizes all effects of the advice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __madvise(p: *mut c_void, n: usize, a: i32) -> i32 {
    call(Op::Advice, p as usize, n, signed_word(a), false)
}
/// # Safety
/// A non-DONTNEED advice names an owned mapping and its valid byte range.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_madvise(p: *mut c_void, n: usize, a: i32) -> i32 {
    // Unlike Linux MADV_DONTNEED, the POSIX hint must not discard bytes.
    if !advise_kernel(a) {
        return 0;
    }
    call(Op::Advice, p as usize, n, signed_word(a), true)
}
/// # Safety
/// The owned mapping and output vector must satisfy the Linux mincore ABI:
/// at least ceil(len/page size) bytes writable in the vector on success.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mincore(p: *mut c_void, n: usize, v: *mut u8) -> i32 {
    call(Op::Core, p as usize, n, v as usize as u64, false)
}
/// # Safety
/// The mapping and range are live and the caller authorizes its writeback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn msync(p: *mut c_void, n: usize, f: i32) -> i32 {
    call(Op::Sync, p as usize, n, signed_word(f), false)
}
/// # Safety
/// The caller owns the mapping and authorizes pinning its declared range.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mlock(p: *const c_void, n: usize) -> i32 {
    call(Op::Lock, p as usize, n, 0, false)
}
/// # Safety
/// The caller owns the mapping and authorizes pinning its declared range.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mlock2(p: *const c_void, n: usize, f: u32) -> i32 {
    let (op, flags) = lock_route(f);
    call(op, p as usize, n, flags, false)
}
/// # Safety
/// The caller coordinates the mapping and its locking lifetime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn munlock(p: *const c_void, n: usize) -> i32 {
    call(Op::Unlock, p as usize, n, 0, false)
}

#[unsafe(no_mangle)]
pub extern "C" fn mlockall(flags: i32) -> i32 {
    call(Op::LockAll, signed_word(flags) as usize, 0, 0, false)
}

#[unsafe(no_mangle)]
pub extern "C" fn munlockall() -> i32 {
    call(Op::UnlockAll, 0, 0, 0, false)
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn native_remap(
    mut r: u64,
    start: usize,
    len: usize,
    prot: u64,
    offset: usize,
    flags: u64,
) -> u64 {
    unsafe {
        asm!("syscall", inlateout("rax") r, in("rdi") start,
             in("rsi") len, in("rdx") prot, in("r10") offset, in("r8") flags,
             lateout("rcx") _, lateout("r11") _, options(nostack));
    }
    r
}

/// # Safety
/// The caller owns and synchronizes the entire affected mapping, and
/// authorizes changing its backing-page offsets as defined by Linux.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn remap_file_pages(
    addr: *mut c_void,
    len: usize,
    prot: i32,
    offset: usize,
    flags: i32,
) -> i32 {
    let (prot, offset, flags) = remap_words(prot, offset, flags);
    // Keep the existing three-register call path unchanged for other APIs.
    let mut r = number(Op::RemapFile);
    unsafe {
        #[cfg(target_arch = "x86_64")]
        {
            r = native_remap(r, addr as usize, len, prot, offset, flags);
        }
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(r),
                crate::arch::Word::word(addr as usize),
                crate::arch::Word::word(len),
                crate::arch::Word::word(prot),
                crate::arch::Word::word(offset),
                crate::arch::Word::word(flags),
                0,
            ) as _;
        }
    }
    let (v, e) = policy(r, false);
    if e != 0 {
        unsafe {
            __errno_location().write(e);
        }
    }
    v
}

#[cfg(kani)]
#[path = "../../../verification/bounded/memadvice.rs"]
mod bounded;
