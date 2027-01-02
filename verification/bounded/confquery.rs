//! Linux path selectors from musl 1.2.6 src/conf/{pathconf,fpathconf}.c.
use super::*;
#[path = "calls.rs"]
mod calls;

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn path_limits() {
    let values = [
        8, 255, 255, 255, 4096, 4096, 1, 1, 0, 1, -1, -1, -1, 64, 4096, 4096, 4096, 4096, 4096, -1,
        1,
    ];
    let (key, fd, before): (i32, i32, i32) = kani::any();
    let path = core::ptr::without_provenance::<c_char>(kani::any());
    unsafe {
        calls::ERRNO = before;
    }
    let result = if kani::any() {
        pathconf(path, key, Tracked::assume_new())
    } else {
        fpathconf(fd, key, Tracked::assume_new())
    };
    let (want, errno) = if (key as u32) < 21 {
        (values[key as usize], before)
    } else {
        (-1, 22)
    };
    kani::assert(
        result == want && unsafe { calls::ERRNO } == errno,
        "path selector result and errno",
    );
}
