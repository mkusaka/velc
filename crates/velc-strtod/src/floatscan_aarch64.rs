//! AArch64 floating input with a 113-bit intermediate.
//!
//! The conversion follows musl 1.2.6 src/internal/floatscan.c operation by
//! operation, so results, end positions, errno and exceptions agree in every
//! rounding mode. `long double` is the software binary128 type `Q`. Decimal
//! numbers first go through `scaled`, which is not from musl; its results are
//! those of musl because both round the exact value once.
//!
//! Copyright (c) 2005-2020 Rich Felker, et al. MIT license; see
//! crates/velc-quad/LICENSE-MUSL.
use super::scaled::{Format, scaled};
use super::soft::Q;
use core::arch::aarch64::uint8x16_t;
use core::ffi::{c_char, c_void};

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn iswspace(c: u32) -> i32;
}

const EINVAL: i32 = 22;
const ERANGE: i32 = 34;
const MANT_DIG: i32 = 113;
const LIMBS: usize = 2048;
const MASK: usize = LIMBS - 1;
const DIGITS: usize = 4;
const BILLION: u32 = 1_000_000_000;
const TH: [u32; DIGITS] = [10384593, 717069655, 257060992, 658440191];
/// Decimal digits that always fit in a word.
const WORD_DIGITS: u32 = 19;
const P10S: [u32; 8] = [
    10,
    100,
    1000,
    10000,
    100_000,
    1_000_000,
    10_000_000,
    100_000_000,
];
const HALF: Q = Q::pow2(-1);

fn set_errno(e: i32) {
    // SAFETY: the runtime returns this thread's writable errno object.
    unsafe { __errno_location().write(e) }
}

#[derive(Clone, Copy)]
enum Precision {
    Single,
    Double,
    Extended,
}

/// Input characters; the position after the last one reads as a terminator.
trait Source {
    fn at(&self, i: usize) -> u8;
}
/// NUL-terminated string. The scanner never moves past a NUL.
struct Text(*const u8);
impl Source for Text {
    #[inline(always)]
    fn at(&self, i: usize) -> u8 {
        // SAFETY: no character before index i was the terminator.
        unsafe { self.0.add(i).read() }
    }
}
/// NUL-terminated wide string; other characters above 127 never match.
struct WideText(*const u32);
impl Source for WideText {
    #[inline(always)]
    fn at(&self, i: usize) -> u8 {
        // SAFETY: no character before index i was the terminator.
        let c = unsafe { self.0.add(i).read() };
        if c < 128 { c as u8 } else { b'@' }
    }
}
struct Window<'a>(&'a [u8]);
impl Source for Window<'_> {
    #[inline(always)]
    fn at(&self, i: usize) -> u8 {
        self.0.get(i).copied().unwrap_or(0)
    }
}

struct Reader<S> {
    source: S,
    pos: usize,
}
impl<S: Source> Reader<S> {
    #[inline(always)]
    fn get(&mut self) -> u8 {
        let c = self.source.at(self.pos);
        self.pos = self.pos.wrapping_add(1);
        c
    }
    #[inline(always)]
    fn unget(&mut self) {
        self.pos = self.pos.wrapping_sub(1);
    }
    /// Reports that nothing was converted.
    fn reject(&mut self) -> Q {
        self.pos = 0;
        Q::ZERO
    }
}

#[inline(always)]
fn dec(c: u8) -> Option<u32> {
    let d = u32::from(c.wrapping_sub(b'0'));
    if d < 10 { Some(d) } else { None }
}

fn scanexp<S: Source>(f: &mut Reader<S>, pok: bool) -> Option<i64> {
    let mut c = f.get();
    let mut negative = false;
    if c == b'+' || c == b'-' {
        negative = c == b'-';
        c = f.get();
        if dec(c).is_none() && pok {
            f.unget();
        }
    }
    if dec(c).is_none() {
        f.unget();
        return None;
    }
    let mut y = 0i64;
    while let Some(d) = dec(c) {
        if y < i64::MAX / 100 {
            y = 10 * y + i64::from(d);
        }
        c = f.get();
    }
    f.unget();
    Some(if negative { -y } else { y })
}

fn signed(sign: i32, x: u64) -> Q {
    let x = Q::from_u64(x);
    if sign < 0 { -x } else { x }
}
fn overflow(sign: i32) -> Q {
    set_errno(ERANGE);
    signed(sign, 1) * Q::MAX * Q::MAX
}
fn underflow(sign: i32) -> Q {
    set_errno(ERANGE);
    signed(sign, 1) * Q::MIN_POSITIVE * Q::MIN_POSITIVE
}
fn zero(sign: i32) -> Q {
    if sign < 0 { -Q::ZERO } else { Q::ZERO }
}

/// Where the digits of a number are, from the first one that is not zero.
struct Digits {
    /// Position of the first digit.
    first: usize,
    count: i64,
    /// Digits in front of the radix point, with the exponent.
    point: i64,
}

fn decfloat<S: Source>(
    f: &mut Reader<S>,
    mut c: u8,
    bits: i32,
    emin: i32,
    sign: i32,
    pok: bool,
) -> Q {
    let (mut gotdig, mut gotrad) = (false, false);
    let mut point = 0i64;
    while c == b'0' {
        gotdig = true;
        c = f.get();
    }
    if c == b'.' {
        gotrad = true;
        c = f.get();
        while c == b'0' {
            gotdig = true;
            point -= 1;
            c = f.get();
        }
    }
    let first = f.pos.wrapping_sub(1);
    // The first 38 digits, and whether another one is not zero.
    let (mut words, mut used) = ([0u64; 2], 0u32);
    let (mut count, mut more) = (0i64, false);
    loop {
        if let Some(d) = dec(c) {
            count += 1;
            if used < WORD_DIGITS {
                words[0] = words[0] * 10 + u64::from(d);
                used += 1;
            } else if used < 2 * WORD_DIGITS {
                words[1] = words[1] * 10 + u64::from(d);
                used += 1;
            } else {
                more |= d != 0;
            }
        } else if c == b'.' && !gotrad {
            gotrad = true;
            point = count;
        } else {
            break;
        }
        c = f.get();
    }
    gotdig |= count != 0;
    if !gotrad {
        point = count;
    }

    if gotdig && c | 32 == b'e' {
        let e10 = match scanexp(f, pok) {
            Some(e) => e,
            None if pok => {
                f.unget();
                0
            }
            None => return f.reject(),
        };
        point += e10;
    } else {
        f.unget();
    }
    if !gotdig {
        set_errno(EINVAL);
        return f.reject();
    }

    // Zero, and early overflow and underflow.
    if count == 0 {
        return zero(sign);
    }
    if point > i64::from(-emin / 2) {
        return overflow(sign);
    }
    if point < i64::from(emin - 2 * MANT_DIG) {
        return underflow(sign);
    }

    if !more && words[1] == 0 {
        // The digits from here on are zeros.
        let kept = i64::from(used.min(WORD_DIGITS));
        if point == kept && words[0] >> bits.min(63) == 0 {
            return signed(sign, words[0]);
        }
        // Without pushback the caller may drop the value before it becomes a
        // float, and then musl leaves an integer like this one unrounded.
        if bits < 30 && !pok && point <= 9 {
            let (mut value, mut last) = (words[0], kept);
            while value % 10 == 0 {
                value /= 10;
                last -= 1;
            }
            if last < 9 && last <= point {
                for _ in last..point {
                    value *= 10;
                }
                return signed(sign, value);
            }
        }
    }

    let mut value = u128::from(words[0]);
    if used > WORD_DIGITS {
        let mut unit = 1u64;
        for _ in WORD_DIGITS..used {
            unit *= 10;
        }
        value = value * u128::from(unit) + u128::from(words[1]);
    }
    let power = point - i64::from(used);
    if let Some(r) = scaled(value, power, more, sign < 0, Format { bits, emin }) {
        if r.tiny {
            set_errno(ERANGE);
        }
        return r.value;
    }
    let digits = Digits {
        first,
        count,
        point,
    };
    limbs(&f.source, &digits, bits, emin, sign)
}

/// The conversion of musl on limbs of nine digits.
#[inline(never)]
fn limbs<S: Source>(source: &S, digits: &Digits, mut bits: i32, emin: i32, sign: i32) -> Q {
    let mut x = [0u32; LIMBS];
    let emax = -emin - bits + 3;
    let (mut j, mut k) = (0u32, 0usize);
    let (mut at, mut left) = (digits.first, digits.count);
    while left > 0 {
        if let Some(d) = dec(source.at(at)) {
            left -= 1;
            if k < LIMBS - 3 {
                x[k & MASK] = x[k & MASK] * 10 + d;
                j += 1;
                if j == 9 {
                    k += 1;
                    j = 0;
                }
            } else if d != 0 {
                x[LIMBS - 4] |= 1;
            }
        }
        at = at.wrapping_add(1);
    }

    // Align the incomplete final base 10^9 digit.
    if j != 0 {
        while j < 9 {
            x[k & MASK] = x[k & MASK].wrapping_mul(10);
            j += 1;
        }
        k += 1;
    }
    let mut a = 0usize;
    let mut z = k;
    let mut e2 = 0i32;
    let mut rp = digits.point as i32;

    while x[z.wrapping_sub(1) & MASK] == 0 {
        z -= 1;
    }

    // Align the radix point to a base 10^9 digit boundary.
    if rp % 9 != 0 {
        let rpm9 = if rp >= 0 { rp % 9 } else { rp % 9 + 9 };
        let p10 = P10S.get((8 - rpm9) as usize).copied().unwrap_or(10);
        let p10 = core::num::NonZeroU32::new(p10).unwrap_or(core::num::NonZeroU32::MIN);
        let scale = BILLION / p10;
        let mut carry = 0;
        let mut k = a;
        while k != z {
            let digit = x[k & MASK];
            let rest = digit % p10;
            x[k & MASK] = digit / p10 + carry;
            carry = scale * rest;
            if k == a && x[k & MASK] == 0 {
                a = (a + 1) & MASK;
                rp -= 9;
            }
            k += 1;
        }
        if carry != 0 {
            x[z & MASK] = carry;
            z += 1;
        }
        rp += 9 - rpm9;
    }

    // Upscale until the wanted bits are left of the radix point.
    const POINT: i32 = 9 * DIGITS as i32;
    while rp < POINT || rp == POINT && x[a & MASK] < TH[0] {
        let mut carry = 0u32;
        e2 -= 29;
        let mut k = z.wrapping_sub(1) & MASK;
        loop {
            let tmp = (u64::from(x[k & MASK]) << 29) + u64::from(carry);
            if tmp > u64::from(BILLION) {
                carry = (tmp / u64::from(BILLION)) as u32;
                x[k & MASK] = (tmp % u64::from(BILLION)) as u32;
            } else {
                carry = 0;
                x[k & MASK] = tmp as u32;
            }
            if k == z.wrapping_sub(1) & MASK && k != a && x[k & MASK] == 0 {
                z = k;
            }
            if k == a {
                break;
            }
            k = k.wrapping_sub(1) & MASK;
        }
        if carry != 0 {
            rp += 9;
            a = a.wrapping_sub(1) & MASK;
            if a == z {
                z = z.wrapping_sub(1) & MASK;
                x[z.wrapping_sub(1) & MASK] |= x[z & MASK];
            }
            x[a & MASK] = carry;
        }
    }

    // Downscale until exactly that many bits are left of the radix point.
    loop {
        let mut carry = 0u32;
        let mut i = 0;
        while i < DIGITS {
            let k = (a + i) & MASK;
            if k == z || x[k] < TH[i] {
                i = DIGITS;
                break;
            }
            if x[k] > TH[i] {
                break;
            }
            i += 1;
        }
        if i == DIGITS && rp == POINT {
            break;
        }
        let sh = if rp > 9 + POINT { 9 } else { 1 };
        e2 += sh;
        let mut k = a;
        while k != z {
            let digit = x[k & MASK];
            let rest = digit & ((1 << sh) - 1);
            x[k & MASK] = (digit >> sh) + carry;
            carry = (BILLION >> sh) * rest;
            if k == a && x[k & MASK] == 0 {
                a = (a + 1) & MASK;
                rp -= 9;
            }
            k = (k + 1) & MASK;
        }
        if carry != 0 {
            if (z + 1) & MASK != a {
                x[z & MASK] = carry;
                z = (z + 1) & MASK;
            } else {
                x[z.wrapping_sub(1) & MASK] |= 1;
            }
        }
    }

    // Assemble the wanted bits.
    let mut y = Q::ZERO;
    let billion = Q::from_u64(u64::from(BILLION));
    for i in 0..DIGITS {
        if (a + i) & MASK == z {
            x[z & MASK] = 0;
            z = (z + 1) & MASK;
        }
        y = billion * y + Q::from_u64(u64::from(x[(a + i) & MASK]));
    }
    y = y * signed(sign, 1);

    // Limit the precision of subnormal results.
    let mut denormal = false;
    if bits > MANT_DIG + e2 - emin {
        bits = (MANT_DIG + e2 - emin).max(0);
        denormal = true;
    }
    // The bias forces rounding at the wanted bit.
    let mut frac = Q::ZERO;
    let mut bias = Q::ZERO;
    if bits < MANT_DIG {
        bias = Q::pow2(2 * MANT_DIG - bits - 1).copysign(y);
        frac = y.fmod(Q::pow2(MANT_DIG - bits));
        y = y - frac;
        y = y + bias;
    }
    // The decimal tail affects rounding.
    let tail = (a + DIGITS) & MASK;
    if tail != z {
        let t = x[tail];
        let last = (a + DIGITS + 1) & MASK == z;
        let quarters = match t.cmp(&500_000_000) {
            core::cmp::Ordering::Less => i32::from(t != 0 || !last),
            core::cmp::Ordering::Greater => 3,
            core::cmp::Ordering::Equal => {
                if last {
                    2
                } else {
                    3
                }
            }
        };
        if quarters != 0 {
            frac = frac + signed(sign, quarters as u64) * Q::pow2(-2);
        }
        if MANT_DIG - bits >= 2 && frac.fmod(Q::ONE).is_zero() {
            frac = frac + Q::ONE;
        }
    }
    y = y + frac;
    y = y - bias;

    if (e2 + MANT_DIG) & i32::MAX > emax - 5 {
        if y.abs() >= Q::pow2(MANT_DIG) {
            if denormal && bits == MANT_DIG + e2 - emin {
                denormal = false;
            }
            y = y * HALF;
            e2 += 1;
        }
        if e2 + MANT_DIG > emax || denormal && !frac.is_zero() {
            set_errno(ERANGE);
        }
    }
    y.scalbn(e2)
}

fn hexfloat<S: Source>(f: &mut Reader<S>, mut bits: i32, emin: i32, sign: i32, pok: bool) -> Q {
    let mut x = 0u32;
    let mut y = Q::ZERO;
    let mut scale = Q::ONE;
    let sixteenth = Q::pow2(-4);
    let (mut gottail, mut gotrad, mut gotdig) = (false, false, false);
    let (mut rp, mut dc) = (0i64, 0i64);

    let mut c = f.get();
    while c == b'0' {
        gotdig = true;
        c = f.get();
    }
    if c == b'.' {
        gotrad = true;
        c = f.get();
        while c == b'0' {
            gotdig = true;
            rp -= 1;
            c = f.get();
        }
    }
    loop {
        let d = match c {
            b'0'..=b'9' => u32::from(c - b'0'),
            b'a'..=b'f' => u32::from(c - b'a' + 10),
            b'A'..=b'F' => u32::from(c - b'A' + 10),
            b'.' if !gotrad => {
                rp = dc;
                gotrad = true;
                c = f.get();
                continue;
            }
            _ => break,
        };
        gotdig = true;
        if dc < 8 {
            x = x * 16 + d;
        } else if dc < i64::from(MANT_DIG / 4 + 1) {
            scale = scale * sixteenth;
            y = y + Q::from_u64(u64::from(d)) * scale;
        } else if d != 0 && !gottail {
            y = y + HALF * scale;
            gottail = true;
        }
        dc += 1;
        c = f.get();
    }
    if !gotdig {
        f.unget();
        if pok {
            f.unget();
            if gotrad {
                f.unget();
            }
        } else {
            f.pos = 0;
        }
        return zero(sign);
    }
    if !gotrad {
        rp = dc;
    }
    while dc < 8 {
        x = x.wrapping_mul(16);
        dc += 1;
    }
    let mut e2 = 0i64;
    if c | 32 == b'p' {
        e2 = match scanexp(f, pok) {
            Some(e) => e,
            None if pok => {
                f.unget();
                0
            }
            None => return f.reject(),
        };
    } else {
        f.unget();
    }
    e2 += 4 * rp - 32;

    if x == 0 {
        return zero(sign);
    }
    if e2 > i64::from(-emin) {
        return overflow(sign);
    }
    if e2 < i64::from(emin - 2 * MANT_DIG) {
        return underflow(sign);
    }
    let mut e2 = e2 as i32;

    while x < 0x8000_0000 {
        if y >= HALF {
            x = x + x + 1;
            y = y + (y - Q::ONE);
        } else {
            x += x;
            y = y + y;
        }
        e2 -= 1;
    }
    if bits > 32 + e2 - emin {
        bits = (32 + e2 - emin).max(0);
    }
    let unit = signed(sign, 1);
    let mut bias = Q::ZERO;
    if bits < MANT_DIG {
        bias = Q::pow2(32 + MANT_DIG - bits - 1).copysign(unit);
    }
    if bits < 32 && !y.is_zero() && x & 1 == 0 {
        x += 1;
        y = Q::ZERO;
    }
    y = bias + unit * Q::from_u64(u64::from(x)) + unit * y;
    y = y - bias;
    if y.is_zero() {
        set_errno(ERANGE);
    }
    y.scalbn(e2)
}

fn matches<S: Source>(f: &mut Reader<S>, c: &mut u8, word: &[u8]) -> usize {
    let mut i = 0;
    for &w in word {
        if *c | 32 != w {
            break;
        }
        i += 1;
        if i < word.len() {
            *c = f.get();
        }
    }
    i
}

/// Converts from the current position; a final position of 0 means that there
/// was no conversion.
fn floatscan<S: Source>(f: &mut Reader<S>, precision: Precision, pok: bool) -> Q {
    let (bits, emin) = match precision {
        Precision::Single => (24, -149),
        Precision::Double => (53, -1074),
        Precision::Extended => (113, -16494),
    };
    let mut c = f.get();
    while c == b' ' || c.wrapping_sub(9) < 5 {
        c = f.get();
    }
    let mut sign = 1;
    if c == b'+' || c == b'-' {
        if c == b'-' {
            sign = -1;
        }
        c = f.get();
    }

    let mut i = matches(f, &mut c, b"infinity");
    if i == 3 || i == 8 || i > 3 && pok {
        if i != 8 {
            f.unget();
            if pok {
                while i > 3 {
                    f.unget();
                    i -= 1;
                }
            }
        }
        return if sign < 0 { -Q::INFINITY } else { Q::INFINITY };
    }
    if i == 0 {
        i = matches(f, &mut c, b"nan");
    }
    if i == 3 {
        if f.get() != b'(' {
            f.unget();
            return Q::NAN;
        }
        let mut length = 1usize;
        loop {
            c = f.get();
            if c.is_ascii_alphanumeric() || c == b'_' {
                length += 1;
                continue;
            }
            if c == b')' {
                return Q::NAN;
            }
            f.unget();
            if !pok {
                set_errno(EINVAL);
                return f.reject();
            }
            f.pos = f.pos.wrapping_sub(length);
            return Q::NAN;
        }
    }
    if i != 0 {
        f.unget();
        set_errno(EINVAL);
        return f.reject();
    }
    if c == b'0' {
        c = f.get();
        if c | 32 == b'x' {
            return hexfloat(f, bits, emin, sign, pok);
        }
        f.unget();
        c = b'0';
    }
    decfloat(f, c, bits, emin, sign, pok)
}

unsafe fn text(s: *const c_char, end: *mut *mut c_char, precision: Precision) -> Q {
    let mut f = Reader {
        source: Text(s.cast()),
        pos: 0,
    };
    let y = floatscan(&mut f, precision, true);
    if !end.is_null() {
        // SAFETY: the caller supplied writable storage; pos is in the string.
        unsafe { end.write(s.add(f.pos).cast_mut()) };
    }
    y
}
unsafe fn wide(s: *const u32, end: *mut *mut u32, precision: Precision) -> Q {
    let mut skip = 0usize;
    // SAFETY: the terminator is not white space.
    while unsafe { iswspace(s.add(skip).read()) } != 0 {
        skip += 1;
    }
    let mut f = Reader {
        // SAFETY: skip characters of the string were read.
        source: WideText(unsafe { s.add(skip) }),
        pos: 0,
    };
    let y = floatscan(&mut f, precision, true);
    if !end.is_null() {
        let used = if f.pos == 0 { 0 } else { skip + f.pos };
        // SAFETY: as in text.
        unsafe { end.write(s.add(used).cast_mut()) };
    }
    y
}
#[inline(always)]
fn vector(x: Q) -> uint8x16_t {
    // SAFETY: both are 16-byte plain data in the same byte order.
    unsafe { core::mem::transmute(x.0) }
}

/// # Safety
/// `s` is a NUL-terminated string; `p` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strtod(s: *const c_char, p: *mut *mut c_char) -> f64 {
    unsafe { text(s, p, Precision::Double) }.to_f64()
}
/// # Safety
/// See strtod.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn atof(s: *const c_char) -> f64 {
    unsafe { strtod(s, core::ptr::null_mut()) }
}
/// # Safety
/// See strtod.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strtof(s: *const c_char, p: *mut *mut c_char) -> f32 {
    unsafe { text(s, p, Precision::Single) }.to_f32()
}
/// # Safety
/// See strtod. The result is a binary128 value in q0.
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn strtold(s: *const c_char, p: *mut *mut c_char) -> uint8x16_t {
    vector(unsafe { text(s, p, Precision::Extended) })
}
/// # Safety
/// See strtod. Every supported locale uses the "." radix character.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strtod_l(
    s: *const c_char,
    p: *mut *mut c_char,
    _locale: *mut c_void,
) -> f64 {
    unsafe { strtod(s, p) }
}
/// # Safety
/// See strtod_l.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strtof_l(
    s: *const c_char,
    p: *mut *mut c_char,
    _locale: *mut c_void,
) -> f32 {
    unsafe { strtof(s, p) }
}
/// # Safety
/// See strtod_l and strtold.
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn strtold_l(
    s: *const c_char,
    p: *mut *mut c_char,
    _locale: *mut c_void,
) -> uint8x16_t {
    unsafe { strtold(s, p) }
}
/// # Safety
/// `s` is a NUL-terminated wide string; `p` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wcstod(s: *const u32, p: *mut *mut u32) -> f64 {
    unsafe { wide(s, p, Precision::Double) }.to_f64()
}
/// # Safety
/// See wcstod.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wcstof(s: *const u32, p: *mut *mut u32) -> f32 {
    unsafe { wide(s, p, Precision::Single) }.to_f32()
}
/// # Safety
/// See wcstod and strtold.
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn wcstold(s: *const u32, p: *mut *mut u32) -> uint8x16_t {
    vector(unsafe { wide(s, p, Precision::Extended) })
}

/// Converts one scanf input item with musl's no-pushback rules and returns
/// the used length. Without `narrow`, an assignment-suppressed item, the
/// conversion to the destination type and its exceptions do not happen.
/// # Safety
/// `s` holds `len` readable bytes and `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_scan_float(
    s: *const u8,
    len: usize,
    double: bool,
    narrow: bool,
    out: *mut u64,
) -> usize {
    let mut f = Reader {
        source: Window(unsafe { core::slice::from_raw_parts(s, len) }),
        pos: 0,
    };
    let precision = if double {
        Precision::Double
    } else {
        Precision::Single
    };
    let y = floatscan(&mut f, precision, false);
    let bits = match (narrow, double) {
        (false, _) => 0,
        (true, true) => y.to_f64().to_bits(),
        (true, false) => u64::from(y.to_f32().to_bits()),
    };
    unsafe { out.write(bits) };
    f.pos
}
/// As `__velc_scan_float` for long double. `out` receives the binary128
/// encoding as two words, low word first.
/// # Safety
/// `s` holds `len` readable bytes and `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_scan_float80(
    s: *const u8,
    len: usize,
    out: *mut [u64; 2],
) -> usize {
    let mut f = Reader {
        source: Window(unsafe { core::slice::from_raw_parts(s, len) }),
        pos: 0,
    };
    let y = floatscan(&mut f, Precision::Extended, false);
    unsafe { out.write([y.0 as u64, (y.0 >> 64) as u64]) };
    f.pos
}
core::arch::global_asm!(
    ".hidden __velc_scan_float",
    ".hidden __velc_scan_float80",
    ".weak __strtod_l",
    ".set __strtod_l, strtod_l",
    ".weak __strtof_l",
    ".set __strtof_l, strtof_l",
    ".weak __strtold_l",
    ".set __strtold_l, strtold_l",
);
