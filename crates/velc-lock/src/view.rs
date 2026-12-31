//! A resource published at a particular write, not at a particular value.
//!
//! An acquiring RMW reads its immediate predecessor in modification order.
//! It can open an `At` only from that write. Its separate sequence receipt
//! also covers releasing heads followed only by RMWs on the same word.
//! Neither result requires an order on different words.
#[cfg(verus_keep_ghost)]
use super::word::{Permission, gets, gives, log};
use core::marker::PhantomData;
#[cfg(verus_keep_ghost)]
use core::sync::atomic::Ordering;
use vstd::prelude::*;

verus! {

pub ghost struct Write { pub word: int, pub index: int }

#[inline(always)]
pub open spec fn last(p: Permission) -> Write {
    Write { word: p.id(), index: log(p).len() - 1 }
}

/// First write of the suffix ending at `last(p)` whose later writes are all RMWs.
/// In particular, a foreign plain store cannot preserve an earlier head.
#[inline(always)]
pub uninterp spec fn sequence_start(p: Permission) -> int;

pub ghost struct SequenceReceipt { pub start: int, pub end: Write }

#[inline(always)]
pub open spec fn sequence_at(p: Permission) -> SequenceReceipt {
    SequenceReceipt { start: sequence_start(p), end: last(p) }
}

#[inline(always)]
pub open spec fn covers_publication(receipt: SequenceReceipt, publication: Write) -> bool {
    receipt.end.word == publication.word && receipt.start <= publication.index <= receipt.end.index
}

/// The right may rest in a shared invariant, but cannot be opened just by
/// opening the invariant.
pub tracked struct At<R> { right: R, ghost write: Write }

impl<R> At<R> {
    #[inline(always)]
    pub closed spec fn right(self) -> R { self.right }
    #[inline(always)]
    pub closed spec fn write(self) -> Write { self.write }
}

/// Only an atomic operation fills in `read` and `sent`. The resource to send
/// goes in before the operation. A receipt is local to that operation's thread.
pub tracked struct Transfer<R> {
    pending: Option<R>,
    sent: Option<At<R>>,
    ghost read: Option<Write>,
    ghost sequence: Option<SequenceReceipt>,
    ghost publication: Option<Write>,
    ghost thread: PhantomData<*mut ()>,
}

impl<R> Transfer<R> {
    #[inline(always)]
    pub closed spec fn pending(self) -> Option<R> { self.pending }
    #[inline(always)]
    pub closed spec fn sent(self) -> Option<At<R>> { self.sent }
    #[inline(always)]
    pub closed spec fn sequence(self) -> Option<SequenceReceipt> { self.sequence }
    #[inline(always)]
    pub closed spec fn publication(self) -> Option<Write> { self.publication }
    #[inline(always)]
    pub closed spec fn read(self) -> Option<Write> { self.read }

    #[inline(always)]
    pub proof fn prepare(tracked pending: Option<R>) -> (tracked out: Self)
        ensures out.pending() == pending, out.sent() is None, out.read() is None, out.sequence() is None, out.publication() is None,
    {
        Self { pending, sent: None, read: None, sequence: None, publication: None, thread: PhantomData }
    }

    #[inline(always)]
    pub proof fn open(tracked self, tracked at: At<R>) -> (tracked out: R)
        requires self.read() == Some(at.write()),
        ensures out == at.right(),
    {
        at.right
    }

    #[inline(always)]
    pub proof fn sent_right(tracked self) -> (tracked out: At<R>)
        requires self.sent() is Some,
        ensures out == self.sent()->0,
    {
        self.sent.tracked_unwrap()
    }
}

/// The additional ghost effect of a successful RMW on one word. C11 and Arm:
/// see the direct handoff and intervening-RMW cases in `weak/litmus.py`.
#[inline(always)]
pub open spec fn transferred<R>(old: Transfer<R>, new: Transfer<R>, before: Permission, after: Permission, order: Ordering)
    -> bool
{
    &&& sequence_start(after) == sequence_start(before)
    &&& new.read() == if gets(order) { Some(last(before)) } else { None }
    &&& new.sequence() == if gets(order) { Some(sequence_at(before)) } else { None }
    &&& new.publication() == if gives(order) { Some(last(after)) } else { None }
    &&& new.pending() == if gives(order) { None } else { old.pending() }
    &&& (new.sent() is Some <==> gives(order) && old.pending() is Some)
    &&& new.sent() is Some ==> new.sent()->0.right() == old.pending()->0 && new.sent()->0.write() == last(after)
}

}
