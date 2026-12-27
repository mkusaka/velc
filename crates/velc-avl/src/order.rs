//! The functions of the C caller.
use super::tree::N;
use core::ffi::{c_int, c_void};
use vstd::prelude::*;

/// A key of the program, of which this unit never reads anything.
pub type Key = *const u8;
pub type Cmp = unsafe extern "C" fn(*const c_void, *const c_void) -> c_int;
pub type Visit = unsafe extern "C" fn(*const c_void, c_int, c_int);
pub type Reclaim = unsafe extern "C" fn(*mut c_void);

verus! {

/// The comparison of the caller.
#[repr(transparent)]
#[verifier::external_body]
pub struct Order(pub Cmp);

impl Order {
    /// The comparison orders all keys that are used with it. C asks for that, but the
    /// memory of a tree does not depend on it.
    pub uninterp spec fn total(self) -> bool;

    /// The place of a key in this order.
    pub uninterp spec fn rank(self, key: Key) -> int;

    /// Calls it for the key that is looked for and one of the tree.
    #[verifier::external_body]
    #[inline(always)]
    pub fn compare(self, a: Key, b: Key) -> (r: i32)
        ensures self.total() ==> (r > 0 <==> self.rank(a) > self.rank(b)) && (r == 0 <==> self.rank(a) == self.rank(b)),
    {
        // SAFETY: the caller of the C entry gave a function that takes its keys.
        unsafe { (self.0)(a.cast(), b.cast()) }
    }
}

/// The function of the caller that sees the nodes.
#[repr(transparent)]
#[verifier::external_body]
pub struct Calls(pub Visit);

impl Calls {
    /// Shows it a node, of which it may read the key.
    #[verifier::external_body]
    #[inline(always)]
    pub fn visit(self, x: N, when: i32, depth: i32) {
        // SAFETY: the caller of twalk gave a function that takes a node of the tree.
        unsafe { (self.0)(x.cast_const().cast(), when, depth) }
    }
}

/// The function of the caller that gets the keys at the end.
#[repr(transparent)]
#[verifier::external_body]
pub struct Heir(pub Option<Reclaim>);

impl Heir {
    #[verifier::external_body]
    #[inline(always)]
    pub fn take(self, key: Key) {
        if let Some(f) = self.0 {
            // SAFETY: the caller of tdestroy gave a function that takes its keys.
            unsafe { f(key.cast_mut().cast()) }
        }
    }
}

}
impl Clone for Order {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}
impl Copy for Order {}
impl Clone for Calls {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}
impl Copy for Calls {}
impl Clone for Heir {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}
impl Copy for Heir {}
