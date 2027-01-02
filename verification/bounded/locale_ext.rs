//! musl src/locale/localeconv.c and src/ctype/__ctype_get_mb_cur_max.c.
use super::*;
#[path = "calls.rs"]
mod calls;
use crate::multibyte::__ctype_get_mb_cur_max;

static SELECTED: AtomicPtr<Locale> = AtomicPtr::new(null_mut());

fn record_word(offset: usize) -> *mut u8 {
    kani::assert(
        offset == 168,
        "locale query uses the native thread locale slot",
    );
    (&raw const SELECTED).cast_mut().cast()
}

#[kani::proof]
#[kani::stub(super::record, record_word)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn locale_answers() {
    let (before, global_utf, choice): (i32, bool, u8) = kani::any();
    unsafe { calls::ERRNO = before };
    // The startup C locale and an untouched per-thread selector are both null.
    assert!(__ctype_get_mb_cur_max() == 1);
    let (chosen, utf) = match choice {
        0 => ((&raw const POSIX).cast_mut(), false),
        1 => ((&raw const UTF8).cast_mut(), true),
        _ => (null_mut(), global_utf),
    };
    let map = if global_utf {
        (&raw const C_UTF8).cast_mut()
    } else {
        null_mut()
    };
    GLOBAL.maps[0].store(map, Ordering::Relaxed);
    SELECTED.store(chosen, Ordering::Relaxed);
    kani::assert(
        __ctype_get_mb_cur_max() == if utf { 4 } else { 1 },
        "locale width uses the selected character type",
    );
    assert!(
        SELECTED.load(Ordering::Relaxed) == chosen && GLOBAL.maps[0].load(Ordering::Relaxed) == map
    );

    let conv = localeconv();
    kani::assert(
        conv.decimal_point == b".\0",
        "localeconv returns the musl decimal point",
    );
    assert!(conv.empty == [&[0]; 9] && conv.flags == [c_char::MAX; 14]);
    assert!(core::ptr::eq(conv, localeconv()) && unsafe { calls::ERRNO } == before);
}
