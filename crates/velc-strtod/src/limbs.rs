//! Long decimal significands on limbs of nine digits, as musl 1.2.6
//! src/internal/floatscan.c keeps them. The ring is filled first and then
//! scaled in place, so that no other copy of the digits is needed.
//!
//! Copyright (c) 2005-2020 Rich Felker, et al. MIT license; see
//! crates/velc-quad/LICENSE-MUSL.
pub(super) const LIMBS: usize = 2048;
pub(super) const MASK: usize = LIMBS - 1;
const BILLION: u32 = 1_000_000_000;
const P10S: [u32; 8] = [
    10,
    100,
    1000,
    10000,
    100_000,
    1_000_000,
    10_000_000,
    100_000_000,
];

/// Digits in the ring, from the first one that is not zero.
pub(super) struct Ring<'a> {
    pub(super) x: &'a mut [u32; LIMBS],
    /// Full limbs, and digits in the one after them.
    limbs: usize,
    digits: u32,
}
/// The ring from `first` to `end` holds a number whose radix point is after
/// `D` limbs, times 2^exponent.
pub(super) struct Scaled {
    pub(super) first: usize,
    pub(super) end: usize,
    pub(super) exponent: i32,
}
impl<'a> Ring<'a> {
    /// `x` is zero, or the caller filled it by the rule of `push`.
    pub(super) fn new(x: &'a mut [u32; LIMBS], limbs: usize, digits: u32) -> Self {
        Self { x, limbs, digits }
    }
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub(super) fn push(&mut self, d: u32) {
        if self.limbs < LIMBS - 3 {
            let limb = &mut self.x[self.limbs & MASK];
            *limb = *limb * 10 + d;
            self.digits += 1;
            if self.digits == 9 {
                self.limbs += 1;
                self.digits = 0;
            }
        } else if d != 0 {
            self.x[LIMBS - 4] |= 1;
        }
    }

    /// Scale until the integer part is as large as possible, but not more than
    /// `top`. `point` counts the digits in front of the radix point.
    #[inline(always)]
    pub(super) fn scale<const D: usize>(&mut self, point: i32, top: &[u32; D]) -> Scaled {
        let x = &mut *self.x;
        let (mut z, mut j) = (self.limbs, self.digits);
        // Align the incomplete final base 10^9 digit.
        if j != 0 {
            while j < 9 {
                x[z & MASK] = x[z & MASK].wrapping_mul(10);
                j += 1;
            }
            z += 1;
        }
        let mut a = 0usize;
        let mut e2 = 0i32;
        let mut rp = point;

        while x[z.wrapping_sub(1) & MASK] == 0 {
            z -= 1;
        }

        // Align the radix point to a base 10^9 digit boundary.
        if rp % 9 != 0 {
            let rpm9 = if rp >= 0 { rp % 9 } else { rp % 9 + 9 };
            let p10 = P10S.get((8 - rpm9) as usize).copied().unwrap_or(10);
            let p10 = core::num::NonZeroU32::new(p10).unwrap_or(core::num::NonZeroU32::MIN);
            let scale = BILLION / p10;
            let mut carry = 0;
            let mut k = a;
            while k != z {
                let digit = x[k & MASK];
                let rest = digit % p10;
                x[k & MASK] = digit / p10 + carry;
                carry = scale * rest;
                if k == a && x[k & MASK] == 0 {
                    a = (a + 1) & MASK;
                    rp -= 9;
                }
                k += 1;
            }
            if carry != 0 {
                x[z & MASK] = carry;
                z += 1;
            }
            rp += 9 - rpm9;
        }

        // Upscale until the wanted bits are left of the radix point.
        let target = 9 * D as i32;
        while rp < target || rp == target && x[a & MASK] < top[0] {
            let mut carry = 0u32;
            e2 -= 29;
            let mut k = z.wrapping_sub(1) & MASK;
            loop {
                let tmp = (u64::from(x[k & MASK]) << 29) + u64::from(carry);
                if tmp > u64::from(BILLION) {
                    carry = (tmp / u64::from(BILLION)) as u32;
                    x[k & MASK] = (tmp % u64::from(BILLION)) as u32;
                } else {
                    carry = 0;
                    x[k & MASK] = tmp as u32;
                }
                if k == z.wrapping_sub(1) & MASK && k != a && x[k & MASK] == 0 {
                    z = k;
                }
                if k == a {
                    break;
                }
                k = k.wrapping_sub(1) & MASK;
            }
            if carry != 0 {
                rp += 9;
                a = a.wrapping_sub(1) & MASK;
                if a == z {
                    z = z.wrapping_sub(1) & MASK;
                    x[z.wrapping_sub(1) & MASK] |= x[z & MASK];
                }
                x[a & MASK] = carry;
            }
        }

        // Downscale until exactly that many bits are left of the radix point.
        loop {
            let mut carry = 0u32;
            let mut i = 0;
            while i < D {
                let k = (a + i) & MASK;
                if k == z || x[k] < top[i] {
                    i = D;
                    break;
                }
                if x[k] > top[i] {
                    break;
                }
                i += 1;
            }
            if i == D && rp == target {
                break;
            }
            let sh = if rp > 9 + target { 9 } else { 1 };
            e2 += sh;
            let mut k = a;
            while k != z {
                let digit = x[k & MASK];
                let rest = digit & ((1 << sh) - 1);
                x[k & MASK] = (digit >> sh) + carry;
                carry = (BILLION >> sh) * rest;
                if k == a && x[k & MASK] == 0 {
                    a = (a + 1) & MASK;
                    rp -= 9;
                }
                k = (k + 1) & MASK;
            }
            if carry != 0 {
                if (z + 1) & MASK != a {
                    x[z & MASK] = carry;
                    z = (z + 1) & MASK;
                } else {
                    x[z.wrapping_sub(1) & MASK] |= 1;
                }
            }
        }
        Scaled {
            first: a,
            end: z,
            exponent: e2,
        }
    }
}
/// What follows the integer part in quarters of its unit, where one also
/// stands for less than a half and three for more.
pub(super) fn rest<const D: usize>(x: &[u32; LIMBS], s: &Scaled) -> u32 {
    let tail = (s.first + D) & MASK;
    if tail == s.end {
        return 0;
    }
    let t = x[tail];
    let last = (s.first + D + 1) & MASK == s.end;
    match t.cmp(&500_000_000) {
        core::cmp::Ordering::Less => u32::from(t != 0 || !last),
        core::cmp::Ordering::Greater => 3,
        core::cmp::Ordering::Equal => {
            if last {
                2
            } else {
                3
            }
        }
    }
}
