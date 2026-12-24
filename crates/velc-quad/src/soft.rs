//! IEEE 754 binary128 arithmetic on integer registers for AArch64.
//!
//! Every operation rounds once in the FPCR rounding mode and accumulates its
//! exceptions in FPSR. Tininess is detected before rounding, as the AArch64
//! hardware does for the narrower formats. The module has no dependency, so
//! several freestanding objects can include it.
use core::arch::asm;
use core::cmp::Ordering;
use core::ops::{Add, Div, Mul, Neg, Sub};

pub const INVALID: u32 = 1;
pub const DIVBYZERO: u32 = 2;
pub const OVERFLOW: u32 = 4;
pub const UNDERFLOW: u32 = 8;
pub const INEXACT: u32 = 16;

pub const NEAREST: u32 = 0;
pub const DOWN: u32 = 1;
pub const UP: u32 = 2;

const FRAC: u32 = 112;
const HIDDEN: u128 = 1 << FRAC;
const FRAC_MASK: u128 = HIDDEN - 1;
const SIGN: u128 = 1 << 127;
const INF: u128 = 0x7fff << FRAC;
const QUIET: u128 = 1 << 111;
const BIAS: i32 = 0x3fff;

/// Current rounding mode: 0 nearest, 1 down, 2 up, 3 toward zero.
#[inline(always)]
pub fn rounding() -> u32 {
    let control: u64;
    // SAFETY: reading FPCR has no side effect.
    unsafe {
        asm!("mrs {}, fpcr", out(reg) control, options(nomem, nostack, preserves_flags));
    }
    // RMode is 0 nearest, 1 plus infinity, 2 minus infinity, 3 zero.
    (0b11_01_10_00 >> ((control >> 22 & 3) * 2)) as u32 & 3
}

/// Exceptions of `mask` that are currently accumulated.
#[inline(always)]
pub fn test_except(mask: u32) -> u32 {
    let status: u64;
    // SAFETY: reading FPSR has no side effect.
    unsafe {
        asm!("mrs {}, fpsr", out(reg) status, options(nomem, nostack, preserves_flags));
    }
    status as u32 & mask
}

/// Accumulates `flags`.
#[inline(always)]
pub fn raise(flags: u32) {
    if flags != 0 {
        // SAFETY: only sets cumulative exception bits.
        unsafe {
            asm!("mrs {s}, fpsr", "orr {s}, {s}, {f}", "msr fpsr, {s}",
                s = out(reg) _, f = in(reg) u64::from(flags),
                options(nomem, nostack, preserves_flags));
        }
    }
}

/// Clears `flags`.
#[inline(always)]
pub fn clear_except(flags: u32) {
    // SAFETY: only clears cumulative exception bits.
    unsafe {
        asm!("mrs {s}, fpsr", "bic {s}, {s}, {f}", "msr fpsr, {s}",
            s = out(reg) _, f = in(reg) u64::from(flags),
            options(nomem, nostack, preserves_flags));
    }
}

/// A binary128 value held as its encoding.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Q(pub u128);

#[inline(always)]
fn shift_jam(m: u128, n: u32) -> u128 {
    match n {
        0 => m,
        1..=127 => m >> n | u128::from(m << (128 - n) != 0),
        _ => u128::from(m != 0),
    }
}

#[inline(always)]
fn wide_mul(a: u128, b: u128) -> (u128, u128) {
    const LOW: u128 = u64::MAX as u128;
    let (a1, a0) = (a >> 64, a & LOW);
    let (b1, b0) = (b >> 64, b & LOW);
    let low = a0 * b0;
    let mid = a1 * b0 + (low >> 64);
    let mid2 = a0 * b1 + (mid & LOW);
    (a1 * b1 + (mid >> 64) + (mid2 >> 64), mid2 << 64 | low & LOW)
}

/// Rounds `m * 2^(e - 127 - bias)`, whose top bit is bit 127 and whose bit 0
/// is sticky, to a format with `frac` fraction bits and the all-ones exponent
/// `max`. Returns the unsigned encoding.
#[inline]
fn round_pack(negative: bool, e: i32, m: u128, frac: u32, max: i32) -> u128 {
    let mode = rounding();
    let away = (mode == UP && !negative) || (mode == DOWN && negative);
    let infinity = (max as u128) << frac;
    if e < max {
        let tiny = e < 1;
        let (e, m) = if tiny {
            (1, shift_jam(m, (1 - e) as u32))
        } else {
            (e, m)
        };
        let drop = 127 - frac;
        let half = 1u128 << (drop - 1);
        let rest = m & (2 * half - 1);
        let kept = m >> drop;
        let up = if mode == NEAREST {
            rest > half || rest == half && kept & 1 != 0
        } else {
            away && rest != 0
        };
        let bits = (((e - 1) as u128) << frac) + kept + u128::from(up);
        if bits < infinity {
            if rest != 0 {
                raise(if tiny { UNDERFLOW | INEXACT } else { INEXACT });
            }
            return bits;
        }
    }
    raise(OVERFLOW | INEXACT);
    if mode == NEAREST || away {
        infinity
    } else {
        infinity - 1
    }
}

#[inline(always)]
fn finish(negative: bool, e: i32, m: u128) -> Q {
    Q(u128::from(negative) << 127 | round_pack(negative, e, m, FRAC, 0x7fff))
}

/// The default NaN of an invalid operation. The AArch64 soft-float ABI
/// library fills the whole fraction, unlike the C `NAN` constant.
#[inline(always)]
fn invalid() -> Q {
    raise(INVALID);
    Q(INF | FRAC_MASK)
}

/// NaN selection of the AArch64 soft-float ABI library: the first operand
/// unless only the second one is signaling.
#[cold]
fn propagate(x: Q, y: Q) -> Q {
    if x.is_signaling() || y.is_signaling() {
        raise(INVALID);
    }
    let r = if !x.is_nan() || !x.is_signaling() && y.is_signaling() {
        y
    } else {
        x
    };
    Q(r.0 | QUIET)
}

/// The first 7 bits of `2^63 / sqrt(x)` for each eighth-bit step of x in [1, 4).
const RECIPROCAL_ROOT: [u8; 96] = {
    let mut table = [0u8; 96];
    let mut i = 0;
    while i < 96 {
        // The middle of the step is (2 i + 65) / 64; find y with y * y * middle <= 2^16.
        let mut y = 255u32;
        while y * y * (2 * i as u32 + 65) > 1 << 22 {
            y -= 1;
        }
        table[i] = y as u8;
        i += 1;
    }
    table
};

/// The integer root of `radicand * 2^102` and what is left. The leading two
/// bits of the radicand are not both zero.
///
/// Newton steps for the reciprocal root and one for the root give an estimate
/// that is wrong by a few units. The remainder is exact modulo 2^128, which is
/// far more than it can be, so the last loops make the result exact.
fn root_of(radicand: u128) -> (u128, u128) {
    let high = |a: u64, b: u64| ((u128::from(a) * u128::from(b)) >> 64) as u64;
    let x = (radicand >> 64) as u64;
    // 2^63 / sqrt(x), from 7 to 13, 26, 52 and 60 bits.
    let mut y = u64::from(RECIPROCAL_ROOT[((x >> 57) as usize).wrapping_sub(32) % 96]) << 55;
    for _ in 0..4 {
        y = high(y, (3 << 60) - high(high(y, y), x)) << 3;
    }
    let root = high(x, y);
    let error = radicand.wrapping_sub((u128::from(root) * u128::from(root)) << 4) as i128;
    let step = ((error >> 12) * i128::from(y)) >> 64;
    let mut root = (u128::from(root) << 53).wrapping_add_signed(step);
    let mut rest = (radicand << 102).wrapping_sub(root.wrapping_mul(root)) as i128;
    while rest < 0 {
        root -= 1;
        rest += (root << 1 | 1) as i128;
    }
    while rest > (root << 1) as i128 {
        rest -= (root << 1 | 1) as i128;
        root += 1;
    }
    (root, rest as u128)
}

impl Q {
    pub const ZERO: Q = Q(0);
    pub const ONE: Q = Q(0x3fff << FRAC);
    pub const INFINITY: Q = Q(INF);
    pub const NAN: Q = Q(INF | QUIET);
    /// `LDBL_MAX`.
    pub const MAX: Q = Q(INF - 1);
    /// `LDBL_MIN`, the smallest normal number.
    pub const MIN_POSITIVE: Q = Q(HIDDEN);

    /// Exact power of two in the normal range.
    pub const fn pow2(n: i32) -> Q {
        Q(((BIAS + n) as u128) << FRAC)
    }
    /// Exact conversion of a finite normal or zero binary64 constant.
    pub const fn d(x: f64) -> Q {
        let b = x.to_bits();
        let sign = ((b >> 63) as u128) << 127;
        let e = (b >> 52 & 0x7ff) as i32;
        if e == 0 {
            return Q(sign);
        }
        Q(sign
            | ((e - 1023 + BIAS) as u128) << FRAC
            | ((b & ((1 << 52) - 1)) as u128) << (FRAC - 52))
    }
    /// Sign and exponent halfword.
    #[inline(always)]
    pub const fn se(self) -> u32 {
        (self.0 >> FRAC) as u32
    }
    /// Biased exponent.
    #[inline(always)]
    pub const fn exp(self) -> i32 {
        (self.se() & 0x7fff) as i32
    }
    /// Replaces the sign and exponent halfword.
    #[inline(always)]
    pub const fn with_se(self, se: u32) -> Q {
        Q(self.0 & FRAC_MASK | ((se & 0xffff) as u128) << FRAC)
    }
    #[inline(always)]
    pub const fn frac(self) -> u128 {
        self.0 & FRAC_MASK
    }
    #[inline(always)]
    pub const fn sign(self) -> bool {
        self.0 >> 127 != 0
    }
    #[inline(always)]
    pub const fn abs(self) -> Q {
        Q(self.0 & !SIGN)
    }
    #[inline(always)]
    pub const fn copysign(self, sign: Q) -> Q {
        Q(self.0 & !SIGN | sign.0 & SIGN)
    }
    #[inline(always)]
    pub const fn is_nan(self) -> bool {
        self.0 & !SIGN > INF
    }
    #[inline(always)]
    pub const fn is_infinite(self) -> bool {
        self.0 & !SIGN == INF
    }
    #[inline(always)]
    pub const fn is_finite(self) -> bool {
        self.0 & !SIGN < INF
    }
    #[inline(always)]
    pub const fn is_zero(self) -> bool {
        self.0 & !SIGN == 0
    }
    const fn is_signaling(self) -> bool {
        self.is_nan() && self.0 & QUIET == 0
    }

    /// Exponent and significand with the leading bit at bit 127, for a finite
    /// nonzero value.
    #[inline(always)]
    fn normalized(self) -> (i32, u128) {
        let e = self.exp();
        if e != 0 {
            return (e, (self.frac() | HIDDEN) << 15);
        }
        let m = self.frac() << 15;
        let shift = m.leading_zeros();
        (1 - shift as i32, m << (shift & 127))
    }

    pub fn from_i64(x: i64) -> Q {
        let r = Q::from_u64(x.unsigned_abs());
        if x < 0 { -r } else { r }
    }
    pub fn from_u64(x: u64) -> Q {
        if x == 0 {
            return Q::ZERO;
        }
        let shift = x.leading_zeros();
        let m = u128::from(x << shift) << (FRAC - 63);
        Q((((BIAS + 62 - shift as i32) as u128) << FRAC) + m)
    }
    pub fn from_f64(x: f64) -> Q {
        let b = x.to_bits();
        Q::widen(b >> 63 != 0, (b << 1 >> 53) as i32, b << 12, 0x7ff, 1023)
    }
    pub fn from_f32(x: f32) -> Q {
        let b = u64::from(x.to_bits());
        Q::widen(b >> 31 != 0, (b >> 23 & 0xff) as i32, b << 41, 0xff, 127)
    }
    #[inline(always)]
    fn widen(negative: bool, e: i32, top: u64, max: i32, bias: i32) -> Q {
        let sign = u128::from(negative) << 127;
        let frac = u128::from(top) << (FRAC - 64);
        if e == max {
            let r = Q(sign | INF | frac);
            if r.is_signaling() {
                raise(INVALID);
                return Q(r.0 | QUIET);
            }
            return r;
        }
        if e != 0 {
            return Q(sign | ((e - bias + BIAS) as u128) << FRAC | frac);
        }
        if top == 0 {
            return Q(sign);
        }
        let shift = top.leading_zeros() + 1;
        let e = 1 - bias + BIAS - shift as i32;
        Q(sign | (e as u128) << FRAC | frac << shift & FRAC_MASK)
    }
    fn narrow(self, frac: u32, max: i32, bias: i32) -> u64 {
        let infinity = (max as u64) << frac;
        if !self.is_finite() {
            if self.is_infinite() {
                return infinity;
            }
            if self.is_signaling() {
                raise(INVALID);
            }
            return infinity | 1 << (frac - 1) | (self.frac() >> (FRAC - frac)) as u64;
        }
        if self.is_zero() {
            return 0;
        }
        let (e, m) = self.normalized();
        round_pack(self.sign(), e - BIAS + bias, m, frac, max) as u64
    }
    pub fn to_f64(self) -> f64 {
        f64::from_bits(u64::from(self.sign()) << 63 | self.narrow(52, 0x7ff, 1023))
    }
    pub fn to_f32(self) -> f32 {
        f32::from_bits(u32::from(self.sign()) << 31 | self.narrow(23, 0xff, 127) as u32)
    }
    /// Truncates to a signed integer of `bits` width, saturating with
    /// `INVALID` out of range.
    #[inline(always)]
    fn to_int(self, bits: i32) -> i64 {
        let e = self.exp() - BIAS;
        if e < 0 {
            if !self.is_zero() {
                raise(INEXACT);
            }
            return 0;
        }
        let m = (self.frac() | HIDDEN) << 15;
        let negative = self.sign();
        let limit = 1u64 << (bits - 1);
        if e < bits {
            let whole = (m >> (127 - e)) as u64;
            if whole < limit || negative && whole == limit {
                if m << (e + 1) != 0 {
                    raise(INEXACT);
                }
                let whole = whole as i64;
                return if negative {
                    whole.wrapping_neg()
                } else {
                    whole
                };
            }
        }
        raise(INVALID);
        if negative {
            (limit as i64).wrapping_neg()
        } else {
            (limit - 1) as i64
        }
    }
    pub fn to_i64(self) -> i64 {
        self.to_int(64)
    }
    pub fn to_i32(self) -> i32 {
        self.to_int(32) as i32
    }

    #[inline(always)]
    fn add_signed(self, y: Q) -> Q {
        let x = self;
        if !x.is_finite() || !y.is_finite() {
            if x.is_nan() || y.is_nan() {
                return propagate(x, y);
            }
            if x.is_infinite() && y.is_infinite() && x.0 != y.0 {
                return invalid();
            }
            return if x.is_infinite() { x } else { y };
        }
        let (big, small) = if x.abs().0 >= y.abs().0 {
            (x, y)
        } else {
            (y, x)
        };
        let part = |v: Q| {
            let e = v.exp();
            // The leading bit of a normal number is bit 126.
            let hidden = if e != 0 { HIDDEN } else { 0 };
            (if e != 0 { e } else { 1 }, (v.frac() | hidden) << 14)
        };
        let (e, a) = part(big);
        let (f, b) = part(small);
        let b = shift_jam(b, (e - f) as u32);
        let m = if big.sign() == small.sign() {
            a + b
        } else {
            a - b
        };
        if m == 0 {
            if x.sign() == y.sign() {
                return x;
            }
            return Q(u128::from(rounding() == DOWN) << 127);
        }
        let shift = m.leading_zeros();
        finish(big.sign(), e + 1 - shift as i32, m << (shift & 127))
    }

    /// Correctly rounded square root.
    pub fn sqrt(self) -> Q {
        if self.is_nan() {
            return propagate(self, self);
        }
        if self.is_zero() {
            return self;
        }
        if self.sign() {
            return invalid();
        }
        if self.is_infinite() {
            return self;
        }
        let (e, m) = self.normalized();
        let e = e - BIAS;
        // The radicand is in [1, 4); its integer bits are bits 127 and 126.
        let digits = if e & 1 == 0 { m >> 1 } else { m };
        let (root, rest) = root_of(digits);
        finish(false, (e >> 1) + BIAS, root << 13 | u128::from(rest != 0))
    }

    /// `self * y + z` with one rounding, for finite nonzero operands.
    pub fn fused(self, y: Q, z: Q) -> Q {
        let negative = self.sign() != y.sign();
        let (ex, mx) = self.normalized();
        let (ey, my) = y.normalized();
        let (ez, mz) = z.normalized();
        // Both terms are 256-bit integers whose leading bit is bit 254.
        let (hi, lo) = wide_mul(mx, my);
        let mut e = ex + ey - BIAS + 1;
        let (hi, lo) = if hi >> 127 != 0 {
            (hi >> 1, hi << 127 | lo >> 1)
        } else {
            e -= 1;
            (hi, lo)
        };
        let jam = |(hi, lo): (u128, u128), n: u32| match n {
            0 => (hi, lo),
            1..=127 => (
                hi >> n,
                hi << (128 - n) | lo >> n | u128::from(lo << (128 - n) != 0),
            ),
            _ => (0, shift_jam(hi, n - 128) | u128::from(lo != 0)),
        };
        let mut product = (hi, lo);
        let mut addend = (mz >> 1, mz << 127);
        if e >= ez {
            addend = jam(addend, (e - ez) as u32);
        } else {
            product = jam(product, (ez - e) as u32);
            e = ez;
        }
        let mut sign = negative;
        let sub = |a: (u128, u128), b: (u128, u128)| {
            let (lo, borrow) = a.1.overflowing_sub(b.1);
            (a.0 - b.0 - u128::from(borrow), lo)
        };
        let (hi, lo) = if negative == z.sign() {
            let (lo, carry) = product.1.overflowing_add(addend.1);
            (product.0 + addend.0 + u128::from(carry), lo)
        } else if product >= addend {
            sub(product, addend)
        } else {
            sign = z.sign();
            sub(addend, product)
        };
        if hi | lo == 0 {
            return Q(u128::from(rounding() == DOWN) << 127);
        }
        let (hi, lo) = if hi == 0 {
            e -= 128;
            (lo, 0)
        } else {
            (hi, lo)
        };
        let shift = hi.leading_zeros() & 127;
        let (hi, lo) = if shift == 0 {
            (hi, lo)
        } else {
            (hi << shift | lo >> (128 - shift), lo << shift)
        };
        finish(sign, e + 1 - shift as i32, hi | u128::from(lo != 0))
    }

    // The remaining functions follow musl's scalbnl.c and fmodl.c.
    // Copyright (c) 2005-2020 Rich Felker, et al. MIT license; see
    // LICENSE-MUSL.

    pub fn scalbn(self, mut n: i32) -> Q {
        const UP_STEP: Q = Q::pow2(16383);
        const DOWN_STEP: Q = Q::pow2(-16382 + 113);
        let mut x = self;
        if n > 16383 {
            x = x * UP_STEP;
            n -= 16383;
            if n > 16383 {
                x = x * UP_STEP;
                n -= 16383;
                if n > 16383 {
                    n = 16383;
                }
            }
        } else if n < -16382 {
            x = x * DOWN_STEP;
            n += 16382 - 113;
            if n < -16382 {
                x = x * DOWN_STEP;
                n += 16382 - 113;
                if n < -16382 {
                    n = -16382;
                }
            }
        }
        x * Q::pow2(n)
    }

    pub fn fmod(self, y: Q) -> Q {
        let x = self;
        let mut ex = x.exp();
        let mut ey = y.exp();
        let sign = x.se() & 0x8000;
        if y.is_zero() || y.is_nan() || ex == 0x7fff {
            // Raises invalid unless an operand is a quiet NaN.
            #[allow(clippy::eq_op)]
            return (x * y) / (x * y);
        }
        let (mut ux, mut uy) = (x.abs(), y.abs());
        if ux.0 <= uy.0 {
            return if ux.0 == uy.0 { Q::ZERO * x } else { x };
        }
        if ex == 0 {
            ux = ux * Q::pow2(120);
            ex = ux.se() as i32 - 120;
        }
        if ey == 0 {
            uy = uy * Q::pow2(120);
            ey = uy.se() as i32 - 120;
        }
        let mut mx = ux.frac() | HIDDEN;
        let my = uy.frac() | HIDDEN;
        while ex > ey {
            if mx >= my {
                mx -= my;
                if mx == 0 {
                    return Q::ZERO * x;
                }
            }
            mx <<= 1;
            ex -= 1;
        }
        if mx >= my {
            mx -= my;
            if mx == 0 {
                return Q::ZERO * x;
            }
        }
        let shift = mx.leading_zeros() - 15;
        mx <<= shift & 127;
        ex -= shift as i32;
        if ex <= 0 {
            Q(mx).with_se((ex + 120) as u32 | sign) * Q::pow2(-120)
        } else {
            Q(mx).with_se(ex as u32 | sign)
        }
    }
}

impl Neg for Q {
    type Output = Q;
    #[inline(always)]
    fn neg(self) -> Q {
        Q(self.0 ^ SIGN)
    }
}
impl Add for Q {
    type Output = Q;
    fn add(self, y: Q) -> Q {
        self.add_signed(y)
    }
}
impl Sub for Q {
    type Output = Q;
    fn sub(self, y: Q) -> Q {
        // A NaN operand keeps its sign.
        if y.is_nan() {
            return propagate(self, y);
        }
        self.add_signed(-y)
    }
}
impl Mul for Q {
    type Output = Q;
    fn mul(self, y: Q) -> Q {
        let x = self;
        let negative = x.sign() != y.sign();
        let sign = (x.0 ^ y.0) & SIGN;
        if !x.is_finite() || !y.is_finite() {
            if x.is_nan() || y.is_nan() {
                return propagate(x, y);
            }
            if x.is_zero() || y.is_zero() {
                return invalid();
            }
            return Q(sign | INF);
        }
        if x.is_zero() || y.is_zero() {
            return Q(sign);
        }
        let (ex, mx) = x.normalized();
        let (ey, my) = y.normalized();
        let (hi, lo) = wide_mul(mx, my);
        let m = hi | u128::from(lo != 0);
        let shift = m.leading_zeros();
        finish(
            negative,
            ex + ey - BIAS + 1 - shift as i32,
            m << (shift & 127),
        )
    }
}
impl Div for Q {
    type Output = Q;
    fn div(self, y: Q) -> Q {
        let x = self;
        let negative = x.sign() != y.sign();
        let sign = (x.0 ^ y.0) & SIGN;
        if !x.is_finite() || !y.is_finite() {
            if x.is_nan() || y.is_nan() {
                return propagate(x, y);
            }
            if x.is_infinite() && y.is_infinite() {
                return invalid();
            }
            return Q(if x.is_infinite() { sign | INF } else { sign });
        }
        if y.is_zero() {
            if x.is_zero() {
                return invalid();
            }
            raise(DIVBYZERO);
            return Q(sign | INF);
        }
        if x.is_zero() {
            return Q(sign);
        }
        let (ex, mx) = x.normalized();
        let (ey, my) = y.normalized();
        let divisor = my >> 15;
        let mut rest = mx >> 15;
        let mut quotient = 0u128;
        if rest >= divisor {
            rest -= divisor;
            quotient = 1;
        }
        // Eight radix 2^15 digits. The estimate never exceeds the digit.
        let top = core::num::NonZeroU64::MIN.saturating_add((divisor >> 64) as u64);
        for _ in 0..8 {
            rest <<= 15;
            let mut digit = (rest >> 64) as u64 / top;
            rest -= u128::from(digit) * divisor;
            while rest >= divisor {
                rest -= divisor;
                digit += 1;
            }
            quotient = quotient << 15 | u128::from(digit);
        }
        let shift = quotient.leading_zeros();
        let m = quotient << (shift & 127) | u128::from(rest != 0);
        finish(negative, ex - ey + BIAS + 7 - shift as i32, m)
    }
}
impl PartialEq for Q {
    /// Quiet comparison: only a signaling NaN is invalid.
    fn eq(&self, y: &Q) -> bool {
        if self.is_nan() || y.is_nan() {
            if self.is_signaling() || y.is_signaling() {
                raise(INVALID);
            }
            return false;
        }
        self.0 == y.0 || (self.0 | y.0) & !SIGN == 0
    }
}
impl PartialOrd for Q {
    /// Signaling comparison: any NaN is invalid.
    fn partial_cmp(&self, y: &Q) -> Option<Ordering> {
        if self.is_nan() || y.is_nan() {
            raise(INVALID);
            return None;
        }
        let key = |v: Q| {
            let magnitude = v.abs().0 as i128;
            if v.sign() { -magnitude } else { magnitude }
        };
        Some(key(*self).cmp(&key(*y)))
    }
}
