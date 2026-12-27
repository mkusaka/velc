// SHA-256 value core; FIPS 180-3. The constants are transcribed from
// musl v1.2.6's crypt_sha256.c (public domain SHA implementation).
// Pin 9fa28ece75d8a2191de7c5bb53bed224c5947417; file SHA256:
// 26f3ae83a89a52640f3979df81eb50a431e75c83d5c18f1487325a39ee84fb73.
#![no_std]
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-crypt/src/common.rs"]
mod common;
#[path = "../../velc-crypt/src/digest.rs"]
mod digest;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[path = "../../velc-crypt/src/sha.rs"]
mod sha;
use caller::{head, tail, tail_mut};
use digest::clear;
use vstd::prelude::*;

include!("constants.rs");

verus! {

/// The bytes of a digest, and what is particular in the text of this method.
const SIZE: usize = 32;
const MARK: u8 = b'5';
const ROOM: usize = 79;
const LAST: usize = 3;
const PLACES: [[usize; 3]; 10] = [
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
const TEST_HASH: [u8; 73] = *b"$5$rounds=1234$abc0123456789$3VfDjPt05VHFn47C/ojFZ6KRPYrOjj1lLbH.dkF3bZ6\0";

/// The bytes that `PLACES` leaves.
#[inline(always)]
fn last(md: &[u8; SIZE]) -> u32 {
    ((md[31] as u32) << 8) | md[30] as u32
}

/// Where the padding begins, and whether the length needs a block of its own.
#[inline(always)]
fn pad_plan(bytes: u64) -> (r: (usize, bool))
    ensures r.0 == bytes % 64, r.0 < 64, r.1 == (r.0 >= 56),
{
    let tail = (bytes % 64) as usize;
    (tail, tail >= 56)
}

/// The words that word `i` of the schedule needs.
#[inline(always)]
fn schedule_indices(i: usize) -> (r: (usize, usize, usize, usize))
    requires 16 <= i < 64,
    ensures r.0 + 2 == i, r.1 + 7 == i, r.2 + 15 == i, r.3 + 16 == i,
{
    (i - 2, i - 7, i - 15, i - 16)
}

struct Sha {
    h: [u32; 8],
    block: [u8; 64],
    bytes: u64,
}

impl Sha {
    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            block: [0; 64],
            bytes: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        let mut data = data;
        while !data.is_empty()
            decreases data.len(),
        {
            let from = (self.bytes % 64) as usize;
            let room = 64 - from;
            let n = if data.len() < room { data.len() } else { room };
            tail_mut(&mut self.block, from).split_at_mut(n).0.copy_from_slice(head(data, n));
            data = tail(data, n);
            self.bytes = self.bytes.wrapping_add(n as u64);
            if n == room {
                compress(&mut self.h, &self.block);
            }
        }
    }

    fn finish(self) -> [u8; SIZE] {
        let mut h = self.h;
        let mut block = self.block;
        let (from, spill) = pad_plan(self.bytes);
        let bits = self.bytes.wrapping_mul(8);
        block[from] = 0x80;
        if spill {
            clear(&mut block, from + 1, 64);
            compress(&mut h, &block);
            clear(&mut block, 0, 56);
        } else {
            clear(&mut block, from + 1, 56);
        }
        for i in 0..8usize {
            block[56 + i] = (bits >> (56 - 8 * i as u64)) as u8;
        }
        compress(&mut h, &block);
        let mut out = [0u8; SIZE];
        for i in 0..SIZE {
            out[i] = (h[i / 4] >> (24 - 8 * (i % 4) as u32)) as u8;
        }
        out
    }
}

fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
    let mut words = [0u32; 64];
    for i in 0..16usize {
        words[i] = ((block[4 * i] as u32) << 24) | ((block[4 * i + 1] as u32) << 16)
            | ((block[4 * i + 2] as u32) << 8) | block[4 * i + 3] as u32;
    }
    for i in 16..64usize {
        let (a, b, c, d) = schedule_indices(i);
        let x = words[a];
        let y = words[c];
        let r1 = x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10);
        let r0 = y.rotate_right(7) ^ y.rotate_right(18) ^ (y >> 3);
        words[i] = r1.wrapping_add(words[b]).wrapping_add(r0).wrapping_add(words[d]);
    }
    let (mut a, mut b, mut c, mut d) = (h[0], h[1], h[2], h[3]);
    let (mut e, mut f, mut g, mut j) = (h[4], h[5], h[6], h[7]);
    for i in 0..64usize {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choose = g ^ (e & (f ^ g));
        let t1 = j.wrapping_add(s1).wrapping_add(choose).wrapping_add(K[i]).wrapping_add(words[i]);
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
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(j);
}

/// Fixed-musl archive ABI only. Not a recommended format for new passwords.
///
/// # Safety
/// The key and the setting are strings, and the result has room for 79 bytes. It may be the
/// memory of the setting.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_sha256(key: *const u8, setting: *const u8, output: *mut u8) -> *mut u8
    requires
        0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX, output@.addr != 0, output@.addr + 79 <= usize::MAX,
{
    // SAFETY: the contract.
    unsafe { sha::answer(key, setting, output) }
}

}
