//! The functions with a locale argument ignore it, for all arguments. The
//! classes themselves are compared with musl in `tests/aarch64/every`.
use super::*;
#[path = "calls.rs"]
mod calls;

// musl src/multibyte/{btowc,wctob,internal.h}; locales allow one or four bytes.
static mut LOCALE_WIDTH: usize = 0;
static mut WIDTH_BEFORE: i32 = 0;
unsafe extern "C" fn locale_width() -> usize {
    unsafe {
        kani::assert(
            calls::ERRNO == WIDTH_BEFORE,
            "byte conversion preserves errno at the locale query",
        );
        LOCALE_WIDTH
    }
}

#[kani::proof]
#[kani::stub(crate::__ctype_get_mb_cur_max, locale_width)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn byte_conversions() {
    let (byte_input, wide_input, single, before): (i32, u32, bool, i32) = kani::any();
    unsafe {
        LOCALE_WIDTH = if single { 1 } else { 4 };
        WIDTH_BEFORE = before;
        calls::ERRNO = before;
    }
    let byte = byte_input as u8;
    let codepoint = if byte < 128 {
        u32::from(byte)
    } else if single && byte_input != -1 {
        0xdfff & (byte as i8 as i32 as u32)
    } else {
        u32::MAX
    };
    kani::assert(
        btowc(byte_input) == codepoint,
        "btowc follows musl's byte and EOF policy",
    );
    assert!(unsafe { calls::ERRNO } == before);
    let low_byte = if wide_input < 128 || (single && wide_input.wrapping_sub(0xdf80) < 128) {
        i32::from(wide_input as u8)
    } else {
        -1
    };
    kani::assert(
        wctob(wide_input) == low_byte,
        "wctob follows musl's code-unit policy",
    );
    assert!(unsafe { calls::ERRNO } == before);
}

/// One answer for one question, in place of the search in the table.
static mut ASKED: [(u32, usize); 2] = [(0, 0); 2];
static mut COUNT: usize = 0;
static mut ANSWER: i32 = 0;
fn class(c: u32, tag: usize) -> i32 {
    unsafe {
        ASKED[COUNT] = (c, tag);
        COUNT += 1;
        ANSWER
    }
}

/// `iswspace` compares the points themselves and asks no table.
const SPACE: usize = 9;

macro_rules! same {
    ($($local:ident $plain:ident)*) => {
        #[kani::proof]
        #[kani::stub(crate::iswctype, class)]
        fn locales() {
            let (c, chosen): (u32, usize) = (kani::any(), kani::any());
            let locale = core::ptr::without_provenance_mut(kani::any());
            unsafe { ANSWER = kani::any() };
            let mut row = 0;
            $(
                if chosen == row {
                    let (a, b) = ($local(c, locale), $plain(c));
                    if row == SPACE {
                        unsafe { assert!(a == b && COUNT == 0) };
                        return;
                    }
                    unsafe { assert!(a == b && COUNT == 2 && ASKED[0].0 == c && ASKED[0].1 == row + 1) };
                    unsafe { assert!(ASKED[0].0 == ASKED[1].0 && ASKED[0].1 == ASKED[1].1) };
                    return;
                }
                row += 1;
            )*
        }
    };
}
same! {
    __iswalnum_l iswalnum
    __iswalpha_l iswalpha
    __iswblank_l iswblank
    __iswcntrl_l iswcntrl
    __iswdigit_l iswdigit
    __iswgraph_l iswgraph
    __iswlower_l iswlower
    __iswprint_l iswprint
    __iswpunct_l iswpunct
    __iswspace_l iswspace
    __iswupper_l iswupper
    __iswxdigit_l iswxdigit
}
