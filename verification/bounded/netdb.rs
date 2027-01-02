//! Empty database dispositions, as in musl src/network/{gethostent,getservent}.c.
use crate::reference_empty::*;
#[path = "calls.rs"]
mod calls;

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn empty_databases() {
    let before: i32 = kani::any();
    unsafe { calls::ERRNO = before };
    match kani::any::<u8>() {
        0 => sethostent(kani::any()),
        1 => endhostent(),
        2 => setservent(kani::any()),
        _ => endservent(),
    }
    kani::assert(
        unsafe { calls::ERRNO } == before,
        "empty network database entries preserve errno",
    );
}
