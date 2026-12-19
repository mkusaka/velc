#![no_std]
// SHA-512 core, Rust reconstruction from the public-domain SHA-512
// implementation in musl 1.2.6 crypt_sha512.c (based on FIPS 180-3).
mod consts;
use consts::K;
use vstd::prelude::*;

verus! {
#[inline(always)]
fn padding_plan(residue: usize) -> (p: (usize, bool))
    requires residue < 128,
    ensures
        p.0 == residue + 1,
        1 <= p.0 <= 128,
        p.1 == (p.0 > 112),
        !p.1 ==> p.0 <= 112,
{
    let start = residue + 1;
    (start, start > 112)
}

#[inline(always)]
fn schedule_slots(i: usize) -> (p: (usize, usize, usize, usize))
    requires 16 <= i < 80,
    ensures p.0 == i - 2, p.1 == i - 7, p.2 == i - 15, p.3 == i - 16,
        p.0 < i, p.1 < i, p.2 < i, p.3 < i,
{
    (i - 2, i - 7, i - 15, i - 16)
}
}

struct Sha512 {
    state: [u64; 8],
    block: [u8; 128],
    len: u128,
}

impl Default for Sha512 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha512 {
    const fn new() -> Self {
        Self {
            state: [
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
            len: 0,
        }
    }

    fn update(&mut self, mut input: &[u8]) {
        let at = (self.len & 127) as usize;
        self.len = self.len.wrapping_add(input.len() as u128);
        if at != 0 {
            let n = (128 - at).min(input.len());
            self.block[at..at + n].copy_from_slice(&input[..n]);
            if at + n < 128 {
                return;
            }
            compress(&mut self.state, &self.block);
            input = &input[n..];
        }
        let (blocks, tail) = input.as_chunks::<128>();
        for block in blocks {
            compress(&mut self.state, block);
        }
        self.block[..tail.len()].copy_from_slice(tail);
    }

    fn finish(mut self) -> [u8; 64] {
        let residue = (self.len & 127) as usize;
        let (mut start, extra) = padding_plan(residue);
        self.block[residue] = 0x80;
        if extra {
            self.block[start..].fill(0);
            compress(&mut self.state, &self.block);
            start = 0;
        }
        self.block[start..112].fill(0);
        self.block[112..].copy_from_slice(&self.len.wrapping_mul(8).to_be_bytes());
        compress(&mut self.state, &self.block);
        let mut output = [0; 64];
        for (lane, word) in output.as_chunks_mut::<8>().0.iter_mut().zip(self.state) {
            *lane = word.to_be_bytes();
        }
        output
    }
}

fn compress(state: &mut [u64; 8], input: &[u8; 128]) {
    let mut words = [0u64; 80];
    for (dst, src) in words.iter_mut().zip(input.as_chunks::<8>().0) {
        *dst = u64::from_be_bytes(*src);
    }
    for i in 16..80 {
        let (a, b, c, d) = schedule_slots(i);
        let x = words[c];
        let y = words[a];
        words[i] = (y.rotate_right(19) ^ y.rotate_right(61) ^ (y >> 6))
            .wrapping_add(words[b])
            .wrapping_add(x.rotate_right(1) ^ x.rotate_right(8) ^ (x >> 7))
            .wrapping_add(words[d]);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (k, w) in K.into_iter().zip(words) {
        let t1 = h
            .wrapping_add(e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41))
            .wrapping_add(g ^ (e & (f ^ g)))
            .wrapping_add(k)
            .wrapping_add(w);
        let t2 = (a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39))
            .wrapping_add((a & b) | (c & (a | b)));
        (a, b, c, d, e, f, g, h) = (t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g);
    }
    for (dst, src) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *dst = dst.wrapping_add(src);
    }
}

mod legacy;
