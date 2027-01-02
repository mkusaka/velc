#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::Room;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{ffi::c_char, ptr};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::caller;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write},
};
include!("signals.rs");
use velc_base::translate;
velc_base::untranslated!();
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn getenv(n: *const c_char) -> *mut c_char;
    fn ttyname_r(f: i32, out: *mut c_char, n: usize) -> i32;
}
verus! {
#[allow(clippy::manual_range_contains)]
fn index(n:i32)->(i:usize)
 ensures i<=64,i==if 1<=n<=64{n as usize}else{0usize}
{if n>0 && n<=64{n as usize}else{0}}
fn cap(n:i32)->(r:i32)
 ensures r==if n<0{-1i32}else if n>3{3i32}else{n}
{if n<0{-1}else if n>3{3}else{n}}
/// The first loads, as many as the array of the caller has.
#[inline(always)]
fn give(out:&mut Room<'_,f64>,loads:&[f64;3])
 requires old(out).all().len()<=3
 ensures final(out).all().len()==old(out).all().len(),
  forall|j:int| 0<=j<old(out).all().len() ==> #[trigger] final(out).all()[j]==MemContents::Init(loads[j])
{
 let n=out.len();
 let mut i=0;
 while i<n
  invariant i<=n<=3,out.all().len()==n==old(out).all().len(),
   forall|j:int| 0<=j<i ==> #[trigger] out.all()[j]==MemContents::Init(loads[j])
  decreases n-i
 {
  out.set(i,loads[i]);
  i+=1;
 }
}
const CTERMID_BYTES: [u8;9] = [47,100,101,118,47,116,116,121,0];
#[inline(always)]
fn ctermid_bytes()->(p:[u8;9])
    ensures p@ == seq![47u8,100,101,118,47,116,116,121,0],
            forall |i:int| 0<=i<8 ==> #[trigger] p@[i]!=0
{ CTERMID_BYTES }

#[allow(unused_braces)] // The static's ensures clause requires a block.
exec static CTERMID_PATH: [u8; 9]
    ensures CTERMID_PATH@ == seq![47u8,100,101,118,47,116,116,121,0],
{ CTERMID_BYTES }

#[inline(always)]
pub closed spec fn path_at(r: *mut c_char, cells: caller::Cells<u8>) -> bool {
    &&& caller::holds(cells, r as *mut u8, 9)
    &&& caller::valued(cells, 9)
    &&& caller::content(cells, 9) == seq![47u8,100,101,118,47,116,116,121,0]
}

/// # Safety
/// A non-null out supplies at least 9 exclusive writable bytes. A null
/// out returns read-only static storage, despite the historical char * ABI.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ctermid(out: *mut c_char,
    Tracked(slot): Tracked<&mut Option<PointsTo<[u8; 9]>>>,
) -> (r: *mut c_char)
    requires out@.addr != 0 ==> *old(slot) is Some && old(slot)->0.ptr() == out as *mut [u8; 9],
    ensures if out@.addr == 0 {
        &&& *final(slot) == *old(slot) && r@.addr != 0
        &&& exists|cells: &caller::Cells<u8>| #[trigger] path_at(r, *cells)
    } else {
        &&& r == out && *final(slot) is Some && final(slot)->0.ptr() == out as *mut [u8; 9]
        &&& final(slot)->0.is_init()
        &&& final(slot)->0.value()@ == seq![47u8,100,101,118,47,116,116,121,0]
    },
{
    if out.addr() == 0 {
        let path = &CTERMID_PATH;
        let (p, Tracked(cells)) = caller::cells_of(path);
        proof {
            assert(caller::content(*cells, 9) =~= path@);
            assert(path_at(p as *mut c_char, *cells));
        }
        p as *mut c_char
    } else {
        ptr_mut_write(out as *mut [u8; 9], Tracked(slot.tracked_borrow_mut()), ctermid_bytes());
        out
    }
}
}
const _: () = assert!(size_of::<Tracked<&mut Option<PointsTo<[u8; 9]>>>>() == 0);
static mut TTY: [c_char; 32] = [0; 32];
#[unsafe(no_mangle)]
pub extern "C" fn ttyname(fd: i32) -> *mut c_char {
    let p = (&raw mut TTY).cast::<c_char>();
    let r = unsafe { ttyname_r(fd, p, 32) };
    if r != 0 {
        unsafe { __errno_location().write(r) };
        ptr::null_mut()
    } else {
        p
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn getlogin() -> *mut c_char {
    // Kani does not read C string literals.
    static NAME: [u8; 8] = *b"LOGNAME\0";
    unsafe { getenv(NAME.as_ptr().cast()) }
}
#[unsafe(no_mangle)]
pub extern "C" fn strsignal(n: i32) -> *mut c_char {
    let text = SIGNALS[index(n)];
    // SAFETY: without a locale object the one of the thread counts.
    unsafe { translate::translated(text, translate::LC_MESSAGES, ptr::null()).cast_mut() }
}
/// # Safety
/// For a positive request, out points to min(request,3) writable doubles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getloadavg(out: *mut f64, n: i32) -> i32 {
    let r = cap(n);
    if r <= 0 {
        return r;
    }
    // Linux x86-64 sysinfo is 112 bytes; loads is three unsigned longs at offset 8.
    let mut info = [0u64; 14];
    let mut rc = 99i64;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")rc,in("rdi")info.as_mut_ptr(),lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            rc = crate::arch::syscall(
                crate::arch::Word::word(rc),
                crate::arch::Word::word(info.as_mut_ptr()),
                0,
                0,
                0,
                0,
                0,
            ) as _;
        }
    }
    if rc != 0 {
        unsafe { __errno_location().write(-rc as i32) };
        return -1;
    }
    let loads = [info[1], info[2], info[3]].map(|load| load as f64 / 65536.0);
    // SAFETY: the contract.
    give(&mut unsafe { Room::new(out, r as usize) }, &loads);
    r
}

#[cfg(kani)]
#[path = "../../../verification/bounded/makeshim.rs"]
mod bounded;
