//! DES password hashes and the block interface. The algorithm follows the
//! FreeSec implementation; see the notice in `des_tables.rs`.
use super::des_tables::*;
use core::ffi::c_char;
use vstd::prelude::*;

const SHIFTS: [u32; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];
const ASCII64: &[u8; 64] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

#[derive(Clone, Copy)]
pub(super) struct Schedule {
    l: [u32; 16],
    r: [u32; 16],
}

verus! {
/// Six-bit value of a salt byte. Bytes outside the alphabet get the value
/// that UFC-crypt computes with a signed `char`, whatever our `char` is.
fn salt_bits(ch: u8) -> (r: u32)
    ensures r < 64,
{
    let signed = if ch < 0x80 { ch as i32 } else { ch as i32 - 0x100 };
    let v = if signed >= 97 { signed - 59 }
        else if signed >= 65 { signed - 53 }
        else { signed - 46 };
    let w = (v + 256) as u32;
    assert(w & 0x3f < 64) by(bit_vector);
    w & 0x3f
}

/// Bytes that would break a password file line.
fn unsafe_salt(ch: u8) -> (r: bool)
    ensures r == (ch == 0 || ch == 10 || ch == 58),
{
    ch == 0 || ch == b'\n' || ch == b':'
}
}

/// The 24 salt bits in the order the round function uses.
fn salt_mask(salt: u32) -> u32 {
    (salt << 8).reverse_bits()
}

pub(super) fn schedule(key: [u8; 8]) -> Schedule {
    let [a, b, c, d, e, f, g, h] = key;
    let raw0 = u32::from_be_bytes([a, b, c, d]);
    let raw1 = u32::from_be_bytes([e, f, g, h]);
    let nibble = |w: u32, at: usize| ((w >> (28 - 4 * at)) & 15) as usize;

    // Key permutation, split into two 28-bit halves.
    let (mut k0, mut k1) = (0, 0);
    for i in 0..4 {
        let j = 2 * i;
        k0 |= KEY_PERM_MASKL[i][nibble(raw0, j)] | KEY_PERM_MASKL[i + 4][nibble(raw1, j)];
        k1 |= KEY_PERM_MASKR[j][nibble(raw0, j)]
            | KEY_PERM_MASKR[j + 1][nibble(raw0, j + 1)]
            | KEY_PERM_MASKR[i + 8][nibble(raw1, j + 1)];
    }

    // Rotate the halves and compress them for each round.
    let mut out = Schedule {
        l: [0; 16],
        r: [0; 16],
    };
    let mut turn = 0;
    for (round, step) in SHIFTS.iter().enumerate() {
        turn += step;
        let t0 = (k0 << turn) | (k0 >> (28 - turn));
        let t1 = (k1 << turn) | (k1 >> (28 - turn));
        for i in 0..4 {
            let high = 25 - 7 * i as u32;
            let low = high - 4;
            out.l[round] |= COMP_MASKL0[i][((t0 >> high) & 7) as usize]
                | COMP_MASKL1[i][((t0 >> low) & 15) as usize];
            out.r[round] |= COMP_MASKR0[i][((t1 >> high) & 7) as usize]
                | COMP_MASKR1[i][((t1 >> low) & 15) as usize];
        }
    }
    out
}

/// Run `count` DES iterations on one block of two big-endian halves.
fn cipher(input: [u32; 2], count: u32, salt: u32, key: &Schedule) -> [u32; 2] {
    let nibble = |w: u32, at: usize| ((w >> (28 - 4 * at)) & 15) as usize;
    let (mut l, mut r) = (0, 0);
    for i in 0..8 {
        l |= IP_MASKL[i][nibble(input[0], i)] | IP_MASKL[i + 8][nibble(input[1], i)];
        r |= IP_MASKR[i][nibble(input[0], i)] | IP_MASKR[i + 8][nibble(input[1], i)];
    }
    for _ in 0..count {
        for (kl, kr) in key.l.iter().zip(&key.r) {
            // Expand R to 48 bits.
            let mut left = ((r & 0x0000_0001) << 23)
                | ((r & 0xf800_0000) >> 9)
                | ((r & 0x1f80_0000) >> 11)
                | ((r & 0x01f8_0000) >> 13)
                | ((r & 0x001f_8000) >> 15);
            let mut right = ((r & 0x0001_f800) << 7)
                | ((r & 0x0000_1f80) << 5)
                | ((r & 0x0000_01f8) << 3)
                | ((r & 0x0000_001f) << 1)
                | ((r & 0x8000_0000) >> 31);
            // The salt swaps bits between the halves before the key is added.
            let swap = (left ^ right) & salt;
            left ^= swap ^ kl;
            right ^= swap ^ kr;
            // S-boxes combined with the P-box permutation.
            let mut f = 0;
            for i in 0..4 {
                let at = 18 - 6 * i as u32;
                f |= PSBOX[i][((left >> at) & 63) as usize]
                    | PSBOX[i + 4][((right >> at) & 63) as usize];
            }
            (l, r) = (r, l ^ f);
        }
        (l, r) = (r, l);
    }
    let (mut lo, mut ro) = (0, 0);
    for i in 0..4 {
        ro |= FP_MASKR[i][nibble(l, 2 * i)] | FP_MASKR[i + 4][nibble(r, 2 * i)];
        lo |= FP_MASKL[i][nibble(l, 2 * i + 1)] | FP_MASKL[i + 4][nibble(r, 2 * i + 1)];
    }
    [lo, ro]
}

/// Four-character salt or count field of an extended setting.
unsafe fn field(at: *const u8) -> Option<u32> {
    let mut v = 0;
    for i in 0..4 {
        // SAFETY: a terminator is not in the alphabet and stops the loop.
        let ch = unsafe { at.add(i).read() };
        let bits = salt_bits(ch);
        if ASCII64[bits as usize] != ch {
            return None;
        }
        v |= bits << (6 * i);
    }
    Some(v)
}

/// Hash into `out`. Returns the text length without its terminator.
///
/// # Safety
/// `key` and `setting` are readable C strings.
unsafe fn hash(mut key: *const u8, setting: *const u8, out: &mut [u8; 21]) -> Option<usize> {
    // Each block byte holds seven key bits, shifted left; zero padded.
    let take = |key: &mut *const u8| {
        // SAFETY: the cursor never passes the terminator.
        unsafe {
            let ch = key.read();
            if ch != 0 {
                *key = key.add(1);
            }
            ch << 1
        }
    };
    let mut block = [0u8; 8];
    for b in &mut block {
        *b = take(&mut key);
    }
    let mut keys = schedule(block);

    // SAFETY: both strings are readable up to their terminators.
    unsafe {
        let (count, salt, mut n);
        if setting.read() == b'_' {
            count = field(setting.add(1)).filter(|c| *c != 0)?;
            salt = field(setting.add(5))?;
            while key.read() != 0 {
                // Encrypt the block with itself, then add the next eight.
                let [a, b, c, d, e, f, g, h] = block;
                let halves = [
                    u32::from_be_bytes([a, b, c, d]),
                    u32::from_be_bytes([e, f, g, h]),
                ];
                let [x, y] = cipher(halves, 1, 0, &keys);
                block[..4].copy_from_slice(&x.to_be_bytes());
                block[4..].copy_from_slice(&y.to_be_bytes());
                for b in &mut block {
                    *b ^= take(&mut key);
                }
                keys = schedule(block);
            }
            core::ptr::copy_nonoverlapping(setting, out.as_mut_ptr(), 9);
            n = 9;
        } else {
            let first = setting.read();
            if unsafe_salt(first) || unsafe_salt(setting.add(1).read()) {
                return None;
            }
            let second = setting.add(1).read();
            count = 25;
            salt = (salt_bits(second) << 6) | salt_bits(first);
            out[0] = first;
            out[1] = second;
            n = 2;
        }
        let [r0, r1] = cipher([0, 0], count, salt_mask(salt), &keys);
        let mut put = |bits: u32, digits: u32| {
            for i in (0..digits).rev() {
                out[n] = ASCII64[((bits >> (6 * i)) & 63) as usize];
                n += 1;
            }
        };
        put(r0 >> 8, 4);
        put((r0 << 16) | (r1 >> 16), 4);
        put(r1 << 2, 3);
        out[n] = 0;
        Some(n)
    }
}

core::arch::global_asm!(".hidden __crypt_des");

/// # Safety
/// `key` and `setting` are readable C strings and `output` is writable for
/// 21 bytes. A rejected setting leaves `output` unchanged.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_des(
    key: *const c_char,
    setting: *const c_char,
    output: *mut c_char,
) -> *mut c_char {
    // SAFETY: the caller's contract; the self-test uses constant strings.
    unsafe {
        let first = setting.cast::<u8>().read();
        let mut text = [0u8; 21];
        let mut good = false;
        if let Some(n) = hash(key.cast(), setting.cast(), &mut text) {
            core::ptr::copy_nonoverlapping(text.as_ptr(), output.cast(), n + 1);
            good = true;
        }
        // The self-test detects a miscompiled cipher and overwrites the
        // sensitive stack contents of the first call.
        let (test, expected): (&[u8], &[u8]) = if first == b'_' {
            (b"_0.../9Zz\0", b"_0.../9ZzX7iSJNd21sU")
        } else {
            (b"\x80x\0", b"\x80x22/wK52ZKGA")
        };
        let secret = b"\x80\xff\x80\x01 \x7f\x81\x80\x80\x0d\x0a\xff\x7f \x81 test\0";
        let checked = hash(secret.as_ptr(), test.as_ptr(), &mut text).and_then(|n| text.get(..n))
            == Some(expected);
        if good && checked {
            output
        } else if first == b'*' {
            c"x".as_ptr().cast_mut()
        } else {
            c"*".as_ptr().cast_mut()
        }
    }
}

static mut BLOCK_KEY: Schedule = Schedule {
    l: [0; 16],
    r: [0; 16],
};

unsafe fn gather(bits: *const c_char) -> u32 {
    // SAFETY: the caller guarantees 32 readable bit bytes.
    (0..32).fold(0, |v, i| {
        (v << 1) | (unsafe { bits.add(i).cast::<u8>().read() } & 1) as u32
    })
}

/// # Safety
/// `key` is readable for 64 bytes, each holding one bit.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setkey(key: *const c_char) {
    // SAFETY: caller contract; callers serialize the static key.
    unsafe {
        let words = (u64::from(gather(key)) << 32) | u64::from(gather(key.add(32)));
        (&raw mut BLOCK_KEY).write(schedule(words.to_be_bytes()));
    }
}

/// # Safety
/// `block` is readable and writable for 64 bytes, each holding one bit.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn encrypt(block: *mut c_char, decrypt: i32) {
    // SAFETY: caller contract; callers serialize the static key.
    unsafe {
        let mut key = (&raw const BLOCK_KEY).read();
        if decrypt != 0 {
            key.l.reverse();
            key.r.reverse();
        }
        let out = cipher([gather(block), gather(block.add(32))], 1, 0, &key);
        for i in 0..64 {
            let bit = (out[i / 32] >> (31 - i % 32)) & 1;
            block.add(i).write(bit as c_char);
        }
    }
}
