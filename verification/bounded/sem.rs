//! musl 1.2.6 src/thread/sem_{init,destroy,getvalue}.c on Linux LP64.
use super::*;
#[path = "calls.rs"]
mod calls;

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn initialize() {
    let (value, shared, before, initialized, index): (u32, i32, i32, bool, u8) = kani::any();
    let at = usize::from(index % 10);
    let old: u32 = kani::any();
    let mut image = [MaybeUninit::<u32>::uninit(); 10];
    if initialized || at == 0 || at == 9 {
        image[at].write(old);
    }
    unsafe {
        calls::ERRNO = before;
        let result = sem_init(image.as_mut_ptr().add(1).cast(), shared, value);
        let valid = value <= i32::MAX as u32;
        assert!(result == if valid { 0 } else { -1 });
        assert!(calls::ERRNO == if valid { before } else { 22 });
        let written = valid && (1..=3).contains(&at);
        if initialized || at == 0 || at == 9 || written {
            let expected = match (written, at) {
                (true, 1) => value,
                (true, 2) => 0,
                (true, 3) => {
                    if shared == 0 {
                        128
                    } else {
                        0
                    }
                }
                _ => old,
            };
            kani::assert(
                image[at].assume_init() == expected,
                "sem_init writes only the three musl words",
            );
        }
    }
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn destroy() {
    let before = kani::any();
    let old: [u32; 10] = kani::any();
    let mut image = old;
    unsafe { calls::ERRNO = before };
    let result = sem_destroy(image.as_mut_ptr().wrapping_add(1).cast());
    let at = usize::from(kani::any::<u8>() % 10);
    kani::assert(
        result == 0 && image[at] == old[at],
        "sem_destroy is a no-op",
    );
    unsafe { assert!(calls::ERRNO == before) };
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn observe_count() {
    let before = kani::any();
    let old: [u32; 10] = kani::any();
    let mut image = old;
    let (front, back): (i32, i32) = kani::any();
    let mut output = [
        MaybeUninit::new(front),
        MaybeUninit::uninit(),
        MaybeUninit::new(back),
    ];
    unsafe {
        calls::ERRNO = before;
        assert!(
            sem_getvalue(
                image.as_mut_ptr().add(1).cast(),
                output.as_mut_ptr().add(1).cast()
            ) == 0
        );
        kani::assert(
            output[1].assume_init() as u32 == old[1] % (1u32 << 31),
            "sem_getvalue drops the waiter bit",
        );
        let at = usize::from(kani::any::<u8>() % 10);
        assert!(
            output[0].assume_init() == front
                && output[2].assume_init() == back
                && image[at] == old[at]
        );
        assert!(calls::ERRNO == before);
    }
}
