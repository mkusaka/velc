#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::c_char,
    mem::{align_of, offset_of, size_of},
};
use vstd::prelude::*;

verus! {
#[repr(C)]
pub struct Fs{
    kind:u64, block:u64, blocks:u64,free:u64,avail:u64,
    files:u64,ffree:u64,fsid:[i32;2],name:u64,fragment:u64,flags:u64,spare:[u64;4],
}
#[repr(C)]
pub struct Vfs{
    block:u64,fragment:u64,blocks:u64,free:u64,avail:u64,
    files:u64,ffree:u64,favail:u64,fsid:u64,flags:u64,name:u64,kind:u32,reserved:[i32;5],
}
fn convert(f:&Fs)->(v:Vfs)
 ensures
 v.block==f.block,
 v.fragment==if f.fragment==0 {f.block}else{f.fragment},
 v.blocks==f.blocks,v.free==f.free,v.avail==f.avail,
 v.files==f.files,v.ffree==f.ffree,v.favail==f.ffree,
 v.fsid as int==if f.fsid[0]>=0 {f.fsid[0] as int}else{f.fsid[0] as int+18446744073709551616int},
 v.flags==f.flags,v.name==f.name,v.kind as int==f.kind as int%4294967296,
 v.reserved@==seq![0i32,0,0,0,0]
{
 let lo=f.fsid[0];
 let fsid=if lo>=0 {lo as u64}else{u64::MAX-(-(lo as i64+1)) as u64};
 Vfs{block:f.block,fragment:if f.fragment==0 {f.block}else{f.fragment},
 blocks:f.blocks,free:f.free,avail:f.avail,files:f.files,ffree:f.ffree,
 favail:f.ffree,fsid,flags:f.flags,name:f.name,kind:(f.kind%4294967296) as u32,reserved:[0;5]}
}
fn error(r:usize)->(e:i32)
 ensures if r>=usize::MAX-4094 {1<=e<=4095 && r as int+e as int==usize::MAX as int+1}else{e==0}
{if r>=usize::MAX-4094 {(usize::MAX-r+1) as i32}else{0}}
fn legacy_flags(flags:i32,same_uid:bool,same_gid:bool)->(e:i32)
 ensures e==if flags==0 {0i32}else if flags!=0x200 {22i32}
   else if same_uid && same_gid {0i32}else{38i32}
{if flags==0 {0}else if flags!=0x200 {22}else if same_uid && same_gid {0}else{38}}
fn modern_path(flags:i32)->(b:bool)
 ensures b==(flags!=0)
{flags!=0}
fn legacy_kernel(code:i32)->(b:bool)
 ensures b==(code==38)
{code==38}
}
const _: () = assert!(
    size_of::<Fs>() == 120
        && align_of::<Fs>() == 8
        && offset_of!(Fs, fsid) == 56
        && offset_of!(Fs, flags) == 80
        && size_of::<Vfs>() == 112
        && align_of::<Vfs>() == 8
        && offset_of!(Vfs, kind) == 88
);
const ZERO: Fs = Fs {
    kind: 0,
    block: 0,
    blocks: 0,
    free: 0,
    avail: 0,
    files: 0,
    ffree: 0,
    fsid: [0; 2],
    name: 0,
    fragment: 0,
    flags: 0,
    spare: [0; 4],
};
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
global_asm!(".weak statfs", ".set statfs,{s}", ".weak fstatfs", ".set fstatfs,{f}",
 s=sym stat_native, f=sym fstat_native);
global_asm!(".weak eaccess", ".set eaccess,euidaccess");
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")n=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,
 lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                0,
                0,
            ) as _;
        }
    }
    r
}
fn fail(e: i32) -> i32 {
    unsafe { __errno_location().write(e) };
    -1
}
fn ret(r: usize) -> i32 {
    let e = error(r);
    if e == 0 { r as i32 } else { fail(e) }
}
unsafe extern "C" fn stat_native(p: *const c_char, out: *mut Fs) -> i32 {
    unsafe { out.write(ZERO) };
    ret(raw(137, p as usize, out as usize, 0, 0))
}
unsafe extern "C" fn fstat_native(fd: i32, out: *mut Fs) -> i32 {
    unsafe { out.write(ZERO) };
    ret(raw(138, fd as usize, out as usize, 0, 0))
}
#[unsafe(no_mangle)]
/// # Safety
/// Path is a readable C string; output is a writable native statvfs.
pub unsafe extern "C" fn statvfs(path: *const c_char, out: *mut Vfs) -> i32 {
    let mut fs = ZERO;
    if unsafe { stat_native(path, &raw mut fs) } < 0 {
        return -1;
    }
    unsafe { out.write(convert(&fs)) };
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// Output is a writable native statvfs.
pub unsafe extern "C" fn fstatvfs(fd: i32, out: *mut Vfs) -> i32 {
    let mut fs = ZERO;
    if unsafe { fstat_native(fd, &raw mut fs) } < 0 {
        return -1;
    }
    unsafe { out.write(convert(&fs)) };
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// Path is a readable C string.
pub unsafe extern "C" fn faccessat(fd: i32, path: *const c_char, mode: i32, flags: i32) -> i32 {
    if modern_path(flags) {
        let r = raw(
            439,
            fd as usize,
            path as usize,
            mode as usize,
            flags as usize,
        );
        if !legacy_kernel(error(r)) {
            return ret(r);
        }
        let uid = raw(102, 0, 0, 0, 0) == raw(107, 0, 0, 0, 0);
        let gid = raw(104, 0, 0, 0, 0) == raw(108, 0, 0, 0, 0);
        let e = legacy_flags(flags, uid, gid);
        if e != 0 {
            return fail(e);
        }
    }
    ret(raw(269, fd as usize, path as usize, mode as usize, 0))
}
#[unsafe(no_mangle)]
/// # Safety
/// Path is a readable C string.
pub unsafe extern "C" fn euidaccess(path: *const c_char, mode: i32) -> i32 {
    unsafe { faccessat(-100, path, mode, 0x200) }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/fsstat.rs"]
mod bounded;
