//! A window has no backend: exercise only the cursor, never refill or unlock.
use super::{Reader, Stream};
use core::mem::ManuallyDrop;

#[kani::proof]
#[kani::unwind(5)]
fn window() {
    let bytes: [u8; 3] = kani::any();
    let n = usize::from(kani::any::<u8>() & 3);
    let mut cursor = ManuallyDrop::new(Reader {
        stream: Stream(core::ptr::null_mut()),
        locked: false,
        bytes: &bytes[..n],
        used: 0,
    });
    for (i, &byte) in bytes[..n].iter().enumerate() {
        assert_eq!(cursor.advance(), i32::from(byte));
        if kani::any() {
            cursor.retreat();
            assert_eq!(cursor.used, i);
            assert_eq!(cursor.advance(), i32::from(byte));
        }
        assert_eq!(cursor.used, i + 1);
    }
    assert_eq!(cursor.advance(), -1);
    assert_eq!(cursor.used, n);
}
