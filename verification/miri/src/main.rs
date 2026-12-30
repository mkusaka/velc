use std::cell::Cell;
use std::ffi::{CStr, c_char, c_void};
use std::mem::MaybeUninit;
use std::ptr;
use velc_regex::{Regex, regcomp, regerror, regexec, regfree};

mod wide_classes;

thread_local! { static UTF: Cell<bool> = const { Cell::new(false) }; }

#[unsafe(no_mangle)]
extern "C" fn __ctype_get_mb_cur_max() -> usize {
    if UTF.get() { 4 } else { 1 }
}

#[unsafe(no_mangle)]
extern "C" fn __velc_lctrans(s: *const c_char, _: i32, _: *const c_void) -> *const c_char {
    s
}

// Regex only requests one character, with a positive bound and an output slot.
#[unsafe(no_mangle)]
unsafe extern "C" fn mbtowc(out: *mut i32, s: *const u8, n: usize) -> i32 {
    assert!(n > 0);
    let first = unsafe { s.read() };
    if first < 128 || !UTF.get() {
        let c = if first < 128 {
            first as i32
        } else {
            0xdf00 + first as i32
        };
        unsafe { out.write(c) };
        return i32::from(first != 0);
    }
    let width = match first {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return -1,
    };
    if width > n {
        return -1;
    }
    let mut bytes = [0; 4];
    for (i, b) in bytes[..width].iter_mut().enumerate() {
        *b = unsafe { s.add(i).read() };
        if i > 0 && *b & 0xc0 != 0x80 {
            return -1;
        }
    }
    match std::str::from_utf8(&bytes[..width]) {
        Ok(s) => {
            unsafe { out.write(s.chars().next().unwrap() as i32) };
            width as i32
        }
        Err(_) => -1,
    }
}

struct Compiled(*const Regex);
// POSIX permits simultaneous regexec; the driver joins before regfree.
unsafe impl Sync for Compiled {}

impl Compiled {
    fn search(&self, s: &CStr, count: usize, flags: i32, slots: usize) -> i32 {
        fn output<T>(slots: &mut [MaybeUninit<T>]) -> *mut T {
            slots.as_mut_ptr().cast()
        }
        let mut matches = vec![MaybeUninit::uninit(); slots].into_boxed_slice();
        unsafe { regexec(self.0, s.as_ptr(), count, output(&mut matches), flags) }
    }
}

fn regex(p: &CStr, s: &CStr, cflags: i32, eflags: i32, n: usize) {
    let mut storage = MaybeUninit::uninit();
    let re = storage.as_mut_ptr();
    let mut status = unsafe { regcomp(re, p.as_ptr(), cflags) };
    if status == 0 {
        status = Compiled(re).search(s, n, eflags, n);
        unsafe { regfree(re) };
    }
    // Like regex/edges.c, no extra byte is available to the truncating copy.
    let mut message = [MaybeUninit::<u8>::uninit(); 3];
    let n = unsafe { regerror(status, re, message.as_mut_ptr().cast(), message.len()) };
    assert!(n > message.len());
    assert_eq!(unsafe { message[2].assume_init() }, 0);
}

fn unescape(line: &str) -> Vec<u8> {
    let mut line = line.as_bytes();
    let mut out = Vec::new();
    while let Some((&b, tail)) = line.split_first() {
        line = tail;
        out.push(match (b, line) {
            (b'\\', [b'\\', rest @ ..]) => {
                line = rest;
                b'\\'
            }
            (b'\\', [b'x', a, b, rest @ ..]) => {
                line = rest;
                let digit = |b: u8| (b as char).to_digit(16).unwrap() as u8;
                digit(*a) * 16 + digit(*b)
            }
            (b'\\', _) => panic!("malformed corpus escape"),
            _ => b,
        });
    }
    out
}

fn corpus(rows: impl Iterator<Item = &'static str>, backrefs: bool) {
    let mut cases = 0;
    for line in rows {
        let bytes = unescape(line);
        let header = |i| bytes.get(i).copied().unwrap_or(0);
        let tail = bytes.get(4..).unwrap_or_default();
        let mut halves = tail.splitn(2, |&b| b == 0);
        let pattern = halves.next().unwrap();
        let subject = halves
            .next()
            .unwrap_or_default()
            .split(|&b| b == 0)
            .next()
            .unwrap();
        // The selected regressions have short subjects and no recursive backreference.
        if pattern.len() > 24
            || subject.len() > if backrefs { 5 } else { 12 }
            || pattern.contains(&b'{')
            || (!backrefs
                && pattern
                    .windows(2)
                    .any(|p| p[0] == b'\\' && matches!(p[1], b'1'..=b'9')))
        {
            continue;
        }
        UTF.set(header(2) & 1 != 0);
        let p = std::ffi::CString::new(pattern).unwrap();
        let s = std::ffi::CString::new(subject).unwrap();
        regex(
            &p,
            &s,
            (header(0) & 15).into(),
            (header(1) & 3).into(),
            usize::from(header(3) % 9),
        );
        cases += 1;
    }
    assert!(cases > 0);
    println!("regex corpus rows run: {cases}");
    UTF.set(false);
}

fn main() {
    let wrong = std::env::args().nth(1);
    wide_classes::check(wrong.as_deref() == Some("unterminated-class"));
    let mut storage = MaybeUninit::uninit();
    let re = storage.as_mut_ptr();
    assert_eq!(unsafe { regcomp(re, c"(a|ab)(c|bcd)(d*)".as_ptr(), 1) }, 0);
    let shared = Compiled(re);
    if wrong.as_deref() == Some("short-matches") {
        // Wrong version: one slot short; Miri must reject the second store.
        shared.search(c"abcd", 2, 0, 1);
        panic!("short match array was not rejected");
    }
    std::thread::scope(|scope| {
        scope.spawn(|| assert_eq!(shared.search(c"abcd", 4, 0, 4), 0));
        assert_eq!(shared.search(c"zabcd", 4, 0, 4), 0);
    });
    unsafe { regfree(re) };

    regex(c"\\(a\\)\\1", c"aa", 0, 0, 2);
    regex(c"[", c"", 1, 0, 0);
    unsafe { regerror(1, ptr::null(), ptr::null_mut(), 0) };
    corpus(
        include_str!("../../../tests/fuzz/corpus/regex.txt")
            .lines()
            .take(32),
        false,
    );
    corpus(
        include_str!("../../../tests/fuzz/regress/regex.txt")
            .lines()
            .skip(15)
            .take(7),
        true,
    );
}
