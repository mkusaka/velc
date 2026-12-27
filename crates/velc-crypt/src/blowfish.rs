//! bcrypt password hashes (`$2a$`, `$2b$`, `$2x$`, `$2y$`). The algorithm and
//! its compatibility rules follow Solar Designer's crypt_blowfish; see the
//! notice in `blowfish_tables.rs`.
use super::blowfish_tables::*;
#[cfg(verus_keep_ghost)]
use super::caller::layouts;
use super::caller::{Room, Text, ended};
use super::common::failed;
#[cfg(verus_keep_ghost)]
use super::common::{digit, result};
use super::des::sealed;
use vstd::prelude::*;

verus! {

/// "OrpheanBeholderScryDoubt", big-endian.
const MAGIC: [u32; 6] = [
    0x4F727068, 0x65616E42, 0x65686F6C, 0x64657253, 0x63727944, 0x6F756274,
];
/// Prefix, cost and salt: `$2a$NN$` and 22 characters.
const HEAD: usize = 29;
/// With 31 digits of the hash, but not the zero.
const TOTAL: usize = 60;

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
    ensures r.is_some() ==> r.unwrap() < 64, r.is_some() <==> digit(ch),
{
    if ch == 46 { Some(0) }
    else if ch == 47 { Some(1) }
    else if (65..=90).contains(&ch) { Some(ch - 63) }
    else if (97..=122).contains(&ch) { Some(ch - 69) }
    else if (48..=57).contains(&ch) { Some(ch + 6) }
    else { None }
}

/// The character for the low six bits, the inverse of `value`.
fn character(word: u32) -> (r: u8)
    ensures digit(r),
{
    let v = (word % 64) as u8;
    if v < 2 { v + 46 } else if v < 28 { v + 63 } else if v < 54 { v + 69 } else { v - 6 }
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

struct State {
    p: [u32; 18],
    s: [[u32; 256]; 4],
}

impl State {
    #[inline(always)]
    fn round(&self, x: u32) -> u32 {
        (self.s[0][(x >> 24) as u8 as usize].wrapping_add(self.s[1][(x >> 16) as u8 as usize])
            ^ self.s[2][(x >> 8) as u8 as usize]).wrapping_add(self.s[3][x as u8 as usize])
    }

    fn encrypt(&self, l: u32, r: u32) -> (u32, u32) {
        let mut l = l ^ self.p[0];
        let mut r = r;
        for i in 0..8usize {
            r ^= self.round(l) ^ self.p[2 * i + 1];
            l ^= self.round(r) ^ self.p[2 * i + 2];
        }
        (r ^ self.p[17], l)
    }

    /// Replace every subkey by a chained encryption, mixing in `salt`.
    fn rekey(&mut self, salt: &[u32; 4]) {
        let mut last = (0, 0);
        for i in 0..9usize {
            let at = 2 * (i % 2);
            last = self.encrypt(last.0 ^ salt[at], last.1 ^ salt[at + 1]);
            self.p[2 * i] = last.0;
            self.p[2 * i + 1] = last.1;
        }
        for i in 0..512usize {
            let at = 2 * ((i + 1) % 2);
            last = self.encrypt(last.0 ^ salt[at], last.1 ^ salt[at + 1]);
            self.s[i / 128][2 * (i % 128)] = last.0;
            self.s[i / 128][2 * (i % 128) + 1] = last.1;
        }
    }
}

/// Expand the key cyclically, terminator included. Returns the expanded key
/// for the main loop and the initial P-box.
fn expand(key: &Text<u8>, flags: u8) -> ([u32; 18], [u32; 18]) {
    let mut expanded = [0u32; 18];
    let mut initial = [0u32; 18];
    let mut sign = 0u32;
    let mut diff = 0u32;
    let mut next = key.again();
    for i in 0..18usize {
        let mut correct = 0u32;
        let mut buggy = 0u32;
        for j in 0..4usize {
            let ch = next.char_at(0);
            correct = (correct << 8) | ch as u32;
            buggy = (buggy << 8) | (ch as i8) as u32;
            if j != 0 {
                sign |= buggy & 0x80;
            }
            if ch == 0 {
                next = key.again();
            } else {
                next.skip();
            }
        }
        diff |= correct ^ buggy;
        let word = if flags & 1 != 0 { buggy } else { correct };
        expanded[i] = word;
        initial[i] = INITIAL_P[i] ^ word;
    }
    // Deviate from the correct algorithm only where a set of passwords given
    // to the buggy variant would collide with this one: some sign extension
    // happened, yet both variants agree.
    diff |= diff >> 16;
    diff = (diff & 0xffff).wrapping_add(0xffff);
    let safety = (flags as u32 & 2) << 15;
    initial[0] ^= (sign << 9) & !diff & safety;
    (expanded, initial)
}

/// The settings that musl takes: `$2`, a known letter, `$`, a cost from `least` to 19, `$` and
/// 22 characters of the salt. What follows has no meaning.
spec fn accepted(s: Seq<u8>, least: int) -> bool {
    &&& s.len() >= 29
    &&& s[0] == 36 && s[1] == 50 && s[3] == 36 && s[6] == 36
    &&& s[2] == 97 || s[2] == 98 || s[2] == 120 || s[2] == 121
    &&& 48 <= s[4] <= 49 && 48 <= s[5] <= 57
    &&& (s[4] - 48) * 10 + s[5] - 48 >= least
    &&& forall|i: int| 7 <= i < 29 ==> digit(#[trigger] s[i])
}

/// 16 bytes of the salt as four words.
fn salt_words(bits: &[u8; 22]) -> [u32; 4] {
    let mut words = [0u32; 4];
    for i in 0..16usize {
        let from = i / 3 * 4 + i % 3;
        let shift = 2 * (i % 3) as u32 + 2;
        let byte = ((bits[from] as u32) << shift) | (bits[from + 1] as u32 >> (6 - shift));
        words[i / 4] = (words[i / 4] << 8) | (byte & 255);
    }
    words
}

/// The six words of the hash.
fn digest(key: &Text<u8>, flags: u8, log: u32, salt: &[u32; 4]) -> [u32; 6]
    requires log <= 19,
{
    let (expanded, initial) = expand(key, flags);
    let mut state = State { p: initial, s: INITIAL_S };
    state.rekey(salt);
    for _i in 0..1u32 << log {
        for i in 0..18usize {
            state.p[i] ^= expanded[i];
        }
        state.rekey(&[0; 4]);
        for i in 0..18usize {
            state.p[i] ^= salt[i % 4];
        }
        state.rekey(&[0; 4]);
    }
    let mut out = [0u32; 6];
    for i in 0..3usize {
        let mut both = (MAGIC[2 * i], MAGIC[2 * i + 1]);
        for _i in 0..64u32 {
            both = state.encrypt(both.0, both.1);
        }
        out[2 * i] = both.0;
        out[2 * i + 1] = both.1;
    }
    out
}

/// The result for a key and a setting, or none if musl refuses the setting. The cost has to be
/// at least `least`.
fn hash(key: &Text<u8>, setting: &Text<u8>, least: u32) -> (r: Option<[u8; 61]>)
    ensures
        r.is_some() <==> accepted(setting.rest(), least as int),
        r matches Some(text) ==> text@.take(28) == setting.rest().take(28) && digit(text@[28])
            && result(text@, text@.take(29), 31),
{
    let ghost s = setting.rest();
    let mut text = [0u8; TOTAL + 1];
    let mut i = 0;
    while i < HEAD
        invariant
            i <= 29,
            s == setting.rest(), i <= s.len(), text@[60] == 0,
            forall|j: int| 0 <= j < i ==> text@[j] == #[trigger] s[j],
        decreases 29 - i,
    {
        let c = setting.char_at(i);
        if c == 0 {
            return None;
        }
        text[i] = c;
        i += 1;
    }
    if text[0] != b'$' || text[1] != b'2' || text[3] != b'$' || text[6] != b'$' {
        return None;
    }
    let flags = subtype(text[2])?;
    let log = cost(text[4], text[5])?;
    if log < least {
        return None;
    }
    let mut bits = [0u8; 22];
    for i in 0..22usize
        invariant
            s == setting.rest(), s.len() >= 29, forall|j: int| 0 <= j < 29 ==> text@[j] == #[trigger] s[j],
            forall|j: int| 7 <= j < 7 + i ==> digit(#[trigger] s[j]),
    {
        let c = text[7 + i];
        assert(c == s[7 + i]);
        bits[i] = value(c)?;
    }
    let words = digest(key, flags, log, &salt_words(&bits));

    // Only two bits of the last salt character are significant.
    text[HEAD - 1] = character(bits[21] as u32 & 0x30);
    // Historical format: only 23 of the 24 bytes are encoded.
    let bytes = [words[0], words[1], words[2], words[3], words[4], words[5] & 0xffff_ff00];
    for i in 0..31usize
        invariant
            forall|j: int| 0 <= j < 28 ==> text@[j] == #[trigger] s[j], digit(text@[28]), text@[60] == 0,
            forall|j: int| 29 <= j < 29 + i ==> digit(#[trigger] text@[j]),
    {
        // Six bits from bit `6 * i` on, which may lie in two words.
        let word = 6 * i / 32;
        let next = if word < 5 { bytes[word + 1] } else { 0 };
        let pair = ((bytes[word] as u64) << 32) | next as u64;
        text[HEAD + i] = character(((pair >> (58 - (6 * i % 32) as u64)) % 64) as u32);
    }
    proof {
        assert(text@.take(28) =~= s.take(28));
    }
    Some(text)
}

const SECRET: [u8; 10] = *b"8b \xd0\xc1\xd2\xcf\xcc\xd8\0";
const PROBE: [u8; 12] = *b"\xff\xa334\xff\xff\xff\xa3345\0";

/// The self-test of musl. It checks a complete hash and the safety measure separately, and
/// overwrites the secrets on the stack.
fn healthy(letter: u8) -> bool {
    let mut test = sealed(*b"$2a$00$abcdefghijklmnopqrstuu\0");
    test[2] = letter;
    let expected = if letter == b'x' { *b"VUrPmXD6q/nVSSp7pNDhCR9071IfIRe" } else { *b"i1D709vfamulimlGcq0qq3UvuUasvEa" };
    let secret = sealed(SECRET);
    let Some(text) = hash(&ended(&secret, Ghost(9)), &ended(&test, Ghost(29)), 0) else { return false };
    let mut wrong = 0;
    for i in 0..HEAD {
        wrong |= text[i] ^ test[i];
    }
    for i in 0..31usize {
        wrong |= text[HEAD + i] ^ expected[i];
    }
    let probe = sealed(PROBE);
    let probe = ended(&probe, Ghost(11));
    let (safe_key, safe) = expand(&probe, 2);
    let (plain_key, plain) = expand(&probe, 4);
    let mut other = (safe[0] ^ 0xdb9c59bc ^ 0x10000) | (plain_key[17] ^ 0x33343500) | (plain[0] ^ 0xdb9c59bc);
    for i in 0..18usize {
        other |= safe_key[i] ^ plain_key[i];
        if i != 0 {
            other |= safe[i] ^ plain[i];
        }
    }
    wrong == 0 && other == 0
}

core::arch::global_asm!(".hidden __crypt_blowfish");

/// # Safety
/// `key` and `setting` are strings and `output` has room for 61 bytes. It may be the memory of
/// the setting, which is not read any more when the result is written. A refused setting
/// leaves it as it was.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_blowfish(key: *const u8, setting: *const u8, output: *mut u8) -> *mut u8
    requires
        0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX, output@.addr != 0, output@.addr + 61 <= usize::MAX,
{
    proof { layouts(); }
    // SAFETY: the contract.
    let (key, setting) = unsafe { (Text::bytes(key), Text::bytes(setting)) };
    let text = hash(&key, &setting, 4);
    let good = text.is_some();
    let mut letter = b'a';
    if let Some(text) = text {
        // SAFETY: the contract.
        let mut room = unsafe { Room::new(output, 61) };
        room.copy(&text);
        letter = text[2];
    }
    if healthy(letter) && good { output } else { failed(false) }
}

}
