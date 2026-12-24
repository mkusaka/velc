#![allow(clippy::cmp_null)] // Verus uses the raw pointer comparison.
use super::{associate, compare, memcmp, memcpy, memmove, memset, Image, Span};
use core::ffi::{c_int, c_void};
use core::ptr::null_mut;
use vstd::prelude::*;

verus! {
#[inline(always)]
unsafe fn offset(c: &Span, value: c_int, reverse: bool) -> (i: usize)
    ensures i <= c.n, i < c.n ==> compare::hit(c, i as int, value as u8),
        !reverse ==> compare::absent(c, 0, i as int, value as u8),
        reverse && i == c.n ==> compare::absent(c, 0, c.n as int, value as u8),
        reverse && i < c.n ==> compare::absent(c, i + 1, c.n as int, value as u8),
{
    if reverse {
        unsafe { compare::last_byte(c, value as u8) }
    } else {
        unsafe { compare::first_byte(c, value as u8) }
    }
}

// Compute the wrapped address with the input pointer's provenance. No memory load.
#[inline(always)]
fn byte_position(p: *mut c_void, i: usize) -> (r: *mut c_void)
    ensures r as usize == (p as usize).wrapping_add(i),
        r@.provenance == p@.provenance
{
    p.with_addr((p as usize).wrapping_add(i))
}

#[inline(always)]
fn found(s: *const c_void, i: usize, n: usize) -> (r: *mut c_void)
    requires i <= n
    ensures i == n ==> r as usize == 0,
        i < n ==> r as usize == (s as usize).wrapping_add(i) && r@.provenance == s@.provenance,
{
    if i == n {
        null_mut()
    } else {
        byte_position(s as *mut c_void, i)
    }
}

/// # Safety
/// Bytes through the first occurrence or n, whichever comes first, are readable.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memchr(s: *const c_void, x: c_int, n: usize) -> (r: *mut c_void)
    ensures n==0 ==> r as usize==0,
            r as usize!=0 ==> r@.provenance==s@.provenance,
            r as usize!=0 && s as usize as int + n <= usize::MAX ==>
              (s as usize as int) <= (r as usize as int) < (s as usize as int) + n,
{
    let c = unsafe { associate(null_mut(), s as *const u8, n) };
    let i = unsafe { offset(&c, x, false) };
    let r = found(s, i, n);
    proof {
        assert(c.s() == s as usize as int);
        assert(compare::absent(&c, 0, i as int, x as u8));
        assert(i < n ==> compare::hit(&c, i as int, x as u8));
    }
    r
}

/// # Safety
/// The n-byte span starting at s must be readable.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__memrchr"))]
pub unsafe extern "C" fn memrchr(s: *const c_void, x: c_int, n: usize) -> (r: *mut c_void)
    ensures n==0 ==> r as usize==0,
            r as usize!=0 ==> r@.provenance==s@.provenance,
            r as usize!=0 && s as usize as int + n <= usize::MAX ==>
              (s as usize as int) <= (r as usize as int) < (s as usize as int) + n,
{
    let c = unsafe { associate(null_mut(), s as *const u8, n) };
    let i = unsafe { offset(&c, x, true) };
    let r = found(s, i, n);
    proof {
        assert(c.s() == s as usize as int);
        assert(i == n ==> compare::absent(&c, 0, n as int, x as u8));
        assert(i < n ==> compare::hit(&c, i as int, x as u8)
                       && compare::absent(&c, i + 1, n as int, x as u8));
    }
    r
}

// Keep the sizable mover out of the search body while threading its exact model.
// Only the three ordinary arguments remain in the native call.
#[inline(never)]
unsafe fn transfer_prefix(d: *mut u8, s: *const u8, n: usize, Ghost(before): Ghost<Image>)
    -> (after: Ghost<Image>)
    ensures after@ == super::transfer::moved(before,d as usize as int,s as usize as int,0,n as int)
{
    let mut view = Span { dst: d, src: s, n, mem: Ghost(before) };
    unsafe { super::transfer::move_bytes(&mut view); }
    view.mem
}

// Use one call image for both the pre-copy search and the prefix transfer.
// A second independently modeled memcpy call would not establish this relation.
#[inline(always)]
unsafe fn copy_through(c:&mut Span,x:c_int)->(r:*mut c_void)
    ensures final(c).same(*old(c)),
        exists |i:int| 0<=i<=old(c).n &&
            #[trigger] compare::absent(old(c),0,i,x as u8) &&
            (i<old(c).n ==> compare::hit(old(c),i,x as u8)) &&
            {let count=if i<old(c).n{i+1}else{i};
             final(c).mem@==super::transfer::moved(old(c).mem@,old(c).d(),old(c).s(),0,count) &&
             (if i<old(c).n {r as usize==(old(c).dst as usize).wrapping_add(count as usize) &&
                          r@.provenance==old(c).dst@.provenance} else {r as usize==0})},
        old(c).n==0 ==> r as usize==0,
        r as usize!=0 ==> r@.provenance==old(c).dst@.provenance,
        r as usize!=0 && old(c).d() + old(c).n <=usize::MAX ==>
            old(c).d() < (r as usize as int) <= old(c).d()+old(c).n,
{
    let n=c.n;let i=unsafe{offset(c,x,false)};
    let count=if i<n{i+1}else{n};
    proof{
        assert(compare::absent(old(c),0,i as int,x as u8));
        assert(i<n ==> compare::hit(old(c),i as int,x as u8));
    }
    let _out=unsafe{transfer_prefix(c.dst,c.src,count,Ghost(c.mem@))};
    proof { c.mem= _out; }
    if i<n{
        byte_position(c.dst as *mut c_void,count)
    }else{null_mut()}
}

/// # Safety
/// Source and destination are disjoint and readable/writable through the
/// first matching byte or n, whichever comes first.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memccpy(d:*mut c_void,s:*const c_void,x:c_int,n:usize)->(r:*mut c_void)
    ensures n==0 ==> r as usize==0,
        r as usize!=0 ==> r@.provenance==d@.provenance,
        r as usize!=0 && d as usize as int+n<=usize::MAX ==> (d as usize as int) < (r as usize as int) <= (d as usize as int)+n,
{
    let mut c=unsafe{associate(d as *mut u8,s as *const u8,n)};
    unsafe{copy_through(&mut c,x)}
}

/// # Safety
/// As for memcpy, including its disjointness requirement.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mempcpy(d: *mut c_void, s: *const c_void, n: usize) -> (r: *mut c_void)
    ensures r as usize == (d as usize).wrapping_add(n), r@.provenance == d@.provenance,
{
    unsafe {
        memcpy(d, s, n);
    }
    byte_position(d, n)
}

/// # Safety
/// As for memcmp. Return the exact first unsigned byte difference.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn bcmp(a: *const c_void, b: *const c_void, n: usize) -> (r: c_int)
    ensures -255 <= r <= 255, (n == 0 || a == b) ==> r == 0,
{
    unsafe { memcmp(a, b, n) }
}

/// # Safety
/// Source precedes destination in this API; the spans may overlap.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn bcopy(s: *const c_void, d: *mut c_void, n: usize) {
    unsafe {
        memmove(d, s, n);
    }
}

/// # Safety
/// Destination is writable for n bytes.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn bzero(d: *mut c_void, n: usize) {
    unsafe {
        memset(d, 0, n);
    }
}

// No assertion about the compiler is inserted into the memory model here.
// This opaque side effect is the compiler-level erasure boundary.
#[verifier::external_body]
#[inline(always)]
unsafe fn store_barrier(d: *mut c_void) {
    unsafe {
        core::arch::asm!("/* {p} */", p = in(reg) d, options(nostack, preserves_flags));
    }
}

/// # Safety
/// Destination is writable for n bytes. This clears that exact region;
/// it does not address copies of the data held elsewhere.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn explicit_bzero(d: *mut c_void, n: usize) {
    unsafe {
        memset(d, 0, n);
        store_barrier(d);
    }
}
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __memrchr",
    ".weak memrchr",
    ".set memrchr, __memrchr"
);
