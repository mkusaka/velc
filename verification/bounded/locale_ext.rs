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

static mut RELEASE: Option<usize> = None;
static mut RELEASE_ERRNO: (i32, i32) = (0, 0);

unsafe extern "C" fn drop_locale(p: *mut core::ffi::c_void) {
    unsafe {
        let previous = RELEASE;
        let (before, after) = RELEASE_ERRNO;
        kani::assert(
            previous.is_none() && calls::ERRNO == before,
            "freelocale delegate sees caller errno",
        );
        RELEASE = Some(p.addr());
        calls::ERRNO = after;
    }
}

fn handle(allow_global: bool) -> (*mut Locale, bool) {
    match kani::any::<u8>() & 7 {
        0 => (null_mut(), false),
        1 => ((&raw const POSIX).cast_mut(), false),
        2 => ((&raw const UTF8).cast_mut(), false),
        3 => ((&raw const DEFAULT).cast_mut(), false),
        4 => ((&raw const DEFAULT_CTYPE).cast_mut(), false),
        5 if allow_global => (global(), false),
        _ => {
            let address: usize = kani::any();
            kani::assume(address != 0 && address != usize::MAX);
            kani::assume(
                address != (&raw const POSIX).addr()
                    && address != (&raw const UTF8).addr()
                    && address != (&raw const DEFAULT).addr()
                    && address != (&raw const DEFAULT_CTYPE).addr(),
            );
            (core::ptr::without_provenance_mut(address), true)
        }
    }
}

// musl src/locale/{uselocale,freelocale,newlocale}.c. Only opaque handles are read.
#[kani::proof]
#[kani::unwind(6)]
#[kani::stub(super::record, record_word)]
#[kani::stub(super::free, drop_locale)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn locale_lifetimes() {
    let (before, after, release, index, a, b): (i32, i32, bool, u8, usize, usize) = kani::any();
    let (previous, _) = handle(false);
    let (arg, allocated) = handle(!release);
    let at = usize::from(index) % CATEGORIES;
    let first = core::ptr::without_provenance_mut(a);
    let second = core::ptr::without_provenance_mut(b);
    GLOBAL.maps[at].store(first, Ordering::Relaxed);
    DEFAULT.maps[at].store(second, Ordering::Relaxed);
    SELECTED.store(previous, Ordering::Relaxed);
    unsafe {
        calls::ERRNO = before;
        RELEASE_ERRNO = (before, after);
    }
    if release {
        kani::assume(!allocated || previous != arg);
        unsafe { freelocale(arg) };
        let observed = unsafe { RELEASE };
        kani::assert(
            observed == allocated.then_some(arg.addr()),
            "freelocale releases only allocated handles",
        );
        assert!(
            SELECTED.load(Ordering::Relaxed) == previous
                && unsafe { calls::ERRNO } == if allocated { after } else { before }
        );
    } else {
        let got = unsafe { __uselocale(arg) };
        let expected = if arg.is_null() {
            previous
        } else if arg == global() {
            null_mut()
        } else {
            arg
        };
        kani::assert(
            SELECTED.load(Ordering::Relaxed) == expected,
            "uselocale installs the requested locale or leaves the selector alone",
        );
        assert!(
            got == if previous.is_null() {
                global()
            } else {
                previous
            }
        );
        let observed = unsafe { RELEASE };
        assert!(observed.is_none() && unsafe { calls::ERRNO } == before);
    }
    assert!(
        GLOBAL.maps[at].load(Ordering::Relaxed) == first
            && DEFAULT.maps[at].load(Ordering::Relaxed) == second
    );
}

#[repr(C, align(16))]
struct LocaleRoom {
    front: [usize; 2],
    image: core::mem::MaybeUninit<Locale>,
    back: usize,
}
const _: () = assert!(core::mem::offset_of!(LocaleRoom, image) == 16);
static mut DUP_ALLOC: (Option<usize>, *mut Locale, i32, i32) = (None, null_mut(), 0, 0);

unsafe extern "C" fn alloc_locale(size: usize) -> *mut core::ffi::c_void {
    unsafe {
        let (last, out, before, after) = DUP_ALLOC;
        kani::assert(
            last.is_none() && calls::ERRNO == before,
            "duplocale allocator sees caller errno exactly once",
        );
        DUP_ALLOC.0 = Some(size);
        calls::ERRNO = after;
        out.cast()
    }
}

fn category_map(maps: &[Map; 18], choice: u8) -> *mut Map {
    match usize::from(choice % 20) {
        0 => null_mut(),
        1 => (&raw const C_UTF8).cast_mut(),
        i => (&raw const maps[i - 2]).cast_mut(),
    }
}

// musl src/locale/duplocale.c: one allocation and an image of six category pointers.
#[kani::proof]
#[kani::unwind(20)]
#[kani::stub(velc_alloc::private::malloc, alloc_locale)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn duplicate_locale() {
    use core::mem::MaybeUninit;
    let (choice, slot, before, after, fail): (u8, u8, i32, i32, bool) = kani::any();
    let [live_codes, global_codes, default_codes]: [[u8; 6]; 3] = kani::any();
    let (front, back): ([usize; 2], usize) = kani::any();
    // Only the map addresses and their equality matter. Use enough live
    // representatives for any aliasing pattern of the three six-slot images.
    let maps: [Map; 18] = core::array::from_fn(|_| unsafe { core::ptr::read(&raw const C_UTF8) });
    let live = Locale::first(null());
    for i in 0..6 {
        live.maps[i].store(category_map(&maps, live_codes[i]), Ordering::Relaxed);
        GLOBAL.maps[i].store(category_map(&maps, global_codes[i]), Ordering::Relaxed);
        DEFAULT.maps[i].store(category_map(&maps, default_codes[i]), Ordering::Relaxed);
    }
    DEFAULT_CTYPE.maps[0].store(category_map(&maps, default_codes[0]), Ordering::Relaxed);
    let at = usize::from(slot) % CATEGORIES;
    let (arg, want) = match choice % 6 {
        0 => (global(), category_map(&maps, global_codes[at])),
        1 => ((&raw const POSIX).cast_mut(), null_mut()),
        2 => (
            (&raw const UTF8).cast_mut(),
            if at == 0 {
                (&raw const C_UTF8).cast_mut()
            } else {
                null_mut()
            },
        ),
        3 => (
            (&raw const DEFAULT).cast_mut(),
            category_map(&maps, default_codes[at]),
        ),
        4 => (
            (&raw const DEFAULT_CTYPE).cast_mut(),
            if at == 0 {
                category_map(&maps, default_codes[0])
            } else {
                null_mut()
            },
        ),
        _ => (
            (&raw const live).cast_mut(),
            category_map(&maps, live_codes[at]),
        ),
    };
    let mut room = LocaleRoom {
        front,
        image: MaybeUninit::uninit(),
        back,
    };
    let target = if fail {
        null_mut()
    } else {
        room.image.as_mut_ptr()
    };
    unsafe {
        calls::ERRNO = before;
        DUP_ALLOC = (None, target, before, after);
        let result = __duplocale(arg);
        let allocation = DUP_ALLOC.0;
        assert!(allocation == Some(6 * size_of::<usize>()) && result == target);
        if !fail {
            kani::assert(
                room.image.assume_init_ref().maps[at].load(Ordering::Relaxed) == want,
                "duplocale copies every selected category pointer",
            );
        }
        assert!(
            calls::ERRNO == after
                && room.front[0] == front[0]
                && room.front[1] == front[1]
                && room.back == back
        );
        assert!(live.maps[at].load(Ordering::Relaxed) == category_map(&maps, live_codes[at]));
        assert!(GLOBAL.maps[at].load(Ordering::Relaxed) == category_map(&maps, global_codes[at]));
        assert!(DEFAULT.maps[at].load(Ordering::Relaxed) == category_map(&maps, default_codes[at]));
    }
}
