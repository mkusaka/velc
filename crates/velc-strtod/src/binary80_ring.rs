//! Default x86-64 binary80 conversion. The ring computes the input to musl's
//! x87 rounding sequence; the assembler runs it at the caller's active PC/RC.
use super::{
    __errno_location, __velc_dec80_early_overflow, __velc_dec80_short, J, Num, Result80,
    number_or_special, parse, reduced_x87_precision,
};
use crate::float_parse::{CompactSource, Units};
use crate::limbs::{
    LIMBS,
    words::{self, Cut80, Decimal80},
};
use core::mem::MaybeUninit;

unsafe extern "C" {
    fn __velc_ring_round80(
        a: u32,
        b: u32,
        c: u32,
        tail: u32,
        scale: i32,
        negative: bool,
    ) -> Result80;
    fn __velc_ring_hex80(
        first: u32,
        next: u64,
        n: u32,
        sticky: bool,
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
fn hex(a: &Num<2>) -> Result80 {
    let bits = a.n.bits();
    let exp = a.scale.saturating_add(i64::from(bits) + 16382);
    if bits <= 64 && !a.sticky && (1..0x7fff).contains(&exp)
        && (bits <= 24 || !reduced_x87_precision()) {
        return Result80::from_parts(a.n.word(0) << (64 - bits), exp as u16, a.negative);
    }
    let scale = a
        .scale
        .saturating_add(4 * a.digits as i64)
        .saturating_sub(32)
        .clamp(-16574, 16446);
    let (front, _, cut) = crate::float_parse::hex_window(&a.n.d, a.n.bits() as usize);
    let sticky = a.sticky || (crate::float_parse::low_bit(&a.n.d, a.n.n) as usize) < cut;
    // `hex_window` leaves the first eight digits above the nine fractional
    // digits. Lower digits contribute only the sticky bit.
    unsafe {
        __velc_ring_hex80(
            (front >> 36) as u32,
            (front as u64) & ((1 << 36) - 1),
            a.digits.saturating_sub(8).min(9) as u32,
            sticky,
            scale as i32,
            a.negative,
        )
    }
}

#[inline(never)]
fn decimal(bytes: &(impl Units + ?Sized), a: &Num<2>) -> Result80 {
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
    let mut parsed = parse::<2, { (LIMBS - 3) * 9 }, false, 17>(bytes, strict);
    let a = match number_or_special(&mut parsed) {
        Ok(a) => a,
        Err(done) => return done,
    };
    let r = if a.digits == 0 {
        Result80::from_parts(0, 0, a.negative)
    } else if a.hex {
        hex(a)
    } else {
        decimal(bytes, a)
    };
    (r, 0, a.end, 0)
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
    round(words::scale80(x, full, digits, point as i32), negative)
}
