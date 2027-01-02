//! Decimal output of double and long double.
//!
//! The value is kept in limbs of nine decimal digits aligned to the radix
//! point. The binary exponent is applied by whole passes over the limbs, and
//! limbs beyond the requested precision are dropped on the way, after the
//! algorithm of musl's `fmt_fp`.
use super::float_fmt::{raise_hex_flags_masked, round_up, rounding};
use super::format_grammar::{ALT, LEFT, PLUS, SPACE, ZERO};
use super::sink::Out;
use super::stdio::{Significand, Spec};
use vstd::prelude::*;

// The shortest nonzero long double has 11514 decimal digits before its last
// nonzero one in binary80 and 11563 in binary128, a double at most 767.
#[cfg(target_arch = "x86_64")]
const SLOTS: usize = 1284;
#[cfg(target_arch = "aarch64")]
const SLOTS: usize = 1286;
const SLOTS64: usize = 90;
const EOVERFLOW: i32 = 75;

verus! {
#[cfg(target_arch = "aarch64")]
const COMPACT_SLOTS: usize = 24;
/// Limbs from the radix point on that a seed can take, and one to spare.
const SEEDS: usize = 12;
/// Bits in front of the radix point of a seed, less one.
const LEAD: i32 = 28;
const BASE: u32 = 1_000_000_000;
#[cfg(target_arch = "x86_64")]
const MANTISSA: usize = 64;
#[cfg(target_arch = "aarch64")]
const MANTISSA: usize = 113;
/// 2^84, the unit of a seed with 29 bits in front of the radix point.
const SEED_UNIT: u128 = 19_342_813_113_834_066_795_298_816;

spec fn ten(n: int) -> int
    decreases n,
{ if n <= 0 { 1 } else { 10 * ten(n - 1) } }

spec fn two(n: int) -> int
    decreases n,
{ if n <= 0 { 1 } else { 2 * two(n - 1) } }

/// Integer and fraction of a 113-bit significand scaled below 2^29.
fn seed_split(sig: u128) -> (r: (u32, u128))
    requires sig < 536_870_912 * SEED_UNIT,
    ensures r.0 < 536_870_912, r.1 < SEED_UNIT, r.0 * SEED_UNIT + r.1 == sig,
{ ((sig / SEED_UNIT) as u32, sig % SEED_UNIT) }

/// The next nine decimal digits of a fraction and what is left of it.
fn seed_limb(fraction: u128) -> (r: (u32, u128))
    requires fraction < SEED_UNIT,
    ensures r.0 < BASE, r.1 < SEED_UNIT, r.0 * SEED_UNIT + r.1 == fraction * BASE,
{
    let scaled = fraction * 1_000_000_000;
    ((scaled / SEED_UNIT) as u32, scaled % SEED_UNIT)
}

fn shifted_limb(a:u32,m:u32,c:u32)->(r:(u32,u32))
    requires a<1_000_000_000, 0<m<=536_870_912, c<m,
    ensures r.0<1_000_000_000, r.1<m,
        r.0 as int+1_000_000_000int*r.1==a as int*m+c
{
    proof {
        assert(a as int*m+c<1_000_000_000int*m) by(nonlinear_arith)
            requires a<1_000_000_000,0<m,c<m;
        assert(1_000_000_000int*m<=536_870_912_000_000_000int) by(nonlinear_arith)
            requires m<=536_870_912;
    }
    let prod=a as u64*m as u64+c as u64;
    ((prod%1_000_000_000) as u32,(prod/1_000_000_000) as u32)
}

proof fn binary_split(limb: u32, sh: u32)
    requires 1 <= sh <= 9,
    ensures
        limb as int == (limb >> sh) * two(sh as int) + (limb & (((1u32 << sh) - 1) as u32)),
        (limb & (((1u32 << sh) - 1) as u32)) < two(sh as int),
        (1_000_000_000u32 >> sh) * two(sh as int) == 1_000_000_000,
        1u32 << sh == two(sh as int),
{
    reveal_with_fuel(two, 10);
    assert(1u32 << 1 == 2 && 1u32 << 2 == 4 && 1u32 << 3 == 8 && 1u32 << 4 == 16
        && 1u32 << 5 == 32 && 1u32 << 6 == 64 && 1u32 << 7 == 128 && 1u32 << 8 == 256
        && 1u32 << 9 == 512) by(bit_vector);
    assert(1_000_000_000u32 >> 1 == 500_000_000 && 1_000_000_000u32 >> 2 == 250_000_000
        && 1_000_000_000u32 >> 3 == 125_000_000 && 1_000_000_000u32 >> 4 == 62_500_000
        && 1_000_000_000u32 >> 5 == 31_250_000 && 1_000_000_000u32 >> 6 == 15_625_000
        && 1_000_000_000u32 >> 7 == 7_812_500 && 1_000_000_000u32 >> 8 == 3_906_250
        && 1_000_000_000u32 >> 9 == 1_953_125) by(bit_vector);
    let (high, step) = ((limb >> sh) as int, two(sh as int));
    if sh == 1 {
        assert(limb >> 1 == limb / 2 && limb & (((1u32 << 1) - 1) as u32) == limb % 2) by(bit_vector);
        assert(high * step == high * 2) by(nonlinear_arith) requires step == 2;
    } else if sh == 2 {
        assert(limb >> 2 == limb / 4 && limb & (((1u32 << 2) - 1) as u32) == limb % 4) by(bit_vector);
        assert(high * step == high * 4) by(nonlinear_arith) requires step == 4;
    } else if sh == 3 {
        assert(limb >> 3 == limb / 8 && limb & (((1u32 << 3) - 1) as u32) == limb % 8) by(bit_vector);
        assert(high * step == high * 8) by(nonlinear_arith) requires step == 8;
    } else if sh == 4 {
        assert(limb >> 4 == limb / 16 && limb & (((1u32 << 4) - 1) as u32) == limb % 16) by(bit_vector);
        assert(high * step == high * 16) by(nonlinear_arith) requires step == 16;
    } else if sh == 5 {
        assert(limb >> 5 == limb / 32 && limb & (((1u32 << 5) - 1) as u32) == limb % 32) by(bit_vector);
        assert(high * step == high * 32) by(nonlinear_arith) requires step == 32;
    } else if sh == 6 {
        assert(limb >> 6 == limb / 64 && limb & (((1u32 << 6) - 1) as u32) == limb % 64) by(bit_vector);
        assert(high * step == high * 64) by(nonlinear_arith) requires step == 64;
    } else if sh == 7 {
        assert(limb >> 7 == limb / 128 && limb & (((1u32 << 7) - 1) as u32) == limb % 128) by(bit_vector);
        assert(high * step == high * 128) by(nonlinear_arith) requires step == 128;
    } else if sh == 8 {
        assert(limb >> 8 == limb / 256 && limb & (((1u32 << 8) - 1) as u32) == limb % 256) by(bit_vector);
        assert(high * step == high * 256) by(nonlinear_arith) requires step == 256;
    } else {
        assert(limb >> 9 == limb / 512 && limb & (((1u32 << 9) - 1) as u32) == limb % 512) by(bit_vector);
        assert(high * step == high * 512) by(nonlinear_arith) requires step == 512;
    }
}

/// Divide a limb by 2^sh. The remainder becomes a carry in units of the next
/// limb, exactly, because 2^9 divides 10^9.
#[inline(always)]
fn halved_limb(limb: u32, sh: u32, carry: u32) -> (r: (u32, u32))
    requires limb < BASE, 1 <= sh <= 9, carry <= BASE - (BASE >> sh),
    ensures r.0 < BASE, r.1 <= BASE - (BASE >> sh),
        (BASE >> sh) * two(sh as int) == BASE,
        r.0 * BASE + r.1 == limb * (BASE >> sh) + carry * BASE,
{
    proof {
        binary_split(limb, sh);
        let (q, rest, scale, step) = (limb >> sh, limb & (((1u32 << sh) - 1) as u32),
            BASE >> sh, two(sh as int));
        assert(1 <= step <= 512) by { reveal_with_fuel(two, 10); }
        assert(q < scale) by(nonlinear_arith)
            requires limb == q * step + rest, limb < BASE, scale * step == BASE,
                rest >= 0, step >= 1;
        assert(scale * rest <= BASE - scale) by(nonlinear_arith)
            requires rest <= step - 1, scale * step == BASE, scale >= 0;
        assert(q * BASE + scale * rest == limb * scale) by(nonlinear_arith)
            requires limb == q * step + rest, scale * step == BASE;
    }
    ((limb >> sh) + carry, (BASE >> sh) * (limb & ((1u32 << sh) - 1)))
}

/// Limbs that decide `p` digits: a quotient of a significand by a power of
/// two is told from a tie by about a third as many digits as it has bits.
#[allow(clippy::manual_div_ceil)]
fn kept_limbs(p: usize) -> (r: usize)
    requires p <= 0x7fff_ffff,
    ensures r == 1 + (p + MANTISSA / 3 + 8) / 9, 9 * (r - 1) >= p + MANTISSA / 3,
{ 1 + (p + MANTISSA / 3 + 8) / 9 }

/// The limb after the radix point (from zero, negative before it) that holds
/// the first digit dropped after `places` decimals, and the unit kept in it.
fn round_place(places: i32) -> (r: (i32, u32))
    requires -5000 <= places <= 0x10_0000,
    ensures r.0 == places as int / 9, r.1 == ten(9 - places as int % 9),
        10 <= r.1 <= BASE, BASE as int % r.1 as int == 0, r.1 % 2 == 0,
{
    let q = (places + 9000) as u32;
    let unit = match q % 9 {
        0 => 1_000_000_000,
        1 => 100_000_000,
        2 => 10_000_000,
        3 => 1_000_000,
        4 => 100_000,
        5 => 10_000,
        6 => 1000,
        7 => 100,
        _ => 10,
    };
    proof { reveal_with_fuel(ten, 10); }
    ((q / 9) as i32 - 1000, unit)
}

/// The dropped part as one digit for `round_up`: 0 for nothing, 5 for a tie.
fn residue(rest: u32, unit: u32, more: bool) -> (r: u8)
    requires rest < unit, unit <= BASE, unit % 2 == 0,
    ensures r <= 6, (r == 0) == (rest == 0 && !more), (r == 5) == (2 * rest == unit && !more),
        (r > 5) == (2 * rest > unit || 2 * rest == unit && more),
{
    let half = unit / 2;
    if rest > half || rest == half && more { 6 }
    else if rest == half { 5 }
    else if rest != 0 || more { 1 }
    else { 0 }
}

/// Clear the digits below `step`, add one step if asked, and carry.
fn decimal_carry(value:u32,step:u32,up:bool)->(r:(u32,bool))
    requires value<1_000_000_000,1<=step<=1_000_000_000,1_000_000_000int%(step as int)==0,
    ensures r.0<1_000_000_000, r.0 as int%(step as int)==0,
        r.0 as int+if r.1 {1_000_000_000int} else {0int}
            ==value as int-(value as int%(step as int))+if up {step as int} else {0int},
{
    assert(value%step<=value) by { vstd::arithmetic::div_mod::lemma_mod_decreases(value as nat,step as nat); }
    let kept=value-value%step;
    proof {
        let (s,q,n)=(step as int,value as int/(step as int),1_000_000_000int/(step as int));
        assert(kept==q*s && n*s==1_000_000_000 && q>=0) by(nonlinear_arith)
            requires kept==value as int-value as int%s,q==value as int/s,s>=1,
                n==1_000_000_000int/s,1_000_000_000int%s==0,value>=0;
        assert(q+1<=n) by(nonlinear_arith) requires q*s<n*s,s>=1;
        assert((q+1)*s==q*s+s && (q+1)*s<=n*s) by(nonlinear_arith) requires q+1<=n,s>=1;
        assert((q*s)%s==0 && ((q+1)*s)%s==0) by {
            vstd::arithmetic::div_mod::lemma_mod_multiples_basic(q,s);
            vstd::arithmetic::div_mod::lemma_mod_multiples_basic(q+1,s);
        }
        assert(0int%s==0) by { vstd::arithmetic::div_mod::lemma_small_mod(0nat,step as nat); }
    }
    let next=if up {kept+step} else {kept};
    if next==1_000_000_000 {(0,true)} else {(next,false)}
}

proof fn quotient(n: int, unit: int, q: int, rest: int)
    requires n == q * unit + rest, 0 <= rest < unit,
    ensures n / unit == q, n % unit == rest,
{
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n, unit, q, rest);
}

/// The nine digits of a limb.
#[inline(never)]
fn limb_text(limb: u32) -> (r: [u8; 9])
    requires limb < BASE,
    ensures forall|i: int| 0 <= i < 9 ==> #[trigger] r[i] == 48 + limb as int / ten(8 - i) % 10,
{
    // Halves, then pairs: short chains of divisions by constants.
    let (high, low) = (limb / 10_000, limb % 10_000);
    let (top, middle) = (high / 10_000, high % 10_000);
    let (a, b, c, d) = (middle / 100, middle % 100, low / 100, low % 100);
    let text = [
        (48 + top) as u8,
        (48 + a / 10) as u8,
        (48 + a % 10) as u8,
        (48 + b / 10) as u8,
        (48 + b % 10) as u8,
        (48 + c / 10) as u8,
        (48 + c % 10) as u8,
        (48 + d / 10) as u8,
        (48 + d % 10) as u8,
    ];
    proof {
        assert(ten(0) == 1 && ten(1) == 10 && ten(2) == 100 && ten(3) == 1000 && ten(4) == 10_000
            && ten(5) == 100_000 && ten(6) == 1_000_000 && ten(7) == 10_000_000
            && ten(8) == 100_000_000) by { reveal_with_fuel(ten, 10); }
        let n = limb as int;
        let (a1, b1, c1, d1) = (a as int / 10, b as int / 10, c as int / 10, d as int / 10);
        let (a0, b0, c0, d0) = (a as int % 10, b as int % 10, c as int % 10, d as int % 10);
        let n8 = top as int;
        let n7 = 10 * n8 + a1;
        let n6 = 10 * n7 + a0;
        let n5 = 10 * n6 + b1;
        let n4 = 10 * n5 + b0;
        let n3 = 10 * n4 + c1;
        let n2 = 10 * n3 + c0;
        let n1 = 10 * n2 + d1;
        assert(n == 10 * n1 + d0);
        quotient(n, 10, n1, d0);
        quotient(n1, 10, n2, d1);
        quotient(n2, 10, n3, c0);
        quotient(n3, 10, n4, c1);
        quotient(n4, 10, n5, b0);
        quotient(n5, 10, n6, b1);
        quotient(n6, 10, n7, a0);
        quotient(n7, 10, n8, a1);
        quotient(n, 100, n2, 10 * d1 + d0);
        quotient(n, 1000, n3, n - 1000 * n3);
        quotient(n, 10_000, n4, n - 10_000 * n4);
        quotient(n, 100_000, n5, n - 100_000 * n5);
        quotient(n, 1_000_000, n6, n - 1_000_000 * n6);
        quotient(n, 10_000_000, n7, n - 10_000_000 * n7);
        quotient(n, 100_000_000, n8, n - 100_000_000 * n8);
        assert forall|i: int| 0 <= i < 9 implies
            #[trigger] text[i] == 48 + limb as int / ten(8 - i) % 10 by {
            if i == 0 {} else if i == 1 {} else if i == 2 {} else if i == 3 {} else if i == 4 {}
            else if i == 5 {} else if i == 6 {} else if i == 7 {} else { assert(i == 8); }
        }
    }
    text
}

/// Binary exponent of the last bit of a double's significand.
fn decimal_shift64(raw:u16)->(p:i32)
    requires raw<0x7ff,
    ensures -1074<=p<=971,p as int==if raw==0 {-1074} else {raw as int-1075},
{
    if raw==0 {-1074} else {raw as i32-1075}
}
#[cfg(target_arch = "x86_64")]
fn decimal_shift(raw:u16)->(p:i32)
    requires raw<0x7fff,
    ensures -16445<=p<=16320,
        p as int==if raw==0 {-16445} else {raw as int-16446},
{
    if raw==0 {-16445} else {raw as i32-16446}
}
#[cfg(target_arch = "aarch64")]
fn decimal_shift(raw:u16)->(p:i32)
    requires raw<0x7fff,
    ensures -16494<=p<=16271,
        p as int==if raw==0 {-16494} else {raw as int-16495},
{
    if raw==0 {-16494} else {raw as i32-16495}
}

fn decimal_cut(form:u8,exp:i32,p:i32)->(c:i32)
    requires -5000<=exp<=5000, 0<=p<=2_147_478_646,
    ensures c as int==if form==b'f' {p as int+exp+1} else if form==b'e' {p as int+1} else {p as int},
{
    if form==b'f' {p+exp+1} else if form==b'e' {p+1} else {p}
}

#[cfg(target_arch = "x86_64")]
fn has_seed_tail(sig:u64)->(r:bool)
    ensures r==(sig&0x7_ffff_ffff!=0),
{ sig&0x7_ffff_ffff!=0 }
// The binary128 reference splits the normalized significand after scaling by
// 2^28 as well, so the first conversion is exact for 29 leading bits only.
#[cfg(target_arch = "aarch64")]
fn has_seed_tail(sig:u128)->(r:bool)
    ensures r==(sig&0x7_ffff_ffff_ffff_ffff_ffff_ffffu128!=0),
{ sig&0x7_ffff_ffff_ffff_ffff_ffff_ffffu128!=0 }

// A right shift appends at most one limb per nine bits (or two per
// eighteen). A short left shift and the final rounding can each carry once.
#[cfg(target_arch = "aarch64")]
fn compact_binary128(raw: u16) -> (yes: bool)
    ensures yes == (16351 <= raw <= 16415),
        yes ==> {
            let shift = raw as int - 16383 - LEAD as int;
            -60 <= shift <= 4 && SEEDS + (if shift < 0 { (-shift + 8) / 9 } else { 1 }) + 1 <= COMPACT_SLOTS
        },
{
    if raw < 16351 { return false; }
    raw <= 16415
}

fn decimal_notation(form:u8,exp:i32,p:i32)->(sci:bool)
    ensures sci==(form==b'e'||form==b'g'&&(exp< -4||p<=exp)),
{ form==b'e'||form==b'g'&&(exp< -4||p<=exp) }
}

/// `limbs[a..z]` with the most significant first. The units are in the limb
/// at `r`, which may lie outside; every limb outside `a..z` is zero.
struct Decimal<'a> {
    limbs: &'a mut [u32],
    a: usize,
    z: usize,
    r: i32,
}
impl<'a> Decimal<'a> {
    /// `sig` has its leading bit on top, of binary exponent `exp`.
    fn new(limbs: &'a mut [u32], sig: Significand, exp: i32, need: Need) -> Option<Self> {
        let shift = if sig == 0 { 0 } else { exp - LEAD };
        let r = if shift < 0 {
            0
        } else {
            limbs.len().checked_sub(SEEDS)?
        };
        #[allow(clippy::unnecessary_cast)] // Binary80 is narrower.
        let (first, mut fraction) = seed_split((sig as u128) << (128 - Significand::BITS) >> 15);
        *limbs.get_mut(r)? = first;
        let mut z = r + 1;
        while fraction != 0 {
            let limb;
            (limb, fraction) = seed_limb(fraction);
            *limbs.get_mut(z)? = limb;
            z += 1;
        }
        let mut d = Self {
            limbs,
            a: r,
            z,
            r: r as i32,
        };
        if shift < 0 {
            d.halve(shift.unsigned_abs(), need)?;
        } else {
            d.double(shift.unsigned_abs())?;
        }
        Some(d)
    }
    fn double(&mut self, mut shift: u32) -> Option<()> {
        while shift != 0 {
            let step = shift.min(29);
            let mut carry = 0;
            for limb in self.limbs.get_mut(self.a..self.z)?.iter_mut().rev() {
                (*limb, carry) = shifted_limb(*limb, 1 << step, carry);
            }
            if carry != 0 {
                self.a = self.a.checked_sub(1)?;
                *self.limbs.get_mut(self.a)? = carry;
            }
            self.trim();
            shift -= step;
        }
        Some(())
    }
    fn halve(&mut self, mut shift: u32, need: Need) -> Option<()> {
        // An empty range stays empty: everything is beyond the precision.
        while shift != 0 && self.a < self.z {
            // Two divisions in one pass save half of the loads and stores.
            let twice = shift >= 18;
            let step = shift.min(9);
            let (mut carry, mut second) = (0, 0);
            let used = self.limbs.get_mut(self.a..self.z)?;
            if twice {
                let (pairs, last) = used.as_chunks_mut();
                for [high, low] in pairs {
                    let (first, next);
                    (first, carry) = halved_limb(*high, 9, carry);
                    (next, carry) = halved_limb(*low, 9, carry);
                    (*high, second) = halved_limb(first, 9, second);
                    (*low, second) = halved_limb(next, 9, second);
                }
                for limb in last {
                    let half;
                    (half, carry) = halved_limb(*limb, 9, carry);
                    (*limb, second) = halved_limb(half, 9, second);
                }
                // What the first division left goes through the second, too.
                let half;
                (half, second) = halved_limb(carry, 9, second);
                self.push(half, second)?;
                shift -= 18;
            } else {
                // Pairs keep the compiler from using vectors, whose loads wait
                // for the stores of the pass before and take four times as long.
                let (pairs, last) = used.as_chunks_mut();
                for [high, low] in pairs {
                    (*high, carry) = halved_limb(*high, step, carry);
                    (*low, carry) = halved_limb(*low, step, carry);
                }
                for limb in last {
                    (*limb, carry) = halved_limb(*limb, step, carry);
                }
                self.push(carry, 0)?;
                shift -= step;
            }
            if *self.limbs.get(self.a)? == 0 {
                self.a += 1;
            }
            let from = if need.fixed { self.r } else { self.a as i32 };
            self.z = self.z.min((from + need.limbs as i32) as usize);
        }
        Some(())
    }
    /// Append two limbs without the zeros at the end.
    #[inline(always)]
    fn push(&mut self, first: u32, second: u32) -> Option<()> {
        let count = if second != 0 {
            2
        } else {
            usize::from(first != 0)
        };
        if count > self.limbs.len() - self.z {
            self.compact()?;
        }
        if count != 0 {
            *self.limbs.get_mut(self.z)? = first;
        }
        if count == 2 {
            *self.limbs.get_mut(self.z + 1)? = second;
        }
        self.z += count;
        Some(())
    }
    #[cold]
    fn compact(&mut self) -> Option<()> {
        for to in 0..self.z - self.a {
            *self.limbs.get_mut(to)? = *self.limbs.get(self.a + to)?;
        }
        self.r -= self.a as i32;
        self.z -= self.a;
        self.a = 0;
        Some(())
    }
    fn trim(&mut self) {
        while self.z > self.a && self.limbs.get(self.z - 1) == Some(&0) {
            self.z -= 1;
        }
    }
    fn limb(&self, at: i32) -> u32 {
        if at < self.a as i32 || at >= self.z as i32 {
            return 0;
        }
        self.limbs.get(at as usize).copied().unwrap_or(0)
    }
    /// Decimal exponent of the leading digit.
    fn exponent(&self) -> i32 {
        let lead = self.limb(self.a as i32).checked_ilog10().unwrap_or(0);
        9 * (self.r - self.a as i32) + lead as i32
    }
    /// Round to `places` decimals, which may be negative. True if inexact.
    fn round(&mut self, places: i32, negative: bool) -> Option<bool> {
        if places >= 9 * (self.z as i32 - self.r - 1) {
            return Some(false);
        }
        let (offset, unit) = round_place(places);
        let mut at = self.r + 1 + offset;
        let limb = self.limb(at);
        let first = residue(limb % unit, unit, at + 1 != self.z as i32);
        if first == 0 {
            return Some(false);
        }
        let odd = (limb / unit) & 1 != 0 || unit == BASE && self.limb(at - 1) & 1 != 0;
        let up = round_up(rounding(), negative, first, false, odd);
        let (kept, mut carry) = decimal_carry(limb, unit, up);
        let index = usize::try_from(at).ok()?;
        self.a = self.a.min(index);
        self.z = index + 1;
        *self.limbs.get_mut(index)? = kept;
        while carry {
            at -= 1;
            let next;
            (next, carry) = decimal_carry(self.limb(at), 1, true);
            let index = usize::try_from(at).ok()?;
            self.a = self.a.min(index);
            *self.limbs.get_mut(index)? = next;
        }
        Some(true)
    }
    /// Decimals up to the last nonzero digit, negative if it is before the
    /// units, zero for a zero.
    fn decimals(&self) -> i32 {
        let mut last = self.limb(self.z as i32 - 1);
        if last == 0 {
            return 0;
        }
        let mut places = 9 * (self.z as i32 - self.r - 1);
        while last.is_multiple_of(10) {
            last /= 10;
            places -= 1;
        }
        places
    }
    /// Write `n` digits from position `at` relative to the radix point.
    fn emit(&self, out: &mut Out<'_>, at: i32, mut n: usize) -> Result<(), i32> {
        let mut limb = self.r + 1 + at.div_euclid(9);
        let mut skip = at.rem_euclid(9) as usize;
        while n != 0 && limb < self.z as i32 {
            let mut text = [0; 72];
            let (groups, _) = text.as_chunks_mut::<9>();
            let count = (skip + n).div_ceil(9).min((self.z as i32 - limb) as usize);
            for group in groups.iter_mut().take(count) {
                *group = limb_text(self.limb(limb));
                limb += 1;
            }
            let part = text.get(skip..count.min(8) * 9).ok_or(EOVERFLOW)?;
            let part = part.get(..n).unwrap_or(part);
            out.bytes(part)?;
            n -= part.len();
            skip = 0;
        }
        out.repeat(b'0', n)
    }
}

/// Limbs to keep, counted from the units or from the leading limb.
struct Need {
    limbs: usize,
    fixed: bool,
}

// Each workspace belongs to its own stack frame.
#[inline(never)]
pub(super) fn decimal64(sp: &Spec, out: &mut Out<'_>, bits: u64) -> Result<(), i32> {
    let raw = (bits >> 52) as u16 & 0x7ff;
    let fraction = bits & ((1 << 52) - 1);
    let sig = fraction | u64::from(raw != 0) << 52;
    let value = (sig as Significand, decimal_shift64(raw), raw == 0);
    decimal(sp, out, bits >> 63 != 0, value, &mut [0; SLOTS64])
}
#[inline(never)]
pub(super) fn decimal80(
    sp: &Spec,
    out: &mut Out<'_>,
    sig: Significand,
    se: u16,
) -> Result<(), i32> {
    let raw = se & 0x7fff;
    let value = (sig, decimal_shift(raw), raw == 0);
    #[cfg(target_arch = "aarch64")]
    {
        if compact_binary128(raw) {
            return decimal(sp, out, se >> 15 != 0, value, &mut [0; COMPACT_SLOTS]);
        }
        decimal128_full(sp, out, se >> 15 != 0, value)
    }
    #[cfg(target_arch = "x86_64")]
    decimal(sp, out, se >> 15 != 0, value, &mut [0; SLOTS])
}

#[cfg(target_arch = "aarch64")]
#[inline(never)]
fn decimal128_full(
    sp: &Spec,
    out: &mut Out<'_>,
    negative: bool,
    value: (Significand, i32, bool),
) -> Result<(), i32> {
    decimal(sp, out, negative, value, &mut [0; SLOTS])
}

/// Print a finite value: a significand, the exponent of its last bit, and
/// whether its format has no smaller exponent.
#[inline(never)]
fn decimal(
    sp: &Spec,
    out: &mut Out<'_>,
    negative: bool,
    (sig, shift, lowest): (Significand, i32, bool),
    limbs: &mut [u32],
) -> Result<(), i32> {
    let form = sp.conv.to_ascii_lowercase();
    let alt = sp.flags & ALT != 0;
    let mut p = sp.prec.unwrap_or(6).min(i32::MAX as usize);
    if form == b'g' {
        p = p.max(1);
    }
    let sig_nonzero = sig != 0;
    let exp = shift + Significand::BITS as i32 - 1 - sig.leading_zeros() as i32;
    let sig = sig.checked_shl(sig.leading_zeros()).unwrap_or(0);
    let need = Need {
        limbs: kept_limbs(p),
        fixed: form == b'f',
    };
    let mut d = Decimal::new(limbs, sig, exp, need).ok_or(EOVERFLOW)?;
    let top = d.exponent();
    // No value has this many digits, so more precision rounds the same way.
    // Only a fixed notation, where it cancels out, can see a lower exponent.
    let lead = top.max(-5000);
    let cut = decimal_cut(form, lead, p.min(1 << 19) as i32);
    let inexact = d.round(cut - lead - 1, negative).ok_or(EOVERFLOW)?;
    d.trim();
    raise_hex_flags_masked(lowest && sig_nonzero, inexact || has_seed_tail(sig));
    let exp = d.exponent();
    let sci = decimal_notation(form, exp, p as i32);
    let mut decimals = p;
    if form == b'g' {
        // Position of the first decimal among the significant digits.
        let whole = if sci { 1 } else { exp + 1 };
        decimals = (p as i64 - i64::from(whole)) as usize;
        if !alt {
            let live = d.decimals() + if sci { exp } else { 0 };
            decimals = decimals.min(live.max(0) as usize);
        }
    }
    let whole = if sci { 1 } else { (exp + 1).max(1) as usize };
    let point = alt || decimals != 0;
    let sign: &[u8] = if negative {
        b"-".as_slice()
    } else if sp.flags & PLUS != 0 {
        b"+"
    } else if sp.flags & SPACE != 0 {
        b" "
    } else {
        b""
    };
    let mut tail = [0u8; 6];
    let mut tail_at = tail.len();
    if sci {
        let mut e = exp.unsigned_abs();
        while e > 0 || tail_at > 4 {
            tail_at -= 1;
            *tail.get_mut(tail_at).ok_or(EOVERFLOW)? = b'0' + (e % 10) as u8;
            e /= 10;
        }
        tail_at -= 1;
        *tail.get_mut(tail_at).ok_or(EOVERFLOW)? = if exp < 0 { b'-' } else { b'+' };
        tail_at -= 1;
        *tail.get_mut(tail_at).ok_or(EOVERFLOW)? = if sp.conv.is_ascii_uppercase() {
            b'E'
        } else {
            b'e'
        };
    }
    let len = whole + decimals + usize::from(point) + tail.len() - tail_at + sign.len();
    let pad = sp.width.saturating_sub(len);
    let long = out.begin(pad + len)?;
    let zero = sp.flags & (ZERO | LEFT) == ZERO;
    if !zero && sp.flags & LEFT == 0 {
        out.repeat(b' ', pad)?;
    }
    out.bytes(sign)?;
    if zero {
        out.repeat(b'0', pad)?;
    }
    // Position of the first fractional digit relative to the original radix point.
    let first = if sci { -exp } else { 0 };
    if out.is_stream() {
        let shape = super::fragments::Shape {
            whole,
            point,
            decimals,
            live: (d.decimals() - first).max(0) as usize,
            top,
            exponent: sci.then_some(exp),
        };
        let mut at = first - whole as i32;
        super::fragments::decimal(out, &shape, |out, n| {
            // Each stream piece lies in one limb, even across a scientific radix point.
            let skip = at.rem_euclid(9) as usize;
            let text = limb_text(d.limb(d.r + 1 + at.div_euclid(9)));
            at += n as i32;
            out.bytes(text.get(skip..skip + n).ok_or(EOVERFLOW)?)
        })?;
    } else {
        d.emit(out, first - whole as i32, whole)?;
        if point {
            out.bytes(b".")?;
        }
        d.emit(out, first, decimals)?;
    }
    out.bytes(tail.get(tail_at..).ok_or(EOVERFLOW)?)?;
    if sp.flags & LEFT != 0 {
        out.repeat(b' ', pad)?;
    }
    if long { Err(EOVERFLOW) } else { Ok(()) }
}
