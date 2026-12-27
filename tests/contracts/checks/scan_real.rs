//! hooks: scan crates/velc-scan/src/real.rs
use super::*;
use crate::pbt::*;

/// The two words, without what has no meaning.
fn words(v: FloatValue) -> (u64, u64) {
    (v.mant, if cfg!(target_arch = "x86_64") { v.se & 0xffff } else { v.se })
}

// A whole number of some digits, by three ways.
check!(scanned_reals, 10000, |d| {
    let n = d.size(1, 15);
    let mut paper = Paper(MaybeUninit::uninit());
    let start = (&raw mut paper.0).cast::<u8>();
    let room = paper.room();
    ensure!(room.spot(0) == start && room.len() == DIGITS + EXTRA && size_of::<Paper>() == DIGITS + EXTRA);
    let mut text = Token { room, len: 0 };
    let mut ring = Ring { x: [0; LIMBS], limbs: 0, part: 0 };
    let negative = d.bool();
    if negative {
        text.push(b'-');
    }
    let mut whole = 0u64;
    for i in 0..n {
        let digit = if i == 0 { d.size(1, 9) } else { d.size(0, 9) } as u8;
        text.push(b'0' + digit);
        ring.push(b'0' + digit);
        whole = 10 * whole + digit as u64;
    }
    let sign = if negative { -1.0 } else { 1.0 };
    // An item that is not stored is not rounded either.
    let assigned = d.bool();
    let value = |bits: u64| if assigned { bits } else { 0 };
    ensure!(narrower(&text, true, assigned) == value((sign * whole as f64).to_bits()));
    if n < 8 {
        ensure!(narrower(&text, false, assigned) == value((sign as f32 * whole as f32).to_bits() as u64));
    }
    let long = words(long_double(&text));
    ensure!(words(joined(&mut ring, n as i64, negative)) == long);
    let e = 63 - whole.leading_zeros() as u64;
    let head = 0x3fff + e | (negative as u64) << 15;
    ensure!(long == if cfg!(target_arch = "x86_64") {
        (whole << (63 - e), head)
    } else {
        // 112 bits behind the point, the upper 48 of them in the second word.
        let bits = (whole as u128) << (112 - e) & ((1 << 112) - 1);
        (bits as u64, head << 48 | (bits >> 64) as u64)
    });
});
