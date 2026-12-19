//! Private SHA-512 crypt interoperability. Not a dispatcher or recommendation
//! for new applications. Procedure and self-test from the pinned public-domain
//! musl crypt_sha512.c, SHA-256 7148156d195d9bef7eb57a1b2108439679a02372d0fac418004722513bd7b95c.
use crate::Sha512;
use core::{ffi::c_char, ptr, slice};
use vstd::prelude::*;

#[path = "perm.rs"]
mod perm;
use perm::PERM;

unsafe extern "C" {
    fn strtoul(s: *const c_char, end: *mut *mut c_char, base: i32) -> usize;
}

const KEY_MAX: usize = 256;
const SALT_MAX: usize = 16;
const DEFAULT_ROUNDS: usize = 5000;
const B64: &[u8; 64] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const FAIL: &[u8; 2] = b"*\0";
const TEST_INPUT: &[u8] = b"Xy01@#\x01\x02\x80\x7f\xff\r\n\x81\t !";
const TEST_SALT: &[u8] = b"abc0123456789";
const TEST_HASH: &[u8] =
    b"$6$rounds=1234$abc0123456789$BCpt8zLrc/RcyuXmCDOE1ALqMXB2MH6n1g891HhFj8.w7LxGv.FTkqq6Vxc/km3Y0jE0j24jY5PIv/oOu6reg1\0";

verus! {
#[inline(always)]
fn explicit_rounds(parsed: usize) -> (r: Option<usize>)
    ensures r.is_some() == (parsed <= 9_999_999),
        r.is_some() ==> r.unwrap()==if parsed < 1000 {1000usize}else{parsed},
{
    if parsed > 9_999_999 {
        None
    } else if parsed < 1000 {
        Some(1000)
    } else {
        Some(parsed)
    }
}
}

fn repeat_hash(h: &mut Sha512, mut n: usize, digest: &[u8; 64]) {
    while n > 64 {
        h.update(digest);
        n -= 64;
    }
    h.update(&digest[..n]);
}

fn hash(key: &[u8], salt: &[u8], rounds: usize) -> [u8; 64] {
    let mut h = Sha512::new();
    h.update(key);
    h.update(salt);
    h.update(key);
    let b = h.finish();
    let mut h = Sha512::new();
    h.update(key);
    h.update(salt);
    repeat_hash(&mut h, key.len(), &b);
    let mut bits = key.len();
    while bits != 0 {
        h.update(if bits & 1 != 0 { &b } else { key });
        bits >>= 1;
    }
    let mut a = h.finish();

    let mut h = Sha512::new();
    for _ in 0..key.len() {
        h.update(key);
    }
    let dp = h.finish();
    let mut h = Sha512::new();
    for _ in 0..16 + usize::from(a[0]) {
        h.update(salt);
    }
    let ds = h.finish();
    for i in 0..rounds {
        let mut h = Sha512::new();
        if i & 1 != 0 {
            repeat_hash(&mut h, key.len(), &dp);
        } else {
            h.update(&a);
        }
        if i % 3 != 0
            && let Some(prefix) = ds.get(..salt.len())
        {
            h.update(prefix);
        }
        if i % 7 != 0 {
            repeat_hash(&mut h, key.len(), &dp);
        }
        if i & 1 != 0 {
            h.update(&a);
        } else {
            repeat_hash(&mut h, key.len(), &dp);
        }
        a = h.finish();
    }
    a
}

fn append(at: &mut usize, out: &mut [u8; 128], s: &[u8]) {
    let end = *at + s.len();
    if let Some(target) = out.get_mut(*at..end) {
        target.copy_from_slice(s);
        *at = end;
    }
}

fn to64<const N: usize>(at: &mut usize, out: &mut [u8; 128], mut word: usize) {
    let mut encoded = [0; N];
    for x in &mut encoded {
        *x = B64[word & 63];
        word >>= 6;
    }
    append(at, out, &encoded);
}

fn format_hash(md: &[u8; 64], salt: &[u8], rounds: Option<usize>) -> ([u8; 128], usize) {
    let mut out = [0; 128];
    let mut at = 0;
    append(&mut at, &mut out, b"$6$");
    if let Some(mut r) = rounds {
        append(&mut at, &mut out, b"rounds=");
        let mut decimal = [0u8; 20];
        let mut j = decimal.len();
        while r != 0 && j > 0 {
            j -= 1;
            if let Some(digit) = decimal.get_mut(j) {
                *digit = b'0' + (r % 10) as u8;
            }
            r /= 10;
        }
        if let Some(digits) = decimal.get(j..) {
            append(&mut at, &mut out, digits);
        }
        append(&mut at, &mut out, b"$");
    }
    append(&mut at, &mut out, salt);
    append(&mut at, &mut out, b"$");
    for [x, y, z] in PERM {
        let (Some(&dx), Some(&dy), Some(&dz)) = (md.get(x), md.get(y), md.get(z)) else {
            continue;
        };
        let word = (usize::from(dx) << 16) | (usize::from(dy) << 8) | usize::from(dz);
        to64::<4>(&mut at, &mut out, word);
    }
    to64::<2>(&mut at, &mut out, usize::from(md[63]));
    (out, at + 1)
}

/// # Safety
/// Private C ABI. The two inputs are readable C strings; the caller's owned
/// output object is writable and has at least 128 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_sha512(
    key: *const u8,
    setting: *const u8,
    output: *mut u8,
) -> *mut u8 {
    // The bounded reads below stop at the first NUL. strtoul is the pinned
    // libc call: its real positive overflow/errno behavior remains visible.
    let p = unsafe { encode(key, setting, output) };
    let (self_check, n) = format_hash(&hash(TEST_INPUT, TEST_SALT, 1234), TEST_SALT, Some(1234));
    if !p || self_check.get(..n) != Some(TEST_HASH) {
        FAIL.as_ptr().cast_mut()
    } else {
        output
    }
}

unsafe fn prefix(input: *const u8, expected: &[u8]) -> bool {
    for (i, &b) in expected.iter().enumerate() {
        if unsafe { input.add(i).read() } != b {
            return false;
        }
    }
    true
}

unsafe fn encode(key: *const u8, setting: *const u8, output: *mut u8) -> bool {
    let mut klen = 0;
    while klen <= KEY_MAX && unsafe { key.add(klen).read() } != 0 {
        klen += 1;
    }
    if klen > KEY_MAX || !unsafe { prefix(setting, b"$6$") } {
        return false;
    }
    let mut s = unsafe { setting.add(3) };
    let mut r = None;
    if unsafe { prefix(s, b"rounds=") } {
        let digits = unsafe { s.add(7) };
        if !unsafe { digits.read() }.is_ascii_digit() {
            return false;
        }
        let mut end = ptr::null_mut();
        let parsed = unsafe { strtoul(digits.cast(), &mut end, 10) };
        if unsafe { end.read() } != b'$' as c_char {
            return false;
        }
        let Some(value) = explicit_rounds(parsed) else {
            return false;
        };
        r = Some(value);
        s = unsafe { end.add(1) }.cast();
    }
    let mut slen = 0;
    while slen < SALT_MAX {
        let b = unsafe { s.add(slen).read() };
        if b == 0 || b == b'$' {
            break;
        }
        if b == b'\n' || b == b':' {
            return false;
        }
        slen += 1;
    }
    let key = unsafe { slice::from_raw_parts(key, klen) };
    let salt = unsafe { slice::from_raw_parts(s, slen) };
    let (out, n) = format_hash(&hash(key, salt, r.unwrap_or(DEFAULT_ROUNDS)), salt, r);
    unsafe { ptr::copy_nonoverlapping(out.as_ptr(), output, n) };
    true
}
