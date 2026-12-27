//! `errno` for a unit that does not define it.
#![allow(dead_code)]
#[allow(clippy::duplicate_mod)] // Macros only, for each file that needs them.
#[macro_use]
#[path = "lib.rs"]
mod contracts;
#[allow(clippy::duplicate_mod)] // Another module of the unit may name the same words.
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

/// The place of `errno`, for a function that uses it more than once. Every call of C may
/// change the value. The pointer keeps this type on the thread.
#[repr(transparent)]
pub(crate) struct Errno(*mut i32);

impl Errno {
    #[verifier::type_invariant]
    spec fn wf(self) -> bool {
        own_errno(self.0)
    }

    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self(__errno_location())
    }

    #[inline(always)]
    pub(crate) fn get(&self) -> i32 {
        proof { use_type_invariant(self); }
        load(self.0)
    }

    #[inline(always)]
    pub(crate) fn set(&mut self, code: i32) {
        proof { use_type_invariant(&*self); }
        store(self.0, code)
    }
}

}
