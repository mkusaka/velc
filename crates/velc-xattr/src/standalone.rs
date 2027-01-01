#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_char, c_void};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::prelude::*;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
verus! {
#[derive(Clone,Copy)]
enum Operation {Set,Get,List,Remove}
#[derive(Clone,Copy)]
enum Address {Follow,NoFollow,Fd}
fn number(op:Operation,at:Address)->(nr:usize)
 ensures nr==match (op,at) {
   (Operation::Set,Address::Follow)=>188usize,(Operation::Set,Address::NoFollow)=>189usize,(Operation::Set,Address::Fd)=>190usize,
   (Operation::Get,Address::Follow)=>191usize,(Operation::Get,Address::NoFollow)=>192usize,(Operation::Get,Address::Fd)=>193usize,
   (Operation::List,Address::Follow)=>194usize,(Operation::List,Address::NoFollow)=>195usize,(Operation::List,Address::Fd)=>196usize,
   (Operation::Remove,Address::Follow)=>197usize,(Operation::Remove,Address::NoFollow)=>198usize,(Operation::Remove,Address::Fd)=>199usize,
 }
{
 let base=match op{Operation::Set=>188usize,Operation::Get=>191,Operation::List=>194,Operation::Remove=>197};
 base+match at{Address::Follow=>0usize,Address::NoFollow=>1,Address::Fd=>2}
}
fn int_word(n:i32)->(r:usize)
 ensures n>=0 ==> r as int==n as int,
         n<0 ==> r as int==usize::MAX as int+n as int+1
{
 if n>=0 {n as usize}else{usize::MAX-((-1i64-n as i64) as usize)}
}
fn errno_word(r:usize)->(e:i32)
 ensures e==if usize::MAX as int-4094<=r as int {(usize::MAX as int-r as int+1) as i32}else{0i32}
{
 if r>=usize::MAX-4094{(usize::MAX-r+1) as i32}else{0}
}
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn native_call(mut r: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    unsafe {
        asm!("syscall",inlateout("rax")r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,lateout("rcx")_,lateout("r11")_,options(nostack));
    }
    r
}

#[inline]
fn invoke(op: Operation, at: Address, a: usize, b: usize, c: usize, d: usize, e: usize) -> isize {
    let mut r = number(op, at);
    unsafe {
        #[cfg(target_arch = "x86_64")]
        {
            r = native_call(r, a, b, c, d, e);
        }
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(r),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                crate::arch::Word::word(e),
                0,
            ) as _;
        }
    }
    let err = errno_word(r);
    if err != 0 {
        unsafe {
            __errno_location().write(err);
        }
        -1
    } else {
        r as isize
    }
}
macro_rules! getter {
    ($sym:ident,$ty:ty,$kind:ident,$word:expr) => {
        /// # Safety
        /// Any path/name must be a readable NUL-terminated string. A nonzero size
        /// requires a caller-owned output buffer writable for the declared size.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $sym(
            at: $ty,
            name: *const c_char,
            out: *mut c_void,
            size: usize,
        ) -> isize {
            invoke(
                Operation::Get,
                Address::$kind,
                ($word)(at),
                name as usize,
                out as usize,
                size,
                0,
            )
        }
    };
}
macro_rules! setter {
    ($sym:ident,$ty:ty,$kind:ident,$word:expr) => {
        /// # Safety
        /// Any path/name must be a readable NUL-terminated string. A nonzero size
        /// requires input memory readable for the declared size.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $sym(
            at: $ty,
            name: *const c_char,
            buf: *const c_void,
            size: usize,
            flags: i32,
        ) -> i32 {
            invoke(
                Operation::Set,
                Address::$kind,
                ($word)(at),
                name as usize,
                buf as usize,
                size,
                int_word(flags),
            ) as i32
        }
    };
}
macro_rules! lister {
    ($sym:ident,$ty:ty,$kind:ident,$word:expr) => {
        /// # Safety
        /// Any path must be a readable NUL-terminated string. A nonzero size
        /// requires a caller-owned output buffer writable for the declared size.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $sym(at: $ty, out: *mut c_char, size: usize) -> isize {
            invoke(
                Operation::List,
                Address::$kind,
                ($word)(at),
                out as usize,
                size,
                0,
                0,
            )
        }
    };
}
macro_rules! remover {
    ($sym:ident,$ty:ty,$kind:ident,$word:expr) => {
        /// # Safety
        /// Any path/name must be a readable NUL-terminated string.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $sym(at: $ty, name: *const c_char) -> i32 {
            invoke(
                Operation::Remove,
                Address::$kind,
                ($word)(at),
                name as usize,
                0,
                0,
                0,
            ) as i32
        }
    };
}
getter!(getxattr, *const c_char, Follow, |p| p as usize);
getter!(lgetxattr, *const c_char, NoFollow, |p| p as usize);
getter!(fgetxattr, i32, Fd, int_word);
setter!(setxattr, *const c_char, Follow, |p| p as usize);
setter!(lsetxattr, *const c_char, NoFollow, |p| p as usize);
setter!(fsetxattr, i32, Fd, int_word);
lister!(listxattr, *const c_char, Follow, |p| p as usize);
lister!(llistxattr, *const c_char, NoFollow, |p| p as usize);
lister!(flistxattr, i32, Fd, int_word);
remover!(removexattr, *const c_char, Follow, |p| p as usize);
remover!(lremovexattr, *const c_char, NoFollow, |p| p as usize);
remover!(fremovexattr, i32, Fd, int_word);

#[cfg(kani)]
#[path = "../../../verification/bounded/xattr.rs"]
mod bounded;
