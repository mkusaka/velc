//! Verified requested/reported byte accounting. The only trusted adapter
//! invokes Linux getrandom with flags zero into the caller-owned window.
use crate::{
    caller::Room,
    checks::{self, EntropyStep, Window},
};
use vstd::prelude::*;

verus! {
pub struct Fill {
    pub errno:i32,
    #[allow(dead_code)] // The contract names it.
    pub done:usize,
    pub interrupted:bool,
}

/// getrandom for a part of the room. The answer may be anything, but a count that is
/// not larger than the window says how many of its bytes have a value now.
#[verifier::external_body]
#[inline(always)]
fn kernel_fill(room:&mut Room<'_,u8>,w:&Window)->(r:usize)
    requires w.need>0, w.start as int+w.need as int<=old(room).all().len(),
    ensures final(room).start()==old(room).start(),
        final(room).all().len()==old(room).all().len(),
        forall|i:int| 0<=i<old(room).all().len() && !(w.start<=i<w.start+w.need) ==>
            #[trigger] final(room).all()[i]==old(room).all()[i],
        r<=w.need ==> forall|i:int| w.start<=i<w.start+r ==> (#[trigger] final(room).all()[i]).is_init(),
{
    // SAFETY: the window is in the room.
    unsafe {crate::tempfile::raw_random(room.spot(w.start),w.need,checks::SECURE_RANDOM_FLAGS)}
}

/// Fills the room with bytes of the kernel's random source. On success each byte has
/// a value, and otherwise the first `done`.
#[verifier::exec_allows_no_decreases_clause] // Linux may interrupt the operation arbitrarily often.
pub(crate) fn gather(room:&mut Room<'_,u8>)->(r:Fill)
    requires old(room).all().len()<=checks::ENTROPY_CAP,
    ensures final(room).all().len()==old(room).all().len(), final(room).start()==old(room).start(),
        r.done<=final(room).all().len(), r.errno>=0, r.errno==0 ==> r.done==final(room).all().len(),
        forall|i:int| 0<=i<r.done ==> (#[trigger] final(room).all()[i]).is_init(),
        old(room).all().len()==0 ==> r.errno==0 && !r.interrupted,
{
    let n=room.len();
    let mut done=0;
    let mut interrupted=false;
    loop
        invariant done<=n<=checks::ENTROPY_CAP, n==0 ==> !interrupted,
            n==room.all().len(), n==old(room).all().len(), room.start()==old(room).start(),
            forall|i:int| 0<=i<done ==> (#[trigger] room.all()[i]).is_init(),
    {
        let Some(w)=checks::window(n,done) else {
            return Fill{errno:0,done,interrupted};
        };
        let reported=kernel_fill(room,&w);
        match checks::entropy_step(&w,reported) {
            EntropyStep::Progress(next)=>done=next,
            EntropyStep::Retry=>{interrupted=true;},
            EntropyStep::Failure(e)=>return Fill{errno:e,done,interrupted},
        }
    }
}
}
