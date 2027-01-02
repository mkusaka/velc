//! musl 1.2.6 src/thread/sem_{init,destroy,getvalue}.c on Linux LP64.
use super::*;
#[path = "calls.rs"]
mod calls;

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn initialize() {
    let (value, shared, before): (u32, i32, i32) = kani::any();
    let old: [u32; 10] = kani::any();
    let mut image = old;
    unsafe {
        calls::ERRNO = before;
        let result = sem_init(image.as_mut_ptr().add(1).cast(), shared, value);
        let valid = value <= i32::MAX as u32;
        assert!(result == if valid { 0 } else { -1 });
        assert!(calls::ERRNO == if valid { before } else { 22 });
        let mut expected = old;
        if valid {
            expected[1] = value;
            expected[2] = 0;
            expected[3] = if shared == 0 { 128 } else { 0 };
        }
        kani::assert(image == expected, "sem_init writes only the three musl words");
    }
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn destroy() {
    let before = kani::any();
    let old: [u32; 8] = kani::any();
    let mut image = old;
    unsafe { calls::ERRNO = before };
    let result = sem_destroy(image.as_mut_ptr().cast());
    kani::assert(result == 0 && image == old, "sem_destroy is a no-op");
    unsafe { assert!(calls::ERRNO == before) };
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn observe_count() {
    let before = kani::any();
    let old: [u32; 8] = kani::any();
    let mut image = old;
    let frame: [i32; 3] = kani::any();
    let mut output = frame;
    unsafe {
        calls::ERRNO = before;
        assert!(sem_getvalue(image.as_mut_ptr().cast(), output.as_mut_ptr().add(1)) == 0);
        kani::assert(output[1] as u32 == old[0] % (1u32 << 31), "sem_getvalue drops the waiter bit");
        assert!(output[0] == frame[0] && output[2] == frame[2] && image == old);
        assert!(calls::ERRNO == before);
    }
}
