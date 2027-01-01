//! AArch64 floating input with a 113-bit intermediate.
//!
//! The conversion follows musl 1.2.6 src/internal/floatscan.c operation by
//! operation, so results, end positions, errno and exceptions agree in every
//! rounding mode. Only `hexfloat` differs: it rounds once, and to the
//! right side of a tie (M27), and errno tells of every overflow (M105) and underflow (M106).
//! For decimal numbers errno also tells of a subnormal power of two (M107). `long double` is the software binary128 type `Q`. Decimal
//! numbers first go through `scaled`, which is not from musl; its results are
//! those of musl because both round the exact value once.
//!
//! Copyright (c) 2005-2020 Rich Felker, et al. MIT license; see
//! crates/velc-quad/LICENSE-MUSL.
use super::caller::{Text, bytes};
use super::limbs::{LIMBS, MASK, Ring, rest};
use super::numeral::{
    Again, Decimal, Hexadecimal, Narrow, Number, Reader, Source, WORD_DIGITS, Wide, Window, read,
};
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
const DIGITS: usize = 4;
const BILLION: u32 = 1_000_000_000;
/// The largest 113-bit integer in limbs.
const TOP: [u32; DIGITS] = [10384593, 717069655, 257060992, 658440191];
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

/// The value of a decimal number.
#[inline(always)]
fn decfloat<S: Source>(number: Decimal<S>, bits: i32, emin: i32, sign: i32, pok: bool) -> Q {
    let Decimal {
        words,
        used,
        more,
        count,
        point,
        digits,
    } = number;
    if let Some(y) = extreme(point, emin, sign) {
        return y;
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
        let unit = if used == 2 * WORD_DIGITS {
            10u64.pow(WORD_DIGITS)
        } else {
            10u64.pow(used - WORD_DIGITS)
        };
        value = value * u128::from(unit) + u128::from(words[1]);
    }
    let power = point - i64::from(used);
    if let Some(r) = scaled(value, power, more, sign < 0, Format { bits, emin }) {
        // musl says nothing of a subnormal result that it rounds up to a power of two
        // (M107). `scanf` does as musl.
        if r.tiny && (pok || !r.carried) {
            set_errno(ERANGE);
        }
        return r.value;
    }
    limbs(digits, count, point, bits, emin, sign, pok)
}

/// Early overflow and underflow.
#[inline(always)]
fn extreme(point: i64, emin: i32, sign: i32) -> Option<Q> {
    if point > i64::from(-emin / 2) {
        Some(overflow(sign))
    } else if point < i64::from(emin - 2 * MANT_DIG) {
        Some(underflow(sign))
    } else {
        None
    }
}

/// The conversion of musl on limbs of nine digits.
#[inline(never)]
fn limbs<S: Source>(
    mut digits: Again<S>,
    count: i64,
    point: i64,
    bits: i32,
    emin: i32,
    sign: i32,
    pok: bool,
) -> Q {
    let mut x = [0u32; LIMBS];
    let mut ring = Ring::new(&mut x, 0, 0);
    let mut left = count;
    while left > 0 {
        let c = digits.next();
        if c == 0 {
            break;
        }
        if c.is_ascii_digit() {
            left -= 1;
            ring.push(u32::from(c - b'0'));
        }
    }
    round(ring, point as i32, bits, emin, sign, pok)
}

/// Remainder of finite `x` modulo 2^power, for 0 <= power <= MANT_DIG.
fn power_remainder(x: Q, power: i32) -> Q {
    let drop = Q::pow2(power).exp() - x.exp() + MANT_DIG - 1;
    if drop >= MANT_DIG {
        return x;
    }
    // Clearing only fraction bits keeps the exponent, so subtraction is exact.
    let whole = Q(x.0 & (u128::MAX << drop.max(0)));
    (x - whole).copysign(x)
}

/// Round the digits of a ring that is not zero.
#[inline(never)]
fn round(mut ring: Ring<'_>, point: i32, mut bits: i32, emin: i32, sign: i32, pok: bool) -> Q {
    let emax = -emin - bits + 3;
    let normal = emin + bits - 1;
    let mut scaled = ring.scale(point, &TOP);
    let x = ring.x;
    let a = scaled.first;
    let mut e2 = scaled.exponent;

    // Assemble the wanted bits.
    let mut y = Q::ZERO;
    let billion = Q::from_u64(u64::from(BILLION));
    for i in 0..DIGITS {
        if (a + i) & MASK == scaled.end {
            x[scaled.end] = 0;
            scaled.end = (scaled.end + 1) & MASK;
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
        frac = power_remainder(y, MANT_DIG - bits);
        y = y - frac;
        y = y + bias;
    }
    // The decimal tail affects rounding.
    if (a + DIGITS) & MASK != scaled.end {
        let quarters = rest::<DIGITS>(x, &scaled);
        if quarters != 0 {
            frac = frac + signed(sign, u64::from(quarters)) * Q::pow2(-2);
        }
        if MANT_DIG - bits >= 2 && power_remainder(frac, 0).is_zero() {
            frac = frac + Q::ONE;
        }
    }
    y = y + frac;
    y = y - bias;

    if (e2 + MANT_DIG) & i32::MAX > emax - 5 {
        if y.abs() >= Q::pow2(MANT_DIG) {
            if denormal && bits == MANT_DIG + e2 - emin {
                // The result is a power of two, for which musl leaves errno alone also if
                // it is subnormal (M107). `scanf` does as musl.
                denormal = pok && e2 + MANT_DIG < normal;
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

/// The value of a hexadecimal number.
#[cold]
fn hexfloat(number: &Hexadecimal, mut bits: i32, emin: i32, sign: i32, pok: bool) -> Q {
    let emax = -emin - bits + 3;
    let normal = emin + bits - 1;
    let mut x = number.first;
    let e2 = number.exponent;
    if e2 > i64::from(-emin) {
        return overflow(sign);
    }
    if e2 < i64::from(emin - 2 * MANT_DIG) {
        return underflow(sign);
    }
    let mut e2 = e2 as i32;
    // The 22 trailing hex digits and the half-unit for a nonzero rest
    // take only 89 bits, so both the sum and the scaling are exact in Q.
    const { assert!(4 * super::numeral::TAIL < MANT_DIG as u32) };
    let literal = bits == MANT_DIG;
    let (next, used, more) = if literal && number.used > 21 {
        (number.next >> 4, 21, number.more || number.next & 15 != 0)
    } else {
        (number.next, number.used, number.more)
    };
    let tail = (next << 1) | u128::from(more);
    let bits_after = 4 * used as i32 + 1;
    let hi = Q::from_u64((tail >> 64) as u64);
    let lo = Q::from_u64(tail as u64);
    let mut y = (hi * Q::pow2(64) + lo) * Q::pow2(-bits_after);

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
    if literal && bits < 32 && !y.is_zero() && x & 1 == 0 {
        x += 1;
        y = Q::ZERO;
    }
    let whole = unit * Q::from_u64(u64::from(x));
    let tail = unit * y;
    y = if !literal && bits < 32 && !y.is_zero() {
        // The wanted bit is above those of `y`, so for the rounding `y` is like one
        // half. musl adds `x` and `y` one after the other, and rounds twice.
        bias + (whole + unit * HALF)
    } else {
        bias + whole + tail
    };
    y = y - bias;
    // musl looks at the exponent before the shift and at a result of zero, and so leaves
    // errno alone for numbers that are a little too large (M105) and for other results
    // that are too small to be exact (M106). `scanf` does as musl.
    if y.is_zero()
        || !literal && pok && {
            let top = e2 + 31 + i32::from(y.abs() >= Q::pow2(32));
            top >= emax || top < normal && y - whole != tail
        }
    {
        set_errno(ERANGE);
    }
    y.scalbn(e2)
}

/// Converts from the start; a final position of 0 means that there was no
/// conversion.
fn floatscan<S: Source>(f: &mut Reader<S>, precision: Precision, pok: bool) -> Q {
    let (bits, emin) = match precision {
        Precision::Single => (24, -149),
        Precision::Double => (53, -1074),
        Precision::Extended => (113, -16494),
    };
    let (negative, number) = read(f, pok);
    let sign = if negative { -1 } else { 1 };
    match number {
        Number::Nothing => Q::ZERO,
        Number::Invalid => {
            set_errno(EINVAL);
            Q::ZERO
        }
        Number::Zero => zero(sign),
        Number::Infinity if negative => -Q::INFINITY,
        Number::Infinity => Q::INFINITY,
        Number::Nan => Q::NAN,
        Number::Hexadecimal(number) => hexfloat(&number, bits, emin, sign, pok),
        Number::Decimal(number) => decfloat(number, bits, emin, sign, pok),
    }
}

/// # Safety
/// As for strtod.
unsafe fn text(s: *const c_char, end: *mut *mut c_char, precision: Precision) -> Q {
    // SAFETY: the contract.
    let mut f = Reader::new(Narrow(unsafe { Text::bytes(s.cast()) }));
    let y = floatscan(&mut f, precision, true);
    if !end.is_null() {
        // SAFETY: the contract.
        unsafe { end.write(s.wrapping_add(f.used()).cast_mut()) };
    }
    y
}
/// Whether a character that is not zero is white space.
fn blank(c: i32) -> bool {
    // SAFETY: a function of a number.
    unsafe { iswspace(c as u32) != 0 }
}
/// # Safety
/// As for wcstod.
unsafe fn wide(s: *const u32, end: *mut *mut u32, precision: Precision) -> Q {
    // SAFETY: the contract.
    let mut from = unsafe { Text::wide(s.cast()) };
    while *from.peek() != 0 && blank(*from.peek()) {
        from.skip();
    }
    let start = from.place();
    let mut f = Reader::new(Wide(from));
    let y = floatscan(&mut f, precision, true);
    if !end.is_null() {
        let to = if f.used() == 0 {
            s
        } else {
            start.wrapping_add(f.used()).cast()
        };
        // SAFETY: the contract.
        unsafe { end.write(to.cast_mut()) };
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
    // SAFETY: the contract.
    let mut f = Reader::new(Window(unsafe { bytes(s, len) }));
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
    f.used()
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
    // SAFETY: the contract.
    let mut f = Reader::new(Window(unsafe { bytes(s, len) }));
    let y = floatscan(&mut f, Precision::Extended, false);
    unsafe { out.write([y.0 as u64, (y.0 >> 64) as u64]) };
    f.used()
}
/// Long double from the digits of a long item, which the scanner collected in
/// limbs. `point` counts the digits in front of the radix point.
/// # Safety
/// `x` is a ring as `Ring::push` fills it, not zero, and `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_scan_limbs(
    x: *mut [u32; LIMBS],
    limbs: usize,
    digits: u32,
    point: i64,
    negative: bool,
    out: *mut [u64; 2],
) {
    let sign = if negative { -1 } else { 1 };
    let emin = -16494;
    let y = extreme(point, emin, sign).unwrap_or_else(|| {
        let ring = Ring::new(unsafe { &mut *x }, limbs, digits);
        round(ring, point as i32, MANT_DIG, emin, sign, false)
    });
    unsafe { out.write([y.0 as u64, (y.0 >> 64) as u64]) };
}
core::arch::global_asm!(
    ".hidden __velc_scan_float",
    ".hidden __velc_scan_limbs",
    ".hidden __velc_scan_float80",
    ".weak __strtod_l",
    ".set __strtod_l, strtod_l",
    ".weak __strtof_l",
    ".set __strtof_l, strtof_l",
    ".weak __strtold_l",
    ".set __strtold_l, strtold_l",
);
