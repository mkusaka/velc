//! Integer steps of the binary128 arithmetic, with their exact meaning.
//!
//! `soft.rs` reads the encodings, the rounding mode and the status flags; the
//! functions here only see integers. Proven: products, quotients and lost bits
//! are exact, and one rounding of a value of any exponent gives the result
//! and the exceptions that IEEE 754 defines with tininess before rounding.
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::{
    arithmetic::{div_mod::*, mul::*, power2::*},
    bits::*,
};

verus! {

/// `m / 2^n` rounded down, with bit 0 set when a part was lost.
pub open spec fn jammed(m: nat, n: nat) -> nat {
    let q = m / pow2(n);
    if m % pow2(n) != 0 && q % 2 == 0 { q + 1 } else { q }
}

#[inline(always)]
pub fn shift_jam(m: u128, n: u32) -> (r: u128)
    ensures r as nat == jammed(m as nat, n as nat),
{
    proof { lemma2_to64(); }
    if n == 0 {
        assert(m as nat % 1 == 0 && m as nat / 1 == m as nat);
        return m;
    }
    if n < 128 {
        let q = m >> n;
        let lost = m << (128 - n) != 0;
        proof {
            lemma_u128_shr_is_div(m, n as u128);
            lemma_pow2_pos(n as nat);
            let back = (q << n) as u128;
            assert(q == m >> n && back == q << n && 0 < n < 128 ==>
                (m << ((128 - n) as u32) != 0 <==> back != m) && back <= m) by (bit_vector);
            assert(m >> n as u128 == m >> n) by (bit_vector) requires 0 < n < 128;
            lemma_fundamental_div_mod(m as int, pow2(n as nat) as int);
            assert(q as nat * pow2(n as nat) <= m) by (nonlinear_arith)
                requires m as int == pow2(n as nat) as int * (q as int) + (m as int % pow2(n as nat) as int),
                    m as int % pow2(n as nat) as int >= 0;
            lemma_u128_shl_is_mul(q, n as u128);
            assert(q << n as u128 == q << n) by (bit_vector) requires 0 < n < 128;
            lemma_mul_is_commutative(q as int, pow2(n as nat) as int);
            assert(q | 1 == if q % 2 == 0 { (q + 1) as u128 } else { q }) by (bit_vector);
            assert(q | 0 == q) by (bit_vector);
        }
        return q | if lost { 1 } else { 0 };
    }
    proof {
        lemma_pow2_128();
        if n > 128 { lemma_pow2_strictly_increases(128, n as nat); }
        lemma_small_mod(m as nat, pow2(n as nat));
        lemma_basic_div(m as int, pow2(n as nat) as int);
    }
    if m != 0 { 1 } else { 0 }
}

proof fn lemma_pow2_128()
    ensures pow2(128) == 0x1_0000_0000_0000_0000_0000_0000_0000_0000,
        pow2(127) == 0x8000_0000_0000_0000_0000_0000_0000_0000,
{
    lemma2_to64();
    lemma_pow2_adds(64, 64);
    lemma_pow2_unfold(128);
}

/// The product of two 128-bit integers as its high and low halves.
#[inline(always)]
pub fn wide_mul(a: u128, b: u128) -> (r: (u128, u128))
    ensures r.0 as int * pow2(128) + r.1 == a as int * b as int,
{
    let (a1, a0) = (a >> 64, a & 0xffff_ffff_ffff_ffff);
    let (b1, b0) = (b >> 64, b & 0xffff_ffff_ffff_ffff);
    proof {
        halves(a);
        halves(b);
        let (x, y, z, w, m) = (a1 as int, a0 as int, b1 as int, b0 as int, 0xffff_ffff_ffff_ffffint);
        assert(0 <= y * w <= m * m && 0 <= x * w <= m * m && 0 <= y * z <= m * m && 0 <= x * z <= m * m)
            by (nonlinear_arith) requires 0 <= x <= m, 0 <= y <= m, 0 <= z <= m, 0 <= w <= m;
    }
    let low = a0 * b0;
    proof { halves(low); }
    let mid = a1 * b0 + (low >> 64);
    proof { halves(mid); }
    let mid2 = a0 * b1 + (mid & 0xffff_ffff_ffff_ffff);
    proof {
        halves(mid2);
        lemma_pow2_128();
        let h = 0x1_0000_0000_0000_0000int;
        let (x, y, z, w) = (a1 as int, a0 as int, b1 as int, b0 as int);
        let (l0, l1) = ((low & 0xffff_ffff_ffff_ffff) as int, (low >> 64) as int);
        let (m0, m1) = ((mid & 0xffff_ffff_ffff_ffff) as int, (mid >> 64) as int);
        let (n0, n1) = ((mid2 & 0xffff_ffff_ffff_ffff) as int, (mid2 >> 64) as int);
        assert((x * h + y) * (z * h + w) == (x * h) * (z * h) + (x * h) * w + y * (z * h) + y * w) by (nonlinear_arith);
        assert((x * h) * (z * h) == (x * z) * (h * h)) by (nonlinear_arith);
        assert((x * h) * w + y * (z * h) == (x * w + y * z) * h) by (nonlinear_arith);
        assert(a as int * b as int == (x * z + m1 + n1) * (h * h) + n0 * h + l0) by (nonlinear_arith)
            requires a as int * b as int == (x * z) * (h * h) + (x * w + y * z) * h + y * w,
                y * w == l1 * h + l0, x * w + l1 == m1 * h + m0, y * z + m0 == n1 * h + n0;
        // The high half cannot overflow, because the product is below 2^256.
        assert(a as int * b as int <= (h * h - 1) * (h * h - 1)) by (nonlinear_arith)
            requires 0 <= a as int <= h * h - 1, 0 <= b as int <= h * h - 1;
        assert(x * z + m1 + n1 < h * h) by (nonlinear_arith)
            requires a as int * b as int == (x * z + m1 + n1) * (h * h) + n0 * h + l0, n0 >= 0, l0 >= 0,
                a as int * b as int <= (h * h - 1) * (h * h - 1), h == 0x1_0000_0000_0000_0000int;
        assert(mid2 << 64 | low & 0xffff_ffff_ffff_ffff
            == (mid2 & 0xffff_ffff_ffff_ffff) * 0x1_0000_0000_0000_0000 + (low & 0xffff_ffff_ffff_ffff)) by (bit_vector);
        assert(h * h == 0x1_0000_0000_0000_0000_0000_0000_0000_0000int) by (nonlinear_arith)
            requires h == 0x1_0000_0000_0000_0000int;
    }
    (a1 * b1 + (mid >> 64) + (mid2 >> 64), mid2 << 64 | low & 0xffff_ffff_ffff_ffff)
}

proof fn halves(a: u128)
    ensures a == (a >> 64) * 0x1_0000_0000_0000_0000 + (a & 0xffff_ffff_ffff_ffff),
        a >> 64 <= 0xffff_ffff_ffff_ffff, a & 0xffff_ffff_ffff_ffff <= 0xffff_ffff_ffff_ffff,
{
    assert(a == (a >> 64) * 0x1_0000_0000_0000_0000 + (a & 0xffff_ffff_ffff_ffff)
        && a >> 64 <= 0xffff_ffff_ffff_ffff && a & 0xffff_ffff_ffff_ffff <= 0xffff_ffff_ffff_ffff) by (bit_vector);
}

pub const NEAREST: u32 = 0;
pub const DOWN: u32 = 1;
pub const UP: u32 = 2;
pub const OVERFLOW: u32 = 4;
pub const UNDERFLOW: u32 = 8;
pub const INEXACT: u32 = 16;

/// Whether a directed mode rounds a magnitude away from zero.
pub open spec fn away(mode: u32, negative: bool) -> bool {
    mode == UP && !negative || mode == DOWN && negative
}

/// Whether `m / 2^n`, `n > 0`, rounds up to the next integer.
pub open spec fn rounds_up(mode: u32, negative: bool, m: nat, n: nat) -> bool {
    let (q, rest, half) = (m / pow2(n), m % pow2(n), pow2((n - 1) as nat));
    if mode == NEAREST { rest > half || rest == half && q % 2 == 1 } else { away(mode, negative) && rest != 0 }
}

/// The encoding and the exceptions of `m * 2^(e - 127 - bias)` in a format
/// with `frac` fraction bits and the all-ones exponent `max`.
pub open spec fn rounded(mode: u32, negative: bool, e: int, m: nat, frac: nat, max: int) -> (nat, u32) {
    let tiny = e < 1;
    let n = (if tiny { 1 - e } else { 0 } + 127 - frac) as nat;
    let bits = (if tiny { 0 } else { e - 1 }) * pow2(frac) + m / pow2(n)
        + if rounds_up(mode, negative, m, n) { 1int } else { 0 };
    let infinity = max * pow2(frac);
    if e < max && bits < infinity {
        (bits as nat, if m % pow2(n) == 0 { 0 } else if tiny { 24 } else { 16 })
    } else if mode == NEAREST || away(mode, negative) {
        (infinity as nat, 20)
    } else {
        ((infinity - 1) as nat, 20)
    }
}

/// Dropping `d > 1` more bits sees no difference between a value and the
/// value with its lost part in bit 0.
proof fn lemma_jam(m: nat, n: nat, d: nat)
    requires d >= 2,
    ensures ({
        let (j, h) = (jammed(m, n), pow2((d - 1) as nat));
        let (rest, half) = (m % pow2(n + d), pow2((n + d - 1) as nat));
        &&& j / pow2(d) == m / pow2(n + d)
        &&& (j % pow2(d) == 0) == (rest == 0)
        &&& (j % pow2(d) > h) == (rest > half)
        &&& (j % pow2(d) == h) == (rest == half)
    }),
{
    let (p, t2, h) = (pow2(n) as int, pow2(d) as int, pow2((d - 1) as nat) as int);
    let g = pow2((d - 2) as nat) as int;
    lemma_pow2_pos(n);
    lemma_pow2_pos(d);
    lemma_pow2_pos((d - 2) as nat);
    lemma_pow2_unfold(d);
    lemma_pow2_unfold((d - 1) as nat);
    lemma_pow2_adds(n, d);
    lemma_pow2_adds(n, (d - 1) as nat);
    let (q, t) = (m as int / p, m as int % p);
    let (a, b) = (q / t2, q % t2);
    lemma_fundamental_div_mod(m as int, p);
    lemma_fundamental_div_mod(q, t2);
    lemma_mod_bound(m as int, p);
    lemma_mod_bound(q, t2);
    let c = jammed(m, n) - t2 * a;
    assert(t2 * a == 2 * (2 * g * a)) by (nonlinear_arith) requires t2 == 4 * g;
    assert(q % 2 == b % 2);
    assert(c == if t != 0 && b % 2 == 0 { b + 1 } else { b });
    assert(jammed(m, n) == a * t2 + c) by (nonlinear_arith) requires c == jammed(m, n) - t2 * a;
    lemma_fundamental_div_mod_converse(jammed(m, n) as int, t2, a, c);
    let rest = b * p + t;
    assert(m == a * (p * t2) + rest) by (nonlinear_arith)
        requires m == p * q + t, q == t2 * a + b, rest == b * p + t;
    assert(0 <= rest < p * t2) by (nonlinear_arith)
        requires 0 <= b <= t2 - 1, 0 <= t < p, rest == b * p + t;
    lemma_fundamental_div_mod_converse(m as int, p * t2, a, rest);
    assert(b >= h ==> b * p >= p * h) by (nonlinear_arith) requires p > 0;
    assert(b <= h - 1 ==> rest < p * h) by (nonlinear_arith) requires p > 0, 0 <= t < p, rest == b * p + t;
    assert(b >= h + 1 ==> rest > p * h) by (nonlinear_arith) requires p > 0, 0 <= t, rest == b * p + t;
    assert(b == 0 ==> b * p == 0) by (nonlinear_arith);
    assert(b >= 1 ==> b * p >= 1) by (nonlinear_arith) requires p > 0;
    assert(b == h ==> b * p == p * h) by (nonlinear_arith);
}

/// One rounding. The top bit of `m` is bit 127.
#[inline(always)]
pub fn round(mode: u32, negative: bool, e: i32, m: u128, frac: u32, max: i32) -> (r: (u128, u32))
    requires
        m >= 0x8000_0000_0000_0000_0000_0000_0000_0000, 2 <= frac <= 112, 2 <= max <= 0x7fff,
        e >= -0x4000_0000,
    ensures (r.0 as nat, r.1) == rounded(mode, negative, e as int, m as nat, frac as nat, max as int),
{
    let away = (mode == UP && !negative) || (mode == DOWN && negative);
    let ghost unit = pow2(frac as nat) as int;
    let ghost start = e as int;
    proof {
        assert(8u32 | 16u32 == 24u32 && 4u32 | 16u32 == 20u32) by (bit_vector);
        lemma_pow2_128();
        lemma_pow2_pos(frac as nat);
        lemma_pow2_adds(frac as nat, (127 - frac) as nat);
        lemma_pow2_adds(15, 112);
        lemma2_to64();
        if frac < 112 { lemma_pow2_strictly_increases(frac as nat, 112); }
        assert(max * unit < 0x8000 * pow2(112)) by (nonlinear_arith)
            requires 0 < max < 0x8000, 0 < unit <= pow2(112);
        assert(max * unit >= 2 * unit) by (nonlinear_arith) requires max >= 2, unit > 0;
        lemma_u128_shl_is_mul(max as u128, frac as u128);
        assert((max as u128) << frac as u128 == (max as u128) << frac) by (bit_vector) requires frac < 128;
    }
    let infinity = (max as u128) << frac;
    if e < max {
        let tiny = e < 1;
        let ghost lost = (if tiny { 1 - e } else { 0 }) as nat;
        let ghost whole = m as nat;
        let (e, m) = if tiny {
            (1, shift_jam(m, (1 - e) as u32))
        } else {
            proof { assert(whole / 1 == whole && whole % 1 == 0); }
            (e, m)
        };
        let drop = 127 - frac;
        let half = 1u128 << (drop - 1);
        proof {
            assert(m as nat == jammed(whole, lost));
            lemma_jam(whole, lost, drop as nat);
            lemma_pow2_strictly_increases((drop - 1) as nat, 127);
            lemma_pow2_pos((drop - 1) as nat);
            lemma_pow2_pos(drop as nat);
            assert(1 * pow2((drop - 1) as nat) == pow2((drop - 1) as nat));
            assert(((drop - 1) as u128) as nat == (drop - 1) as nat);
            lemma_u128_shl_is_mul(1, (drop - 1) as u128);
            assert(1u128 << (drop - 1) as u128 == 1u128 << (drop - 1) as u32) by (bit_vector)
                requires 0 < drop < 128;
            lemma_pow2_unfold(drop as nat);
            lemma_u128_low_bits_mask_is_mod(m, drop as nat);
            lemma_fundamental_div_mod(m as int, pow2(drop as nat) as int);
            lemma_u128_shr_is_div(m, drop as u128);
            assert(m >> drop as u128 == m >> drop) by (bit_vector) requires 0 < drop < 128;
        }
        let rest = m & (2 * half - 1);
        let kept = m >> drop;
        let up = if mode == NEAREST {
            rest > half || rest == half && kept & 1 != 0
        } else {
            away && rest != 0
        };
        proof {
            assert(kept & 1 == kept % 2) by (bit_vector);
            // The kept part has at most frac + 1 bits.
            assert(kept < 2 * unit) by (nonlinear_arith)
                requires m as int == pow2(drop as nat) * kept + rest, rest >= 0, m < 2 * (unit * pow2(drop as nat)),
                    pow2(drop as nat) > 0;
            assert((e - 1) * unit + 2 * unit <= max * unit) by (nonlinear_arith) requires e + 1 <= max, unit > 0;
            assert((e - 1) * unit >= 0) by (nonlinear_arith) requires e >= 1, unit > 0;
            lemma_u128_shl_is_mul((e - 1) as u128, frac as u128);
            assert(((e - 1) as u128) << frac as u128 == ((e - 1) as u128) << frac) by (bit_vector) requires frac < 128;
        }
        let bits = (((e - 1) as u128) << frac) + kept + if up { 1 } else { 0 };
        proof {
            assert(half == pow2((drop - 1) as nat));
            assert(rest == m as nat % pow2(drop as nat));
            assert(kept == whole / pow2(lost + drop as nat));
            assert((lost + drop as nat) as int == lost + 127 - frac);
            assert(up == rounds_up(mode, negative, whole, lost + drop as nat));
            assert(infinity == max * pow2(frac as nat));
            assert((e - 1) * unit == (if tiny { 0 } else { start - 1 }) * unit);
            assert(bits == (e - 1) * unit + whole / pow2(lost + drop as nat) + if up { 1int } else { 0 });
        }
        if bits < infinity {
            return (bits, if rest == 0 { 0 } else if tiny { UNDERFLOW | INEXACT } else { INEXACT });
        }
    }
    (if mode == NEAREST || away { infinity } else { infinity - 1 }, OVERFLOW | INEXACT)
}

/// `x * 2^120` divided by `y`: the quotient and the remainder. Both operands
/// have their leading bit at bit 112.
#[inline(always)]
pub fn divide(x: u128, y: u128) -> (r: (u128, u128))
    requires 0x1_0000_0000_0000_0000_0000_0000_0000 <= x < 0x2_0000_0000_0000_0000_0000_0000_0000,
        0x1_0000_0000_0000_0000_0000_0000_0000 <= y < 0x2_0000_0000_0000_0000_0000_0000_0000,
    ensures r.0 as int * y + r.1 == x * pow2(120), r.1 < y,
{
    let mut rest = x;
    let mut quotient = 0u128;
    if rest >= y {
        rest = rest - y;
        quotient = 1;
    }
    proof { halves(y); lemma2_to64(); }
    assert((y >> 64) as u64 & 0x1_ffff_ffff_ffff == y >> 64) by (bit_vector)
        requires y < 0x2_0000_0000_0000_0000_0000_0000_0000;
    // The mask shows the compiler that the divisor is not zero.
    let top = ((y >> 64) as u64 & 0x1_ffff_ffff_ffff) + 1;
    let mut i = 0u32;
    // Radix 2^15 digits. The estimate never exceeds the digit.
    while i < 8
        invariant i <= 8, rest < y, y < top * 0x1_0000_0000_0000_0000,
            0x1_0000_0000_0000_0000_0000_0000_0000 <= y < 0x2_0000_0000_0000_0000_0000_0000_0000,
            0 < top <= 0x2_0000_0000_0000,
            quotient as int * y + rest == x * pow2((15 * i) as nat),
            quotient < 2 * pow2((15 * i) as nat),
        decreases 8 - i,
    {
        let ghost (before, q, scale) = (rest as int, quotient as int, pow2((15 * i) as nat) as int);
        proof {
            lemma2_to64();
            lemma_pow2_adds((15 * i) as nat, 15);
            lemma_pow2_128();
            if i < 7 { lemma_pow2_strictly_increases((15 * i) as nat, 105); }
            lemma_pow2_adds(105, 22);
            assert(rest << 15 == rest * 0x8000) by (bit_vector)
                requires rest < 0x2_0000_0000_0000_0000_0000_0000_0000;
        }
        rest = rest << 15;
        let ghost shifted = rest as int;
        proof { halves(rest); }
        let mut digit = (rest >> 64) as u64 / top;
        proof {
            let h = (rest >> 64) as int;
            assert((rest >> 64) as u64 == rest >> 64) by (bit_vector);
            lemma_fundamental_div_mod(h, top as int);
            assert(digit * y <= shifted && digit * y >= 0) by (nonlinear_arith)
                requires h == top * digit + h % (top as int), h % (top as int) >= 0, digit >= 0,
                    0 <= y < top * 0x1_0000_0000_0000_0000, h * 0x1_0000_0000_0000_0000 <= shifted;
        }
        rest = rest - digit as u128 * y;
        while rest >= y
            invariant digit as int * y + rest == shifted, shifted < y * 0x8000, y > 0,
            decreases rest,
        {
            proof {
                assert(digit < 0x8000) by (nonlinear_arith)
                    requires digit as int * y + rest == shifted, shifted < y * 0x8000, rest >= y, y > 0;
                assert((digit + 1) * y == digit * y + y) by (nonlinear_arith);
            }
            rest = rest - y;
            digit = digit + 1;
        }
        proof {
            assert(digit < 0x8000) by (nonlinear_arith)
                requires digit as int * y + rest == shifted, shifted < y * 0x8000, rest >= 0, y > 0;
            let d = digit as u128;
            assert(quotient << 15 | d == quotient * 0x8000 + d) by (bit_vector)
                requires quotient < 0x400_0000_0000_0000_0000_0000_0000, d < 0x8000;
            assert((q * 0x8000 + digit) * y + rest == x * (scale * 0x8000)) by (nonlinear_arith)
                requires digit as int * y + rest == before * 0x8000, q * y + before == x * scale;
        }
        quotient = quotient << 15 | digit as u128;
        i = i + 1;
    }
    (quotient, rest)
}

} // verus!
