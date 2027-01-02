//! Correctly rounded `w * 10^q` on integers.
//!
//! The power of five is a product of an exact 128-bit factor and a 256-bit
//! one that is rounded down. The product is therefore exact or known up to a
//! few units of bit 0 of 256 bits. If the rest that rounding drops could lie
//! on either side of a boundary, the caller has to compute the exact value.
#[cfg(target_arch = "aarch64")]
use super::soft::{INEXACT, Q, raise, rounding};
use vstd::prelude::*;

const STEP: i32 = 55;
/// Exponents of the 256-bit factors, in steps.
// Only binary128 needs the outer powers. Binary64 needs at most 38
// significant digits plus the distance to its smallest normal exponent.
const LOW: i32 = if cfg!(target_arch = "aarch64") {
    -91
} else {
    -7
};
const HIGH: i32 = if cfg!(target_arch = "aarch64") { 89 } else { 5 };
const COARSE: usize = (HIGH - LOW + 1) as usize;
/// Factors up to 5^110 fit in 256 bits and are exact.
const EXACT_STEPS: i32 = 2;
const FIVE27: u64 = 7_450_580_596_923_828_125;

/// Normalized exact powers `5^i`. Keep the shifts together to avoid per-entry padding.
const fn fine_table() -> ([u128; STEP as usize], [u8; STEP as usize]) {
    let mut shifts = [0; STEP as usize];
    let mut table = [0; STEP as usize];
    let (mut p, mut i) = (1u128, 0);
    while i < STEP as usize {
        shifts[i] = p.leading_zeros() as u8;
        table[i] = p << shifts[i];
        assert!(table[i] >> shifts[i] == p);
        p *= 5;
        i += 1;
    }
    (table, shifts)
}

#[cfg(target_arch = "aarch64")]
static FINE: ([u128; STEP as usize], [u8; STEP as usize]) = fine_table();

// The low word is zero for every normalized 5^i through i = 27.
#[cfg(target_arch = "x86_64")]
static FINE: ([u64; STEP as usize], [u64; 28], [u8; STEP as usize]) = {
    let (original, shifts) = fine_table();
    let mut high = [0; STEP as usize];
    let mut low = [0; 28];
    let mut i = 0;
    while i < STEP as usize {
        high[i] = (original[i] >> 64) as u64;
        let k = i.saturating_sub(27);
        if k != 0 {
            low[k] = original[i] as u64;
        }
        assert!(join(low[k], high[i]) == original[i]);
        i += 1;
    }
    (high, low, shifts)
};

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn fine_words(i: usize) -> Option<u128> {
    let high = *FINE.0.get(i)?;
    let low = *FINE.1.get(i.saturating_sub(27))?;
    Some(join(low, high))
}

/// 5^(55 j) = m * 2^-shift with bit 255 of m set and the rest cut off. Limbs
/// are in ascending order.
#[derive(Clone, Copy)]
struct Factor {
    m: [u64; 4],
    shift: i32,
}
const LIMBS: usize = 187;
/// The highest 256 bits of a number that has them, and its length in bits.
const fn top(n: &[u64; LIMBS]) -> ([u64; 4], i32) {
    let mut k = LIMBS;
    while n[k - 1] == 0 {
        k -= 1;
    }
    let up = n[k - 1].leading_zeros();
    let mut m = [0; 4];
    let mut i = 0;
    while i < 4 && i < k {
        let below = if i + 1 < k { n[k - 2 - i] } else { 0 };
        m[3 - i] = n[k - 1 - i] << up | (below as u128 >> (64 - up)) as u64;
        i += 1;
    }
    (m, 64 * k as i32 - up as i32)
}
const fn factors() -> [Factor; COARSE] {
    let mut table = [Factor {
        m: [0; 4],
        shift: 0,
    }; COARSE];
    let digits = [FIVE27, FIVE27, 5];
    let zero = (-LOW) as usize;
    let mut n = [0; LIMBS];
    n[0] = 1;
    let mut j = 0;
    loop {
        let (m, bits) = top(&n);
        table[zero + j] = Factor {
            m,
            shift: 256 - bits,
        };
        if j == HIGH as usize {
            break;
        }
        j += 1;
        let mut d = 0;
        while d < 3 {
            let (mut k, mut carry) = (0, 0u128);
            while k < LIMBS {
                carry += n[k] as u128 * digits[d] as u128;
                n[k] = carry as u64;
                carry >>= 64;
                k += 1;
            }
            d += 1;
        }
    }
    // Cutting off each quotient of a power of two gives the same bits as
    // cutting off the last one.
    let mut n = [0; LIMBS];
    n[LIMBS - 1] = 1;
    let mut j = 1;
    while j <= zero {
        let mut d = 0;
        while d < 3 {
            let (mut k, mut rest) = (LIMBS, 0u128);
            while k > 0 {
                k -= 1;
                rest = rest << 64 | n[k] as u128;
                n[k] = (rest / digits[d] as u128) as u64;
                rest %= digits[d] as u128;
            }
            d += 1;
        }
        let (m, bits) = top(&n);
        table[zero - j] = Factor {
            m,
            shift: 64 * (LIMBS as i32 - 1) + 256 - bits,
        };
        j += 1;
    }
    table
}

// Keep the shift out of the padded multiplier record on x86-64.
#[cfg(target_arch = "x86_64")]
static FACTORS: ([[u64; 4]; COARSE], [i16; COARSE]) = {
    let original = factors();
    let mut words = [[0; 4]; COARSE];
    let mut shifts = [0; COARSE];
    let mut i = 0;
    while i < COARSE {
        words[i] = original[i].m;
        shifts[i] = original[i].shift as i16;
        assert!(shifts[i] as i32 == original[i].shift);
        i += 1;
    }
    (words, shifts)
};

#[inline(always)]
const fn split(x: u128) -> [u64; 2] {
    [x as u64, (x >> 64) as u64]
}
#[inline(always)]
const fn join(low: u64, high: u64) -> u128 {
    (high as u128) << 64 | low as u128
}
/// Product as low and high half.
#[inline(always)]
const fn wide(a: u128, b: u128) -> (u128, u128) {
    let ([a0, a1], [b0, b1]) = (split(a), split(b));
    let p00 = a0 as u128 * b0 as u128;
    let p01 = a0 as u128 * b1 as u128 + (p00 >> 64);
    let p10 = a1 as u128 * b0 as u128 + p01 as u64 as u128;
    let high = a1 as u128 * b1 as u128 + (p01 >> 64) + (p10 >> 64);
    (join(p00 as u64, p10 as u64), high)
}
/// The high half of a product of 256-bit numbers as low and high word, and
/// whether the low half is not zero.
#[inline(always)]
const fn high_half(a: (u128, u128), b: &[u64; 4]) -> (u128, u128, bool) {
    let b = (join(b[0], b[1]), join(b[2], b[3]));
    let (r0, c0) = wide(a.0, b.0);
    let (x0, x1) = wide(a.0, b.1);
    let (y0, y1) = wide(a.1, b.0);
    let (z0, z1) = wide(a.1, b.1);
    let (r1, k0) = c0.overflowing_add(x0);
    let (r1, k1) = r1.overflowing_add(y0);
    let (r2, k2) = z0.overflowing_add(x1);
    let (r2, k3) = r2.overflowing_add(y1);
    let (r2, k4) = r2.overflowing_add(k0 as u128 + k1 as u128);
    let r3 = z1 + k2 as u128 + k3 as u128 + k4 as u128;
    (r2, r3, r0 | r1 != 0)
}

// Binary128: j = 14 * block + small, with small in -7..=6. Keep the
// binary64 range directly addressable. For outer powers one byte repairs
// the truncation of both operands and the product, checked at build time.
#[cfg(target_arch = "aarch64")]
const fn compose(a: Factor, b: Factor, correction: u8) -> Factor {
    let [x, y, z, w] = a.m;
    let (lo, hi, _) = high_half((join(x, y), join(z, w)), &b.m);
    let up = (hi >> 127 == 0) as u32;
    let hi = (hi << up) | ((lo >> 127) * up as u128);
    let lo = (lo << up) + correction as u128;
    Factor {
        m: [lo as u64, (lo >> 64) as u64, hi as u64, (hi >> 64) as u64],
        shift: a.shift + b.shift - 256 + up as i32,
    }
}

#[cfg(target_arch = "aarch64")]
type FactorTable = ([Factor; 14], [Factor; 13], [u8; COARSE]);

#[cfg(target_arch = "aarch64")]
const fn outer_factor(table: &FactorTable, i: usize) -> Option<Factor> {
    if i >= COARSE {
        return None;
    }
    let (small, blocks, correction) = table;
    Some(compose(small[i % 14], blocks[i / 14], correction[i]))
}

#[cfg(target_arch = "aarch64")]
static FACTORS: FactorTable = {
    let full = factors();
    let mut small = [full[0]; 14];
    let mut blocks = [full[0]; 13];
    let mut correction = [0; COARSE];
    let mut i = 0;
    while i < small.len() {
        small[i] = full[(-7 - LOW) as usize + i];
        i += 1;
    }
    i = 0;
    while i < blocks.len() {
        blocks[i] = full[14 * i + 7];
        i += 1;
    }
    i = 0;
    while i < COARSE {
        let (a, b) = (small[i % 14], blocks[i / 14]);
        correction[i] = full[i].m[0].wrapping_sub(compose(a, b, 0).m[0]) as u8;
        i += 1;
    }
    let table = (small, blocks, correction);
    i = 0;
    while i < COARSE {
        let got = outer_factor(&table, i).unwrap();
        assert!(got.shift == full[i].shift);
        let mut k = 0;
        while k < 4 {
            assert!(got.m[k] == full[i].m[k]);
            k += 1;
        }
        i += 1;
    }
    table
};

// Keep the temporary factor and its multiplication out of the common path.
#[cfg(target_arch = "aarch64")]
#[cold]
#[inline(never)]
fn outer_product(product: (u128, u128), i: usize) -> Option<(u128, u128, bool, i32)> {
    let factor = outer_factor(&FACTORS, i)?;
    let (low, high, sticky) = high_half(product, &factor.m);
    Some((low, high, sticky, factor.shift))
}

/// A binary format by its precision and the exponent of its last subnormal
/// bit.
#[derive(Clone, Copy)]
pub(super) struct Format {
    pub(super) bits: i32,
    pub(super) emin: i32,
}
/// A rounded result.
#[cfg(target_arch = "aarch64")]
pub(super) struct Rounded {
    pub(super) value: Q,
    /// Subnormal and inexact.
    pub(super) tiny: bool,
    /// Rounded up to a power of two.
    pub(super) carried: bool,
}

verus! {
// Both readers encode nearest, down, up and toward zero as 0, 1, 2, 3.
#[inline(always)]
fn increment(mode:u32,negative:bool,inexact:bool,above:bool,tie:bool,odd:bool)->(r:bool)
    ensures r == if mode==0 {above || tie && odd}
        else {inexact && (if negative {mode==1} else {mode==2})}
{
    if mode==0 {above || tie && odd}
    else {inexact && (mode==2 && !negative || mode==1 && negative)}
}

// A carry gives exactly twice the implicit bit. Absorb it before removing that bit.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn normal_bits(kept:u64,carried:bool,e:i32,double:bool)->(r:u64)
    requires if double {-1022<=e<=1023} else {-126<=e<=127},
        if double {0x10000000000000<=kept<=0x20000000000000 && carried==(kept==0x20000000000000)}
        else {0x800000<=kept<=0x1000000 && carried==(kept==0x1000000)}
    ensures if double {
        r == (e+1023)*0x10000000000000 + (if carried {0int} else {kept-0x10000000000000}) && r<0x7ff0000000000000
    } else {
        r == (e+127)*0x800000 + (if carried {0int} else {kept-0x800000}) && r<0x7f800000
    }
{
    if double {
        ((e+1023) as u64)*0x10000000000000 + if carried {0} else {kept-0x10000000000000}
    } else {
        ((e+127) as u64)*0x800000 + if carried {0} else {kept-0x800000}
    }
}
}

struct Parts {
    kept: u128,
    exponent: i32,
    bits: i32,
    carried: bool,
    inexact: bool,
}

/// `w * 2^shift * 10^q`, or a little more if `more` (w >= 10^37).
/// No exception on an uncertain result or a range exit: the fallback owns it.
#[inline(always)]
fn parts(
    w: u128,
    q: i64,
    shift: u32,
    more: bool,
    negative: bool,
    to: Format,
    mode: u32,
) -> Option<Parts> {
    if w == 0 || q < i64::from(LOW * STEP) || q >= i64::from((HIGH + 1) * STEP) {
        return None;
    }
    let q = q as i32;
    let j = q.div_euclid(STEP);
    let index = q.rem_euclid(STEP) as usize;
    #[cfg(target_arch = "aarch64")]
    let (fine, up) = (*FINE.0.get(index)?, u32::from(*FINE.1.get(index)?));
    #[cfg(target_arch = "x86_64")]
    let (fine, up) = (fine_words(index)?, u32::from(*FINE.2.get(index)?));
    let zeros = w.leading_zeros();
    let product = wide(w << (zeros & 127), fine);
    let mut scale = q + shift as i32 - zeros as i32 - up as i32;
    let (mut low, mut high, mut sticky) = (product.0, product.1, false);
    if j != 0 {
        #[cfg(target_arch = "x86_64")]
        {
            let i = (j - LOW) as usize;
            (low, high, sticky) = high_half(product, FACTORS.0.get(i)?);
            scale += 256 - i32::from(*FACTORS.1.get(i)?);
        }
        #[cfg(target_arch = "aarch64")]
        if let Some(factor) = FACTORS.0.get((j + 7) as usize) {
            (low, high, sticky) = high_half(product, &factor.m);
            scale += 256 - factor.shift;
        } else {
            let (lo, hi, tail, shift) = outer_product(product, (j - LOW) as usize)?;
            (low, high, sticky) = (lo, hi, tail);
            scale += 256 - shift;
        }
    }
    // The value is (high, low) * 2^scale; at most two leading bits are zero.
    let zeros = high.leading_zeros() & 3;
    if zeros != 0 {
        high = high << zeros | low >> (128 - zeros);
        low <<= zeros;
    }
    let exponent = scale - zeros as i32 + 255;
    let least = to.emin + to.bits - 1;
    let bits = to.bits - (least - exponent).max(0);
    if bits < 2 {
        return None;
    }

    // Split the value at the last bit that the format keeps.
    let drop = (128 - bits) as u32 & 127;
    let half = 1u128 << (drop - 1);
    let mut kept = high >> drop;
    let rest = high & (2 * half - 1);
    let mut order = rest.cmp(&half);
    let mut inexact = true;
    if !more && (0..=EXACT_STEPS).contains(&j) {
        let tail = sticky || low != 0;
        inexact = tail || rest != 0;
        if tail && order.is_eq() {
            order = core::cmp::Ordering::Greater;
        }
    } else {
        // The value is above (high, low). It is below that plus eight units
        // of bit 0 or, for a value that is more than w * 10^q, of bit 133.
        let (more_low, more_high) = if more { (0, 1 << 8) } else { (8, 0) };
        let carry = low.overflowing_add(more_low).1;
        let end = rest + more_high + u128::from(carry);
        if order.is_eq() {
            order = core::cmp::Ordering::Greater;
        }
        let bound = if rest >= half { 2 * half } else { half };
        if end >= bound {
            // The value may be the boundary itself.
            let doubled = (kept << 1 | u128::from(rest >= half)) + 1;
            if more || !(-(STEP - 1)..0).contains(&q) || !is_ratio(doubled, w, -q) {
                return None;
            }
            kept = doubled >> 1;
            inexact = doubled & 1 != 0;
            order = if inexact {
                core::cmp::Ordering::Equal
            } else {
                core::cmp::Ordering::Less
            };
        }
    }

    let away = increment(
        mode,
        negative,
        inexact,
        order.is_gt(),
        order.is_eq(),
        kept & 1 != 0,
    );
    kept += u128::from(away);
    let carried = kept >> bits;
    let exponent = exponent + carried as i32;
    if exponent > 1 - least {
        return None;
    }
    Some(Parts {
        kept,
        exponent,
        bits,
        carried: carried != 0,
        inexact,
    })
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(super) fn scaled(w: u128, q: i64, more: bool, negative: bool, to: Format) -> Option<Rounded> {
    let Parts {
        kept,
        exponent,
        bits,
        carried,
        inexact,
    } = parts(w, q, 0, more, negative, to, rounding())?;
    let least = to.emin + to.bits - 1;
    if inexact {
        raise(INEXACT);
    }
    let fraction = kept << (113 - bits - carried as i32) & ((1 << 112) - 1);
    let field = (exponent + 0x3fff) as u128;
    let tiny = exponent < least;
    // A subnormal binary128 number has no leading bit of its own.
    let value = if to.bits == 113 && tiny {
        kept
    } else {
        field << 112 | fraction
    };
    Some(Rounded {
        value: Q(u128::from(negative) << 127 | value),
        tiny: tiny && inexact,
        carried,
    })
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub(super) fn normal(
    (w, shift, more): (u128, u32, bool),
    q: i64,
    negative: bool,
    to: Format,
    mode: u32,
) -> Option<(u64, bool)> {
    let p = parts(w, q, shift, more, negative, to, mode)?;
    // Leave even a carry from the subnormal binade to the x87 range policy.
    if p.bits != to.bits {
        return None;
    }
    let bits = normal_bits(p.kept as u64, p.carried, p.exponent, to.bits == 53);
    Some((bits, p.inexact))
}

#[cfg(all(target_arch = "x86_64", not(velc_fp_exact_ieee)))]
#[inline(always)]
fn candidate80(word: u64, scale: i64) -> Option<(u64, i32)> {
    // Truncate at the halfway place; x87 still performs the rounding.
    let p = parts(
        u128::from(word),
        scale,
        0,
        false,
        false,
        Format {
            bits: 65,
            emin: -16446,
        },
        3,
    )?;
    if p.bits != 65 || p.carried && p.inexact {
        return None;
    }
    let kept = p.kept >> u32::from(p.carried);
    Some(((kept >> 1) as u64, p.exponent))
}

#[cfg(all(target_arch = "x86_64", not(velc_fp_exact_ieee)))]
mod exact_cut80 {
    use crate::{float_parse::radix_seed_cells, limbs::words::Cut80};
    #[cfg(verus_keep_ghost)]
    use vstd::arithmetic::{
        power::{lemma_pow_adds, lemma_pow0, lemma_pow1, pow},
        power2::{lemma_pow2_pos, pow2},
    };
    use vstd::prelude::*;

    verus! {
    // Only the certificate is used as a proof of the answer. The shared scaled
    // kernel proposes a candidate without changing the binary32/64 route.
    #[inline(always)]
    fn pow5(n: u32) -> (r: u64)
        requires n <= 27,
        ensures r == pow(5, n as nat), r > 0,
    {
        let mut i = 0u32;
        let mut p = 1u64;
        proof { lemma_pow0(5); }
        while i < n
            invariant i <= n <= 27, p == pow(5, i as nat), p > 0,
            decreases n - i,
        {
            let step = if n-i >= 9 { 9u32 } else { 1u32 };
            let factor = if step == 9 { 1953125u64 } else { 5u64 };
            proof {
                assert(pow(5,9) == 1953125) by { reveal_with_fuel(pow, 10); }
                lemma_pow1(5);
                lemma_pow_adds(5, i as nat, step as nat);
                if i+step < 27 {
                    vstd::arithmetic::power::lemma_pow_increases(5, (i+step) as nat, 27);
                }
                assert(pow(5,27) == 7450580596923828125) by { reveal_with_fuel(pow, 28); }
            }
            p *= factor;
            i += step;
        }
        p
    }

    #[inline(always)]
    fn shifted(v: u128, shift: u32) -> (r: Option<u128>)
        ensures r.is_some() ==> r.unwrap() == v * pow2(shift as nat),
    {
        if shift >= 128 || v > u128::MAX >> shift { return None; }
        proof {
            let s = shift as u128;
            assert(v <= u128::MAX >> s) by(bit_vector)
                requires shift < 128, v <= u128::MAX >> shift, s == shift as u128;
            vstd::bits::lemma_u128_mul_pow2_le_max_iff_max_shr(v, s, u128::MAX);
            vstd::bits::lemma_u128_shl_is_mul(v, s);
            assert(v << s == v << shift) by(bit_vector) requires s == shift as u128;
        }
        Some(v << shift)
    }

    pub(crate) open spec fn exact_num(w: u64, s: i64, e: i32) -> int {
        let k = s as int + 63 - e;
        w * pow(5, (if s >= 0 { s as int } else { 0 }) as nat) *
            (pow2((if k >= 0 { k } else { 0 }) as nat) as int)
    }

    pub(crate) open spec fn exact_den(s: i64, e: i32) -> int {
        let k = s as int + 63 - e;
        pow(5, (if s < 0 { -(s as int) } else { 0 }) as nat) *
            (pow2((if k < 0 { -k } else { 0 }) as nat) as int)
    }

    pub(crate) open spec fn exact80(w: u64, s: i64, q: u64, tail: u64, e: i32) -> bool {
        let n = exact_num(w, s, e);
        let d = exact_den(s, e);
        let rem = n % d;
        q >= 0x8000000000000000 && d > 0 && q == n / d &&
            tail == if rem == 0 { 0int } else if 2*rem < d { 1 }
                else if 2*rem == d { 2 } else { 3 }
    }

    #[inline(always)]
    fn product64(a: u64, b: u64) -> (r: u128)
        ensures r == a * b,
    {
        assert(a*b <= u128::MAX) by(nonlinear_arith)
            requires 0 <= a <= u64::MAX, 0 <= b <= u64::MAX;
        (a as u128) * (b as u128)
    }

    #[allow(clippy::question_mark)] // Verus uses the explicit Some branch.
    #[inline(always)]
    pub(super) fn certify(word: u64, scale: i64, q: u64, e: i32) -> (r: Option<Cut80>)
        ensures r.is_some() ==> {
            let cut = r.unwrap();
            let tail = if cut.tail == 0 { 0 } else { (cut.tail - 4) as u64 };
            cut.cells@[0] * 1_000_000_000int * 1_000_000_000int +
                cut.cells@[1] * 1_000_000_000int + cut.cells@[2] == q &&
            (cut.tail == 0 || 5 <= cut.tail <= 7) && cut.exponent == e as int - 63 &&
                exact80(word, scale, q, tail, e)
        },
    {
        if !matches!(scale, -27..=27) || q < 0x8000000000000000 { return None; }
        let f = pow5(if scale < 0 { (-scale) as u32 } else { scale as u32 });
        let shift = scale + 63 - e as i64;
        if !matches!(shift, -127..=127) { return None; }
        let mut n = if scale >= 0 { product64(word, f) } else { word as u128 };
        let mut d = if scale < 0 { f as u128 } else { 1u128 };
        proof {
            assert(pow2(0) == 1) by(compute);
            lemma_pow0(5);
            assert(n == word * pow(5, (if scale >= 0 { scale as int } else { 0 }) as nat));
            assert(d == pow(5, (if scale < 0 { -(scale as int) } else { 0 }) as nat));
        }
        if shift >= 0 {
            match shifted(n, shift as u32) { Some(x) => n = x, None => return None }
            assert(n == exact_num(word, scale, e) && d == exact_den(scale, e));
        } else {
            let ghost old_d = d as int;
            let down = (-shift) as u32;
            match shifted(d, down) { Some(x) => d = x, None => return None }
            proof {
                lemma_pow2_pos(down as nat);
                let p = pow2(down as nat) as int;
                assert(d == old_d*p);
                assert(d > 0) by(nonlinear_arith) requires d == old_d*p, old_d > 0, p > 0;
                assert(shift == scale as int + 63 - e);
                assert(down as int == -(scale as int + 63 - e));
                let p5 = pow(5, (if scale >= 0 { scale as int } else { 0 }) as nat);
                assert(n == word*p5);
                let x = word*p5;
                let y = exact_num(word, scale, e);
                assert(y == x*(pow2(0) as int));
                assert(n == y) by(nonlinear_arith)
                    requires n == x, y == x*(pow2(0) as int), pow2(0) == 1;
                assert(d == exact_den(scale, e));
            }
        }
        // A normalized 64-bit quotient and a bounded remainder certify both
        // the binade and the half cell. Never ask the x87 to check a candidate.
        if d > u64::MAX as u128 { return None; }
        let product = product64(q, d as u64);
        if product > n { return None; }
        let rem = n - product;
        if rem >= d { return None; }
        proof {
            vstd::arithmetic::mul::lemma_mul_is_commutative(q as int, d as int);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n as int,d as int,q as int,rem as int);
            assert(rem == exact_num(word,scale,e) % exact_den(scale,e));
            assert(q == exact_num(word,scale,e) / exact_den(scale,e));
        }
        let tail = if rem == 0 { 0 } else if rem < d - rem { 1 }
            else if rem == d - rem { 2 } else { 3 };
        let (a, b, c) = radix_seed_cells(q);
        let marker = if tail == 0 { 0 } else { tail + 4 };
        Some(Cut80 { cells: [a, b, c], tail: marker, exponent: e - 63 })
    }

    }
}

#[cfg(all(target_arch = "x86_64", not(velc_fp_exact_ieee)))]
#[inline(never)]
pub(super) fn normal_cut80(word: u64, scale: i64) -> Option<crate::limbs::words::Cut80> {
    if !(-27..=27).contains(&scale) {
        return None;
    }
    let (q, e) = candidate80(word, scale)?;
    exact_cut80::certify(word, scale, q, e)
}

#[cfg(kani)]
#[path = "../../../verification/bounded/strtod.rs"]
mod bounded;

/// Whether `x * 2^k` is `w / 10^q` for some k.
#[inline(never)]
fn is_ratio(x: u128, w: u128, q: i32) -> bool {
    #[cfg(target_arch = "aarch64")]
    let fine = FINE.0.get(q as usize).copied();
    #[cfg(target_arch = "x86_64")]
    let fine = fine_words(q as usize);
    let Some(fine) = fine else {
        return false;
    };
    let odd = |v: u128| v >> (v.trailing_zeros() & 127);
    wide(odd(x), odd(fine)) == (odd(w), 0)
}
