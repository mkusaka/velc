//! One atomic word for proofs, with the memory orders the code really uses.
//!
//! vstd has only sequentially consistent atomics. The operations here say less:
//! a read-modify-write that succeeds acts on the latest value of its word,
//! because all of them are in the one modification order of that word. A load
//! and a failed exchange say nothing, because their value may be old. An
//! invariant may therefore speak about a single word only, or has to argue the
//! orders itself. Nothing is claimed about other memory; that a critical
//! section is seen by the next owner is the acquire and release pair, which is
//! trusted.
#![allow(dead_code)]
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use vstd::prelude::*;

macro_rules! word {
    ($module:ident, $atomic:ident, $value:ident) => {
        pub(crate) mod $module {
            use super::*;
            verus! {

            pub uninterp spec fn id(a: &$atomic) -> int;

            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn exchange(a: &$atomic, from: $value, to: $value, order: Ordering, Tracked(p): Tracked<&mut Permission>)
                -> (r: Result<$value, $value>)
                requires old(p).id() == id(a),
                ensures
                    final(p).id() == old(p).id(),
                    r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int),
                    r is Err ==> *final(p) == *old(p) && r->Err_0 != from,
                opens_invariants none
                no_unwind
            {
                a.compare_exchange(from, to, order, Ordering::Relaxed)
            }

            /// This one may fail without a reason.
            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn exchange_weak(a: &$atomic, from: $value, to: $value, order: Ordering, Tracked(p): Tracked<&mut Permission>)
                -> (r: Result<$value, $value>)
                requires old(p).id() == id(a),
                ensures
                    final(p).id() == old(p).id(),
                    r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int),
                    r is Err ==> *final(p) == *old(p),
                opens_invariants none
                no_unwind
            {
                a.compare_exchange_weak(from, to, order, Ordering::Relaxed)
            }

            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn swap(a: &$atomic, new: $value, order: Ordering, Tracked(p): Tracked<&mut Permission>) -> (r: $value)
                requires old(p).id() == id(a),
                ensures final(p).id() == old(p).id(), r == old(p).value(), changed(*old(p), *final(p), new as int),
                opens_invariants none
                no_unwind
            {
                a.swap(new, order)
            }

            /// The owner of a lock gives it back. No other thread writes to
            /// the word of an owned lock without a mark, so this is the next
            /// write after the one that took it.
            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn store(a: &$atomic, new: $value, order: Ordering, Tracked(p): Tracked<&mut Permission>)
                requires old(p).id() == id(a), order != Ordering::Acquire, order != Ordering::AcqRel,
                ensures final(p).id() == old(p).id(), changed(*old(p), *final(p), new as int),
                opens_invariants none
                no_unwind
            {
                a.store(new, order)
            }

            /// Any value that the word had.
            #[inline(always)]
            pub fn glance(a: &$atomic) -> $value
                no_unwind
            {
                a.load(Ordering::Relaxed)
            }

            /// The same, as evidence for one value that only releases write.
            /// This load is an acquire, so if it finds that value, the write
            /// comes before the load in every order of events.
            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn recalled(a: &$atomic, _released: Ghost<$value>, Tracked(p): Tracked<&Permission>) -> (r: $value)
                requires p.id() == id(a),
                ensures r == _released@ ==> p.past().contains(r as int),
                opens_invariants none
                no_unwind
            {
                a.load(Ordering::Acquire)
            }

            /// The same, and what was written before that value is visible.
            #[inline(always)]
            pub fn observe(a: &$atomic) -> $value
                no_unwind
            {
                a.load(Ordering::Acquire)
            }

            }
        }
    };
}
word!(signed, AtomicI32, i32);
word!(unsigned, AtomicU32, u32);

verus! {

/// The right to change one word.
#[verifier::external_body]
pub tracked struct Permission { no_copy: NoCopy }

impl Permission {
    pub uninterp spec fn id(self) -> int;
    pub uninterp spec fn value(self) -> int;
    /// All values that the word had, with the present one.
    pub uninterp spec fn past(self) -> Set<int>;
}

/// All values that were written to the word, in their order.
pub uninterp spec fn log(p: Permission) -> Seq<int>;

pub open spec fn changed(a: Permission, b: Permission, new: int) -> bool {
    b.value() == new && b.past() == a.past().insert(new) && log(b) == log(a).push(new)
}

}
