//! The functions of the C caller.
use super::tree::{Cell, N};
use core::ffi::{c_int, c_void};
use vstd::{prelude::*, raw_ptr::PointsTo};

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

    /// The function may be called with this key: the program says so of the key that it
    /// looks for, and of each in the tree that it gives with the function.
    pub uninterp spec fn takes(self, key: Key) -> bool;

    pub open spec fn takes_all(self, items: Seq<(N, Key)>) -> bool {
        forall|i: int| 0 <= i < items.len() ==> self.takes((#[trigger] items[i]).1)
    }

    /// Calls it for the key that is looked for and that of node `x`, which is still in
    /// the tree.
    #[verifier::external_body]
    #[inline(always)]
    pub fn compare(self, a: Key, b: Key, Ghost(x): Ghost<N>, Tracked(cell): Tracked<&Cell>) -> (r: i32)
        requires self.takes(a), self.takes(b), cell.valid(x), cell.key.value() == b,
        ensures self.total() ==> (r > 0 <==> self.rank(a) > self.rank(b)) && (r == 0 <==> self.rank(a) == self.rank(b)),
    {
        // SAFETY: the function takes both keys, and the second is there as long as its node.
        unsafe { (self.0)(a.cast(), b.cast()) }
    }
}

/// The function of the caller that sees the nodes.
#[repr(transparent)]
#[verifier::external_body]
pub struct Calls(pub Visit);

impl Calls {
    /// Shows it a node of the tree, of which it may read the key.
    #[verifier::external_body]
    #[inline(always)]
    pub fn visit(self, x: N, when: i32, depth: i32, Tracked(cell): Tracked<&Cell>)
        requires cell.valid(x), 0 <= when <= 3, 0 <= depth <= 96,
    {
        // SAFETY: this is a node with a key, and the function takes every such node.
        unsafe { (self.0)(x.cast_const().cast(), when, depth) }
    }
}

/// The function of the caller that gets the keys at the end.
#[repr(transparent)]
#[verifier::external_body]
pub struct Heir(pub Option<Reclaim>);

impl Heir {
    /// As for `Order`.
    pub uninterp spec fn takes(self, key: Key) -> bool;

    pub open spec fn takes_all(self, items: Seq<(N, Key)>) -> bool {
        forall|i: int| 0 <= i < items.len() ==> self.takes((#[trigger] items[i]).1)
    }

    /// Gives it the key of a node that is in no tree any more. `word` is the place of the
    /// key in that node, and has no value afterwards: nobody can take the key from there and
    /// give it a second time.
    #[verifier::external_body]
    #[inline(always)]
    pub fn take(self, key: Key, Tracked(word): Tracked<&mut PointsTo<Key>>)
        requires self.takes(key), old(word).is_init(), old(word).value() == key,
        ensures final(word).ptr() == old(word).ptr(), final(word).is_uninit(),
    {
        if let Some(f) = self.0 {
            // SAFETY: the function takes this key, and gets it once.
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
