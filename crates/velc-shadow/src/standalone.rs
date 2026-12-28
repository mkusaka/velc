#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Shadow password lookup by name, in per-user TCB files or /etc/shadow.
//! A hostile user may own the TCB directory, so its file is opened without
//! following links or blocking and must be regular. Nothing is allocated for
//! file contents.
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod cancel;
use cancel::point;
use gate::{errno, error, publish, raw, set_errno, word};
use velc_base::gate;

#[repr(C)]
pub struct Spwd {
    name: *mut c_char,
    password: *mut c_char,
    numbers: [i64; 7],
}
const _: () = assert!(size_of::<Spwd>() == 72);
#[repr(C)]
struct Cleanup {
    words: [usize; 3],
}
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut c_void;
    fn fdopen(fd: i32, mode: *const c_char) -> *mut c_void;
    fn fgets(out: *mut c_char, size: i32, f: *mut c_void) -> *mut c_char;
    fn fclose(f: *mut c_void) -> i32;
    fn _pthread_cleanup_push(
        node: *mut Cleanup,
        run: unsafe extern "C" fn(*mut c_void),
        arg: *mut c_void,
    );
    fn _pthread_cleanup_pop(node: *mut Cleanup, run: i32);
}

const EINVAL: i32 = 22;
const ERANGE: i32 = 34;
const LINE: usize = 256;
#[cfg(target_arch = "aarch64")]
const MODE: usize = 16;
#[cfg(target_arch = "x86_64")]
const MODE: usize = 24;

verus! {
fn missing(e: i32) -> (r: bool)
    ensures r == (e == 2 || e == 20),
{ e == 2 || e == 20 }
fn regular(mode: u32) -> (r: bool)
    ensures r == (mode & 0xf000 == 0x8000),
{ mode & 0xf000 == 0x8000 }
/// The buffer must hold the name and a minimum of record text.
fn roomy(size: usize, name: usize) -> (r: bool)
    ensures r == (size as int >= name as int + 100),
{ size >= 100 && size - 100 >= name }
}

/// Numeric field at `at`; an empty one is -1. Stops at the first other byte.
fn number(line: &[u8], at: &mut usize) -> i64 {
    let peek = |i: usize| line.get(i).copied().unwrap_or(0);
    if matches!(peek(*at), b':' | b'\n') {
        return -1;
    }
    let mut n = 0i64;
    while peek(*at).is_ascii_digit() {
        n = n.wrapping_mul(10).wrapping_add(i64::from(peek(*at) - b'0'));
        *at += 1;
    }
    n
}

/// Terminate the field that begins at `from` and give the start of the next.
fn cut(line: &mut [u8], from: usize) -> Option<usize> {
    let end = from + line.get(from..)?.iter().position(|b| *b == b':')?;
    *line.get_mut(end)? = 0;
    Some(end + 1)
}

/// Parse one line and terminate its text fields. After a failure `line` and
/// `out` have what was read up to there, as in musl.
fn parse(line: &mut [u8], out: &mut Spwd) -> Option<()> {
    let base = line.as_mut_ptr();
    out.name = base.cast();
    let password = cut(line, 0)?;
    out.password = base.wrapping_add(password).cast();
    let numbers = cut(line, password)?;
    let rest = line.get(numbers..)?;
    let mut at = 0;
    for (i, field) in out.numbers.iter_mut().enumerate() {
        *field = number(rest, &mut at);
        let end = if i == 6 { b'\n' } else { b':' };
        if rest.get(at) != Some(&end) {
            return None;
        }
        at += 1;
    }
    Some(())
}

unsafe extern "C" fn close_stream(f: *mut c_void) {
    // SAFETY: registered with the open stream only.
    unsafe {
        fclose(f);
    }
}

/// Open the record source. Err(0) means that no source exists.
fn source(name: &[u8]) -> Result<*mut c_void, i32> {
    const HEAD: &[u8] = b"/etc/tcb/";
    const TAIL: &[u8] = b"/shadow\0";
    let mut path = [0u8; 275];
    if HEAD.len() + name.len() + TAIL.len() > path.len() {
        return Err(EINVAL);
    }
    for (to, from) in path.iter_mut().zip(HEAD.iter().chain(name).chain(TAIL)) {
        *to = *from;
    }
    #[cfg(target_arch = "aarch64")]
    const FLAGS: usize = 0x80000 | 0x800 | 0o100000;
    #[cfg(target_arch = "x86_64")]
    const FLAGS: usize = 0x80000 | 0x800 | 0o400000;
    // SAFETY: terminated paths, live buffers, and a descriptor owned here.
    unsafe {
        let fd = publish(point(
            2,
            [path.as_ptr().expose_provenance(), FLAGS, 0, 0, 0, 0],
        )) as i32;
        if fd >= 0 {
            let mut status = [0u8; 256];
            set_errno(EINVAL);
            let e = error(raw(
                5,
                [
                    word(fd),
                    status.as_mut_ptr().expose_provenance(),
                    0,
                    0,
                    0,
                    0,
                ],
            ));
            if e != 0 {
                set_errno(e);
            } else {
                let mode = u32::from_ne_bytes([
                    status[MODE],
                    status[MODE + 1],
                    status[MODE + 2],
                    status[MODE + 3],
                ]);
                if regular(mode) {
                    let f = fdopen(fd, c"rb".as_ptr());
                    if !f.is_null() {
                        return Ok(f);
                    }
                }
            }
            raw(3, [word(fd), 0, 0, 0, 0, 0]);
            return Err(errno());
        }
        if !missing(errno()) {
            return Err(errno());
        }
        let f = fopen(c"/etc/shadow".as_ptr(), c"rbe".as_ptr());
        if !f.is_null() {
            return Ok(f);
        }
        Err(if missing(errno()) { 0 } else { errno() })
    }
}

/// # Safety
/// `name` is a C string; `buf` is writable for `size` bytes; `out` and
/// `found` are writable. On success the record points into `buf`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getspnam_r(
    name: *const c_char,
    out: *mut Spwd,
    buf: *mut c_char,
    size: usize,
    found: *mut *mut Spwd,
) -> i32 {
    let saved = errno();
    let fail = |e| {
        set_errno(e);
        e
    };
    // SAFETY: the caller's contract.
    let name = unsafe {
        found.write(ptr::null_mut());
        CStr::from_ptr(name).to_bytes()
    };
    // `contains` would need the memchr of core, which is not linked.
    #[allow(clippy::manual_contains)]
    if matches!(name.first(), None | Some(b'.')) || name.iter().any(|b| *b == b'/') {
        return fail(EINVAL);
    }
    if !roomy(size, name.len()) {
        return fail(ERANGE);
    }
    let f = match source(name) {
        Ok(f) => f,
        Err(e) => return if e == 0 { 0 } else { fail(e) },
    };
    let mut status = 0;
    let mut skip = false;
    let mut node = Cleanup { words: [0; 3] };
    // SAFETY: the stream stays open until the matching pop, which closes it.
    unsafe {
        _pthread_cleanup_push(&raw mut node, close_stream, f);
        while !fgets(buf, size.min(i32::MAX as usize) as i32, f).is_null() {
            let n = CStr::from_ptr(buf).to_bytes().len();
            if n == 0 {
                break;
            }
            let line = core::slice::from_raw_parts_mut(buf.cast::<u8>(), n);
            let whole = line.last() == Some(&b'\n');
            if skip || !line.starts_with(name) || line.get(name.len()) != Some(&b':') {
                skip = !whole;
                continue;
            }
            if !whole {
                status = ERANGE;
                break;
            }
            if parse(line, &mut *out).is_some() {
                found.write(out);
                break;
            }
        }
        _pthread_cleanup_pop(&raw mut node, 1);
    }
    set_errno(if status != 0 { status } else { saved });
    status
}

/// # Safety
/// `name` is a C string. The result refers to shared static storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getspnam(name: *const c_char) -> *mut Spwd {
    static mut RECORD: Spwd = Spwd {
        name: ptr::null_mut(),
        password: ptr::null_mut(),
        numbers: [0; 7],
    };
    static mut TEXT: *mut c_char = ptr::null_mut();
    let saved = errno();
    let mut found = ptr::null_mut();
    // SAFETY: C callers serialize this non-reentrant function.
    unsafe {
        if TEXT.is_null() {
            TEXT = malloc(LINE).cast();
        }
        if TEXT.is_null() {
            return ptr::null_mut();
        }
        let e = getspnam_r(name, &raw mut RECORD, TEXT, LINE, &raw mut found);
        set_errno(if e != 0 { e } else { saved });
    }
    found
}
