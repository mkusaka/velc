//! Reduction of a long double argument modulo pi/2.
//!
//! Origin: FreeBSD /usr/src/lib/msun/ld80/e_rem_pio2.c and
//! /usr/src/lib/msun/src/k_rem_pio2.c, through musl 1.2.6 `__rem_pio2l.c` and
//! `__rem_pio2_large.c`.
//!
//! Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//! Copyright (c) 2008 Steven G. Kargl, David Schultz, Bruce D. Evans.
//!
//! Developed at SunSoft, a Sun Microsystems, Inc. business.
//! Permission to use, copy, modify, and distribute this software is freely
//! granted, provided that this notice is preserved.
//!
//! Optimized by Bruce D. Evans.
use super::soft::Q;
use super::tables::*;

/// Quadrant and the remainder as an unevaluated sum.
pub fn rem_pio2(x: Q) -> (i32, Q, Q) {
    const TOINT: Q = Q(Q::pow2(112).0 | 1 << 111);
    let ex = x.exp();
    // |x| ~< 2^45 * pi/2
    if (x.0 << 1 >> 97) < (((0x3fff + 45) << 16 | 0x921f) as u128) {
        let mut quotient = x * REM_INVPIO2 + TOINT - TOINT;
        let mut n = quotient.to_i64() as i32 & 0x7fff_ffff;
        let mut r = x - quotient * REM_PIO2_1;
        let mut w = quotient * REM_PIO2_1T;
        // Matters with directed rounding.
        let step = if r - w < -REM_PIO4 {
            -1
        } else if r - w > REM_PIO4 {
            1
        } else {
            0
        };
        if step != 0 {
            n += step;
            quotient = if step < 0 {
                quotient - Q::ONE
            } else {
                quotient + Q::ONE
            };
            r = x - quotient * REM_PIO2_1;
            w = quotient * REM_PIO2_1T;
        }
        let mut y = r - w;
        if ex - y.exp() > 51 {
            let mut t = r;
            w = quotient * REM_PIO2_2;
            r = t - w;
            w = quotient * REM_PIO2_2T - ((t - r) - w);
            y = r - w;
            if ex - y.exp() > 119 {
                t = r;
                w = quotient * REM_PIO2_3;
                r = t - w;
                w = quotient * REM_PIO2_3T - ((t - r) - w);
                y = r - w;
            }
        }
        return (n, y, (r - y) - w);
    }
    if ex == 0x7fff {
        let y = x - x;
        return (0, y, y);
    }
    // |x| scaled into five 24-bit digits.
    let mut z = x.with_se(0x3fff + 23);
    let mut digits = [0.0f64; 8];
    for digit in digits.iter_mut().take(4) {
        *digit = f64::from(z.to_i32());
        z = (z - Q::from_f64(*digit)) * Q::pow2(24);
    }
    digits[4] = z.to_f64();
    let mut last = 4usize;
    while last > 0 && at(&digits, last) == 0.0 {
        last -= 1;
    }
    let (n, parts) = large(&digits, last, ex - 0x3fff - 23);
    let mut w = Q::from_f64(parts[1]);
    w = w + Q::from_f64(parts[2]);
    let first = Q::from_f64(parts[0]);
    let r = first + w;
    w = w - (r - first);
    if x.sign() { (-n, -r, -w) } else { (n, r, w) }
}

/// Element access; every index below stays inside the 32-entry arrays.
#[inline(always)]
fn at<T: Copy, const N: usize>(a: &[T; N], i: usize) -> T {
    const { assert!(N.is_power_of_two()) };
    a[i & (N - 1)]
}
#[inline(always)]
fn put<T, const N: usize>(a: &mut [T; N], i: usize, v: T) {
    const { assert!(N.is_power_of_two()) };
    a[i & (N - 1)] = v;
}
fn floor(x: f64) -> f64 {
    let r: f64;
    // SAFETY: a register-only rounding instruction.
    unsafe {
        core::arch::asm!("frintm {r:d}, {x:d}", r = lateout(vreg) r, x = in(vreg) x,
            options(nomem, nostack, preserves_flags));
    }
    r
}
/// Exact power of two in the normal range.
fn pow2(n: i32) -> f64 {
    f64::from_bits(((1023 + n) as u64) << 52)
}
const DOWN24: f64 = f64::from_bits((1023 - 24) << 52);
const UP24: f64 = f64::from_bits((1023 + 24) << 52);

/// `__rem_pio2_large` with precision 3: `x[0..=jx] * 2^e0` modulo pi/2.
fn large(x: &[f64; 8], jx: usize, e0: i32) -> (i32, [f64; 3]) {
    const JK: usize = 6;
    let jv = ((e0 - 3) / 24).max(0) as usize;
    let mut q0 = e0 - 24 * (jv as i32 + 1);
    let ipio2 = |i: usize| f64::from(IPIO2.get(i).copied().unwrap_or(0));

    let mut f = [0.0f64; 32];
    for i in 0..=(jx + JK) {
        if jv + i >= jx {
            put(&mut f, i, ipio2(jv + i - jx));
        }
    }
    let product = |f: &[f64; 32], i: usize| {
        let mut sum = 0.0;
        for j in 0..=jx {
            sum += at(x, j) * at(f, jx + i - j);
        }
        sum
    };
    let mut q = [0.0f64; 32];
    for i in 0..=JK {
        put(&mut q, i, product(&f, i));
    }

    let mut iq = [0i32; 32];
    let mut jz = JK;
    let (mut z, mut n, mut ih);
    loop {
        // Distill q[] into iq[] in reverse order.
        z = at(&q, jz);
        for i in 0..jz {
            let high = f64::from((DOWN24 * z) as i32);
            put(&mut iq, i, (z - UP24 * high) as i32);
            z = at(&q, jz - i - 1) + high;
        }
        z *= pow2(q0);
        z -= 8.0 * floor(z * 0.125);
        n = z as i32;
        z -= f64::from(n);
        ih = 0;
        if q0 > 0 {
            let top = at(&iq, jz - 1);
            let i = top >> ((24 - q0) & 31);
            n += i;
            let top = top - (i << ((24 - q0) & 31));
            put(&mut iq, jz - 1, top);
            ih = top >> ((23 - q0) & 31);
        } else if q0 == 0 {
            ih = at(&iq, jz - 1) >> 23;
        } else if z >= 0.5 {
            ih = 2;
        }
        if ih > 0 {
            // The fraction exceeds one half: use 1-q.
            n += 1;
            let mut carry = false;
            for i in 0..jz {
                let j = at(&iq, i);
                if carry {
                    put(&mut iq, i, 0xff_ffff - j);
                } else if j != 0 {
                    carry = true;
                    put(&mut iq, i, 0x100_0000 - j);
                }
            }
            if q0 == 1 || q0 == 2 {
                let top = at(&iq, jz - 1) & (0xff_ffff >> q0);
                put(&mut iq, jz - 1, top);
            }
            if ih == 2 {
                z = 1.0 - z;
                if carry {
                    z -= pow2(q0);
                }
            }
        }
        if z != 0.0 {
            break;
        }
        let mut any = 0;
        for i in JK..jz {
            any |= at(&iq, i);
        }
        if any != 0 {
            break;
        }
        // Not enough digits; add as many terms as there are zero ones.
        let mut k = 1;
        while k < JK && at(&iq, JK - k) == 0 {
            k += 1;
        }
        for i in jz + 1..=jz + k {
            put(&mut f, jx + i, ipio2(jv + i));
            let term = product(&f, i);
            put(&mut q, i, term);
        }
        jz += k;
        if jz + jx > 31 {
            break;
        }
    }

    if z == 0.0 {
        // Chop off zero terms.
        jz -= 1;
        q0 -= 24;
        while jz > 0 && at(&iq, jz) == 0 {
            jz -= 1;
            q0 -= 24;
        }
    } else {
        z *= pow2(-q0);
        if z >= UP24 {
            let high = f64::from((DOWN24 * z) as i32);
            put(&mut iq, jz, (z - UP24 * high) as i32);
            jz += 1;
            q0 += 24;
            put(&mut iq, jz, high as i32);
        } else {
            put(&mut iq, jz, z as i32);
        }
    }

    let mut scale = pow2(q0);
    for i in (0..=jz).rev() {
        put(&mut q, i, scale * f64::from(at(&iq, i)));
        scale *= DOWN24;
    }
    let mut fq = [0.0f64; 32];
    for i in (0..=jz).rev() {
        let mut sum = 0.0;
        for k in 0..=JK.min(jz - i) {
            sum += at(&PIO2, k) * at(&q, i + k);
        }
        put(&mut fq, jz - i, sum);
    }
    for low in [1, 2] {
        for i in (low..=jz).rev() {
            let (a, b) = (at(&fq, i - 1), at(&fq, i));
            let sum = a + b;
            put(&mut fq, i, b + (a - sum));
            put(&mut fq, i - 1, sum);
        }
    }
    let mut tail = 0.0;
    for i in (2..=jz).rev() {
        tail += at(&fq, i);
    }
    let y = [fq[0], fq[1], tail];
    (n & 7, if ih == 0 { y } else { y.map(|v| -v) })
}
