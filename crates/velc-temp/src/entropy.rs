//! Verified requested/reported byte accounting. The only trusted adapter
//! invokes Linux getrandom with flags zero into the caller-owned window.
use crate::checks::{self, EntropyStep, Window};
use vstd::prelude::*;

verus! {
pub struct Fill {
    pub errno:i32,
    pub done:usize,
    pub interrupted:bool,
}

/// Linux owns the bytes written and return semantics. The C caller provides
/// writable storage for the total requested size; Verus proves this window
/// stays inside it. The syscall result is not constrained by any ensures.
#[verifier::external_body]
#[inline(always)]
unsafe fn kernel_fill(base:*mut u8,w:&Window)->usize
    requires w.need>0, w.start as int+w.need as int<=checks::ENTROPY_CAP,
{
    crate::tempfile::raw_random(base.wrapping_add(w.start),w.need,checks::SECURE_RANDOM_FLAGS)
}

/// # Safety
/// base is writable for n bytes on a valid nonzero request. The actual
/// initialized bytes and source of entropy are Linux kernel obligations.
#[verifier::exec_allows_no_decreases_clause] // Linux may interrupt the operation arbitrarily often.
pub unsafe fn gather(base:*mut u8,n:usize)->(r:Fill)
    ensures r.done<=n, r.errno>=0, r.errno==0 ==> r.done==n,
        n>checks::ENTROPY_CAP ==> r.errno==checks::EIO && r.done==0,
        n==0 ==> r.errno==0 && !r.interrupted,
{
    if !checks::allow_entropy(n) {
        return Fill{errno:checks::EIO,done:0,interrupted:false};
    }
    let mut done=0;
    let mut interrupted=false;
    loop
        invariant done<=n<=checks::ENTROPY_CAP, n==0 ==> !interrupted,
    {
        let Some(w)=checks::window(n,done) else {
            return Fill{errno:0,done,interrupted};
        };
        let reported=unsafe {kernel_fill(base,&w)};
        match checks::entropy_step(&w,reported) {
            EntropyStep::Progress(next)=>done=next,
            EntropyStep::Retry=>{interrupted=true;},
            EntropyStep::Failure(e)=>return Fill{errno:e,done,interrupted},
        }
    }
}
}
