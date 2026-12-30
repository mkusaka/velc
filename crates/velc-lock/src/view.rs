//! A resource published at a particular write, not at a particular value.
//!
//! This is the direct-release case of the view trial: an acquiring RMW reads
//! its immediate predecessor in modification order. It can open an `At` from
//! that write. It cannot use a receipt from another word or another write of
//! the same value. No order on different words or release sequence is needed.
#[cfg(verus_keep_ghost)]
use super::word::{Permission, gets, gives, log};
use core::marker::{PhantomData, PhantomPinned};
#[cfg(verus_keep_ghost)]
use core::sync::atomic::Ordering;
use vstd::prelude::*;

verus! {

pub ghost struct Write { pub word: int, pub index: int }

#[inline(always)]
pub open spec fn last(p: Permission) -> Write {
    Write { word: p.id(), index: log(p).len() - 1 }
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
    ghost thread: PhantomData<*mut ()>,
    ghost local: PhantomPinned,
}

impl<R> Transfer<R> {
    #[inline(always)]
    pub closed spec fn pending(self) -> Option<R> { self.pending }
    #[inline(always)]
    pub closed spec fn sent(self) -> Option<At<R>> { self.sent }
    #[inline(always)]
    pub closed spec fn read(self) -> Option<Write> { self.read }

    #[inline(always)]
    pub proof fn prepare(tracked pending: Option<R>) -> (tracked out: Self)
        ensures out.pending() == pending, out.sent() is None, out.read() is None,
    {
        Self { pending, sent: None, read: None, thread: PhantomData, local: PhantomPinned }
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

/// The additional ghost effect of an RMW. `before` and `after` refer to one
/// word. C11 and Arm: see the successive lock releases in `weak/litmus.py`.
#[inline(always)]
pub open spec fn transferred<R>(old: Transfer<R>, new: Transfer<R>, before: Permission, after: Permission, order: Ordering)
    -> bool
{
    &&& new.read() == if gets(order) { Some(last(before)) } else { None }
    &&& new.pending() == if gives(order) { None } else { old.pending() }
    &&& (new.sent() is Some <==> gives(order) && old.pending() is Some)
    &&& new.sent() is Some ==> new.sent()->0.right() == old.pending()->0 && new.sent()->0.write() == last(after)
}

}
