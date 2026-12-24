//! Wide case comparison reuses the production Unicode case mapping.
use core::ffi::c_void;
use vstd::prelude::*;

verus! {
fn fold_delta(l:u32,r:u32)->(d:i32)
    ensures d==l.wrapping_sub(r) as i32,
{
    l.wrapping_sub(r) as i32
}

fn match_step(a:i32,b:i32,x:u32,y:u32,remaining:usize)->(r:Option<i32>)
    requires remaining>0,
    ensures r.is_some()==(remaining==1||a==0||b==0||x!=y),
        r.is_some() ==> r.unwrap()==x.wrapping_sub(y) as i32,
    {
        if remaining==1||a==0||b==0||x!=y {Some(fold_delta(x,y))}
        else {None}
    }

fn more_same(a:i32,b:i32,remaining:usize)->(r:bool)
    ensures r==(a==b&&a!=0&&remaining>1),
{a==b&&a!=0&&remaining>1}
}

fn casecmp(mut a: *const i32, mut b: *const i32, mut n: usize) -> i32 {
    while n != 0 {
        // C wide-string validity and alignment are caller preconditions.
        let (x, y) = unsafe { (a.read(), b.read()) };
        if !more_same(x, y, n) {
            if x == y {
                return 0;
            }
            let l = super::towlower(x as u32);
            let r = super::towlower(y as u32);
            if let Some(v) = match_step(x, y, l, r, n) {
                return v;
            }
        }
        n -= 1;
        // Remaining nonzero is established by both step-admission routes.
        a = unsafe { a.add(1) };
        b = unsafe { b.add(1) };
    }
    0
}

/// # Safety
/// Both inputs are readable through the earlier of n or the first NUL,
/// including the NUL when reached. n == 0 entails no pointer access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wcsncasecmp(a: *const i32, b: *const i32, n: usize) -> i32 {
    casecmp(a, b, n)
}

/// # Safety
/// Both inputs are NUL terminated and readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wcscasecmp(a: *const i32, b: *const i32) -> i32 {
    casecmp(a, b, usize::MAX)
}

/// # Safety
/// As wcsncasecmp, with a valid explicit locale handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wcsncasecmp_l(
    a: *const i32,
    b: *const i32,
    n: usize,
    _locale: *mut c_void,
) -> i32 {
    casecmp(a, b, n)
}

/// # Safety
/// As wcscasecmp, with a valid explicit locale handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wcscasecmp_l(a: *const i32, b: *const i32, _locale: *mut c_void) -> i32 {
    casecmp(a, b, usize::MAX)
}
