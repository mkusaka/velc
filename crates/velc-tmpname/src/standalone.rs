#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Obsolete temporary-name generators. They only report that a name did not
//! exist; the inherent creation race is part of the interface.
use core::{
    ffi::{CStr, c_char},
    ptr,
};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::{error, raw, set_errno};

const ENOENT: i32 = 2;
const PATH_MAX: usize = 4096;
#[repr(C)]
struct Time {
    sec: i64,
    nsec: i64,
}
unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__clock_gettime")]
    fn clock_gettime(id: i32, time: *mut Time) -> i32;
    fn strdup(s: *const c_char) -> *mut c_char;
}

verus! {
/// One name character: five bits select one of `A..=P` or `a..=p`.
fn letter(seed: u64) -> (r: u8)
    ensures 65 <= r <= 80 || 97 <= r <= 112,
{
    assert(seed & 15 <= 15) by(bit_vector);
    assert(seed & 16 == 0 || seed & 16 == 16) by(bit_vector);
    65 + (seed & 15) as u8 + ((seed & 16) as u8) * 2
}

/// Length of `dir/prefix_XXXXXX`, or None when it does not fit PATH_MAX.
fn joined(dir: usize, prefix: usize) -> (r: Option<usize>)
    ensures
        r.is_some() == (dir as int + prefix as int + 8 < 4096),
        r.is_some() ==> r.unwrap() as int == dir as int + prefix as int + 8,
{
    if dir >= 4096 || prefix >= 4096 || dir + prefix + 8 >= 4096 { None }
    else { Some(dir + prefix + 8) }
}
}

fn fill(name: &mut [u8]) {
    let mut now = Time { sec: 0, nsec: 0 };
    // SAFETY: valid output; gettid has no arguments.
    let tid = unsafe {
        clock_gettime(0, &mut now);
        raw(186, [0; 6]) as u64
    };
    let mut seed = (now.sec as u64)
        .wrapping_add(now.nsec as u64)
        .wrapping_add(tid.wrapping_mul(65537));
    for b in name {
        *b = letter(seed);
        seed >>= 5;
    }
}

/// Fills the six variable characters of another unit's temporary name.
/// # Safety
/// `name` is writable for six bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_temp_letters(name: *mut u8) {
    // SAFETY: the caller's contract.
    fill(unsafe { core::slice::from_raw_parts_mut(name, 6) });
}
core::arch::global_asm!(".hidden __velc_temp_letters");

/// `path` is terminated. Only a definite ENOENT makes the name usable.
fn absent(path: &[u8]) -> bool {
    let mut one = 0u8;
    // SAFETY: terminated path and a one-byte output buffer.
    error(unsafe {
        raw(
            89,
            [
                path.as_ptr().expose_provenance(),
                (&raw mut one).expose_provenance(),
                1,
                0,
                0,
                0,
            ],
        )
    }) == ENOENT
}

/// # Safety
/// `buf` is null or writable for L_tmpnam (20) bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tmpnam(buf: *mut c_char) -> *mut c_char {
    static mut SHARED: [c_char; 20] = [0; 20];
    let mut name = *b"/tmp/tmpnam_XXXXXX\0";
    for _ in 0..100 {
        fill(&mut name[12..18]);
        if absent(&name) {
            let out = if buf.is_null() {
                (&raw mut SHARED).cast()
            } else {
                buf
            };
            // SAFETY: both destinations hold at least 19 bytes.
            unsafe { ptr::copy_nonoverlapping(name.as_ptr(), out.cast(), name.len()) };
            return out;
        }
    }
    ptr::null_mut()
}

/// # Safety
/// Each argument is null or a readable C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tempnam(dir: *const c_char, prefix: *const c_char) -> *mut c_char {
    // SAFETY: nonnull arguments are C strings.
    let text = |p: *const c_char, other: &'static CStr| unsafe {
        if p.is_null() {
            other
        } else {
            CStr::from_ptr(p)
        }
        .to_bytes()
    };
    let (dir, prefix) = (text(dir, c"/tmp"), text(prefix, c"temp"));
    let Some(end) = joined(dir.len(), prefix.len()) else {
        set_errno(36);
        return ptr::null_mut();
    };
    let mut path = [0u8; PATH_MAX];
    path[..dir.len()].copy_from_slice(dir);
    path[dir.len()] = b'/';
    path[dir.len() + 1..end - 7].copy_from_slice(prefix);
    path[end - 7] = b'_';
    for _ in 0..100 {
        fill(&mut path[end - 6..end]);
        if absent(&path[..end + 1]) {
            // SAFETY: the path is terminated within the buffer.
            return unsafe { strdup(path.as_ptr().cast()) };
        }
    }
    ptr::null_mut()
}

/// # Safety
/// `template` is a writable C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mktemp(template: *mut c_char) -> *mut c_char {
    // SAFETY: the caller supplies a writable C string.
    let name = unsafe {
        let n = CStr::from_ptr(template).to_bytes().len();
        core::slice::from_raw_parts_mut(template.cast::<u8>(), n + 1)
    };
    let end = name.len() - 1;
    if !name[..end].ends_with(b"XXXXXX") {
        name[0] = 0;
        set_errno(22);
        return template;
    }
    for _ in 0..100 {
        fill(&mut name[end - 6..end]);
        let mut status = [0u64; 32];
        // SAFETY: terminated path; the buffer exceeds the kernel stat size.
        let e = error(unsafe {
            raw(
                4,
                [
                    name.as_ptr().expose_provenance(),
                    status.as_mut_ptr().expose_provenance(),
                    0,
                    0,
                    0,
                    0,
                ],
            )
        });
        if e != 0 {
            set_errno(e);
            if e != ENOENT {
                name[0] = 0;
            }
            return template;
        }
    }
    name[0] = 0;
    set_errno(17);
    template
}
