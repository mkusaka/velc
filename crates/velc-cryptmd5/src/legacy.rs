//! Historical musl-compatible private ABI only. Not for new credentials.
//! See ../NOTICE.md for the original work and redistribution terms.
#[cfg(verus_keep_ghost)]
use crate::caller::layouts;
use crate::caller::{Room, Text, head, limited, tail, tail_mut};
#[cfg(verus_keep_ghost)]
use crate::common::result;
use crate::common::{Line, failed};
use crate::digest::clear;
use vstd::prelude::*;

verus! {

/// Where the padding begins, and whether the length needs a block of its own.
#[inline(always)]
fn padding_position(length: u64) -> (r: (usize, bool))
    ensures r.0 < 64, r.0 as int == length as int % 64, r.1 == (r.0 >= 56),
{
    let slot = (length % 64) as usize;
    (slot, slot >= 56)
}

/// Copy only up to the next compression boundary.
#[inline(always)]
fn feed_span(left: usize, slot: usize) -> (r: (usize,bool))
    requires 0 < left, slot < 64,
    ensures 0 < r.0 <= left, slot + r.0 <= 64,
        r.0 as int == if left < 64 - slot { left as int } else { 64 - slot as int },
        r.1 == (slot + r.0 == 64),
{
    let room = 64 - slot;
    if left < room { (left, false) } else { (room, true) }
}

struct Digest {
    len: u64,
    h: [u32; 4],
    buf: [u8; 64],
}

/// One step: the constant of step `i`, and the word that the round takes.
#[inline(always)]
fn step(a: u32, b: u32, mix: u32, words: &[u32; 16], i: usize, word: usize, turn: u32) -> u32
    requires i < 64,
{
    proof { assert(word & 15 < 16) by (bit_vector); }
    b.wrapping_add(
        a.wrapping_add(mix).wrapping_add(words[word & 15]).wrapping_add(K[i]).rotate_left(turn),
    )
}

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
        for i in 0..16usize {
            words[i] = u32::from_le_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (h[0], h[1], h[2], h[3]);
        for j in 0..4usize {
            let i = 4 * j;
            a = step(a, b, d ^ (b & (c ^ d)), &words, i, i, 7);
            d = step(d, a, c ^ (a & (b ^ c)), &words, i + 1, i + 1, 12);
            c = step(c, d, b ^ (d & (a ^ b)), &words, i + 2, i + 2, 17);
            b = step(b, c, a ^ (c & (d ^ a)), &words, i + 3, i + 3, 22);
        }
        for j in 0..4usize {
            let i = 16 + 4 * j;
            a = step(a, b, c ^ (d & (c ^ b)), &words, i, 5 * i + 1, 5);
            d = step(d, a, b ^ (c & (b ^ a)), &words, i + 1, 5 * (i + 1) + 1, 9);
            c = step(c, d, a ^ (b & (a ^ d)), &words, i + 2, 5 * (i + 2) + 1, 14);
            b = step(b, c, d ^ (a & (d ^ c)), &words, i + 3, 5 * (i + 3) + 1, 20);
        }
        for j in 0..4usize {
            let i = 32 + 4 * j;
            a = step(a, b, b ^ c ^ d, &words, i, 3 * i + 5, 4);
            d = step(d, a, a ^ b ^ c, &words, i + 1, 3 * (i + 1) + 5, 11);
            c = step(c, d, d ^ a ^ b, &words, i + 2, 3 * (i + 2) + 5, 16);
            b = step(b, c, c ^ d ^ a, &words, i + 3, 3 * (i + 3) + 5, 23);
        }
        for j in 0..4usize {
            let i = 48 + 4 * j;
            a = step(a, b, c ^ (b | !d), &words, i, 7 * i, 6);
            d = step(d, a, b ^ (a | !c), &words, i + 1, 7 * (i + 1), 10);
            c = step(c, d, a ^ (d | !b), &words, i + 2, 7 * (i + 2), 15);
            b = step(b, c, d ^ (c | !a), &words, i + 3, 7 * (i + 3), 21);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
    }

    fn feed(&mut self, data: &[u8]) {
        let mut data = data;
        while !data.is_empty()
            decreases data.len(),
        {
            let slot = (self.len % 64) as usize;
            let (n, full) = feed_span(data.len(), slot);
            tail_mut(&mut self.buf, slot).split_at_mut(n).0.copy_from_slice(head(data, n));
            data = tail(data, n);
            self.len = self.len.wrapping_add(n as u64);
            if full {
                Self::block(&mut self.h, &self.buf);
            }
        }
    }

    fn finish(self) -> [u8; 16] {
        let mut h = self.h;
        let mut buf = self.buf;
        let (slot, spill) = padding_position(self.len);
        let len = self.len.wrapping_mul(8);
        buf[slot] = 0x80;
        if spill {
            clear(&mut buf, slot + 1, 64);
            Self::block(&mut h, &buf);
            clear(&mut buf, 0, 56);
        } else {
            clear(&mut buf, slot + 1, 56);
        }
        for i in 0..8usize {
            buf[56 + i] = (len >> (8 * i as u64)) as u8;
        }
        Self::block(&mut h, &buf);
        let mut result = [0u8; 16];
        for i in 0..16usize {
            result[i] = (h[i / 4] >> (8 * (i % 4) as u32)) as u8;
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
    ctx.feed(&MARK);
    ctx.feed(salt);
    let mut left = key.len();
    while left > 16
        decreases left,
    {
        ctx.feed(&other);
        left -= 16;
    }
    ctx.feed(head(&other, left));
    other[0] = 0;
    let mut bits = key.len();
    while bits != 0
        invariant bits > 0 ==> key.len() > 0,
        decreases bits,
    {
        ctx.feed(if bits & 1 != 0 { head(&other, 1) } else { head(key, 1) });
        proof { assert(bits >> 1 < bits) by (bit_vector) requires bits != 0; }
        bits >>= 1;
    }
    let mut md = ctx.finish();
    for i in 0..1000u32 {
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

/// `$1$`.
const MARK: [u8; 3] = [36, 49, 36];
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

const PERM: [[usize; 3]; 5] = [[0, 6, 12], [1, 7, 13], [2, 8, 14], [3, 9, 15], [4, 10, 5]];


/// The salt of a setting: at most 8 bytes behind `$1$`, up to a `$`.
spec fn salt_of(s: Seq<u8>, n: int) -> bool {
    &&& 0 <= n <= 8
    &&& 3 + n <= s.len()
    &&& forall|i: int| 3 <= i < 3 + n ==> #[trigger] s[i] != 36
    &&& n < 8 ==> s.len() == 3 + n || s[3 + n] == 36
}

/// `$1$`, the salt and `$`.
spec fn front(salt: Seq<u8>) -> Seq<u8> {
    (MARK@ + salt).push(36)
}

/// The result for a key and a salt.
fn formatted(key: &[u8], salt: &[u8]) -> (r: Line<35>)
    requires salt.len() <= 8,
    ensures r.wf(), result(r.text(), front(salt@), 22),
{
    let md = value(key, salt);
    let mut line = Line::new();
    line.append(&MARK);
    line.append(salt);
    line.push(b'$');
    let ghost front = front(salt@);
    proof {
        assert(line.text() =~= front);
        assert(front.take(front.len() as int) =~= front);
    }
    line.groups(&md, &PERM, Ghost(front));
    line.digits(md[11] as u32, 2, Ghost(front));
    line.close(Ghost(front));
    line
}

/// The result for a key and a setting, or none if musl refuses them: a key of more than 30000
/// bytes, or a setting that does not begin with `$1$`.
fn crypt(key: &[u8], setting: Text<u8>) -> (r: Option<Line<35>>)
    ensures
        r.is_none() <==> key.len() > 30_000 || !MARK@.is_prefix_of(setting.rest()),
        r.is_some() ==> r.unwrap().wf() && exists|n: int| #[trigger] salt_of(setting.rest(), n)
            && result(r.unwrap().text(), front(setting.rest().subrange(3, 3 + n)), 22),
{
    if key.len() > 30_000
        || setting.char_at(0) != b'$' || setting.char_at(1) != b'1' || setting.char_at(2) != b'$'
    {
        return None;
    }
    let mut setting = setting;
    let ghost all = setting.rest();
    proof { assert(MARK@ =~= all.take(3)); }
    setting.pass(3);
    let mut n = 0;
    while n < 8 && setting.char_at(n) != 0 && setting.char_at(n) != b'$'
        invariant
            n <= 8, n <= setting.rest().len(), setting.rest() == all.skip(3), all.len() >= 3,
            forall|i: int| 3 <= i < 3 + n ==> #[trigger] all[i] != 36,
        decreases 8 - n,
    {
        n += 1;
    }
    let salt = setting.first(n);
    proof {
        assert(salt@ =~= all.subrange(3, 3 + n));
        assert(salt_of(all, n as int));
    }
    Some(formatted(key, salt))
}

const TEST_KEY: [u8; 17] = *b"Xy01@#\x01\x02\x80\x7f\xff\r\n\x81\t !";
const TEST_SALT: [u8; 8] = *b"abcd0123";
const TEST_EXPECTED: [u8; 35] = *b"$1$abcd0123$9Qcg8DyviekV3tDGMZynJ1\0";

/// The self-test of musl: a known answer.
fn healthy() -> bool {
    let check = formatted(&TEST_KEY, &TEST_SALT);
    let mut wrong = 0;
    for i in 0..35usize {
        wrong |= check.bytes[i] ^ TEST_EXPECTED[i];
    }
    wrong == 0
}

/// # Safety
/// The key and the setting are strings, and the result has room for 35 bytes. It may be the
/// memory of the setting, which is not read any more when the result is written. A refused
/// setting or key leaves it as it was.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_md5(key: *const u8, setting: *const u8, output: *mut u8) -> *mut u8
    requires
        0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX, output@.addr != 0, output@.addr + 35 <= usize::MAX,
{
    proof { layouts(); }
    // SAFETY: the contract; no byte of the key behind the 30001st is read.
    let line = unsafe { crypt(limited(key, 30_001), Text::bytes(setting)) };
    let good = line.is_some();
    if let Some(line) = line {
        // SAFETY: the contract.
        let mut room = unsafe { Room::new(output, line.used) };
        room.copy(head(&line.bytes, line.used));
    }
    if healthy() && good { output } else { failed(false) }
}
}
