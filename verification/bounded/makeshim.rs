//! See musl 1.2.6 src/unistd/ctermid.c.
use super::*;
use core::mem::MaybeUninit;
#[path = "calls.rs"]
mod calls;

#[kani::proof]
#[kani::stub(super::__errno_location, calls::errno)]
fn terminal_name() {
    let at: usize = kani::any();
    kani::assume(at < 9);
    let before = kani::any();
    let expected = b"/dev/tty\0";
    unsafe {
        calls::ERRNO = before;
        if kani::any() {
            // No call has published or overwritten this static path.
            let p = ctermid(core::ptr::null_mut(), Tracked::assume_new()).cast::<u8>();
            kani::assert(
                !p.is_null() && p.add(at).read() == expected[at],
                "ctermid static path on first use",
            );
        } else {
            let mut bytes = MaybeUninit::<[u8; 11]>::uninit();
            let data = bytes.as_mut_ptr().cast::<u8>();
            let (left, right): (u8, u8) = kani::any();
            if kani::any() {
                bytes.write(kani::any());
            }
            data.write(left);
            data.add(10).write(right);
            let out = data.add(1).cast();
            let p = ctermid(out, Tracked::assume_new());
            kani::assert(
                p == out && out.cast::<u8>().add(at).read() == expected[at],
                "ctermid caller path",
            );
            assert!(data.read() == left && data.add(10).read() == right);
        }
        assert!(calls::ERRNO == before);
    }
}
