//! `errno` for a unit that does not define it.
#![allow(dead_code)]
#[allow(clippy::duplicate_mod)] // Macros only, for each file that needs them.
#[macro_use]
#[path = "lib.rs"]
mod contracts;
#[path = "words.rs"]
mod words;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use words::own_errno;

linked! { __errno_location }

verus! {

#[verifier::external_body]
#[inline(always)]
fn load(at: *mut i32) -> i32
    requires own_errno(at),
{
    // SAFETY: the precondition.
    unsafe { at.read() }
}

#[verifier::external_body]
#[inline(always)]
fn store(at: *mut i32, code: i32)
    requires own_errno(at),
{
    // SAFETY: the precondition.
    unsafe { at.write(code) }
}

#[inline(always)]
pub(crate) fn errno() -> i32 {
    load(__errno_location())
}

#[inline(always)]
pub(crate) fn set_errno(code: i32) {
    store(__errno_location(), code)
}

}
