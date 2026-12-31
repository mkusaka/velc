//! One atomic word for proofs, with the memory orders the code really uses.
//!
//! vstd has only sequentially consistent atomics. The operations here say less:
//! a read-modify-write that succeeds acts on the latest value of its word,
//! because all of them are in the one modification order of that word. A load
//! and a failed exchange say nothing, because their value may be old. There is no plain
//! store: its place in that order is known only to a thread that has seen the last write
//! (`write` in `seen.rs`).
//!
//! A proof about more than one word takes for granted that the operations on all of them
//! can be put in one order. A read-modify-write or a load that does not acquire, and
//! after it in the same thread a write to another of these words that does not release,
//! may be seen the other way around: with relaxed swaps, x=1; y=2 beside y=1; x=2 may
//! leave both words 1. The operations here do not know what the thread did before, so
//! they do not refuse this; those of `seen.rs` do, and all proofs with several words use
//! them: the mutex, the barrier, the condition and the count of `vm.rs`. Who ties words
//! together with the operations here has to exclude that pair: `docs/weak-memory.md`.
//!
//! Swap and successful CAS can attach a staged right to a release write.
//! An acquire receives a receipt for the write it reads, and a separate
//! receipt for its RMW suffix (`view.rs`). Neither orders different words.
#![allow(dead_code)]
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use vstd::prelude::*;

macro_rules! word {
    ($module:ident, $atomic:ident, $value:ident; $resource:ty $(, $param:ident)? $(, #[$transfer_attr:meta])?) => {
        pub mod $module {
            use super::*;
            #[allow(unused_imports)]
            use super::super::view::Transfer;
            #[cfg(verus_keep_ghost)]
            #[allow(unused_imports)]
            use super::super::view::{ReleaseRead, recalls_at, transferred};
            verus! {

            #[inline(always)]
            pub uninterp spec fn id(a: &$atomic) -> int;

            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn exchange $(<$param>)?(a: &$atomic, from: $value, to: $value, order: Ordering, Tracked(p): Tracked<&mut Permission>,
                $(#[$transfer_attr])? Tracked(transfer): Tracked<&mut Transfer<$resource>>) -> (r: Result<$value, $value>)
                requires old(p).id() == id(a),
                ensures
                    final(p).id() == old(p).id(),
                    r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int) && noted(*old(p), *final(p), order),
                    r is Err ==> *final(p) == *old(p) && r->Err_0 != from,
                    r is Ok ==> transferred(*old(transfer), *final(transfer), *old(p), *final(p), order),
                    r is Err ==> *final(transfer) == *old(transfer),
                opens_invariants none
                no_unwind
            {
                a.compare_exchange(from, to, order, Ordering::Relaxed)
            }

            /// This one may fail without a reason.
            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn exchange_weak(a: &$atomic, from: $value, to: $value, order: Ordering, Tracked(p): Tracked<&mut Permission>,
                #[cfg(verus_keep_ghost)] Tracked(transfer): Tracked<&mut Transfer<super::super::Storage>>) -> (r: Result<$value, $value>)
                requires old(p).id() == id(a),
                ensures
                    final(p).id() == old(p).id(),
                    r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int) && noted(*old(p), *final(p), order),
                    r is Err ==> *final(p) == *old(p),
                    r is Ok ==> transferred(*old(transfer), *final(transfer), *old(p), *final(p), order),
                    r is Err ==> *final(transfer) == *old(transfer),
                opens_invariants none
                no_unwind
            {
                a.compare_exchange_weak(from, to, order, Ordering::Relaxed)
            }

            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn swap $(<$param>)?(a: &$atomic, new: $value, order: Ordering, Tracked(p): Tracked<&mut Permission>,
                $(#[$transfer_attr])? Tracked(transfer): Tracked<&mut Transfer<$resource>>) -> (r: $value)
                requires old(p).id() == id(a),
                ensures
                    final(p).id() == old(p).id(), r == old(p).value(), changed(*old(p), *final(p), new as int),
                    noted(*old(p), *final(p), order),
                    transferred(*old(transfer), *final(transfer), *old(p), *final(p), order),
                opens_invariants none
                no_unwind
            {
                a.swap(new, order)
            }

            /// Any value that the word had.
            #[inline(always)]
            pub fn glance(a: &$atomic) -> $value
                no_unwind
            {
                a.load(Ordering::Relaxed)
            }

            /// The same, as evidence that the word had the value, if no write without a
            /// release ever put it there. This load is an acquire, so the write that it
            /// finds comes before it in every order of events. The receipt says which one it is.
            #[verifier::external_body]
            #[verifier::atomic]
            #[inline(always)]
            pub fn recalled(a: &$atomic, Tracked(p): Tracked<&Permission>,
                #[cfg(verus_keep_ghost)] Tracked(receipt): Tracked<&mut ReleaseRead>) -> (r: $value)
                requires p.id() == id(a),
                ensures
                    !p.relaxed().contains(r as int) ==> p.past().contains(r as int),
                    recalls_at(*final(receipt), *p, r as int),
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
word!(signed, AtomicI32, i32; R, R);
// The signature in Verus metadata must be the same in its two passes.
word!(unsigned, AtomicU32, u32; super::super::Storage, #[cfg(verus_keep_ghost)]);

/// The caller omits the entire argument in plain rustc builds with
/// `#[cfg(verus_keep_ghost)]`. Verus code generation keeps the zero-sized
/// argument, but must not introduce a fallback closure for it.
#[macro_export]
macro_rules! word_transfer {
    ($transfer:ident) => {{
        #[cfg(verus_keep_ghost_body)]
        {
            vstd::prelude::verus_exec_expr!(Tracked(&mut $transfer))
        }
        #[cfg(not(verus_keep_ghost_body))]
        {
            vstd::prelude::Tracked::assume_new()
        }
    }};
}

verus! {

/// The right to change one word.
#[verifier::external_body]
pub tracked struct Permission { no_copy: NoCopy }

impl Permission {
    #[inline(always)]
    pub uninterp spec fn id(self) -> int;
    #[inline(always)]
    pub uninterp spec fn value(self) -> int;
    /// All values that the word had, with the present one.
    #[inline(always)]
    pub uninterp spec fn past(self) -> Set<int>;
    /// The values among them that a write without a release put there. A thread that finds
    /// one of them knows nothing about when that was.
    #[inline(always)]
    pub uninterp spec fn relaxed(self) -> Set<int>;
}

#[inline(always)]
pub open spec fn gives(order: Ordering) -> bool { order is Release || order is AcqRel || order is SeqCst }
#[inline(always)]
pub open spec fn gets(order: Ordering) -> bool { order is Acquire || order is AcqRel || order is SeqCst }

/// What a write with this order, after which the word has the value of `b`, does to `relaxed`.
#[inline(always)]
pub open spec fn noted(a: Permission, b: Permission, order: Ordering) -> bool {
    b.relaxed() == if gives(order) { a.relaxed() } else { a.relaxed().insert(b.value()) }
}

/// All values that were written to the word, in their order.
#[inline(always)]
pub uninterp spec fn log(p: Permission) -> Seq<int>;

#[inline(always)]
pub open spec fn changed(a: Permission, b: Permission, new: int) -> bool {
    b.value() == new && b.past() == a.past().insert(new) && log(b) == log(a).push(new)
}

}
