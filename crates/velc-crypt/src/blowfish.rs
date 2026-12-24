//! bcrypt password hashes (`$2a$`, `$2b$`, `$2x$`, `$2y$`). The algorithm and
//! its compatibility rules follow Solar Designer's crypt_blowfish; see the
//! notice in `blowfish_tables.rs`.
use super::blowfish_tables::*;
use core::ffi::c_char;
use vstd::prelude::*;

const ITOA64: &[u8; 64] = b"./ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
/// "OrpheanBeholderScryDoubt", big-endian.
const MAGIC: [u32; 6] = [
    0x4F727068, 0x65616E42, 0x65686F6C, 0x64657253, 0x63727944, 0x6F756274,
];
/// Prefix, cost and salt: `$2a$NN$` and 22 characters.
const HEAD: usize = 29;
const TOTAL: usize = HEAD + 31;

verus! {
/// Compatibility flags of the subtype letter: bit 0 emulates the historical
/// sign extension bug, bit 1 enables the collision safety measure.
fn subtype(letter: u8) -> (r: Option<u8>)
    ensures r == match letter {
        97u8 => Some(2u8),
        98u8 | 121u8 => Some(4u8),
        120u8 => Some(1u8),
        _ => None,
    },
{
    match letter { 97 => Some(2), 98 | 121 => Some(4), 120 => Some(1), _ => None }
}

/// Six-bit value of a salt character.
fn value(ch: u8) -> (r: Option<u8>)
    ensures r.is_some() ==> r.unwrap() < 64,
        r.is_none() == !(ch == 46 || ch == 47 || 48 <= ch <= 57 || 65 <= ch <= 90
            || 97 <= ch <= 122),
{
    if ch == 46 { Some(0) }
    else if ch == 47 { Some(1) }
    else if (65..=90).contains(&ch) { Some(ch - 63) }
    else if (97..=122).contains(&ch) { Some(ch - 69) }
    else if (48..=57).contains(&ch) { Some(ch + 6) }
    else { None }
}

/// Base-2 logarithm of the iteration count from its two digits.
fn cost(tens: u8, ones: u8) -> (r: Option<u32>)
    ensures
        r.is_some() == (48 <= tens <= 49 && 48 <= ones <= 57),
        r.is_some() ==> r.unwrap() as int == (tens as int - 48) * 10 + ones as int - 48
            && r.unwrap() <= 19,
{
    if !(48..=49).contains(&tens) || !(48..=57).contains(&ones) { None }
    else { Some((tens - 48) as u32 * 10 + (ones - 48) as u32) }
}
}

struct State {
    p: [u32; 18],
    s: [[u32; 256]; 4],
}
impl State {
    #[inline(always)]
    fn round(&self, x: u32) -> u32 {
        let [a, b, c, d] = x.to_be_bytes();
        (self.s[0][a as usize].wrapping_add(self.s[1][b as usize]) ^ self.s[2][c as usize])
            .wrapping_add(self.s[3][d as usize])
    }
    fn encrypt(&self, mut l: u32, mut r: u32) -> (u32, u32) {
        l ^= self.p[0];
        for pair in self.p[1..17].as_chunks::<2>().0 {
            r ^= self.round(l) ^ pair[0];
            l ^= self.round(r) ^ pair[1];
        }
        (r ^ self.p[17], l)
    }
    /// Replace every subkey by a chained encryption, mixing in `salt`.
    fn rekey(&mut self, salt: &[u32; 4]) {
        let (mut l, mut r) = (0, 0);
        for i in 0..9 {
            let at = 2 * (i % 2);
            (l, r) = self.encrypt(l ^ salt[at], r ^ salt[at + 1]);
            self.p[2 * i] = l;
            self.p[2 * i + 1] = r;
        }
        for i in 0..512 {
            let at = 2 * ((i + 1) % 2);
            (l, r) = self.encrypt(l ^ salt[at], r ^ salt[at + 1]);
            self.s[i / 128][2 * (i % 128)] = l;
            self.s[i / 128][2 * (i % 128) + 1] = r;
        }
    }
}

/// Expand the key cyclically, terminator included. Returns the expanded key
/// for the main loop and the initial P-box.
///
/// # Safety
/// `key` is a readable C string.
unsafe fn expand(key: *const u8, flags: u8) -> ([u32; 18], [u32; 18]) {
    let (mut expanded, mut initial) = ([0; 18], [0; 18]);
    let (mut sign, mut diff) = (0u32, 0u32);
    let mut at = key;
    for (i, slot) in expanded.iter_mut().enumerate() {
        let (mut correct, mut buggy) = (0u32, 0u32);
        for j in 0..4 {
            // SAFETY: the cursor returns to the start after the terminator.
            let ch = unsafe { at.read() };
            correct = (correct << 8) | u32::from(ch);
            buggy = (buggy << 8) | (ch as i8) as u32;
            if j != 0 {
                sign |= buggy & 0x80;
            }
            // SAFETY: as above.
            at = if ch == 0 { key } else { unsafe { at.add(1) } };
        }
        diff |= correct ^ buggy;
        *slot = if flags & 1 != 0 { buggy } else { correct };
        initial[i] = INITIAL_P[i] ^ *slot;
    }
    // Deviate from the correct algorithm only where a set of passwords given
    // to the buggy variant would collide with this one: some sign extension
    // happened, yet both variants agree.
    diff |= diff >> 16;
    diff = (diff & 0xffff).wrapping_add(0xffff);
    let safety = (u32::from(flags) & 2) << 15;
    initial[0] ^= (sign << 9) & !diff & safety;
    (expanded, initial)
}

/// # Safety
/// `key` and `setting` are readable C strings.
unsafe fn hash(
    key: *const u8,
    setting: *const u8,
    minimum: u32,
    out: &mut [u8; TOTAL + 1],
) -> Option<()> {
    let mut head = [0u8; HEAD];
    for (i, b) in head.iter_mut().enumerate() {
        // SAFETY: reading stops at the first terminator.
        *b = unsafe { setting.add(i).read() };
        if *b == 0 {
            return None;
        }
    }
    let flags = subtype(head[2])?;
    if head[0] != b'$' || head[1] != b'2' || head[3] != b'$' || head[6] != b'$' {
        return None;
    }
    let count = 1u32 << cost(head[4], head[5])?;
    if count < minimum {
        return None;
    }
    let mut bits = [0u8; 22];
    for (b, ch) in bits.iter_mut().zip(&head[7..]) {
        *b = value(*ch)?;
    }
    let mut salt = [0u8; 16];
    for (i, b) in salt.iter_mut().enumerate() {
        let (at, shift) = (i / 3 * 4 + i % 3, 2 * (i % 3) as u32 + 2);
        *b = ((u16::from(bits[at]) << shift) | (u16::from(bits[at + 1]) >> (6 - shift))) as u8;
    }
    let mut words = [0u32; 4];
    for (w, b) in words.iter_mut().zip(salt.as_chunks::<4>().0) {
        *w = u32::from_be_bytes(*b);
    }

    // SAFETY: the caller's contract.
    let (expanded, initial) = unsafe { expand(key, flags) };
    let mut state = State {
        p: initial,
        s: INITIAL_S,
    };
    state.rekey(&words);
    for _ in 0..count {
        for (p, k) in state.p.iter_mut().zip(&expanded) {
            *p ^= k;
        }
        state.rekey(&[0; 4]);
        for (i, p) in state.p.iter_mut().enumerate() {
            *p ^= words[i % 4];
        }
        state.rekey(&[0; 4]);
    }
    let mut digest = [0u8; 24];
    for (to, from) in digest
        .as_chunks_mut::<8>()
        .0
        .iter_mut()
        .zip(MAGIC.as_chunks::<2>().0)
    {
        let (mut l, mut r) = (from[0], from[1]);
        for _ in 0..64 {
            (l, r) = state.encrypt(l, r);
        }
        to[..4].copy_from_slice(&l.to_be_bytes());
        to[4..].copy_from_slice(&r.to_be_bytes());
    }

    out[..HEAD].copy_from_slice(&head);
    // Only two bits of the last salt character are significant.
    out[HEAD - 1] = ITOA64[usize::from(bits[21] & 0x30)];
    // Historical format: only 23 of the 24 bytes are encoded.
    digest[23] = 0;
    for (i, to) in out[HEAD..TOTAL].iter_mut().enumerate() {
        let at = i * 6 / 8;
        let pair = u16::from_be_bytes([digest[at], digest.get(at + 1).copied().unwrap_or(0)]);
        *to = ITOA64[usize::from((pair >> (10 - (i * 6) % 8)) & 63)];
    }
    out[TOTAL] = 0;
    Some(())
}

core::arch::global_asm!(".hidden __crypt_blowfish");

/// # Safety
/// `key` and `setting` are readable C strings and `output` is writable for
/// 61 bytes. A rejected setting leaves `output` unchanged.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_blowfish(
    key: *const c_char,
    setting: *const c_char,
    output: *mut c_char,
) -> *mut c_char {
    let mut text = [0u8; TOTAL + 1];
    let mut test = *b"$2a$00$abcdefghijklmnopqrstuu\0";
    let mut expected = b"i1D709vfamulimlGcq0qq3UvuUasvEa";
    let mut good = false;
    // SAFETY: the caller's contract; the self-test uses constant strings.
    let checked = unsafe {
        if hash(key.cast(), setting.cast(), 16, &mut text).is_some() {
            core::ptr::copy_nonoverlapping(text.as_ptr(), output.cast(), text.len());
            good = true;
            test[2] = text[2];
            if test[2] == b'x' {
                expected = b"VUrPmXD6q/nVSSp7pNDhCR9071IfIRe";
            }
        }
        // As in the DES variant, the self-test also overwrites secrets. It
        // checks a complete hash and the safety measure separately.
        let secret = b"8b \xd0\xc1\xd2\xcf\xcc\xd8\0";
        let same = hash(secret.as_ptr(), test.as_ptr(), 1, &mut text).is_some()
            && text[..HEAD] == test[..HEAD]
            && &text[HEAD..TOTAL] == expected;
        let probe = b"\xff\xa334\xff\xff\xff\xa3345\0";
        let (safe_key, mut safe) = expand(probe.as_ptr(), 2);
        let (plain_key, plain) = expand(probe.as_ptr(), 4);
        safe[0] ^= 0x10000;
        same && safe[0] == 0xdb9c59bc
            && plain_key[17] == 0x33343500
            && safe_key == plain_key
            && safe == plain
    };
    if good && checked {
        output
    } else {
        c"*".as_ptr().cast_mut()
    }
}
