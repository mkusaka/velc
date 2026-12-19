//! Historical musl-compatible private ABI only. Not for new credentials.
//! See ../NOTICE.md for the original work and redistribution terms.
use core::ffi::c_char;
use core::{ptr, slice};
use vstd::prelude::*;

verus! {
#[inline(always)]
fn padding_position(length: u64) -> (r: (usize, bool))
    ensures r.0 < 64, r.0 as int == length as int % 64,
            r.1 == (r.0 >= 56),
{
    let slot = (length % 64) as usize;
    (slot, slot >= 56)
}
#[inline(always)]
fn encoded_positions(salt: usize) -> (r: (usize, usize))
    requires salt <= 8
    ensures r.0 == 4 + salt, r.0 <= 12, r.1 == r.0 + 22, r.1 < 35,
{
    (4 + salt, 26 + salt)
}
}

struct Digest {
    len: u64,
    h: [u32; 4],
    buf: [u8; 64],
}

const ROT: [[u32; 4]; 4] = [
    [7, 12, 17, 22],
    [5, 9, 14, 20],
    [4, 11, 16, 23],
    [6, 10, 15, 21],
];
const K: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

impl Digest {
    fn new() -> Self {
        Self {
            len: 0,
            h: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476],
            buf: [0; 64],
        }
    }

    fn block(h: &mut [u32; 4], block: &[u8; 64]) {
        let mut words = [0u32; 16];
        for (out, [a, b, c, d]) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *out = u32::from_le_bytes([*a, *b, *c, *d]);
        }
        let [mut a, mut b, mut c, mut d] = *h;
        for (i, &k) in K.iter().enumerate() {
            let r = (i >> 4) & 3;
            let (mix, word) = match r {
                0 => (d ^ (b & (c ^ d)), i),
                1 => (c ^ (d & (c ^ b)), 5 * i + 1),
                2 => (b ^ c ^ d, 3 * i + 5),
                _ => (c ^ (b | !d), 7 * i),
            };
            let next = b.wrapping_add(
                a.wrapping_add(mix)
                    .wrapping_add(words[word & 15])
                    .wrapping_add(k)
                    .rotate_left(ROT[r][i & 3]),
            );
            (a, b, c, d) = (d, next, b, c);
        }
        for (out, word) in h.iter_mut().zip([a, b, c, d]) {
            *out = out.wrapping_add(word);
        }
    }

    fn feed(&mut self, data: &[u8]) {
        for &byte in data {
            let at = (self.len & 63) as usize;
            self.buf[at] = byte;
            self.len = self.len.wrapping_add(1);
            if at == 63 {
                Self::block(&mut self.h, &self.buf);
            }
        }
    }

    fn finish(mut self) -> [u8; 16] {
        let (slot, spill) = padding_position(self.len);
        let len = self.len.wrapping_mul(8).to_le_bytes();
        // SAFETY: slot is 0..63; the helper establishes nonspill <=55.
        // Buffer and supplied length bytes are disjoint fixed objects.
        unsafe {
            let base = self.buf.as_mut_ptr();
            base.add(slot).write(0x80);
            if spill {
                ptr::write_bytes(base.add(slot + 1), 0, 63 - slot);
                Self::block(&mut self.h, &self.buf);
                ptr::write_bytes(self.buf.as_mut_ptr(), 0, 56);
            } else {
                ptr::write_bytes(base.add(slot + 1), 0, 55 - slot);
            }
            ptr::copy_nonoverlapping(len.as_ptr(), self.buf.as_mut_ptr().add(56), 8);
        }
        Self::block(&mut self.h, &self.buf);
        let mut result = [0; 16];
        for (dst, v) in result.as_chunks_mut::<4>().0.iter_mut().zip(self.h) {
            *dst = v.to_le_bytes();
        }
        result
    }
}

fn value(key: &[u8], salt: &[u8]) -> [u8; 16] {
    let mut ctx = Digest::new();
    ctx.feed(key);
    ctx.feed(salt);
    ctx.feed(key);
    let mut other = ctx.finish();
    ctx = Digest::new();
    ctx.feed(key);
    ctx.feed(b"$1$");
    ctx.feed(salt);
    let mut left = key.len();
    while left > 16 {
        ctx.feed(&other);
        left -= 16;
    }
    // SAFETY: the previous loop reduced left to 0..=16.
    ctx.feed(unsafe { slice::from_raw_parts(other.as_ptr(), left) });
    other[0] = 0;
    let mut bits = key.len();
    while bits != 0 {
        if bits & 1 != 0 {
            ctx.feed(&other[..1]);
        } else {
            // SAFETY: a nonzero remaining bit implies nonempty original key.
            ctx.feed(unsafe { slice::from_raw_parts(key.as_ptr(), 1) });
        }
        bits >>= 1;
    }
    let mut md = ctx.finish();
    for i in 0..1000 {
        ctx = Digest::new();
        ctx.feed(if i % 2 != 0 { key } else { &md });
        if i % 3 != 0 {
            ctx.feed(salt);
        }
        if i % 7 != 0 {
            ctx.feed(key);
        }
        ctx.feed(if i % 2 != 0 { &md } else { key });
        md = ctx.finish();
    }
    md
}

const ALPHABET: &[u8; 64] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const PERM: [[usize; 3]; 5] = [[0, 6, 12], [1, 7, 13], [2, 8, 14], [3, 9, 15], [4, 10, 5]];

fn encoded(md: [u8; 16]) -> [u8; 22] {
    let mut out = [0; 22];
    for (dst, [a, b, c]) in out.as_chunks_mut::<4>().0.iter_mut().zip(PERM) {
        let mut word = ((md[a] as u32) << 16) | ((md[b] as u32) << 8) | md[c] as u32;
        for byte in dst {
            *byte = ALPHABET[(word & 63) as usize];
            word >>= 6;
        }
    }
    out[20] = ALPHABET[(md[11] & 63) as usize];
    out[21] = ALPHABET[(md[11] >> 6) as usize];
    out
}

fn formatted(key: &[u8], salt: &[u8], out: &mut [u8; 35]) -> usize {
    let word = encoded(value(key, salt));
    let (first, end) = encoded_positions(salt.len());
    // SAFETY: only the parsed salt (0..8) or fixed self-test salt reaches
    // this routine. The verified offsets keep all destinations in out.
    unsafe {
        let p = out.as_mut_ptr();
        ptr::copy_nonoverlapping(b"$1$".as_ptr(), p, 3);
        ptr::copy_nonoverlapping(salt.as_ptr(), p.add(3), salt.len());
        p.add(first - 1).write(b'$');
        ptr::copy_nonoverlapping(word.as_ptr(), p.add(first), 22);
        p.add(end).write(0);
    }
    end + 1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_md5(
    key: *const c_char,
    setting: *const c_char,
    output: *mut c_char,
) -> *mut c_char {
    // Private C ABI: valid C strings, writable result up to 35 bytes.
    // Invalid setting / oversized key leaves caller output unchanged.
    static ERROR: &[u8; 2] = b"*\0";
    const TEST_KEY: &[u8] = b"Xy01@#\x01\x02\x80\x7f\xff\r\n\x81\t !";
    const TEST_EXPECTED: &[u8; 35] = b"$1$abcd0123$9Qcg8DyviekV3tDGMZynJ1\0";
    let k = key.cast::<u8>();
    let s = setting.cast::<u8>();
    unsafe {
        let mut n = 0;
        while n <= 30_000 && k.add(n).read() != 0 {
            n += 1;
        }
        let mut good = false;
        if n <= 30_000 && s.read() == b'$' && s.add(1).read() == b'1' && s.add(2).read() == b'$' {
            let mut salt_n = 0;
            while salt_n < 8 {
                let b = s.add(3 + salt_n).read();
                if b == 0 || b == b'$' {
                    break;
                }
                salt_n += 1;
            }
            let mut buf = [0; 35];
            let written = formatted(
                slice::from_raw_parts(k, n),
                slice::from_raw_parts(s.add(3), salt_n),
                &mut buf,
            );
            ptr::copy_nonoverlapping(buf.as_ptr(), output.cast::<u8>(), written);
            good = true;
        }
        let mut check = [0u8; 35];
        let _ = formatted(TEST_KEY, b"abcd0123", &mut check);
        if !good || &check != TEST_EXPECTED {
            ERROR.as_ptr().cast::<c_char>().cast_mut()
        } else {
            output
        }
    }
}
