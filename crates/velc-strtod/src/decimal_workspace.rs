//! One workspace; source coefficient remains in the caller's byte slice.
use super::Units;
use vstd::prelude::*;
const BASE: u128 = 1_000_000_000;
const CELLS: usize = 2054;
const P10: [u64; 9] = [
    1, 10, 100, 1000, 10000, 100000, 1000000, 10000000, 100000000,
];

verus! {
#[inline(always)]
fn cell_product(word:u32,factor:u32,carry:u32)->(r:(u32,u32))
    requires word<1_000_000_000,0<factor<1_000_000_000,carry<factor
    ensures r.0<1_000_000_000,r.1<factor,
       r.1 as int*1_000_000_000+r.0==word as int*factor+carry
{
    assert((word as int)*(factor as int)<=(999999999int)*(factor as int)) by(nonlinear_arith)
        requires word<=999999999,factor>=0;
    let t=(word as u64)*(factor as u64)+carry as u64;
    ((t%1_000_000_000) as u32,(t/1_000_000_000) as u32)
}
// The value is in [q, q+1), strictly above q iff above is set.
#[inline(always)]
fn floor_order(q:u128,above:bool,cut:u128)->(r:i32)
    ensures -1<=r<=1,
        r<0 <==> q as int+1<=cut,
        r==0 <==> q==cut && !above,
        r>0 <==> cut<q || (cut==q && above),
{
    if q<cut {-1} else if q==cut && !above {0} else {1}
}

#[inline(always)]
fn midpoint(low:u128,high:u128)->(r:u128)
    requires low+2<=high
    ensures low<r<high, r==low+(high-low)/2
{low+(high-low)/2}

#[inline(always)]
pub(super) fn origin(dpos:i64)->(k:i32)
   requires -16573<=dpos<=4934
   ensures -55200<=k<=16400,k as int+65==(dpos as int-1)*3321928094 / 1000000000
{
    let t=(dpos-1)*3321928094;
    (if t<0 {-((-t+999999999)/1000000000)}else{t/1000000000} -65) as i32
}
}

pub(super) struct Power {
    digits: [u32; CELLS],
    len: usize,
    exp: i32,
    omitted: i32,
    err: u128,
}

impl Power {
    pub(super) const fn new() -> Self {
        Self {
            digits: [0; CELLS],
            len: 0,
            exp: 0,
            omitted: 0,
            err: 0,
        }
    }

    fn word(&self, i: usize) -> u32 {
        self.digits.get(i).copied().unwrap_or(0)
    }
    fn write(&mut self, i: usize, v: u32) {
        if let Some(x) = self.digits.get_mut(i) {
            *x = v;
        }
    }
    #[inline(never)]
    fn multiply(&mut self, m: u32) {
        let mut carry = 0u32;
        for i in 0..self.len {
            let (v, c) = cell_product(self.word(i), m, carry);
            self.write(i, v);
            carry = c;
        }
        self.err = self.err.saturating_mul(u128::from(m));
        if carry != 0 {
            if self.len < CELLS {
                self.write(self.len, carry);
                self.len += 1;
            } else {
                // Insert the high carry and collect the discarded low cell in one pass.
                for word in self.digits.iter_mut().rev() {
                    core::mem::swap(word, &mut carry);
                }
                self.err = self.err.saturating_add(u128::from(carry) + BASE - 1) / BASE;
                self.omitted += 9;
            }
        }
    }
    pub(super) fn generate(&mut self, k: i32) {
        self.write(0, 1);
        self.len = 1;
        let (factor, n) = if k < 0 { (5, -k) } else { (2, k) };
        self.exp = k.min(0);
        let chunk = if factor == 5 { 12 } else { 29 };
        let multiplier = if factor == 5 { 244140625 } else { 536870912 };
        for _ in 0..n / chunk {
            self.multiply(multiplier);
        }
        for _ in 0..n % chunk {
            self.multiply(factor);
        }
    }
    // The exact threshold is between these two coefficients, after
    // replacing dropped base cells. In the representable IEC range no
    // cells of the corresponding dyadic thresholds need be dropped.
    #[cold]
    fn one_cmp(
        &self,
        src: &Source<'_, impl Units + ?Sized>,
        q: u128,
        plus: u32,
        upper: bool,
    ) -> i32 {
        let drift = src.scale.min(self.exp + self.omitted);
        let tx = src.scale - drift;
        let ty = self.exp + self.omitted - drift;
        let aoff = (tx / 9) as usize;
        let boff = (ty / 9) as usize;
        let tenx = P10.get((tx % 9) as usize).copied().unwrap_or(1);
        let teny = P10.get((ty % 9) as usize).copied().unwrap_or(1);
        let mut xcarry = plus as u64;
        let mut ycarry = if upper { self.err.saturating_mul(q) } else { 0 };
        let mut xs = 0u64;
        let mut ys = 0u64;
        let mut c = 0i32;
        let limit = (aoff + src.count.div_ceil(9)).max(boff + self.len) + 6;
        let s = src.raw;
        let mut ptr = s.len_units();
        for i in 0..limit {
            let mut a = 0u64;
            if i >= aoff {
                let mut radix = 1;
                while ptr != 0 && radix < BASE as u64 {
                    ptr -= 1;
                    let byte = s.get_byte(ptr);
                    if byte != b'.' {
                        a += u64::from(byte - b'0') * radix;
                        radix *= 10;
                    }
                }
                a += xcarry;
                xcarry = a / (BASE as u64);
                a = a % (BASE as u64) * tenx + xs;
                xs = a / (BASE as u64);
                a %= BASE as u64;
            }
            let mut b = 0u64;
            if i >= boff {
                let j = i - boff;
                let limb = if j < self.len { self.word(j) } else { 0 };
                let t = u128::from(limb) * q + ycarry;
                ycarry = t / BASE;
                b = (t % BASE) as u64 * teny + ys;
                ys = b / (BASE as u64);
                b %= BASE as u64;
            }
            if a != b {
                c = if a < b { -1 } else { 1 };
            }
        }
        c
    }

    #[inline(never)]
    pub(super) fn cmp(&self, src: &Source<'_, impl Units + ?Sized>, q: u128, plus: u32) -> i32 {
        let lower = self.one_cmp(src, q, plus, false);
        if self.err == 0 || lower <= 0 {
            return lower;
        }
        let upper = self.one_cmp(src, q, plus, true);
        if upper >= 0 { upper } else { 0 }
    }
    // The estimate is only a performance hint. Both ends are checked
    // against the full digit streams before the bounds are used.
    fn estimate(&self, src: &Source<'_, impl Units + ?Sized>) -> Option<u128> {
        // Keep 26 digits of the power and enough input for two base-10^10 divisions.
        let mut p = 0u128;
        let start = self.len.saturating_sub(4);
        for j in (start..self.len).rev() {
            p = p * BASE + u128::from(self.word(j));
        }
        if p == 0 {
            return None;
        }
        let mut exp = self.exp + self.omitted + 9 * (start as i32);
        while p >= 10u128.pow(26) {
            p /= 10;
            exp += 1;
        }
        while p < 10u128.pow(25) {
            p *= 10;
            exp -= 1;
        }
        let mut digits = src.scale + src.count as i32 - exp - 10;
        if !(1..=36).contains(&digits) {
            return None;
        }
        let mut a = 0u128;
        for i in 0..src.raw.len_units() {
            let ch = src.raw.get_byte(i);
            if ch != b'.' {
                a = 10 * a + u128::from(ch - b'0');
                digits -= 1;
                if digits == 0 {
                    break;
                }
            }
        }
        for _ in 0..digits {
            a *= 10;
        }
        // p >> 23 fits one word and exceeds 10^18. Each quotient is below
        // 10^11, so dividing the shifted operands overestimates by at most one.
        let divisor = core::num::NonZeroU64::new((p >> 23) as u64)?;
        let mut q = 0;
        for _ in 0..2 {
            let mut part = div_word(a >> 23, divisor);
            if part * p > a {
                part -= 1;
            }
            q = q * 10_000_000_000 + part;
            a = (a - part * p) * 10_000_000_000;
        }
        Some(q)
    }
    pub(super) fn quotient(
        &self,
        src: &Source<'_, impl Units + ?Sized>,
        plus: u32,
    ) -> (u128, bool) {
        let (mut lo, mut hi) = (0, 1u128 << 72);
        let mut above = true; // The source is nonzero.
        let mut guess = self.estimate(src).unwrap_or(0);
        let mut probes = 3;
        while hi - lo > 1 {
            // Try the estimate and its neighbors first. Only a full comparison
            // moves either bound, including on the way back to bisection.
            let q = if probes != 0 && lo < guess && guess < hi {
                probes -= 1;
                guess
            } else {
                probes = 0;
                midpoint(lo, hi)
            };
            let order = self.cmp(src, q, plus);
            if order >= 0 {
                lo = q;
                above = order != 0;
                guess = q + 1;
            } else {
                hi = q;
                guess = q - 1;
            }
        }
        (lo, above)
    }

    // With an exact power, comparisons at integer cuts follow from the floor
    // and its remainder. Omitted cells still need the original interval test.
    pub(super) fn compare_cut(
        &self,
        src: &Source<'_, impl Units + ?Sized>,
        plus: u32,
        floor: (u128, bool),
        cut: u128,
    ) -> i32 {
        if self.err != 0 {
            return self.cmp(src, cut, plus);
        }
        floor_order(floor.0, floor.1, cut)
    }
}
#[cfg(target_arch = "x86_64")]
pub(crate) fn div_word(n: u128, divisor: core::num::NonZeroU64) -> u128 {
    let d = divisor.get();
    let high = (n >> 64) as u64;
    let q_hi = high / d;
    let r = high % d;
    let mut low = n as u64;
    // The prior unsigned remainder is strictly < d, so div cannot
    // overflow its quotient or divide by zero.
    unsafe {
        core::arch::asm!("div {divisor}",divisor=in(reg)d,
            inout("rax")low,inout("rdx")r=>_,options(nomem,nostack));
    }
    (u128::from(q_hi) << 64) | u128::from(low)
}
/// AArch64 has no 128-by-64 division instruction. Schoolbook division in base
/// 2^32 with a normalized divisor needs at most two corrections per digit.
#[cfg(target_arch = "aarch64")]
fn div_word(n: u128, divisor: core::num::NonZeroU64) -> u128 {
    let d = divisor.get();
    let high = (n >> 64) as u64;
    let q_hi = high / d;
    let rest = high % d;
    if rest == 0 {
        return (u128::from(q_hi) << 64) | u128::from(n as u64 / d);
    }
    let shift = d.leading_zeros();
    let d = d << shift;
    let (d1, d0) = (d >> 32, d & 0xffff_ffff);
    let whole = ((u128::from(rest) << 64) | u128::from(n as u64)) << shift;
    let step = |top: u64, digit: u64| {
        let mut q = top / d1;
        let mut r = top % d1;
        while q >> 32 != 0 || q * d0 > ((r << 32) | digit) {
            q -= 1;
            r += d1;
            if r >> 32 != 0 {
                break;
            }
        }
        let next = (top << 32)
            .wrapping_add(digit)
            .wrapping_sub(q.wrapping_mul(d));
        (q, next)
    };
    let low = whole as u64;
    let (q1, r1) = step((whole >> 64) as u64, low >> 32);
    let (q0, _) = step(r1, low & 0xffff_ffff);
    (u128::from(q_hi) << 64) | u128::from((q1 << 32) | q0)
}

pub(super) struct Source<'a, S: Units + ?Sized> {
    pub raw: &'a S,
    pub scale: i32,
    pub count: usize,
}
