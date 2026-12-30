use std::ptr;
use velc_wctype as wide;
use vstd::prelude::Tracked;

pub fn check(unterminated: bool) {
    if unterminated {
        // Wrong version: the descriptor name has no byte for its terminator.
        let name = Box::new(*b"alpha");
        unsafe { wide::wctype(name.as_ptr(), Tracked::assume_new()) };
        panic!("unterminated descriptor was not rejected");
    }

    for (name, tag) in [
        (c"alnum", 1),
        (c"alpha", 2),
        (c"blank", 3),
        (c"cntrl", 4),
        (c"digit", 5),
        (c"graph", 6),
        (c"lower", 7),
        (c"print", 8),
        (c"punct", 9),
        (c"space", 10),
        (c"upper", 11),
        (c"xdigit", 12),
        (c"", 0),
        (c"alphaX", 0),
    ] {
        let name = name.as_ptr().cast();
        unsafe {
            assert_eq!(wide::wctype(name, Tracked::assume_new()), tag);
            assert_eq!(
                wide::__wctype_l(name, ptr::null_mut(), Tracked::assume_new()),
                tag
            );
        }
        for c in [0, 32, 65, 97, 0x1c5, 0xffff, 0x10ffff, u32::MAX] {
            assert_eq!(
                wide::iswctype(c, tag),
                wide::__iswctype_l(c, tag, ptr::null_mut())
            );
        }
    }
    let name = c"tolower".as_ptr().cast();
    let lower = unsafe { wide::wctrans(name, Tracked::assume_new()) };
    assert_eq!(wide::towctrans('A' as u32, lower), 'a' as u32);
    assert_eq!(wide::towctrans(0x01c5, lower), 0x01c6);
    assert_eq!(wide::towctrans(u32::MAX, lower), u32::MAX);
}
