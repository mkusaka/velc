use super::*;

static mut ERRNO: i32 = 0;

unsafe extern "C" fn slot() -> *mut i32 {
    &raw mut ERRNO
}

#[kani::proof]
#[kani::stub(crate::streams::__errno_location, slot)]
fn check_refuse() {
    let fd: i32 = kani::any();
    let e: i32 = kani::any();
    File::borrowed(fd, |file| {
        let mut stream = unsafe { Stream::new(file) };
        let r = stream.refuse(e);
        ensures!(refuse);
    });
}
