#![no_std]
// SHA-512 core, Rust reconstruction from the public-domain SHA-512
// implementation in musl 1.2.6 crypt_sha512.c (based on FIPS 180-3), SHA-256
// 7148156d195d9bef7eb57a1b2108439679a02372d0fac418004722513bd7b95c.
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-crypt/src/common.rs"]
mod common;
mod consts;
#[path = "../../velc-crypt/src/digest.rs"]
mod digest;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[path = "../../velc-crypt/src/sha.rs"]
mod sha;
use caller::{head, tail, tail_mut};
use consts::K;
use digest::clear;
use vstd::prelude::*;

verus! {

/// The bytes of a digest, and what is particular in the text of this method.
const SIZE: usize = 64;
const MARK: u8 = b'6';
const ROOM: usize = 122;
const LAST: usize = 2;
const PLACES: [[usize; 3]; 21] = [
    [0, 21, 42],
    [22, 43, 1],
    [44, 2, 23],
    [3, 24, 45],
    [25, 46, 4],
    [47, 5, 26],
    [6, 27, 48],
    [28, 49, 7],
    [50, 8, 29],
    [9, 30, 51],
    [31, 52, 10],
    [53, 11, 32],
    [12, 33, 54],
    [34, 55, 13],
    [56, 14, 35],
    [15, 36, 57],
    [37, 58, 16],
    [59, 17, 38],
    [18, 39, 60],
    [40, 61, 19],
    [62, 20, 41],
];
const TEST_HASH: [u8; 116] =
    *b"$6$rounds=1234$abc0123456789$BCpt8zLrc/RcyuXmCDOE1ALqMXB2MH6n1g891HhFj8.w7LxGv.FTkqq6Vxc/km3Y0jE0j24jY5PIv/oOu6reg1\0";

/// The bytes that `PLACES` leaves.
#[inline(always)]
fn last(md: &[u8; SIZE]) -> u32 {
    md[63] as u32
}

/// Where the padding begins, and whether the length needs a block of its own.
#[inline(always)]
fn pad_plan(bytes: u64) -> (r: (usize, bool))
    ensures r.0 == bytes % 128, r.0 < 128, r.1 == (r.0 >= 112),
{
    let tail = (bytes % 128) as usize;
    (tail, tail >= 112)
}

/// The words that word `i` of the schedule needs.
#[inline(always)]
fn schedule_indices(i: usize) -> (r: (usize, usize, usize, usize))
    requires 16 <= i < 80,
    ensures r.0 + 2 == i, r.1 + 7 == i, r.2 + 15 == i, r.3 + 16 == i,
{
    (i - 2, i - 7, i - 15, i - 16)
}

struct Sha {
    h: [u64; 8],
    block: [u8; 128],
    bytes: u64,
}

impl Sha {
    fn new() -> Self {
        Self {
            h: [
                0x6a09e667f3bcc908,
                0xbb67ae8584caa73b,
                0x3c6ef372fe94f82b,
                0xa54ff53a5f1d36f1,
                0x510e527fade682d1,
                0x9b05688c2b3e6c1f,
                0x1f83d9abfb41bd6b,
                0x5be0cd19137e2179,
            ],
            block: [0; 128],
            bytes: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        let mut data = data;
        while !data.is_empty()
            decreases data.len(),
        {
            let from = (self.bytes % 128) as usize;
            let room = 128 - from;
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
            clear(&mut block, from + 1, 128);
            compress(&mut h, &block);
            clear(&mut block, 0, 112);
        } else {
            clear(&mut block, from + 1, 112);
        }
        // The length has 16 bytes, and no text here needs more than the last 8.
        clear(&mut block, 112, 120);
        for i in 0..8usize {
            block[120 + i] = (bits >> (56 - 8 * i as u64)) as u8;
        }
        compress(&mut h, &block);
        let mut out = [0u8; SIZE];
        for i in 0..SIZE {
            out[i] = (h[i / 8] >> (56 - 8 * (i % 8) as u64)) as u8;
        }
        out
    }
}

fn compress(h: &mut [u64; 8], block: &[u8; 128]) {
    let mut words = [0u64; 80];
    for i in 0..16usize {
        words[i] = ((block[8 * i] as u64) << 56) | ((block[8 * i + 1] as u64) << 48)
            | ((block[8 * i + 2] as u64) << 40) | ((block[8 * i + 3] as u64) << 32)
            | ((block[8 * i + 4] as u64) << 24) | ((block[8 * i + 5] as u64) << 16)
            | ((block[8 * i + 6] as u64) << 8) | block[8 * i + 7] as u64;
    }
    for i in 16..80usize {
        let (a, b, c, d) = schedule_indices(i);
        let x = words[a];
        let y = words[c];
        let r1 = x.rotate_right(19) ^ x.rotate_right(61) ^ (x >> 6);
        let r0 = y.rotate_right(1) ^ y.rotate_right(8) ^ (y >> 7);
        words[i] = r1.wrapping_add(words[b]).wrapping_add(r0).wrapping_add(words[d]);
    }
    let (mut a, mut b, mut c, mut d) = (h[0], h[1], h[2], h[3]);
    let (mut e, mut f, mut g, mut j) = (h[4], h[5], h[6], h[7]);
    for i in 0..80usize {
        let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
        let choose = g ^ (e & (f ^ g));
        let t1 = j.wrapping_add(s1).wrapping_add(choose).wrapping_add(K[i]).wrapping_add(words[i]);
        let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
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
/// The key and the setting are strings, and the result has room for 122 bytes. It may be the
/// memory of the setting.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_sha512(key: *const u8, setting: *const u8, output: *mut u8) -> *mut u8
    requires
        0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX, output@.addr != 0, output@.addr + 122 <= usize::MAX,
{
    // SAFETY: the contract.
    unsafe { sha::answer(key, setting, output) }
}

}
