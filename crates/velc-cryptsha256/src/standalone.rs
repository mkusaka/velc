// SHA-256 value core; FIPS 180-3. The constants are transcribed from
// musl v1.2.6's crypt_sha256.c (public domain SHA implementation).
// Pin 9fa28ece75d8a2191de7c5bb53bed224c5947417; file SHA256:
// 26f3ae83a89a52640f3979df81eb50a431e75c83d5c18f1487325a39ee84fb73.
#![no_std]
use vstd::prelude::*;

include!("constants.rs");

verus! {
    #[inline(always)]
    fn pad_plan(tail: usize) -> (r: (usize, bool))
        requires tail < 64,
        ensures r.0 == tail, r.0 < 64, r.1 == (tail >= 56),
                !r.1 ==> r.0 < 56,
    {
        (tail, tail >= 56)
    }

    #[inline(always)]
    fn schedule_indices(i: usize) -> (r: (usize, usize, usize, usize))
        requires 16 <= i < 64,
        ensures r.0 + 2 == i, r.1 + 7 == i,
                r.2 + 15 == i, r.3 + 16 == i,
                r.0 < i, r.1 < i, r.2 < i, r.3 < i,
    {
        (i - 2, i - 7, i - 15, i - 16)
    }
}

struct Sha256 {
    h: [u32; 8],
    block: [u8; 64],
    used: usize,
    bytes: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    const fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            block: [0; 64],
            used: 0,
            bytes: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.bytes = self.bytes.wrapping_add(data.len() as u64);
        for &byte in data {
            let Some(slot) = self.block.get_mut(self.used) else {
                return;
            };
            *slot = byte;
            self.used += 1;
            if self.used == 64 {
                Self::compress(&mut self.h, &self.block);
                self.used = 0;
            }
        }
    }

    fn finish(mut self) -> [u8; 32] {
        let (marker, spill) = pad_plan(self.used);
        for (i, byte) in self.block.iter_mut().enumerate().skip(marker) {
            *byte = if i == marker { 0x80 } else { 0 };
        }
        if spill {
            Self::compress(&mut self.h, &self.block);
            self.block.fill(0);
        }
        for (dst, src) in self
            .block
            .iter_mut()
            .skip(56)
            .zip(self.bytes.wrapping_mul(8).to_be_bytes())
        {
            *dst = src;
        }
        Self::compress(&mut self.h, &self.block);
        let mut out = [0; 32];
        for (dest, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(self.h) {
            dest.copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
        let mut words = [0_u32; 64];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for i in 16..64 {
            let (a, b, c, d) = schedule_indices(i);
            let (Some(&x), Some(&b), Some(&y), Some(&d)) =
                (words.get(a), words.get(b), words.get(c), words.get(d))
            else {
                return;
            };
            let r1 = x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10);
            let r0 = y.rotate_right(7) ^ y.rotate_right(18) ^ (y >> 3);
            let Some(out) = words.get_mut(i) else {
                return;
            };
            *out = r1.wrapping_add(b).wrapping_add(r0).wrapping_add(d);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut j] = *h;
        for (k, w) in K.into_iter().zip(words) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choose = g ^ (e & (f ^ g));
            let t1 = j
                .wrapping_add(s1)
                .wrapping_add(choose)
                .wrapping_add(k)
                .wrapping_add(w);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let major = (a & b) | (c & (a | b));
            let t2 = s0.wrapping_add(major);
            j = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (state, lane) in h.iter_mut().zip([a, b, c, d, e, f, g, j]) {
            *state = state.wrapping_add(lane);
        }
    }
}

// Legacy $5$ ABI follows the public-domain musl SHA-crypt source cited above.
// The owner is standalone; it is not a recommendation to choose this legacy format.
use core::ffi::{c_char, c_int};

const B64: &[u8; 64] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const PERM: [[usize; 3]; 10] = [
    [0, 10, 20],
    [21, 1, 11],
    [12, 22, 2],
    [3, 13, 23],
    [24, 4, 14],
    [15, 25, 5],
    [6, 16, 26],
    [27, 7, 17],
    [18, 28, 8],
    [9, 19, 29],
];

unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
}

verus! {
    #[inline(always)]
    fn rounds_plan(n: u64) -> (r: Option<u32>)
        ensures
            n > 9_999_999 ==> r.is_none(),
            n < 1000 ==> r == Some(1000u32),
            1000 <= n <= 9_999_999 ==> r == Some(n as u32),
    {
        if n > 9_999_999 { None }
        else if n < 1000 { Some(1000) }
        else { Some(n as u32) }
    }

    #[inline(always)]
    fn key_count(count: usize) -> (r: bool)
        ensures r == (count <= 256),
    {
        count <= 256
    }

    #[inline(always)]
    fn output_step(count: usize) -> (r: Option<usize>)
        ensures count < 79 ==> r == Some((count + 1) as usize),
                count >= 79 ==> r.is_none(),
    {
        if count < 79 { Some(count + 1) } else { None }
    }

    #[inline(always)]
    fn salt_slot(count: usize) -> (r: bool)
        ensures r == (count < 16),
    {
        count < 16
    }
}

struct Setting {
    rounds: u32,
    explicit: bool,
    salt: [u8; 16],
    len: usize,
}

unsafe fn byte(p: *const u8) -> u8 {
    unsafe { p.read() }
}

unsafe fn starts(p: *const u8, prefix: &[u8]) -> bool {
    // Each successful byte is non-NUL because neither prefix contains NUL.
    for (i, &want) in prefix.iter().enumerate() {
        if unsafe { byte(p.add(i)) } != want {
            return false;
        }
    }
    true
}

unsafe fn parse(mut p: *const u8) -> Option<Setting> {
    if !unsafe { starts(p, b"$5$") } {
        return None;
    }
    p = unsafe { p.add(3) };
    let mut setting = Setting {
        rounds: 5000,
        explicit: false,
        salt: [0; 16],
        len: 0,
    };
    if unsafe { starts(p, b"rounds=") } {
        p = unsafe { p.add(7) };
        if !unsafe { byte(p) }.is_ascii_digit() {
            return None;
        }
        let mut n = Some(0u64);
        loop {
            let x = unsafe { byte(p) };
            if !x.is_ascii_digit() {
                // musl consumes the full digit run, even after strtoul overflow.
                if n.is_none() {
                    unsafe { __errno_location().write(34) };
                }
                if x != b'$' {
                    return None;
                }
                break;
            }
            n = n.and_then(|v| v.checked_mul(10)?.checked_add(u64::from(x - b'0')));
            p = unsafe { p.add(1) };
        }
        setting.rounds = rounds_plan(n?)?;
        setting.explicit = true;
        p = unsafe { p.add(1) };
    }
    while salt_slot(setting.len) {
        let x = unsafe { byte(p.add(setting.len)) };
        if x == 0 || x == b'$' {
            break;
        }
        if x == b'\n' || x == b':' {
            return None;
        }
        *setting.salt.get_mut(setting.len)? = x;
        setting.len += 1;
    }
    Some(setting)
}

fn repeat(h: &mut Sha256, mut len: usize, digest: &[u8; 32]) {
    while len >= 32 {
        h.update(digest);
        len -= 32;
    }
    if let Some(tail) = digest.get(..len) {
        h.update(tail);
    }
}

fn digest(key: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(key);
    h.update(salt);
    h.update(key);
    let b = h.finish();
    let mut h = Sha256::new();
    h.update(key);
    h.update(salt);
    repeat(&mut h, key.len(), &b);
    let mut n = key.len();
    while n != 0 {
        h.update(if n & 1 == 1 { &b } else { key });
        n >>= 1;
    }
    let mut a = h.finish();
    let mut h = Sha256::new();
    for _ in key {
        h.update(key);
    }
    let dp = h.finish();
    let mut h = Sha256::new();
    for _ in 0..(16 + u16::from(a[0])) {
        h.update(salt);
    }
    let ds = h.finish();
    let ds = ds.get(..salt.len()).unwrap_or(&[]);
    for i in 0..rounds {
        let mut h = Sha256::new();
        if i & 1 == 1 {
            repeat(&mut h, key.len(), &dp);
        } else {
            h.update(&a);
        }
        if i % 3 != 0 {
            h.update(ds);
        }
        if i % 7 != 0 {
            repeat(&mut h, key.len(), &dp);
        }
        if i & 1 == 1 {
            h.update(&a);
        } else {
            repeat(&mut h, key.len(), &dp);
        }
        a = h.finish();
    }
    a
}

struct Text {
    bytes: [u8; 79],
    used: usize,
}

impl Text {
    fn push(&mut self, x: u8) -> Option<()> {
        let next = output_step(self.used)?;
        *self.bytes.get_mut(self.used)? = x;
        self.used = next;
        Some(())
    }
    fn append(&mut self, s: &[u8]) -> Option<()> {
        for &x in s {
            self.push(x)?;
        }
        Some(())
    }
    fn digits(&mut self, mut n: u32) -> Option<()> {
        let mut tmp = [0; 7];
        let mut i = tmp.len();
        loop {
            i = i.checked_sub(1)?;
            *tmp.get_mut(i)? = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        self.append(tmp.get(i..)?)
    }
    fn base64(&mut self, mut word: u32, n: usize) -> Option<()> {
        for _ in 0..n {
            self.push(*B64.get((word & 63) as usize)?)?;
            word >>= 6;
        }
        Some(())
    }
}

fn format(setting: &Setting, key: &[u8]) -> Option<Text> {
    let mut out = Text {
        bytes: [0; 79],
        used: 0,
    };
    let salt = setting.salt.get(..setting.len)?;
    let h = digest(key, salt, setting.rounds);
    out.append(b"$5$")?;
    if setting.explicit {
        out.append(b"rounds=")?;
        out.digits(setting.rounds)?;
        out.push(b'$')?;
    }
    out.append(salt)?;
    out.push(b'$')?;
    for [a, b, c] in PERM {
        let word =
            (u32::from(*h.get(a)?) << 16) | (u32::from(*h.get(b)?) << 8) | u32::from(*h.get(c)?);
        out.base64(word, 4)?;
    }
    out.base64((u32::from(h[31]) << 8) | u32::from(h[30]), 3)?;
    out.push(0)?;
    Some(out)
}

unsafe fn encode(key: *const u8, setting: *const u8) -> Option<Text> {
    let mut len = 0;
    while key_count(len) && unsafe { byte(key.add(len)) } != 0 {
        len += 1;
    }
    if !key_count(len) {
        return None;
    }
    let setting = unsafe { parse(setting) }?;
    format(&setting, unsafe { core::slice::from_raw_parts(key, len) })
}

/// Fixed-musl archive ABI only. Not a recommended format for new passwords.
///
/// # Safety
/// Key and setting point to valid NUL-terminated C strings. Output is writable
/// for 79 bytes and does not overlap live inputs. Pointers and caller storage
/// are outside the executable integer proofs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_sha256(
    key: *const c_char,
    setting: *const c_char,
    output: *mut c_char,
) -> *mut c_char {
    let out = unsafe { encode(key.cast(), setting.cast()) };
    let ok = if let Some(text) = out {
        unsafe {
            core::ptr::copy_nonoverlapping(text.bytes.as_ptr(), output.cast(), text.used);
        }
        true
    } else {
        false
    };
    let check = unsafe {
        encode(
            c"Xy01@#\x01\x02\x80\x7f\xff\r\n\x81\t !".as_ptr().cast(),
            c"$5$rounds=1234$abc0123456789$".as_ptr().cast(),
        )
    };
    let expected = b"$5$rounds=1234$abc0123456789$3VfDjPt05VHFn47C/ojFZ6KRPYrOjj1lLbH.dkF3bZ6\0";
    if ok && check.is_some_and(|x| x.bytes.get(..x.used) == Some(expected.as_slice())) {
        output
    } else {
        c"*".as_ptr().cast_mut()
    }
}
