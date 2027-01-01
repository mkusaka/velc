//! Exact integer magnitude and rounding relations for the scalar conversions.
use vstd::prelude::*;

verus! {
use vstd::arithmetic::power2::pow2;

// w is the number of fraction bits, bias the exponent bias. Callers use only
// binary32 (23, 127) and binary64 (52, 1023).
#[inline(always)]
pub open spec fn fields(bits: int, w: int, bias: int) -> (bool, int, int) {
    let unit = pow2(w as nat) as int;
    (bits >= (2 * bias + 2) * unit, bits / unit % (2 * bias + 2), bits % unit)
}

#[inline(always)]
pub open spec fn magnitude(e: int, f: int, w: int, bias: int) -> (int, int) {
    let sig = f + if e == 0 { 0int } else { pow2(w as nat) as int };
    let shift = (if e == 0 { 1int } else { e }) - bias - w;
    if shift >= 0 { (sig * pow2(shift as nat) as int, 1) }
    else { (sig, pow2((-shift) as nat) as int) }
}

// nearest/even, down, up, toward zero, nearest/away, respectively.
#[inline(always)]
pub open spec fn integer(bits: int, w: int, bias: int, mode: int) -> int {
    let (negative, e, f) = fields(bits, w, bias);
    let (n, d) = magnitude(e, f, w, bias);
    let whole = n / d;
    let part = n % d;
    let up = part != 0 && match mode {
        0 => 2 * part > d || (2 * part == d && whole % 2 == 1),
        1 => negative,
        2 => !negative,
        4 => 2 * part >= d,
        _ => false,
    };
    let q = whole + if up { 1int } else { 0int };
    if negative { -q } else { q }
}

#[inline(always)]
pub open spec fn sse_choice(bits: int, w: int, bias: int, mode: int) -> int {
    let q = integer(bits, w, bias, mode);
    if q < i64::MIN as int || q > i64::MAX as int { i64::MIN as int } else { q }
}

/// CVT with unobserved MXCSR. DAZ can substitute signed zero for a subnormal.
/// This describes returning instructions, not traps or the status flags.
#[inline(always)]
pub open spec fn sse_i64(bits: int, w: int, bias: int, result: i64) -> bool {
    let (_, e, _) = fields(bits, w, bias);
    if e == 2 * bias + 1 { result == i64::MIN }
    else { (e == 0 && result == 0) || (exists |mode: int| 0 <= mode < 4
        && result as int == #[trigger] sse_choice(bits, w, bias, mode)) }
}

/// A64 FCVTZS (mode 3) or FCVTAS (mode 4), on return after maskable exceptions.
#[inline(always)]
pub open spec fn arm_i64(bits: int, w: int, bias: int, mode: int) -> int {
    let (negative, e, f) = fields(bits, w, bias);
    let q = integer(bits, w, bias, mode);
    if e == 2 * bias + 1 {
        if f != 0 { 0int } else if negative { i64::MIN as int } else { i64::MAX as int }
    } else if q < i64::MIN as int { i64::MIN as int }
    else if q > i64::MAX as int { i64::MAX as int }
    else { q }
}

/// A64 FRINTX with unobserved FPCR. Infinities keep their bits, and NaNs
/// return quiet NaNs; payload selection and status flags are outside this model.
#[inline(always)]
pub open spec fn arm_rint(bits: int, rounded: int, w: int, bias: int) -> bool {
    let (negative, e, f) = fields(bits, w, bias);
    let (rs, re_, rf) = fields(rounded, w, bias);
    let max = 2 * bias + 1;
    if e == max {
        if f == 0 { rounded == bits } else { re_ == max && rf >= pow2((w - 1) as nat) as int }
    } else {
        let (n, d) = magnitude(re_, rf, w, bias);
        let signed = if rs { -n } else { n };
        &&& re_ < max
        &&& rs == negative
        &&& (e == 0 && n == 0 || (exists |mode: int| 0 <= mode < 4
            && signed == (#[trigger] integer(bits, w, bias, mode)) * d))
    }
}

#[inline(always)]
pub open spec fn arm_lrint(bits: int, w: int, bias: int, result: i64) -> bool {
    exists |rounded: int| #[trigger] arm_rint(bits, rounded, w, bias)
        && result as int == arm_i64(rounded, w, bias, 3)
}
}
