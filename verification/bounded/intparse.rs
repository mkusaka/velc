//! The l64a entry against musl 1.2.6 src/misc/a64l.c.
use super::*;
#[path = "calls.rs"]
mod calls;

#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn encode_l64() {
    let (word, before, index, first): (i64, i32, u8, bool) = kani::any();
    let at = usize::from(index % 7);
    let old: [u8; 7] = if first { [0; 7] } else { kani::any() };
    if !first {
        for (cell, byte) in L64_RESULT.iter().zip(old) {
            cell.store(byte, Ordering::Relaxed);
        }
    }
    unsafe { calls::ERRNO = before };
    let address = l64a(word);
    assert!(address == L64_RESULT[0].as_ptr().cast());
    let x = word as u32;
    let n = (32 - x.leading_zeros()).div_ceil(6) as usize;
    let digits = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let want = if at < n {
        digits[((x >> (6 * at)) & 63) as usize]
    } else if at == n {
        0
    } else {
        old[at]
    };
    kani::assert(
        L64_RESULT[at].load(Ordering::Relaxed) == want,
        "l64a sets the digit prefix and keeps every later byte",
    );
    assert!(unsafe { calls::ERRNO } == before);
}
