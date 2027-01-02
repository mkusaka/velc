#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::{Room, head};
use core::ffi::c_char;
use velc_base::errno::{Frame, set_errno, set_framed};
use vstd::prelude::*;

#[cfg(kani)]
#[path = "../../../verification/bounded/confquery.rs"]
mod bounded;

#[repr(C)]
struct Limit {
    cur: u64,
    hard: u64,
}
unsafe extern "C" {
    fn getrlimit(resource: i32, out: *mut Limit) -> i32;
}
verus! {
const PATH:[u8;14]=*b"/bin:/usr/bin\0";
#[inline(always)]
pub open spec fn path_limit(k:i32)->Option<i64> {
 match k {
  0=>Some(8i64),1|2|3=>Some(255i64),4|5|14|15|16|17|18=>Some(4096i64),
  6|7|9|20=>Some(1i64),8=>Some(0i64),10|11|12|19=>Some(-1i64),13=>Some(64i64),_=>None
 }
}
#[inline(always)]
pub open spec fn path_result(k:i32)->i64 {
 match path_limit(k) { Some(value) => value, None => -1i64 }
}
fn path_value(k:i32)->(r:Option<i64>)
 ensures r==path_limit(k),
 opens_invariants none
{match k{
 0=>Some(8),1..=3=>Some(255),4|5|14..=18=>Some(4096),
 6|7|9|20=>Some(1),8=>Some(0),10|11|12|19=>Some(-1),13=>Some(64),_=>None
}}
#[inline(always)]
pub open spec fn conf_selector(k:i32)->Option<bool> {
 if k==0{Some(true)}else if k==1 || k==5 || 1116<=k<=1151{Some(false)}else{None}
}
#[inline(always)]
pub open spec fn conf_length(k:i32)->int {
 match conf_selector(k) { Some(true) => 14, Some(false) => 1, None => 0 }
}
#[allow(clippy::manual_range_contains)]
fn conf_kind(k:i32)->(r:Option<bool>)
 ensures r==conf_selector(k),
{if k==0{Some(true)}else if k==1 || k==5 || (1116<=k && k<=1151){Some(false)}else{None}}

fn conf_budget(path:bool,n:usize)->(r:(usize,usize))
 ensures r.0==(if path{14usize}else{1usize}),
         n==0 ==> r.1==0,
         n>0 ==> r.1<n && r.1<r.0 && (r.1+1==n || r.1+1==r.0)
{
 let size=if path{14usize}else{1usize};
 let copied=if n==0{0}else{(n-1).min(size-1)};
 (size,copied)
}
#[allow(clippy::manual_range_contains)]
fn page_size(raw:usize)->(p:i32)
 ensures p>0, p as int==if 1<=raw<=i32::MAX as usize{raw as int}else{4096int}
{if raw>0 && raw<=i32::MAX as usize{raw as i32}else{4096}}
fn table_limit(cur:u64)->(r:i32)
 ensures 0<=r, r as int==if cur<i32::MAX as u64{cur as int}else{i32::MAX as int}
{if cur<i32::MAX as u64{cur as i32}else{i32::MAX}}
/// The first `copied` bytes of the value and a zero.
fn answer(mut out:Room<'_,u8>,copied:usize)
 requires copied<out.all().len(),copied<14,
{
 let path=PATH;
 out.copy(head(&path,copied));
 out.set(copied,0);
}
#[inline(always)]
pub open spec fn path_frame(k: i32, before: Frame, after: Frame) -> bool {
    if path_limit(k).is_some() { after == before } else { Frame::wrote(before, after, 22) }
}

fn path_query(k: i32, Tracked(frame): Tracked<&mut Frame>) -> (r: i64)
    ensures r == path_result(k), path_frame(k, *old(frame), *final(frame)),
    opens_invariants none
{
    match path_value(k) {
        Some(r) => r,
        None => {
            set_framed(22, Tracked(frame));
            -1
        }
    }
}
// Pinned musl intentionally does not consult the path.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pathconf(_path: *const c_char, k: i32, Tracked(frame): Tracked<&mut Frame>) -> (r: i64)
    ensures r == path_result(k), path_frame(k, *old(frame), *final(frame)),
    opens_invariants none
{
    path_query(k, Tracked(frame))
}

// Pinned musl intentionally does not consult the file descriptor.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn fpathconf(_fd: i32, k: i32, Tracked(frame): Tracked<&mut Frame>) -> (r: i64)
    ensures r == path_result(k), path_frame(k, *old(frame), *final(frame)),
    opens_invariants none
{
    path_query(k, Tracked(frame))
}

/// # Safety
/// If the name is known and `len` is not zero, `out` is a live, writable range
/// of `min(len, full size with the final NUL)` bytes that does not wrap, is not
/// null and that only this call accesses. It need not be initialized. Otherwise
/// `out` is not used and may be null.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn confstr(k: i32, out: *mut u8, len: usize) -> (r: usize)
    requires
        len != 0 && conf_length(k) != 0 ==>
            caller::lendable(out, if len < conf_length(k) { len as int } else { conf_length(k) }),
    ensures r == conf_length(k),
{
    let Some(path) = conf_kind(k) else {
        set_errno(22);
        return 0;
    };
    let (total, copied) = conf_budget(path, len);
    if len != 0 {
        // SAFETY: the contract.
        answer(unsafe { Room::new(out, copied + 1) }, copied);
    }
    total
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn getpagesize() -> (r: i32)
    ensures r > 0,
{
    page_size(auxv::find(6).0)
}
}
#[unsafe(no_mangle)]
pub extern "C" fn getdtablesize() -> i32 {
    let mut r = Limit { cur: 0, hard: 0 };
    if unsafe { getrlimit(7, &raw mut r) } == 0 {
        table_limit(r.cur)
    } else {
        -1
    }
}

use velc_base::auxv;
use velc_base::caller;
