//! musl 1.2.6 src/malloc/reallocarray.c delegates unless the size product overflows.
use super::*;
#[path = "calls.rs"]
mod calls;

static mut REQUEST: Option<(usize, usize)> = None;
static mut BEFORE: i32 = 0;
static mut AFTER: i32 = 0;
static mut REPLY: *mut c_void = ptr::null_mut();
static mut BYTE: (*mut u8, Option<u8>) = (ptr::null_mut(), None);

unsafe extern "C" fn resize(p: *mut c_void, n: usize) -> *mut c_void {
    unsafe {
        let prior = REQUEST;
        kani::assert(
            prior.is_none() && calls::ERRNO == BEFORE,
            "reallocarray delegate sees the caller errno",
        );
        REQUEST = Some((p.addr(), n));
        let (byte, effect) = BYTE;
        if p == byte.cast()
            && !byte.is_null()
            && let Some(new) = effect
        {
            byte.write(new);
        }
        calls::ERRNO = AFTER;
        REPLY
    }
}

#[kani::proof]
#[kani::stub(super::public::realloc, resize)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn resize_product() {
    use calls::Argument;
    let (count, size, before, after): (usize, usize, i32, i32) = kani::any();
    let (old, front, back, byte, writes, owned): (u8, u8, u8, u8, bool, bool) = kani::any();
    let mut image = [front, old, back];
    let cell = image.as_mut_ptr().wrapping_add(1);
    let input = if owned { cell.cast() } else { Argument::free() };
    let result: *mut c_void = Argument::free();
    // The mathematical product overflows exactly when musl's division guard holds.
    let product = (count as u128) * (size as u128);
    let overflow = product > usize::MAX as u128;
    unsafe {
        BEFORE = before;
        AFTER = after;
        REPLY = result;
        BYTE = (
            if owned { cell } else { ptr::null_mut() },
            writes.then_some(byte),
        );
        calls::ERRNO = before;
        let got = reallocarray(input, count, size);
        let observed = REQUEST;
        kani::assert(
            observed
                == if overflow {
                    None
                } else {
                    Some((input.addr(), product as usize))
                },
            "reallocarray delegates the product only when it fits",
        );
        assert!(got == if overflow { ptr::null_mut() } else { result });
        kani::assert(
            calls::ERRNO == if overflow { 12 } else { after },
            "reallocarray preserves allocator errno or reports overflow",
        );
        assert!(
            image[0] == front
                && image[1]
                    == if owned && !overflow && writes {
                        byte
                    } else {
                        old
                    }
                && image[2] == back
        );
    }
}
