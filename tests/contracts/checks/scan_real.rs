//! hooks: scan crates/velc-scan/src/real.rs
use super::*;
use crate::pbt::*;

/// The two words, without what has no meaning.
fn words(v: FloatValue) -> (u64, u64) {
    (v.mant, if cfg!(target_arch = "x86_64") { v.se & 0xffff } else { v.se })
}

unsafe extern "C" {
    fn feclearexcept(which: i32) -> i32;
    fn fetestexcept(which: i32) -> i32;
}

/// `narrower`, and the floating-point exceptions that it leaves.
unsafe fn narrowed(text: &Token<'_>, double: bool, assigned: bool) -> (u64, i32) {
    const ALL: i32 = if cfg!(target_arch = "x86_64") { 0x3f } else { 0x1f };
    unsafe {
        feclearexcept(ALL);
        let r = narrower(text, double, assigned);
        (r, fetestexcept(ALL))
    }
}
const OVERFLOW: i32 = if cfg!(target_arch = "x86_64") { 8 } else { 4 };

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
    // The bits of an item that is not stored mean nothing, since nobody reads them. What counts is
    // that it is not converted to the type of the destination, which can raise exceptions.
    let assigned = d.bool();
    let (bits, raised) = narrowed(&text, true, assigned);
    ensure!(raised == 0 && (!assigned || bits == (sign * whole as f64).to_bits()));
    let (bits, raised) = narrowed(&text, false, assigned);
    ensure!(!assigned || bits == (sign as f32 * whole as f32).to_bits() as u64);
    // musl does not round a whole number of up to 8 digits before it stores it.
    if n < 8 || n == 8 && (!assigned || whole as f32 as u64 == whole) {
        ensure!(raised == 0);
    }
    // 1e60 is no float. That is seen only if it is stored as one.
    let mut paper = Paper(MaybeUninit::uninit());
    let mut large = Token { room: paper.room(), len: 0 };
    for b in *b"1e60" {
        large.push(b);
    }
    let (bits, raised) = narrowed(&large, false, assigned);
    ensure!((raised & OVERFLOW != 0) == assigned && (!assigned || bits == u64::from(f32::INFINITY.to_bits())));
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
