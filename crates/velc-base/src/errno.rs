//! `errno` for a unit that does not define it.
#![allow(dead_code)]
use crate::linked;
#[cfg(verus_keep_ghost)]
use crate::words::errno_field;
use vstd::prelude::*;

linked! { __errno_location }

verus! {

/// A thread-local permission for initialized `errno` storage, minted only by `place`.
/// Its memory premise (A9) is separate from the address contract. The marker keeps it local.
#[verifier::external_body]
tracked struct Mine { no_copy: NoCopy, thread: core::marker::PhantomData<*mut ()> }

impl Mine {
    uninterp spec fn at(self) -> *mut i32;
}

/// Combine the linked address with the separately trusted memory permission (A9).
#[verifier::external_body]
#[inline(always)]
fn place() -> (r: (*mut i32, Tracked<Mine>))
    ensures r.1@.at() == r.0,
    opens_invariants none
{
    (__errno_location(), Tracked::assume_new())
}

#[verifier::external_body]
#[inline(always)]
fn load(at: *mut i32, Tracked(_mine): Tracked<&Mine>) -> i32
    requires _mine.at() == at,
{
    // SAFETY: the precondition.
    unsafe { at.read() }
}

#[verifier::external_body]
#[inline(always)]
fn store(at: *mut i32, code: i32, Tracked(_mine): Tracked<&Mine>) -> (written: Ghost<i32>)
    requires _mine.at() == at,
    ensures written@ == code,
    opens_invariants none
{
    // SAFETY: the precondition.
    unsafe { at.write(code) };
    Ghost(code)
}

#[inline(always)]
pub fn errno() -> i32 {
    let (at, Tracked(mine)) = place();
    load(at, Tracked(&mine))
}

#[inline(always)]
pub fn set_errno(code: i32) {
    let (at, Tracked(mine)) = place();
    let _written = store(at, code, Tracked(&mine));
}

/// Receipt for the actual store operand, not for a later read of errno.
#[inline(always)]
pub fn set_errno_with_receipt(code: i32) -> (written: Ghost<i32>)
    ensures written@ == code,
{
    let (at, Tracked(mine)) = place();
    store(at, code, Tracked(&mine))
}

/// The calling thread's errno write history during a framed C call. The caller's
/// boundary lends the token; framed code cannot create another one or call an
/// unframed errno writer (those retain the unconstrained invariant mask).
pub tracked struct Frame {
    ghost writes: nat,
    ghost last: i32,
}

impl Frame {
    #[inline(always)]
    pub closed spec fn writes(self) -> nat { self.writes }
    #[inline(always)]
    pub closed spec fn last_written(self) -> i32 { self.last }
    #[inline(always)]
    pub open spec fn wrote(before: Self, after: Self, code: i32) -> bool {
        after.writes() == before.writes() + 1 && after.last_written() == code
    }
}

#[inline(always)]
pub fn set_framed(code: i32, Tracked(frame): Tracked<&mut Frame>)
    ensures Frame::wrote(*old(frame), *final(frame), code),
    opens_invariants none
{
    let (at, Tracked(mine)) = place();
    let Ghost(written) = store(at, code, Tracked(&mine));
    proof {
        frame.writes = frame.writes + 1;
        frame.last = written;
    }
}

/// The place of `errno`, for a function that uses it more than once. Every call of C may
/// change the value.
pub struct Errno(*mut i32, Tracked<Mine>);

impl Errno {
    #[verifier::type_invariant]
    spec fn wf(self) -> bool {
        self.1@.at() == self.0
    }

    #[inline(always)]
    pub fn for_this_thread() -> Self {
        let (at, mine) = place();
        Self(at, mine)
    }

    #[inline(always)]
    pub fn get(&self) -> i32 {
        proof { use_type_invariant(self); }
        load(self.0, Tracked(self.1.borrow()))
    }

    #[inline(always)]
    pub fn set(&mut self, code: i32) {
        proof { use_type_invariant(&*self); }
        let _written = store(self.0, code, Tracked(self.1.borrow()));
    }
}

}
