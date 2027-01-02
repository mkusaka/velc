//! Default x86-64 binary80 conversion. The ring computes the input to musl's
//! x87 rounding sequence; the assembler runs it at the caller's active PC/RC.
use super::{
    __errno_location, __velc_dec80_early_overflow, __velc_dec80_short, J, Num, Result80,
    number_or_special, parse, reduced_x87_precision,
};
use crate::float_parse::{CompactSource, Units, exponent_digits, observed};
#[cfg(verus_keep_ghost)]
use crate::float_parse::{dec_byte, mag_value};
use crate::limbs::{
    LIMBS,
    words::{self, Cut80, Decimal80},
};
use core::mem::MaybeUninit;
use vstd::prelude::*;

unsafe extern "C" {
    fn __velc_ring_round80(
        a: u32,
        b: u32,
        c: u32,
        tail: u32,
        scale: i32,
        negative: bool,
    ) -> Result80;
}

#[inline(always)]
fn round(c: Cut80, negative: bool) -> Result80 {
    let [a, b, c0] = c.cells;
    // The three cells, quarter marker and scale come from the checked cut.
    unsafe { __velc_ring_round80(a, b, c0, c.tail, c.exponent, negative) }
}

fn early(overflow: bool, negative: bool) -> Result80 {
    let edge = if overflow {
        Result80::from_parts(u64::MAX, 0x7ffe, false)
    } else {
        Result80::from_parts(J, 1, false)
    };
    unsafe {
        __errno_location().write(34);
        __velc_dec80_early_overflow(if negative { -1 } else { 1 }, &edge)
    }
}

#[inline(never)]
fn decimal(bytes: &(impl Units + ?Sized), a: &Num<0>) -> Result80 {
    let point = a.scale.saturating_add(a.digits as i64);
    if !(-16573..=8222).contains(&point) {
        return early(point > 8222, a.negative);
    }
    let raw = bytes.section(a.first, a.last).compact_source();
    match words::normalize80(raw, point as i32, a.sticky) {
        Some(Decimal80::Short(word, factor, op)) => unsafe {
            __velc_dec80_short(word, factor, if a.negative { -1 } else { 1 }, op)
        },
        Some(Decimal80::Cut(c)) => round(c, a.negative),
        None => Result80::from_parts(0, 0, a.negative),
    }
}

#[inline(never)]
#[cold]
pub(super) fn bounded(bytes: &(impl Units + ?Sized), strict: bool) -> (Result80, i32, usize, i32) {
    let mut parsed = parse::<0, { (LIMBS - 3) * 9 }, false>(bytes, strict);
    let a = match number_or_special(&mut parsed) {
        Ok(a) => a,
        Err(done) => return done,
    };
    let r = if a.digits == 0 {
        Result80::from_parts(0, 0, a.negative)
    } else {
        decimal(bytes, a)
    };
    (r, 0, a.end, 0)
}

verus! {
/// Read the exact significant span and optional scale in the rewritten token.
#[inline(never)]
fn scan_parts(bytes: &[u8], first: usize) -> (r: Result<(usize, i64), i32>)
    requires first <= bytes@.len(),
    ensures match r {
        Ok((last, scale)) => {
            let s = bytes@;
            first < last <= s.len() &&
            (forall |i: int| first <= i < last ==> dec_byte(#[trigger] s[i])) &&
            if last == s.len() { scale == 0 } else {
                let sign = if last + 1 < s.len() { s[last as int + 1] } else { 0u8 };
                let start = last as int + if sign == 43 || sign == 45 { 2int } else { 1int };
                let mag = mag_value(s, start, s.len() as int);
                let cap = if mag > 0x1_0000_0000int { 0x1_0000_0000int } else { mag };
                s[last as int] == 101 && start < s.len() &&
                    (forall |j: int| start <= j < s.len() ==> dec_byte(#[trigger] s[j])) &&
                    scale as int == if sign == 45 { -cap } else { cap }
            }
        },
        Err(e) => e == 0 || e == 22,
    },
{
    let (_, last) = exponent_digits(bytes, first);
    if last == first { return Err(22); }
    if last == bytes.len() { return Ok((last, 0)); }
    if observed(bytes, last) != b'e' { return Err(22); }
    let sign_at = last + 1;
    let sign = if sign_at < bytes.len() { observed(bytes, sign_at) } else { 0 };
    let start = if sign == b'+' || sign == b'-' { sign_at + 1 } else { sign_at };
    let (scale, end) = exponent_digits(bytes, start);
    if end == start { return Err(0); }
    if end != bytes.len() { return Err(22); }
    Ok((last, if sign == b'-' { -scale } else { scale }))
}
}

/// The scanner has already consumed the item and rewritten the significand
/// as decimal digits followed by an optional `e` and signed scale.
#[inline(never)]
#[cold]
pub(super) fn scan_bounded(
    bytes: &[u8],
    first: usize,
    negative: bool,
) -> (Result80, i32, usize, i32) {
    let invalid = (Result80::from_parts(0, 0, false), 22, 0, 0);
    match bytes.get(first..) {
        Some(b"inf") => return (Result80::from_parts(J, 0x7fff, negative), 0, bytes.len(), 0),
        Some(b"nan") => {
            return (
                Result80::from_parts(J | (J >> 1), 0x7fff, false),
                0,
                bytes.len(),
                0,
            );
        }
        None => return invalid,
        _ => {}
    }
    let (last, scale) = match scan_parts(bytes, first) {
        Ok(parts) => parts,
        Err(err) => return (Result80::from_parts(0, 0, false), err, 0, 0),
    };
    let end = bytes.len();
    let a = Num {
        n: super::Big::zero(),
        negative,
        end,
        scale,
        sticky: false,
        hex: false,
        scan: true,
        digits: last - first,
        first,
        last,
    };
    (decimal(bytes, &a), 0, end, 0)
}

#[inline(never)]
pub(super) fn compact(src: CompactSource<'_>, strict: bool) -> Option<(Result80, i32, usize, i32)> {
    if src.decimal_len() > 100 || reduced_x87_precision() {
        return None;
    }
    let (word, scale, end, negative, _) = crate::float_parse::compact_word80(&src, strict)?;
    if word == 0 {
        return Some((Result80::from_parts(0, 0, negative), 0, end, 0));
    }
    let cut = crate::scaled::normal_cut80(word, scale)?;
    Some((round(cut, negative), 0, end, 0))
}

/// `x` describes the initialized cells filled by the long decimal scanner.
pub(super) fn limbs(
    x: &mut [MaybeUninit<u32>; LIMBS],
    full: usize,
    digits: u32,
    point: i64,
    negative: bool,
) -> Result80 {
    if !(-16573..=8222).contains(&point) {
        return early(point > 8222, negative);
    }
    let point = point as i32;
    if let Some((word, factor, op)) = words::prepacked_short80(x, full, digits, point) {
        return unsafe { __velc_dec80_short(word, factor, if negative { -1 } else { 1 }, op) };
    }
    round(words::scale80(x, full, digits, point), negative)
}
