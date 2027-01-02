#![allow(clippy::cmp_null)] // Verus uses the raw pointer comparison.
use super::{compare, lent, memcmp, memcpy, memmove, memset, Memory, Span};
use core::ffi::{c_int, c_void};
use core::ptr::null_mut;
use vstd::prelude::*;

verus! {
#[inline(always)]
unsafe fn offset(c: &Span, value: c_int, reverse: bool) -> (i: usize)
    requires reverse ==> c.reads(c.s()), !reverse ==> compare::searches(c, value as u8)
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

/// The address of the first or of the last byte x is that of index i, or it is null and i is n.
spec fn answer(c: &Span, x: u8, reverse: bool, i: usize, r: *mut c_void) -> bool {
    &&& i <= c.n && (i < c.n ==> compare::hit(c, i as int, x))
    &&& r as usize == if i < c.n { (c.src as usize).wrapping_add(i) } else { 0 }
    &&& !reverse || i == c.n ==> compare::absent(c, 0, i as int, x)
    &&& reverse && i < c.n ==> compare::absent(c, i + 1, c.n as int, x)
}

/// The address of the first or of the last such byte, or null.
#[inline(always)]
unsafe fn searching(c: &Span, x: c_int, reverse: bool) -> (r: *mut c_void)
    requires reverse ==> c.reads(c.s()), !reverse ==> compare::searches(c, x as u8)
    ensures r as usize != 0 ==> r@.provenance == c.src@.provenance,
        exists |i: usize| #[trigger] answer(c, x as u8, reverse, i, r),
        r as usize != 0 && c.s() + c.n <= usize::MAX ==> c.s() <= (r as usize as int) < c.s() + c.n,
{
    let i = unsafe { offset(c, x, reverse) };
    let r = found(c.src as *const c_void, i, c.n);
    proof { assert(answer(c, x as u8, reverse, i, r)); }
    r
}

// Keep the sizable mover out of the search body while threading its exact model.
// Only the three ordinary arguments remain in the native call.
#[inline(never)]
unsafe fn transfer_prefix(d: *mut u8, s: *const u8, n: usize, Tracked(mem): Tracked<Memory>)
    -> (after: Tracked<Memory>)
    requires (Span { dst: d, src: s, n, mem: Tracked(mem) }).copies()
    ensures after@.image() == super::transfer::moved(mem.image(),d as usize as int,s as usize as int,0,n as int)
{
    let mut view = Span { dst: d, src: s, n, mem: Tracked(mem) };
    unsafe { super::transfer::move_bytes(&mut view); }
    view.mem
}

/// What memccpy needs: both ranges up to the first such byte.
spec fn copies_through(c: Span, x: u8) -> bool {
    &&& compare::searches(&c, x)
    &&& forall |i: int| #[trigger] compare::sought(&c, i, x) ==>
        c.d() + i < usize::MAX && (c.mem@.writable())(c.d() + i)
}

#[allow(dead_code)] // The memory is erased.
struct Through {
    end: *mut c_void,
    mem: Tracked<Memory>,
}

// Use one right for both the search and the prefix transfer. A second one for memcpy
// would not establish this relation.
#[inline(always)]
unsafe fn copy_through(c: Span, x: c_int) -> (r: Through)
    requires copies_through(c, x as u8)
    ensures
        exists |i: int| 0 <= i <= c.n &&
            #[trigger] compare::absent(&c, 0, i, x as u8) &&
            (i < c.n ==> compare::hit(&c, i, x as u8)) && {
                let count = if i < c.n { i + 1 } else { i };
                r.mem@.image() == super::transfer::moved(c.image(), c.d(), c.s(), 0, count) &&
                if i < c.n { r.end as usize == (c.dst as usize).wrapping_add(count as usize) } else { r.end as usize == 0 }
            },
        r.end as usize != 0 ==> r.end@.provenance == c.dst@.provenance,
        r.end as usize != 0 && c.d() + c.n <= usize::MAX ==> c.d() < (r.end as usize as int) <= c.d() + c.n,
{
    let n = c.n;
    let i = unsafe { offset(&c, x, false) };
    let count = if i < n { i + 1 } else { n };
    let (dst, src, mem) = (c.dst, c.src, c.mem);
    proof {
        assert(compare::absent(&c, 0, i as int, x as u8));
        assert(i < n ==> compare::hit(&c, i as int, x as u8));
        assert forall |k: int| 0 <= k < count implies #[trigger] compare::sought(&c, k, x as u8) by {}
        if count > 0 { assert(compare::sought(&c, count - 1, x as u8)); }
        assert forall |a: int| c.s() <= a < c.s() + count implies #[trigger] (mem@.readable())(a) by {
            assert(compare::sought(&c, a - c.s(), x as u8));
        }
        assert forall |a: int| c.d() <= a < c.d() + count implies #[trigger] (mem@.writable())(a) by {
            assert(compare::sought(&c, a - c.d(), x as u8));
        }
    }
    let mem = unsafe { transfer_prefix(dst, src, count, mem) };
    let end = if i < n { byte_position(dst as *mut c_void, count) } else { null_mut() };
    Through { end, mem }
}

/// # Safety
/// Bytes through the first occurrence or n, whichever comes first, are readable, and
/// nobody changes them during the call.
#[allow(improper_ctypes_definitions)] // The right to the prefix is erased.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn memchr(s: *const c_void, x: c_int, n: usize, Tracked(mem): Tracked<Memory>) -> (r: *mut c_void)
    requires compare::searches(&Span { dst: s as *mut u8, src: s as *const u8, n, mem: Tracked(mem) }, x as u8),
    ensures
        r@.addr != 0 ==> r@.provenance == s@.provenance,
        exists |i: usize| #[trigger] answer(&Span { dst: s as *mut u8, src: s as *const u8, n, mem: Tracked(mem) }, x as u8, false, i, r),
{
    let span = Span { dst: s as *mut u8, src: s as *const u8, n, mem: Tracked(mem) };
    unsafe { searching(&span, x, false) }
}

/// # Safety
/// The n-byte span starting at s must be readable, and nobody changes it during the call.
#[allow(improper_ctypes_definitions)] // The right to the span is erased.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__memrchr"))]
unsafe extern "C" fn memrchr(s: *const c_void, x: c_int, n: usize, Tracked(mem): Tracked<Memory>) -> (r: *mut c_void)
    requires (Span { dst: null_mut(), src: s as *const u8, n, mem: Tracked(mem) }).reads(s@.addr as int),
    ensures r@.addr != 0 ==> r@.provenance == s@.provenance,
        exists |i: usize| #[trigger] answer(&Span { dst: null_mut(), src: s as *const u8, n, mem: Tracked(mem) },
            x as u8, true, i, r),
{
    let span = Span { dst: null_mut(), src: s as *const u8, n, mem: Tracked(mem) };
    unsafe { searching(&span, x, true) }
}
}

/// # Safety
/// Source and destination are disjoint and readable/writable through the
/// first matching byte or n, whichever comes first.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memccpy(
    d: *mut c_void,
    s: *const c_void,
    x: c_int,
    n: usize,
) -> *mut c_void {
    unsafe { copy_through(lent(d.cast(), s.cast(), n), x).end }
}

/// # Safety
/// As for memcpy, including its disjointness requirement.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mempcpy(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void {
    unsafe { memcpy(d, s, n) };
    byte_position(d, n)
}

/// # Safety
/// As for memcmp. Return the exact first unsigned byte difference.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn bcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int {
    unsafe { memcmp(a, b, n) }
}

/// # Safety
/// Source precedes destination in this API; the spans may overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn bcopy(s: *const c_void, d: *mut c_void, n: usize) {
    unsafe { memmove(d, s, n) };
}

/// # Safety
/// Destination is writable for n bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn bzero(d: *mut c_void, n: usize) {
    unsafe { memset(d, 0, n) };
}

/// # Safety
/// Destination is writable for n bytes. This clears that exact region;
/// it does not address copies of the data held elsewhere.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn explicit_bzero(d: *mut c_void, n: usize) {
    unsafe {
        memset(d, 0, n);
        // The compiler has to keep the stores for an instruction that it cannot read.
        core::arch::asm!("/* {p} */", p = in(reg) d, options(nostack, preserves_flags));
    }
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __memrchr",
    ".weak memrchr",
    ".set memrchr, __memrchr"
);
