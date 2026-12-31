//! DES password hashes and the block interface. The algorithm follows the
//! FreeSec implementation; see the notice in `des_tables.rs`.
use super::caller::{Cells, Room, Text, ended, head, look, show};
#[cfg(verus_keep_ghost)]
use super::caller::{holds, layouts, valued};
use super::common::{Line, encode, failed};
#[cfg(verus_keep_ghost)]
use super::common::{digit, letter, result};
use super::des_tables::*;
use vstd::prelude::*;

// The four pairs of rows set disjoint bits, so XOR and OR agree between pairs.
const _: () = {
    let mut used = 0u32;
    let mut i = 0;
    while i < 4 {
        let mut bits = 0;
        let mut j = 0;
        while j < 64 {
            bits |= PSBOX[i][j] | PSBOX[i + 4][j];
            j += 1;
        }
        assert!(used & bits == 0);
        used |= bits;
        i += 1;
    }
};

verus! {

/// How far the halves of the key are turned in each round.
const TURNS: [u32; 16] = [1, 2, 4, 6, 8, 10, 12, 14, 15, 17, 19, 21, 23, 25, 27, 28];

#[derive(Clone, Copy)]
pub(super) struct Schedule {
    l: [u32; 16],
    r: [u32; 16],
}

/// The value of a salt byte, for all bytes as UFC-crypt has it where `char` has a sign.
spec fn bits(c: u8) -> int {
    let signed = if c < 0x80 { c as int } else { c - 0x100 };
    let v = if signed >= 97 { signed - 59 } else if signed >= 65 { signed - 53 } else { signed - 46 };
    v % 64
}

/// Six-bit value of a salt byte. Bytes outside the alphabet get the value
/// that UFC-crypt computes with a signed `char`, whatever our `char` is.
fn salt_bits(ch: u8) -> (r: u32)
    ensures r < 64, r == bits(ch), letter(bits(ch)) == ch <==> digit(ch),
{
    let signed = if ch < 0x80 { ch as i32 } else { ch as i32 - 0x100 };
    let v = if signed >= 97 { signed - 59 }
        else if signed >= 65 { signed - 53 }
        else { signed - 46 };
    (v + 256) as u32 % 64
}

/// Bytes that would break a password file line. The end of the setting is one of them.
fn unsafe_salt(ch: u8) -> (r: bool)
    ensures r == (ch == 0 || ch == 10 || ch == 58),
{
    ch == 0 || ch == b'\n' || ch == b':'
}

/// The 24 salt bits in the order the round function uses.
fn salt_mask(salt: u32) -> u32 {
    let mut left = salt;
    let mut mask = 0u32;
    for _i in 0..24u32 {
        mask = (mask << 1) | (left & 1);
        left >>= 1;
    }
    mask
}

/// Digit `place` of eight, the highest first.
#[inline(always)]
fn nibble(w: u32, place: usize) -> (r: usize)
    requires place < 8,
    ensures r < 16,
{
    let by = 28 - 4 * place as u32;
    proof { assert((w >> by) & 15 < 16) by (bit_vector); }
    ((w >> by) & 15) as usize
}

/// Some bits of a word from bit `low` on.
#[inline(always)]
fn part(w: u32, low: u32, mask: u32) -> (r: usize)
    requires low < 32,
    ensures r <= mask,
{
    proof { assert((w >> low) & mask <= mask) by (bit_vector); }
    ((w >> low) & mask) as usize
}

pub(super) fn schedule(raw0: u32, raw1: u32) -> Schedule {
    // Key permutation, split into two 28-bit halves.
    let mut k0 = 0;
    let mut k1 = 0;
    for i in 0..4usize {
        let j = 2 * i;
        k0 |= KEY_PERM_MASKL[i][nibble(raw0, j)] | KEY_PERM_MASKL[i + 4][nibble(raw1, j)];
        k1 |= KEY_PERM_MASKR[j][nibble(raw0, j)]
            | KEY_PERM_MASKR[j + 1][nibble(raw0, j + 1)]
            | KEY_PERM_MASKR[i + 8][nibble(raw1, j + 1)];
    }

    // Rotate the halves and compress them for each round.
    let mut out = Schedule { l: [0; 16], r: [0; 16] };
    for round in 0..16usize {
        let turn = TURNS[round];
        let t0 = (k0 << turn) | (k0 >> (28 - turn));
        let t1 = (k1 << turn) | (k1 >> (28 - turn));
        let mut l = 0;
        let mut r = 0;
        for i in 0..4usize {
            let high = 25 - 7 * i as u32;
            let low = high - 4;
            l |= COMP_MASKL0[i][part(t0, high, 7)] | COMP_MASKL1[i][part(t0, low, 15)];
            r |= COMP_MASKR0[i][part(t1, high, 7)] | COMP_MASKR1[i][part(t1, low, 15)];
        }
        out.l[round] = l;
        out.r[round] = r;
    }
    out
}

/// Run `count` DES iterations on one block of two big-endian halves.
fn cipher(input: (u32, u32), count: u32, salt: u32, key: &Schedule) -> (u32, u32) {
    let mut l = 0u32;
    let mut r = 0u32;
    for i in 0..8usize {
        l |= IP_MASKL[i][nibble(input.0, i)] | IP_MASKL[i + 8][nibble(input.1, i)];
        r |= IP_MASKR[i][nibble(input.0, i)] | IP_MASKR[i + 8][nibble(input.1, i)];
    }
    for _i in 0..count {
        for i in 0..16usize {
            // Expand both 24-bit halves at once, in the two words of one register.
            // Rotate the first six bits of each half directly into place.
            let high = (r >> 9) ^ (r << 23);
            let low = (r >> 25) ^ (r << 7);
            let pair = ((high as u64) << 32) | low as u64;
            let groups = (pair & 0x00fc_0000_00fc_0000)
                | ((pair >> 2) & 0x0003_f000_0003_f000)
                | ((pair >> 4) & 0x0000_0fc0_0000_0fc0)
                | ((pair >> 6) & 0x0000_003f_0000_003f);
            let left = (groups >> 32) as u32;
            let right = groups as u32;
            assert(left == (((r & 0x0000_0001) << 23) | ((r & 0xf800_0000) >> 9)
                | ((r & 0x1f80_0000) >> 11) | ((r & 0x01f8_0000) >> 13) | ((r & 0x001f_8000) >> 15))
                && right == (((r & 0x0001_f800) << 7) | ((r & 0x0000_1f80) << 5)
                | ((r & 0x0000_01f8) << 3) | ((r & 0x0000_001f) << 1) | ((r & 0x8000_0000) >> 31)))
                by (bit_vector) requires
                    high == (r >> 9) ^ (r << 23), low == (r >> 25) ^ (r << 7),
                    pair == ((high as u64) << 32) | low as u64,
                    groups == (pair & 0x00fc_0000_00fc_0000)
                        | ((pair >> 2) & 0x0003_f000_0003_f000)
                        | ((pair >> 4) & 0x0000_0fc0_0000_0fc0)
                        | ((pair >> 6) & 0x0000_003f_0000_003f),
                    left == (groups >> 32) as u32, right == groups as u32;
            // The salt swaps bits between the halves before the key is added.
            let swap = (left ^ right) & salt;
            let left = left ^ swap ^ key.l[i];
            let right = right ^ swap ^ key.r[i];
            // S-boxes combined with the P-box permutation.
            let mut f = 0;
            for i in 0..4usize {
                let low = 18 - 6 * i as u32;
                f ^= PSBOX[i][part(left, low, 63)] | PSBOX[i + 4][part(right, low, 63)];
            }
            let next = l ^ f;
            l = r;
            r = next;
        }
        core::mem::swap(&mut l, &mut r);
    }
    let mut lo = 0;
    let mut ro = 0;
    for i in 0..4usize {
        ro |= FP_MASKR[i][nibble(l, 2 * i)] | FP_MASKR[i + 4][nibble(r, 2 * i)];
        lo |= FP_MASKL[i][nibble(l, 2 * i + 1)] | FP_MASKL[i + 4][nibble(r, 2 * i + 1)];
    }
    (lo, ro)
}

/// The number that four digits say, the lowest first.
spec fn four(s: Seq<u8>, from: int) -> int {
    bits(s[from]) + 64 * bits(s[from + 1]) + 4096 * bits(s[from + 2]) + 262144 * bits(s[from + 3])
}

/// Four characters from `from` on are digits.
spec fn digits(s: Seq<u8>, from: int) -> bool {
    from + 4 <= s.len() && forall|i: int| from <= i < from + 4 ==> digit(#[trigger] s[i])
}

/// Four-character salt or count field of an extended setting.
fn field(setting: &Text<u8>, from: usize) -> (r: Option<u32>)
    requires from <= setting.rest().len(), from <= 5,
    ensures
        r.is_some() <==> digits(setting.rest(), from as int),
        r matches Some(v) ==> v == four(setting.rest(), from as int),
{
    let ghost s = setting.rest();
    let mut v = 0u32;
    let mut unit = 1u32;
    for i in 0..4usize
        invariant
            s == setting.rest(), from + i <= s.len(), from <= 5,
            forall|j: int| from <= j < from + i ==> digit(#[trigger] s[j]),
            unit == (if i == 0 { 1int } else if i == 1 { 64 } else if i == 2 { 4096 } else if i == 3 { 262144 } else { 16777216 }),
            v < unit,
            v == (if i > 0 { bits(s[from as int]) } else { 0 }) + (if i > 1 { 64 * bits(s[from + 1]) } else { 0 })
                + (if i > 2 { 4096 * bits(s[from + 2]) } else { 0 }) + (if i > 3 { 262144 * bits(s[from + 3]) } else { 0 }),
    {
        // The end of the string is no digit and stops the loop.
        let ch = setting.char_at(from + i);
        let value = salt_bits(ch);
        proof { assert(forall|v: u32| v < 64 ==> #[trigger] (v & 63) == v) by (bit_vector); }
        if encode(value) != ch {
            return None;
        }
        proof { assert(value * unit <= 63 * unit) by (nonlinear_arith) requires value <= 63; }
        v += value * unit;
        unit *= 64;
    }
    Some(v)
}

/// What musl reads from a setting: the count, the salt, and how much of the setting the
/// result begins with. After `_` come four digits for the count, which is not zero, and four
/// for the salt. Everything else is two characters, if a line of the password file can have them.
spec fn parsed(s: Seq<u8>) -> Option<(int, int, int)> {
    if s.len() > 0 && s[0] == 95 {
        if digits(s, 1) && digits(s, 5) && four(s, 1) != 0 { Some((four(s, 1), four(s, 5), 9)) } else { None }
    } else if s.len() < 2 || s[0] == 10 || s[0] == 58 || s[1] == 10 || s[1] == 58 {
        None
    } else {
        Some((25, bits(s[0]) + 64 * bits(s[1]), 2))
    }
}

/// Reads a setting as musl does.
fn parse(setting: &Text<u8>) -> (r: Option<(u32, u32, usize)>)
    ensures
        r.is_none() <==> parsed(setting.rest()).is_none(),
        r matches Some(p) ==> parsed(setting.rest()) == Some((p.0 as int, p.1 as int, p.2 as int)),
{
    let first = setting.char_at(0);
    if first == b'_' {
        let count = field(setting, 1)?;
        if count == 0 {
            return None;
        }
        let salt = field(setting, 5)?;
        return Some((count, salt, 9));
    }
    if unsafe_salt(first) {
        return None;
    }
    let second = setting.char_at(1);
    if unsafe_salt(second) {
        return None;
    }
    Some((25, salt_bits(first) + 64 * salt_bits(second), 2))
}

/// The next eight characters of the key as two halves of a block. Each byte holds seven key
/// bits, shifted left; behind the end of the key are zeros.
fn take(key: &mut Text<u8>) -> (r: (u32, u32))
    ensures
        old(key).rest().len() == 0 ==> final(key).rest().len() == 0,
        old(key).rest().len() > 0 ==> final(key).rest().len() < old(key).rest().len(),
{
    let mut both = 0u64;
    for _i in 0..8usize
        invariant
            key.rest().len() <= old(key).rest().len(),
            _i > 0 && old(key).rest().len() > 0 ==> key.rest().len() < old(key).rest().len(),
    {
        let ch = key.char_at(0);
        if ch != 0 {
            key.skip();
        }
        both = (both << 8) | (ch << 1) as u64;
    }
    ((both >> 32) as u32, both as u32)
}

/// The result for a key and a setting, or none if musl refuses the setting.
fn hash(key: Text<u8>, setting: &Text<u8>) -> (r: Option<Line<21>>)
    ensures
        r.is_none() <==> parsed(setting.rest()).is_none(),
        r matches Some(line) ==> line.wf()
            && result(line.text(), setting.rest().take(parsed(setting.rest()).unwrap().2), 11),
{
    let mut key = key;
    let mut block = take(&mut key);
    let mut keys = schedule(block.0, block.1);
    let (count, salt, kept) = parse(setting)?;
    if kept == 9 {
        while key.char_at(0) != 0
            decreases key.rest().len(),
        {
            // Encrypt the block with itself, then add the next eight.
            let halves = cipher(block, 1, 0, &keys);
            let more = take(&mut key);
            block = (halves.0 ^ more.0, halves.1 ^ more.1);
            keys = schedule(block.0, block.1);
        }
    }
    let mut line = Line::new();
    line.append(setting.first(kept));
    let ghost front = setting.rest().take(kept as int);
    proof {
        assert(line.text() =~= front);
        assert(front.take(front.len() as int) =~= front);
    }
    let (r0, r1) = cipher((0, 0), count, salt_mask(salt), &keys);
    digits_of(&mut line, r0 >> 8, 4, Ghost(front));
    digits_of(&mut line, (r0 << 16) | (r1 >> 16), 4, Ghost(front));
    digits_of(&mut line, r1 << 2, 3, Ghost(front));
    line.close(Ghost(front));
    Some(line)
}

/// Goes on with `count` digits for the low bits of a word, the highest first.
fn digits_of(line: &mut Line<21>, word: u32, count: usize, Ghost(front): Ghost<Seq<u8>>)
    requires old(line).open(front), count <= 4, old(line).used + count <= 21,
    ensures final(line).open(front), final(line).used == old(line).used + count,
{
    let mut left = count;
    while left > 0
        invariant left <= count <= 4, line.open(front), line.used == old(line).used + count - left, old(line).used + count <= 21,
        decreases left,
    {
        left -= 1;
        line.digits(word >> (6 * left as u32), 1, Ghost(front));
    }
}

/// The same bytes with a zero at the end, where they have one: Verus does not look into the
/// text of a literal.
#[inline(always)]
pub(super) fn sealed<const N: usize>(text: [u8; N]) -> (r: [u8; N])
    requires N > 0,
    ensures r@[N - 1] == 0, forall|i: int| 0 <= i < N - 1 ==> r@[i] == text@[i],
{
    let mut text = text;
    text[N - 1] = 0;
    text
}

const SECRET: [u8; 21] = *b"\x80\xff\x80\x01 \x7f\x81\x80\x80\x0d\x0a\xff\x7f \x81 test\0";

/// The self-test of musl, with a setting of the same kind. It detects a miscompiled cipher
/// and overwrites the sensitive stack contents of the first call.
fn healthy(extended: bool) -> bool {
    let secret = sealed(SECRET);
    let (test, expected): ([u8; 10], [u8; 21]) = if extended {
        (*b"_0.../9Zz\0", *b"_0.../9ZzX7iSJNd21sU\0")
    } else {
        (*b"\x80x\0\0\0\0\0\0\0\0", *b"\x80x22/wK52ZKGA\0\0\0\0\0\0\0\0")
    };
    let test = sealed(test);
    let Some(line) = hash(ended(&secret, Ghost(20)), &ended(&test, Ghost(9))) else { return false };
    let mut wrong = 0;
    for i in 0..21usize {
        wrong |= line.bytes[i] ^ expected[i];
    }
    wrong == 0
}

/// # Safety
/// `key` and `setting` are strings and `output` has room for 21 bytes. It may be the memory of
/// the setting, which is not read any more when the result is written. A refused setting
/// leaves it as it was.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_des(key: *const u8, setting: *const u8, output: *mut u8) -> *mut u8
    requires
        0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX, output@.addr != 0, output@.addr + 21 <= usize::MAX,
{
    proof { layouts(); }
    // SAFETY: the contract.
    let (key, setting) = unsafe { (Text::bytes(key), Text::bytes(setting)) };
    let first = setting.char_at(0);
    let line = hash(key, &setting);
    let good = line.is_some();
    if let Some(line) = line {
        // SAFETY: the contract.
        let mut room = unsafe { Room::new(output, line.used) };
        room.copy(head(&line.bytes, line.used));
    }
    if healthy(first == b'_') && good { output } else { failed(first == b'*') }
}

/// 32 bytes with one bit each.
fn gather(bits: *const u8, from: usize, Tracked(cells): Tracked<&Cells<u8>>) -> u32
    requires from + 32 <= 64, holds(*cells, bits as *mut u8, 64), valued(*cells, 64),
{
    let mut v = 0;
    for i in 0..32usize
        invariant from + 32 <= 64, holds(*cells, bits as *mut u8, 64), valued(*cells, 64),
    {
        let byte = *look(bits, from + i, Ghost(64), Tracked(cells));
        v = (v << 1) | (byte & 1) as u32;
    }
    v
}

/// # Safety
/// `key` is readable for 64 bytes, each holding one bit. The callers serialize this function
/// and `encrypt`, which share the key.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setkey(key: *const u8)
    requires key@.addr != 0, key@.addr + 64 <= usize::MAX,
{
    proof { layouts(); }
    // SAFETY: the contract.
    let bits = unsafe { show(key, 64) };
    // SAFETY: the callers serialize.
    unsafe { store(schedule(gather(key, 0, bits), gather(key, 32, bits))) }
}

/// # Safety
/// `block` is readable and writable for 64 bytes, each holding one bit; `setkey`.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn encrypt(block: *mut u8, decrypt: i32)
    requires block@.addr != 0, block@.addr + 64 <= usize::MAX,
{
    proof { layouts(); }
    // SAFETY: the callers serialize.
    let mut key = unsafe { stored() };
    if decrypt != 0 {
        key.l.reverse();
        key.r.reverse();
    }
    // SAFETY: the contract.
    let bits = unsafe { show(block, 64) };
    let out = cipher((gather(block, 0, bits), gather(block, 32, bits)), 1, 0, &key);
    // SAFETY: the contract; the bytes were read.
    let mut room = unsafe { Room::new(block, 64) };
    for i in 0..64usize
        invariant room.all().len() == 64,
    {
        let half = if i < 32 { out.0 } else { out.1 };
        room.set(i, ((half >> (31 - i as u32 % 32)) & 1) as u8);
    }
}

/// The key of the last `setkey`.
///
/// # Safety
/// No other thread is in `setkey` meanwhile.
#[verifier::external_body]
#[inline(always)]
unsafe fn stored() -> Schedule {
    // SAFETY: the contract.
    unsafe { (&raw const BLOCK_KEY).read() }
}

/// # Safety
/// No other thread is in `setkey` or `encrypt` meanwhile.
#[verifier::external_body]
#[inline(always)]
unsafe fn store(key: Schedule) {
    // SAFETY: the contract.
    unsafe { (&raw mut BLOCK_KEY).write(key) }
}

}

core::arch::global_asm!(".hidden __crypt_des");

static mut BLOCK_KEY: Schedule = Schedule {
    l: [0; 16],
    r: [0; 16],
};
