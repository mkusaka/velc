use super::*;

#[kani::proof]
#[kani::unwind(6)]
fn check_set_bytes() {
    let old: [u8; 4] = kani::any();
    let mut to = old;
    let k = kani::any_where(|k: &usize| *k <= 4);
    let n = kani::any_where(|n: &usize| *n <= 4 - k);
    let i = kani::any_where(|i: &usize| *i < 4);
    let value = kani::any();
    set_bytes(to.as_mut_ptr(), k, value, n, Tracked::assume_new());
    ensures!(set_bytes);
}

#[kani::proof]
fn check_whole() {
    let before: [u32; 4] = kani::any();
    let mut data = before;
    let k = kani::any_where(|k: &usize| *k <= data.len());
    let n = kani::any_where(|n: &usize| *n <= data.len() - k);
    let i = kani::any_where(|i: &usize| *i < data.len());
    let window = &mut data[k..k + n];
    let base = window.as_mut_ptr();
    let (r, _) = unsafe { whole(window) };
    ensures!(whole);
}

static mut ERRNO: i32 = 0;

unsafe extern "C" fn slot() -> *mut i32 {
    &raw mut ERRNO
}

#[kani::proof]
#[kani::stub(crate::streams::__errno_location, slot)]
fn check_broken() {
    let failed: bool = kani::any();
    crate::streams::File::borrowed(kani::any(), |file| {
        if failed { crate::streams::refuse(file, kani::any()); }
        let stream = unsafe { Stream::new(file) };
        let r = broken(&stream);
        ensures!(broken);
    });
}

#[kani::proof]
fn check_started() {
    let writing: bool = kani::any();
    crate::streams::File::borrowed(kani::any(), |file| {
        if writing { unsafe { file.buffer() }.start_writing(); }
        let stream = unsafe { Stream::new(file) };
        let r = started(&stream);
        ensures!(started);
    });
}

#[kani::proof]
#[kani::stub(__errno_location, slot)]
fn check_last_error() {
    let error: i32 = kani::any();
    unsafe { ERRNO = error; }
    let r = last_error();
    ensures!(last_error);
}
