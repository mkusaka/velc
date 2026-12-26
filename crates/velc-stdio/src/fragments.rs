//! Boundaries of the pieces in which a formatted number reaches a stream.
//!
//! A piece that does not fit in the stream's buffer is written at once
//! together with the buffer, so the boundaries decide where the system calls
//! divide the output. The reference converts nine decimal digits at a time,
//! counted from the radix point, and pads after the last nonzero group.
use super::stdio::Out;
use vstd::prelude::*;

verus! {
/// Length of the first group of `whole` digits in front of the radix point.
fn leading_group(whole: usize) -> (r: usize)
    requires whole >= 1,
    ensures 1 <= r <= 9, r <= whole, (whole - r) % 9 == 0,
{
    let r = (whole - 1) % 9 + 1;
    assert((whole - r) % 9 == 0) by(nonlinear_arith)
        requires whole >= 1, r as int == (whole as int - 1) % 9 + 1;
    r
}

/// Length of the group that starts with `left` digits to go, of which the
/// first `live` end with the last nonzero one. Zero leaves only padding.
fn next_group(left: usize, live: usize) -> (r: usize)
    ensures r <= left, r <= 9, (r == 0) == (left == 0 || live == 0),
        r < 9 ==> r == left || live == 0,
{
    if live == 0 { 0 } else if left < 9 { left } else { 9 }
}

/// Groups of zeros that are digits rather than padding when a number below
/// one is rounded to zero: `top` is the decimal exponent it had before. The
/// reference stops at its first nonzero group or at the rounded one.
fn zero_groups(top: i32, decimals: usize) -> (r: usize)
    ensures
        top >= 0 ==> r == 0,
        top < 0 ==> r <= decimals as int / 9 + 1 && r as int <= (-(top as int) - 1) / 9
            && (r as int == decimals as int / 9 + 1 || r as int == (-(top as int) - 1) / 9),
{
    if top >= 0 { return 0; }
    let first = (-(top + 1)) as usize / 9;
    let rounded = decimals / 9 + 1;
    if first < rounded { first } else { rounded }
}

/// Digits of the most significant group that follow the radix point in
/// scientific notation: groups stay aligned to multiples of 10^9.
fn aligned_rest(exponent: i32, left: usize) -> (r: usize)
    ensures r <= left, r <= 8, r == left || r as int == exponent as int % 9,
{
    let part = exponent % 9;
    let part = if part < 0 { part + 9 } else { part };
    proof {
        assert(part as int == exponent as int % 9) by(nonlinear_arith)
            requires
                exponent >= 0 ==> part as int == exponent as int % 9,
                exponent < 0 ==> part as int == (if (-exponent as int) % 9 == 0 { 0int }
                    else { 9 - (-exponent as int) % 9 });
    }
    if left < part as usize { left } else { part as usize }
}
}

/// A decimal number without its sign and exponent: `whole` digits, `decimals`
/// more after the radix point, the last nonzero one at `live` (from one, zero
/// if there is none).
pub(super) struct Shape {
    pub(super) whole: usize,
    pub(super) point: bool,
    pub(super) decimals: usize,
    pub(super) live: usize,
    /// Decimal exponent before rounding, zero for a zero.
    pub(super) top: i32,
    pub(super) exponent: Option<i32>,
}

pub(super) fn decimal(
    out: &mut Out<'_>,
    shape: &Shape,
    digit: &dyn Fn(usize) -> u8,
) -> Result<(), i32> {
    let mut at = 0;
    let mut group = |out: &mut Out<'_>, n: usize| {
        let mut text = [0u8; 9];
        for b in text.iter_mut().take(n) {
            *b = digit(at);
            at += 1;
        }
        out.bytes(text.get(..n).unwrap_or_default())
    };
    let mut left = shape.decimals;
    let mut live = shape.live;
    let mut whole = shape.whole;
    if shape.exponent.is_some() {
        group(out, 1)?;
    } else {
        while whole != 0 {
            let n = leading_group(whole);
            group(out, n)?;
            whole -= n;
        }
    }
    if shape.point {
        out.bytes(b".")?;
    }
    if let Some(e) = shape.exponent {
        let n = aligned_rest(e, left);
        group(out, n)?;
        left -= n;
        live = live.saturating_sub(n);
    } else if live == 0 {
        for _ in 0..zero_groups(shape.top, left) {
            let n = left.min(9);
            group(out, n)?;
            left -= n;
        }
    }
    loop {
        let n = next_group(left, live);
        if n == 0 {
            break;
        }
        group(out, n)?;
        left -= n;
        live = live.saturating_sub(n);
    }
    out.repeat(b'0', left)
}

/// The decimal text of a finite number, with an exponent in `e` style. `top`
/// is the decimal exponent of the value before rounding.
pub(super) fn text(out: &mut Out<'_>, all: &[u8], top: i32) -> Result<(), i32> {
    let end = all
        .iter()
        .position(|b| matches!(b, b'e' | b'E'))
        .unwrap_or(all.len());
    let (number, tail) = all.split_at_checked(end).unwrap_or((all, b""));
    let radix = number.iter().position(|b| *b == b'.');
    let whole = radix.unwrap_or(number.len());
    let decimals = number.len() - whole - usize::from(radix.is_some());
    let last = number.iter().rposition(|b| !matches!(b, b'0' | b'.'));
    let live = last.unwrap_or(0).saturating_sub(whole);
    let mut exponent = 0i32;
    for b in tail.iter().skip(2) {
        exponent = exponent * 10 + i32::from(*b - b'0');
    }
    if tail.get(1) == Some(&b'-') {
        exponent = -exponent;
    }
    decimal(
        out,
        &Shape {
            whole,
            point: radix.is_some(),
            decimals,
            live,
            top,
            exponent: (!tail.is_empty()).then_some(exponent),
        },
        &|i| {
            let i = if i < whole { i } else { i + 1 };
            number.get(i).copied().unwrap_or(b'0')
        },
    )?;
    out.bytes(tail)
}

/// Hexadecimal text after its `0x`: the digits up to the last nonzero one,
/// the zeros the precision asks for, `zeros` of them not in the text, and the
/// exponent.
pub(super) fn hexadecimal(out: &mut Out<'_>, all: &[u8], zeros: usize) -> Result<(), i32> {
    let end = all
        .iter()
        .position(|b| matches!(b, b'p' | b'P'))
        .unwrap_or(all.len());
    let (number, tail) = all.split_at_checked(end).unwrap_or((all, b""));
    // `contains` would need the memchr of core, which is not linked.
    #[allow(clippy::manual_contains)]
    let used = if number.iter().any(|b| *b == b'.') {
        number.iter().rposition(|b| *b != b'0').map_or(0, |i| i + 1)
    } else {
        number.len()
    };
    out.bytes(number.get(..used).unwrap_or_default())?;
    out.repeat(b'0', number.len() - used + zeros)?;
    out.bytes(tail)
}
