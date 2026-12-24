//! Hexadecimal and special-value rendering of the AArch64 binary128 long
//! double. Decimal output shares the exact-coefficient engine with binary80.
use super::float_fmt::{
    MAX_PREC, Repr, hex_digit, raise_hex_flags_masked, raise80_invalid, round_up, rounding,
};
use vstd::prelude::*;

verus! {
/// Split an interchange encoding into its explicit significand and the sign
/// with the biased exponent. Subnormals keep a clear integer bit.
pub fn unpack(bits: u128) -> (r: (u128, u16))
    ensures
        r.1 as u128 == bits >> 112,
        r.0 & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128
            == bits & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128,
        r.0 >> 112 == if r.1 & 0x7fff == 0 || r.1 & 0x7fff == 0x7fff { 0u128 } else { 1u128 },
{
    let head = (bits >> 112) as u16;
    let fraction = bits & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128;
    assert(bits >> 112 <= 0xffff) by(bit_vector);
    assert((fraction | (1u128 << 112)) & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128 == fraction
        && (fraction | (1u128 << 112)) >> 112 == 1 && fraction >> 112 == 0
        && fraction & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128 == fraction) by(bit_vector)
        requires fraction == bits & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128;
    if head & 0x7fff == 0 || head & 0x7fff == 0x7fff {
        (fraction, head)
    } else {
        (fraction | (1u128 << 112), head)
    }
}

/// Bits discarded when `places` hexadecimal digits of 28 are kept.
fn discard(places: u32) -> (r: u32)
    requires places < 28,
    ensures r == 4 * (28 - places), 4 <= r <= 112,
{
    4 * (28 - places)
}
}

/// Round a normalized 113-bit significand; a carry produces a leading 2 with
/// an unchanged exponent, which is the reference spelling.
fn rounded(value: u128, shift: u32, negative: bool) -> u128 {
    let step = 1u128 << shift;
    let rest = value & (step - 1);
    let top = value >> shift;
    let half = step >> 1;
    let digit = match rest.cmp(&half) {
        core::cmp::Ordering::Greater => 6,
        core::cmp::Ordering::Equal => 5,
        core::cmp::Ordering::Less => u8::from(rest != 0),
    };
    top + u128::from(round_up(rounding(), negative, digit, false, top & 1 != 0))
}

pub(super) fn render128_into(
    out: &mut Repr,
    sig: u128,
    sign_exponent: u16,
    conv: u8,
    precision: Option<usize>,
    alt: bool,
) -> Option<()> {
    let raw = i32::from(sign_exponent & 0x7fff);
    let upper = conv.is_ascii_uppercase();
    out.n = 0;
    out.negative = sign_exponent >> 15 != 0;
    out.ordinary = raw != 0x7fff;
    if !out.ordinary {
        if sig != 0 && sig >> 111 == 0 {
            raise80_invalid();
        }
        return out.bytes_into(match (sig == 0, upper) {
            (true, true) => b"INF",
            (true, false) => b"inf",
            (false, true) => b"NAN",
            (false, false) => b"nan",
        });
    }
    let leading = if sig == 0 {
        0
    } else {
        sig.leading_zeros() as i32 - 15
    };
    let exp = match (sig, raw) {
        (0, _) => 0,
        (_, 0) => -16382 - leading,
        _ => raw - 16383,
    };
    let mut digits = sig << leading;
    let mut p = precision.unwrap_or(28);
    if p > MAX_PREC {
        return None;
    }
    raise_hex_flags_masked(false, digits & ((1u128 << 112) - 1) != 0);
    if p < 28 {
        let shift = discard(p as u32);
        digits = rounded(digits, shift, out.negative) << shift;
    }
    if precision.is_none() {
        while p != 0 && (digits >> (4 * (28 - p))) & 15 == 0 {
            p -= 1;
        }
    }
    out.bytes_into(if upper { b"0X" } else { b"0x" })?;
    out.emit(hex_digit((digits >> 112) as u8, upper))?;
    if p != 0 || alt {
        out.emit(b'.')?;
    }
    for i in 1..=p {
        let digit = if i <= 28 {
            (digits >> (4 * (28 - i))) as u8 & 15
        } else {
            0
        };
        out.emit(hex_digit(digit, upper))?;
    }
    out.emit(if upper { b'P' } else { b'p' })?;
    out.emit(if exp < 0 { b'-' } else { b'+' })?;
    let e = exp.unsigned_abs();
    for scale in [10000, 1000, 100, 10, 1] {
        if e >= scale || scale == 1 {
            out.emit(b'0' + ((e / scale) % 10) as u8)?;
        }
    }
    Some(())
}
