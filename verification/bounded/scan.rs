//! A window has no backend: exercise only the cursor, never refill or unlock.
use super::{Item, Reader, Stream};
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
            kani::assert(cursor.used == i, "scanner unread restores the cursor");
            assert_eq!(cursor.advance(), i32::from(byte));
        }
        assert_eq!(cursor.used, i + 1);
    }
    assert_eq!(cursor.advance(), -1);
    assert_eq!(cursor.used, n);
}

#[kani::proof]
#[kani::unwind(6)]
fn decimal_field() {
    let tens = kani::any::<u8>() % 10;
    let ones = kani::any::<u8>() % 10;
    let bytes = [b':', b' ', b'-', b'0' + tens, b'0' + ones, b'!'];
    let complete = kani::any::<bool>();
    let mut item = ManuallyDrop::new(Item::new(Reader {
        stream: Stream(core::ptr::null_mut()),
        locked: false,
        bytes: &bytes[..if complete { 6 } else { 5 }],
        used: 1,
    }));
    let field = item.decimal_field(0);
    if complete {
        let value = u64::from(tens * 10 + ones).wrapping_neg();
        assert_eq!(field, Some((4, value)));
        kani::assert(
            item.get() == i32::from(b'!'),
            "decimal field leaves its delimiter unread",
        );
    } else {
        assert_eq!(field, None);
        assert_eq!(item.get(), i32::from(b' '));
    }
}
