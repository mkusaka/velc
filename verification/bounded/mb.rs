//! Conversion of one character. The reference functions are the algorithms of
//! musl 1.2.6, so for every input these harnesses compare the result, the
//! written values, the state and errno. A character has at most 4 bytes and
//! the state is a number, so the bounds leave out nothing.
use super::uchar::{c16rtomb, mbrtoc16};
use super::*;

// musl src/multibyte/mbsinit.c inspects only the first unsigned word.
#[kani::proof]
#[kani::stub(crate::errno::__errno_location, error)]
fn initial_state() {
    let (word, reserved, before, missing): (u32, u32, i32, bool) = kani::any();
    let state = State { word, reserved };
    let at = if missing {
        core::ptr::null()
    } else {
        &raw const state
    };
    unsafe { ERROR = before };
    kani::assert(
        unsafe { mbsinit(at) } == i32::from(missing || word == 0),
        "mbsinit inspects only the first state word",
    );
    assert!(state.word == word && state.reserved == reserved && unsafe { ERROR } == before);
}

static mut ERROR: i32 = 0;
static mut UTF: bool = false;

unsafe extern "C" fn error() -> *mut i32 {
    &raw mut ERROR
}

fn utf() -> bool {
    // SAFETY: the harness has one thread.
    unsafe { UTF }
}

/// `R`, `C`, `D`, `E` and `F` of `internal.h`, which make `bittab`.
fn first_state(b: u8) -> u32 {
    let r = |a: u32, b: u32| {
        (if a == 0x80 {
            0x40u32.wrapping_sub(b)
        } else {
            0u32.wrapping_sub(a)
        }) << 23
    };
    let x = u32::from(b);
    let any = r(0x80, 0xc0);
    match b {
        0xc2..=0xdf => any | (x - 0xc0),
        0xe0..=0xef => {
            let x = x - 0xe0;
            (match x {
                0 => r(0xa0, 0xc0),
                0xd => r(0x80, 0xa0),
                _ => any,
            }) | any >> 6
                | x
        }
        _ => {
            let x = x - 0xf0;
            (match x {
                0 => r(0x90, 0xc0),
                4 => r(0x80, 0x90),
                _ => any,
            }) | any >> 6
                | any >> 12
                | x
        }
    }
}

const ILSEQ: usize = usize::MAX;

/// `mbrtowc` of musl on the bytes of `s`; `None` is a null pointer.
fn musl_mbrtowc(wc: &mut i32, s: Option<&[u8]>, st: &mut u32, errno: &mut i32) -> usize {
    let mut fail = |st: &mut u32| {
        *st = 0;
        *errno = 84;
        ILSEQ
    };
    let mut c = *st;
    let Some(s) = s else {
        return if c != 0 { fail(st) } else { 0 };
    };
    if s.is_empty() {
        return usize::MAX - 1;
    }
    let mut at = 0;
    if c == 0 {
        if s[0] < 0x80 {
            *wc = i32::from(s[0]);
            return usize::from(s[0] != 0);
        }
        if !utf() {
            *wc = 0xdfff & i32::from(s[0] as i8);
            return 1;
        }
        if s[0].wrapping_sub(0xc2) > 0xf4 - 0xc2 {
            return fail(st);
        }
        c = first_state(s[0]);
        at = 1;
    }
    if at < s.len() {
        let b = u32::from(s[at]) >> 3;
        let high = b.wrapping_sub(0x10) | b.wrapping_add((c as i32 >> 26) as u32);
        if high & !7 != 0 {
            return fail(st);
        }
        loop {
            c = c << 6 | u32::from(s[at]).wrapping_sub(0x80);
            at += 1;
            if c & 1 << 31 == 0 {
                *st = 0;
                *wc = c as i32;
                return at;
            }
            if at == s.len() {
                break;
            }
            if u32::from(s[at]).wrapping_sub(0x80) >= 0x40 {
                return fail(st);
            }
        }
    }
    *st = c;
    usize::MAX - 1
}

fn musl_wcrtomb(s: &mut [u8; 4], wc: i32, errno: &mut i32) -> usize {
    let c = wc as u32;
    let tail = |shift: u32| 0x80 | (c >> shift & 0x3f) as u8;
    if c < 0x80 {
        s[0] = c as u8;
        1
    } else if !utf() {
        if c.wrapping_sub(0xdf80) >= 0x80 {
            *errno = 84;
            return ILSEQ;
        }
        s[0] = c as u8;
        1
    } else if c < 0x800 {
        (s[0], s[1]) = (0xc0 | (c >> 6) as u8, tail(0));
        2
    } else if c < 0xd800 || c.wrapping_sub(0xe000) < 0x2000 {
        (s[0], s[1], s[2]) = (0xe0 | (c >> 12) as u8, tail(6), tail(0));
        3
    } else if c.wrapping_sub(0x10000) < 0x100000 {
        *s = [0xf0 | (c >> 18) as u8, tail(12), tail(6), tail(0)];
        4
    } else {
        *errno = 84;
        ILSEQ
    }
}

/// Chooses the locale and an old errno, and returns the errno.
fn setup() -> i32 {
    // SAFETY: the harness has one thread.
    unsafe {
        UTF = kani::any();
        ERROR = kani::any();
        ERROR
    }
}

/// The state after any start of a character.
fn any_state() -> u32 {
    let start: [u8; 3] = kani::any();
    let n = kani::any_where(|n: &usize| *n <= 3);
    let mut w = 0;
    if n != 0 && utf() {
        let (mut c, mut e) = (0, 0);
        musl_mbrtowc(&mut c, Some(&start[..n]), &mut w, &mut e);
    }
    w
}

/// Bytes at the end of an object, so that no byte after them can be read.
fn any_bytes(all: &[u8; 5]) -> Option<&[u8]> {
    let from = kani::any_where(|n: &usize| *n <= 5);
    if kani::any() {
        None
    } else {
        Some(&all[from..])
    }
}

fn source(s: Option<&[u8]>) -> (*const u8, usize) {
    s.map_or((null(), kani::any()), |s| (s.as_ptr(), s.len()))
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, error)]
#[kani::stub(mode, utf)]
#[kani::unwind(7)]
fn read_character() {
    let mut errno = setup();
    let all = kani::any();
    let s = any_bytes(&all);
    let (p, n) = source(s);
    let mut word = any_state();
    let mut state = State {
        word,
        reserved: kani::any(),
    };
    let old: i32 = kani::any();
    let (mut a, mut b) = (old, old);
    let write: bool = kani::any();
    // SAFETY: the pointers are valid or null.
    let r = unsafe {
        let to = if write {
            &raw mut a
        } else {
            core::ptr::null_mut()
        };
        mbrtowc(to, p, n, &mut state)
    };
    assert!(r == musl_mbrtowc(&mut b, s, &mut word, &mut errno));
    assert!(a == if write { b } else { old });
    assert!(state.word == word && errno == unsafe { ERROR });
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, error)]
#[kani::stub(mode, utf)]
fn write_character() {
    let mut errno = setup();
    let old: [u8; 4] = kani::any();
    let (mut a, mut b) = (old, old);
    let c: i32 = kani::any();
    // SAFETY: the buffer has room for every character.
    let r = unsafe { wcrtomb(a.as_mut_ptr(), c, core::ptr::null_mut()) };
    assert!(r == musl_wcrtomb(&mut b, c, &mut errno));
    assert!(a == b && errno == unsafe { ERROR });
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, error)]
#[kani::stub(mode, utf)]
#[kani::unwind(7)]
fn read_utf16() {
    let mut errno = setup();
    let all = kani::any();
    let s = any_bytes(&all);
    let (p, n) = source(s);
    let mut word = if kani::any() {
        kani::any_where(|w: &u32| 0xdc00 <= *w && *w < 0xe000)
    } else {
        any_state()
    };
    let mut state = State {
        word,
        reserved: kani::any(),
    };
    let old: u16 = kani::any();
    let mut a = old;
    let write: bool = kani::any();
    // SAFETY: the pointers are valid or null.
    let r = unsafe {
        let to = if write {
            &raw mut a
        } else {
            core::ptr::null_mut()
        };
        mbrtoc16(to, p, n, &mut state)
    };
    let mut out = None;
    let expected = if (word as i32) > 0 {
        out = Some(word as u16);
        word = 0;
        usize::MAX - 2
    } else {
        let mut wc = 0;
        let r = musl_mbrtowc(&mut wc, Some(s.unwrap_or(&[0])), &mut word, &mut errno);
        if r <= 4 {
            if wc >= 0x10000 {
                word = (wc as u32 & 0x3ff) + 0xdc00;
                wc = 0xd7c0 + (wc >> 10);
            }
            out = Some(wc as u16);
        }
        r
    };
    assert!(r == expected && state.word == word && errno == unsafe { ERROR });
    assert!(
        a == if write && s.is_some() {
            out.unwrap_or(old)
        } else {
            old
        }
    );
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, error)]
#[kani::stub(mode, utf)]
fn write_utf16() {
    let mut errno = setup();
    let c: u16 = kani::any();
    let mut word = if kani::any() {
        (kani::any_where(|h: &u32| 0xd800 <= *h && *h < 0xdc00) - 0xd7c0) << 10
    } else {
        0
    };
    let mut state = State { word, reserved: 0 };
    let old: [u8; 4] = kani::any();
    let (mut a, mut b) = (old, old);
    let null = kani::any();
    // SAFETY: the buffer has room for every character.
    let r = unsafe {
        let to = if null {
            core::ptr::null_mut()
        } else {
            a.as_mut_ptr()
        };
        c16rtomb(to, c, &mut state)
    };
    let high = u32::from(c).wrapping_sub(0xd800) < 0x400;
    let low = u32::from(c).wrapping_sub(0xdc00) < 0x400;
    let expected = if null && word == 0 {
        1
    } else if !null && word == 0 && high {
        word = (u32::from(c) - 0xd7c0) << 10;
        0
    } else if null || word != 0 && !low {
        word = 0;
        errno = 84;
        ILSEQ
    } else {
        let wc = if word == 0 {
            u32::from(c)
        } else {
            word + u32::from(c) - 0xdc00
        };
        word = 0;
        musl_wcrtomb(&mut b, wc as i32, &mut errno)
    };
    assert!(r == expected && state.word == word);
    assert!(a == b && errno == unsafe { ERROR });
}
