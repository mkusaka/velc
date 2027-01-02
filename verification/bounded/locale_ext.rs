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
    let (before, choice, index, ready): (i32, u8, u8, bool) = kani::any();
    unsafe { calls::ERRNO = before };
    // An untouched per-thread selector and process C locale are both null.
    assert!(__ctype_get_mb_cur_max() == 1 && unsafe { calls::ERRNO } == before);
    let allocated = Locale::first(null());
    // Only nullness is used; these words stand for any published map address.
    let [global_map, default_map, allocated_map, other]: [usize; 4] = kani::any();
    let global_map = core::ptr::without_provenance_mut(global_map);
    let default_map = core::ptr::without_provenance_mut(default_map);
    let allocated_map = core::ptr::without_provenance_mut(allocated_map);
    let other = core::ptr::without_provenance_mut(other);
    let at = usize::from(index) % CATEGORIES;
    GLOBAL.maps[at].store(other, Ordering::Relaxed);
    GLOBAL.maps[0].store(global_map, Ordering::Relaxed);
    DEFAULT.maps[at].store(other, Ordering::Relaxed);
    DEFAULT.maps[0].store(default_map, Ordering::Relaxed);
    DEFAULT_CTYPE.maps[0].store(default_map, Ordering::Relaxed);
    DEFAULTS_READY.store(ready, Ordering::Relaxed);
    allocated.maps[at].store(other, Ordering::Relaxed);
    allocated.maps[0].store(allocated_map, Ordering::Relaxed);
    let (chosen, utf) = match choice % 6 {
        0 => (null_mut(), !global_map.is_null()),
        1 => ((&raw const POSIX).cast_mut(), false),
        2 => ((&raw const UTF8).cast_mut(), true),
        3 => ((&raw const DEFAULT).cast_mut(), !default_map.is_null()),
        4 => (
            (&raw const DEFAULT_CTYPE).cast_mut(),
            !default_map.is_null(),
        ),
        _ => ((&raw const allocated).cast_mut(), !allocated_map.is_null()),
    };
    SELECTED.store(chosen, Ordering::Relaxed);
    kani::assert(
        __ctype_get_mb_cur_max() == if utf { 4 } else { 1 },
        "locale width uses the selected character type",
    );
    let conv = localeconv();
    kani::assert(
        conv.decimal_point == b".\0",
        "localeconv returns the musl decimal point",
    );
    assert!(conv.empty == [&[0]; 9] && conv.flags == [c_char::MAX; 14]);
    assert!(core::ptr::eq(conv, localeconv()) && unsafe { calls::ERRNO } == before);
    let fixed = if at == 0 { default_map } else { null_mut() };
    assert!(
        SELECTED.load(Ordering::Relaxed) == chosen
            && DEFAULTS_READY.load(Ordering::Relaxed) == ready
    );
    assert!(GLOBAL.maps[at].load(Ordering::Relaxed) == if at == 0 { global_map } else { other });
    assert!(DEFAULT.maps[at].load(Ordering::Relaxed) == if at == 0 { default_map } else { other });
    assert!(
        allocated.maps[at].load(Ordering::Relaxed) == if at == 0 { allocated_map } else { other }
    );
    assert!(DEFAULT_CTYPE.maps[at].load(Ordering::Relaxed) == fixed);
    assert!(POSIX.maps[at].load(Ordering::Relaxed).is_null());
    assert!(
        UTF8.maps[at].load(Ordering::Relaxed)
            == if at == 0 {
                (&raw const C_UTF8).cast_mut()
            } else {
                null_mut()
            }
    );
}
