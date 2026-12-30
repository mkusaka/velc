//! What a finished or running request tells, for all contents of an object.
use super::*;

#[repr(align(8))]
struct Object([u32; 42]);

#[kani::proof]
#[kani::unwind(44)]
fn answers() {
    let mut o = Object(kani::any());
    let old = o.0;
    let cb: *mut Aiocb = o.0.as_mut_ptr().cast();
    unsafe {
        assert!(aio_error(cb, Tracked::assume_new()) as u32 == old[28] & 0x7fff_ffff);
        assert!(
            aio_return(cb, Tracked::assume_new()) as u64
                == u64::from(old[30]) | u64::from(old[31]) << 32
        );
    }
    let at: usize = kani::any();
    kani::assume(at < 42);
    assert!(o.0[at] == old[at]);
}
