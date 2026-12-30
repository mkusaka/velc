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
                for _ in 0..9 {
                    let mut byte = b'0';
                    while ptr != 0 {
                        ptr -= 1;
                        let ch = s.get_byte(ptr);
                        if ch != b'.' {
                            byte = ch;
                            break;
                        }
                    }
                    a += u64::from(byte - b'0') * radix;
                    radix *= 10;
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
        let mut input = 0u64;
        let mut seen = 0;
        for i in 0..src.raw.len_units() {
            let ch = src.raw.get_byte(i);
            if ch == b'.' {
                continue;
            }
            input = 10 * input + u64::from(ch - b'0');
            seen += 1;
            if seen == 17 {
                break;
            }
        }
        let mut p = 0u128;
        let start = self.len.saturating_sub(3);
        for j in (start..self.len).rev() {
            p = p * BASE + u128::from(self.word(j));
        }
        let mut exp = self.exp + self.omitted + 9 * (start as i32);
        while p >= 100_000_000_000_000_000 {
            p /= 10;
            exp += 1;
        }
        let mut a = u128::from(input);
        let mut b = p as u64;
        let delta = src.scale + (src.count - seen) as i32 - exp;
        if b == 0 || !(-19..=38).contains(&delta) {
            return None;
        }
        if delta > 0 {
            for _ in 0..delta {
                a = a.checked_mul(10)?;
            }
        } else {
            for _ in 0..-delta {
                b = b.checked_mul(10)?;
            }
        }
        Some(div_word(a, core::num::NonZeroU64::new(b)?))
    }
    pub(super) fn quotient(&self, src: &Source<'_, impl Units + ?Sized>, plus: u32) -> u128 {
        if let Some(approx) = self.estimate(src) {
            let mut lo = approx.saturating_sub(1 << 21);
            let mut hi = approx.saturating_add(1 << 21);
            if hi < 1 << 72 && self.cmp(src, lo, plus) >= 0 && self.cmp(src, hi, plus) < 0 {
                while hi - lo > 1 {
                    let q = midpoint(lo, hi);
                    if self.cmp(src, q, plus) >= 0 {
                        lo = q;
                    } else {
                        hi = q;
                    }
                }
                return lo;
            }
        }
        let mut q = 0u128;
        for j in (0..72).rev() {
            let bit = 1u128 << j;
            if self.cmp(src, q | bit, plus) >= 0 {
                q |= bit;
            }
        }
        q
    }
}
#[cfg(target_arch = "x86_64")]
fn div_word(n: u128, divisor: core::num::NonZeroU64) -> u128 {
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
