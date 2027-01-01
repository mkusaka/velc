#![allow(clippy::manual_range_contains)] // Keep the executable predicates aligned with Verus contracts.
//! Checked integer representation cores for IEEE nextafter, frexp and modf.
#[cfg(target_arch = "aarch64")]
use super::fp::{add32, add64, div32, div64, mul32, mul64, zero32, zero64};
use super::{decode_binary32, decode_binary64, encode_binary32, encode_binary64};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "x86_64")]
#[path = "decomp_sse.rs"]
mod sse;
#[cfg(target_arch = "x86_64")]
use sse::*;
#[cfg(target_arch = "x86_64")]
use vstd::float::float_cast_spec;
use vstd::prelude::*;
use vstd::raw_ptr::{ptr_mut_write, PointsTo};

verus! {
#[allow(unused_imports)]
use vstd::arithmetic::{div_mod::*,power2::*};
#[allow(unused_imports)]
use vstd::bits::*;

// Exact magnitudes use integer units of the least positive subnormal.
spec fn ieee_units(e:int,f:int,w:nat)->int {
    if e==0 { f } else { (f+pow2(w) as int)*pow2((e-1) as nat) as int }
}
spec fn dyadic64(x:u64)->int {
    ieee_units(((x&0x7fff_ffff_ffff_ffff)>>52) as int,
        (x&0x000f_ffff_ffff_ffff) as int,52)
}
spec fn dyadic32(x:u32)->int {
    ieee_units(((x&0x7fff_ffff)>>23) as int,(x&0x007f_ffff) as int,23)
}
spec fn exact_exp_reconstruction(input:int,frac:int,e:int)->bool {
    if e>=0 { input==frac*pow2(e as nat) as int }
    else { input*pow2((-e) as nat) as int==frac }
}
spec fn normalized_fraction(frac:int,w:nat,bias:int)->bool {
    let one=pow2((bias-1+w as int) as nat) as int;
    0<frac<one && one<=2*frac
}
proof fn exact_shift64(x:u64,s:u32,n:u64)
    requires s<64, n==x<<s, n>>s==x
    ensures n as int==x as int*pow2(s as nat) as int
{
    assert(x<=u64::MAX>>(s as u64)) by(bit_vector) requires n>>s==x,s<64;
    lemma_u64_mul_pow2_le_max_iff_max_shr(x,s as u64,u64::MAX);
    lemma_u64_shl_is_mul(x,s as u64);
    assert(x<<(s as u64)==n) by(bit_vector) requires n==x<<s;
}
proof fn frexp_value(e:int,f:int,w:nat,bias:int,k:int,shift:nat,n:int)
    requires
        bias>2, e>=0,
        pow2(w) as int<=n<2*pow2(w) as int,
        e==0 ==> n==f*pow2(shift) as int && k==2-bias-shift as int,
        e>0 ==> n==f+pow2(w) as int && k==e+1-bias,
    ensures
        exact_exp_reconstruction(ieee_units(e,f,w),n*pow2((bias-2) as nat) as int,k),
        normalized_fraction(n*pow2((bias-2) as nat) as int,w,bias),
{
    let p=(bias-2) as nat;
    let h=pow2(w) as int;
    let scale=pow2(p) as int;
    let one=pow2((bias-1+w as int) as nat) as int;
    lemma_pow2_pos(w);
    lemma_pow2_pos(p);
    lemma_pow2_adds(p,w);
    lemma_pow2_adds(p+w,1nat);
    assert(2u64==1u64<<1u32 && 2u64>>1u32==1u64) by(bit_vector);
    exact_shift64(1,1,2);
    assert(one==2*h*scale) by(nonlinear_arith)
      requires pow2(p+w+1)==pow2(p+w)*pow2(1),
         pow2(p+w)==pow2(p)*pow2(w),pow2(1)==2,
         one==pow2(p+w+1),h==pow2(w),scale==pow2(p);
    assert(0<n*scale<one && one<=2*(n*scale)) by(nonlinear_arith)
      requires h>0,scale>0,h<=n<2*h,one==2*h*scale;
    if e==0 {
        lemma_pow2_adds(shift,p);
        let smaller=pow2(shift) as int;
        let power=pow2((-k) as nat) as int;
        assert(f*power==n*scale) by(nonlinear_arith)
          requires n==f*smaller,power==smaller*scale;
    } else if k>=0 {
        lemma_pow2_adds(p,k as nat);
        let power=pow2(k as nat) as int;
        let factor=pow2((e-1) as nat) as int;
        assert(n*factor==(n*scale)*power) by(nonlinear_arith)
          requires factor==scale*power;
    } else {
        lemma_pow2_adds((e-1) as nat,(-k) as nat);
        let power=pow2((-k) as nat) as int;
        let factor=pow2((e-1) as nat) as int;
        assert((n*factor)*power==n*scale) by(nonlinear_arith)
          requires scale==factor*power;
    }
}


spec fn unit(w:nat,bias:int)->int { pow2((bias+w as int-1) as nat) as int }
spec fn exact_truncation(input:int,integer:int,frac:int,step:int)->bool {
    integer==(input/step)*step && frac==input%step &&
    input==integer+frac && 0<=frac<step
}
proof fn low_remainder(x:u64,d:u64,rem:u64)
    requires 0<d<64, rem==x&((1u64<<d).wrapping_sub(1))
    ensures rem as int==x as int%pow2(d as nat) as int
{
    lemma_u64_low_bits_mask_is_mod(x,d as nat);
    lemma_low_bits_mask_values();
    let shift=d as u32;
    let factor=1u64<<d;
    assert(factor==1u64<<shift && factor>>shift==1u64)
      by(bit_vector) requires d<64,shift==d as u32,factor==1u64<<d;
    exact_shift64(1,shift,factor);
    assert(shift as nat==d as nat);
    lemma_pow2_pos(d as nat);
    assert(factor as int==pow2(d as nat) as int);
    assert(factor>0);
    assert(factor.wrapping_sub(1)==factor-1);
    assert((factor.wrapping_sub(1)) as int==pow2(d as nat) as int-1);
}
proof fn modf_tails(e:int,f:int,w:nat,bias:int)
    requires e>=0, bias>1, 0<=f<pow2(w),
             e<bias || e>=bias+w as int,
    ensures
       e<bias ==> exact_truncation(ieee_units(e,f,w),0,ieee_units(e,f,w),unit(w,bias)),
       e>=bias+w as int ==> exact_truncation(ieee_units(e,f,w),ieee_units(e,f,w),0,unit(w,bias)),
{
    let h=pow2(w) as int;
    let power=(bias+w as int-1) as nat;
    let u=unit(w,bias);
    let x=ieee_units(e,f,w);
    lemma_pow2_pos(power);
    lemma_pow2_pos(w);
    if e<bias {
        if e==0 {
            lemma_pow2_adds(w,(bias-1) as nat);
            lemma_pow2_pos((bias-1) as nat);
            assert(h<=u) by(nonlinear_arith) requires u==h*pow2((bias-1) as nat) as int,
              h>0,pow2((bias-1) as nat)>0;
        } else {
            let t=pow2((e-1) as nat) as int;
            let q=pow2((bias-1-e) as nat) as int;
            lemma_pow2_adds((e-1) as nat,w);
            lemma_pow2_adds((e-1) as nat+w,1nat);
            lemma_pow2_adds(e as nat+w,(bias-1-e) as nat);
            lemma_pow2_pos((e-1) as nat);
            lemma_pow2_pos((bias-1-e) as nat);
            assert(2u64==1u64<<1u32 && 2u64>>1u32==1u64) by(bit_vector);
            exact_shift64(1,1,2);
            let s=pow2((e-1) as nat+w) as int;
            let n=pow2(e as nat+w) as int;
            assert((e-1) as nat+w+1==e as nat+w);
            assert(e as nat+w+(bias-1-e) as nat==power);
            assert(s==t*h);
            assert(pow2(1nat)==2);
            assert(pow2((e-1) as nat+w+1nat)==pow2((e-1) as nat+w)*pow2(1nat));
            assert(n==s*pow2(1nat) as int);
            assert(n==2*s) by(nonlinear_arith) requires n==s*pow2(1nat) as int,pow2(1nat)==2;
            assert(u==n*q);
            assert(u==2*h*t*q) by(nonlinear_arith) requires s==t*h,n==2*s,u==n*q;
            assert(0<=x<u) by(nonlinear_arith)
              requires x==(h+f)*t, h>0, t>0, 0<=f<h, q>0, u==2*h*t*q;
        }
        assert(0<=x<u);
        lemma_fundamental_div_mod_converse(x,u,0,x);
    } else {
        let g=(e-1-power as int) as nat;
        let step=pow2(g) as int;
        let q=(f+h)*step;
        lemma_pow2_adds(power,g);
        assert(x==q*u) by(nonlinear_arith)
          requires x==(f+h)*pow2((e-1) as nat) as int,
            pow2((e-1) as nat) as int==u*step, q==(f+h)*step;
        lemma_fundamental_div_mod_converse(x,u,q,0);
    }
}
proof fn scaled_remainder(e:int,shift:nat,r:int,n:int)
    requires e>shift as int, n==r*pow2(shift) as int,
    ensures n*pow2((e-shift as int-1) as nat) as int==r*pow2((e-1) as nat) as int
{
    let p=(e-shift as int-1) as nat;
    lemma_pow2_adds(p,shift);
    assert(n*pow2(p) as int==r*pow2((e-1) as nat) as int) by(nonlinear_arith)
      requires n==r*pow2(shift) as int, pow2((e-1) as nat)==pow2(p)*pow2(shift);
}
proof fn modf_middle(e:int,f:int,w:nat,bias:int,rem:int)
    requires bias>1, bias<=e<bias+w as int, 0<=f<pow2(w) as int,
      rem==f%pow2((bias+w as int-e) as nat) as int,
    ensures exact_truncation(ieee_units(e,f,w),ieee_units(e,f-rem,w),
       rem*pow2((e-1) as nat) as int,unit(w,bias))
{
    let d=(bias+w as int-e) as nat;
    let u=unit(w,bias);
    let h=pow2(w) as int;
    let cell=pow2(d) as int;
    let scale=pow2((e-1) as nat) as int;
    let q=f/cell+pow2((w as int-d as int) as nat) as int;
    lemma_pow2_pos(d);
    lemma_pow2_pos((e-1) as nat);
    lemma_pow2_adds((e-1) as nat,d);
    lemma_pow2_adds(d,(w as int-d as int) as nat);
    lemma_fundamental_div_mod(f,cell);
    let frac=rem*scale;
    let total=ieee_units(e,f,w);
    let whole=ieee_units(e,f-rem,w);
    assert(0<=frac<u && total==whole+frac && total==q*u+frac && whole==q*u)
      by(nonlinear_arith)
      requires scale>0, u==cell*scale, h==cell*pow2((w as int-d as int) as nat) as int,
          0<=rem<cell, f==cell*(f/cell)+rem,
          frac==rem*scale, total==(f+h)*scale, whole==(f-rem+h)*scale,
          q==f/cell+pow2((w as int-d as int) as nat) as int;
    lemma_fundamental_div_mod_converse(total,u,q,frac);
}

// Restore an implicit leading one while retaining every original bit.
#[inline(always)]
fn normalize64(orig: u64) -> (r: (u64, u32))
    requires 0 < orig < 4503599627370496
    ensures 4503599627370496 <= r.0 < 9007199254740992, 1 <= r.1 <= 52,
        r.0 >> r.1 == orig, r.0 == orig << r.1
{
    // Treat the intrinsic as a proposal, not as an unchecked proof axiom.
    // The bounded integer fallback handles any value failing the exact check.
    let lz = orig.leading_zeros();
    if 12 <= lz && lz < 64 {
        let s = lz - 11;
        let n = orig << s;
        if 4503599627370496 <= n && n < 9007199254740992 && (n >> s) == orig {
            return (n,s);
        }
    }
    let mut n = orig;
    let mut s: u32 = 0;
    assert(n >> s == orig && n == orig << s) by (bit_vector) requires n == orig, s == 0;
    assert(1 <= n < 4503599627370496);
    let ghost prev = n;
    let ghost shift = s;
    if n < 2097152 {
        n <<= 32u32;
        s += 32;
    }
    assert(2097152 <= n < 9007199254740992 && n >> s == orig &&
       n == orig << s && s <= 32) by (bit_vector)
       requires
           1 <= prev < 4503599627370496, shift <= 0,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 2097152 { prev << 32u32 } else { prev },
           s == if prev < 2097152 { shift.wrapping_add(32) } else { shift };
    assert(2097152 <= n < 9007199254740992);
    let ghost prev = n;
    let ghost shift = s;
    if n < 137438953472 {
        n <<= 16u32;
        s += 16;
    }
    assert(137438953472 <= n < 9007199254740992 && n >> s == orig &&
       n == orig << s && s <= 48) by (bit_vector)
       requires
           2097152 <= prev < 9007199254740992, shift <= 32,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 137438953472 { prev << 16u32 } else { prev },
           s == if prev < 137438953472 { shift.wrapping_add(16) } else { shift };
    assert(137438953472 <= n < 9007199254740992);
    let ghost prev = n;
    let ghost shift = s;
    if n < 35184372088832 {
        n <<= 8u32;
        s += 8;
    }
    assert(35184372088832 <= n < 9007199254740992 && n >> s == orig &&
       n == orig << s && s <= 52) by (bit_vector)
       requires
           137438953472 <= prev < 9007199254740992, shift <= 48,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 35184372088832 { prev << 8u32 } else { prev },
           s == if prev < 35184372088832 { shift.wrapping_add(8) } else { shift };
    assert(35184372088832 <= n < 9007199254740992);
    let ghost prev = n;
    let ghost shift = s;
    if n < 562949953421312 {
        n <<= 4u32;
        s += 4;
    }
    assert(562949953421312 <= n < 9007199254740992 && n >> s == orig &&
       n == orig << s && s <= 52) by (bit_vector)
       requires
           35184372088832 <= prev < 9007199254740992, shift <= 52,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 562949953421312 { prev << 4u32 } else { prev },
           s == if prev < 562949953421312 { shift.wrapping_add(4) } else { shift };
    assert(562949953421312 <= n < 9007199254740992);
    let ghost prev = n;
    let ghost shift = s;
    if n < 2251799813685248 {
        n <<= 2u32;
        s += 2;
    }
    assert(2251799813685248 <= n < 9007199254740992 && n >> s == orig &&
       n == orig << s && s <= 52) by (bit_vector)
       requires
           562949953421312 <= prev < 9007199254740992, shift <= 52,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 2251799813685248 { prev << 2u32 } else { prev },
           s == if prev < 2251799813685248 { shift.wrapping_add(2) } else { shift };
    assert(2251799813685248 <= n < 9007199254740992);
    let ghost prev = n;
    let ghost shift = s;
    if n < 4503599627370496 {
        n <<= 1u32;
        s += 1;
    }
    assert(4503599627370496 <= n < 9007199254740992 && n >> s == orig &&
       n == orig << s && s <= 52) by (bit_vector)
       requires
           2251799813685248 <= prev < 9007199254740992, shift <= 52,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 4503599627370496 { prev << 1u32 } else { prev },
           s == if prev < 4503599627370496 { shift.wrapping_add(1) } else { shift };
    assert(s > 0) by (bit_vector) requires s <= 52, n >= 4503599627370496, n >> s == orig, orig < 4503599627370496;
    (n,s)
}

// Effect tags: 0 no FP operation, 1 native NaN add, 2 overflow, 3 tiny.
#[inline(always)]
fn step64(x: u64, y: u64) -> (r: (u64,u32))
    ensures
      {
        let a = x & 0x7fffffffffffffff; let b = y & 0x7fffffffffffffff;
        let negx = x >> 63; let negy = y >> 63;
        if a > 0x7ff0000000000000 || b > 0x7ff0000000000000 {
            r.1 == 1
        } else if x == y || (a == 0 && b == 0) {
            r == (y,0u32)
        } else if a == 0 {
            r.1 == 3 && (r.0 & 0x7fffffffffffffff) == 1 && r.0 >> 63 == negy
        } else {
            let toward_zero = negx != negy || b < a;
            r.0 >> 63 == negx &&
                (r.0 & 0x7fffffffffffffff) as int == (if toward_zero { a as int - 1 } else { a as int + 1 }) &&
                r.1 == if (r.0 & 0x7fffffffffffffff) == 0x7ff0000000000000 {2u32}
                    else if (r.0 & 0x7fffffffffffffff) < 4503599627370496 {3u32} else {0u32}
        }
      },
{
    let a = x & 0x7fffffffffffffffu64; let b = y & 0x7fffffffffffffffu64;
    let xs = x & 0x8000000000000000u64; let ys = y & 0x8000000000000000u64;
    if a > 0x7ff0000000000000 || b > 0x7ff0000000000000 { return (0,1); }
    if x == y || (a == 0 && b == 0) { return (y,0); }
    if a == 0 {
        let result = ys | 1;
        assert((result & 0x7fffffffffffffff) == 1 && result >> 63 == y >> 63) by (bit_vector)
           requires result == (y & 0x8000000000000000u64) | 1;
        return (result,3);
    }
    assert((xs == ys) == ((x >> 63) == (y >> 63))) by (bit_vector)
       requires xs == x & 0x8000000000000000u64, ys == y & 0x8000000000000000u64;
    let mag = if xs != ys || b < a { a - 1 } else { a + 1 };
    assert(mag <= 0x7ff0000000000000) by (bit_vector)
       requires a <= 0x7ff0000000000000, b <= 0x7ff0000000000000, a == x & 0x7fffffffffffffffu64,
         b == y & 0x7fffffffffffffffu64, a > 0, x != y, xs == x & 0x8000000000000000u64,
         ys == y & 0x8000000000000000u64, mag == if xs != ys || b < a {
            a.wrapping_sub(1)
         } else { a.wrapping_add(1) };
    let result = xs | mag;
    assert((result & 0x7fffffffffffffff) == mag && result >> 63 == x >> 63) by (bit_vector)
       requires result == (x & 0x8000000000000000u64) | mag, mag <= 0x7ff0000000000000;
    let effect = if mag == 0x7ff0000000000000 {2} else if mag < 4503599627370496 {3} else {0};
    (result,effect)
}

// Result bits, optional exponent store, subnormal input flag.
#[inline(always)]
fn split_exp64(x: u64) -> (r: (u64, Option<i32>, bool))
    ensures
        {
            let m = x & 0x7fffffffffffffff; let exp = m >> 52;
            if exp == 2047 { r == (x,None,false) }
            else if m == 0 { r == (x,Some(0i32),false) }
            else {
                (r.0 & 0x7fffffffffffffff) >> 52 == 1022 &&
                r.0 >> 63 == x >> 63 && r.1.is_some() && r.2 == (exp == 0) &&
                if exp == 0 {
                    let shift = (2i32 - 1023 - r.1.unwrap()) as u32;
                    1 <= shift <= 52 &&
                    (((r.0 & 0xfffffffffffff) | 4503599627370496u64) >> shift) == m &&
                    (((r.0 & 0xfffffffffffff) | 4503599627370496u64) == m << shift)
                } else {
                    r.1 == Some((exp as int - 1022) as i32)
                       && r.0 & 0xfffffffffffff == x & 0xfffffffffffff
                }
            }
        },
        ((x&0x7fffffffffffffff)>>52)!=2047 ==> {
           r.1.is_some() &&
           exact_exp_reconstruction(dyadic64(x),dyadic64(r.0),r.1.unwrap() as int) &&
           ((x&0x7fffffffffffffff)!=0 ==> normalized_fraction(dyadic64(r.0),52,1023))
        },
{
    let m = x & 0x7fffffffffffffffu64; let exp = m >> 52;
    let sign = x & 0x8000000000000000u64;
    if exp == 2047 { return (x,None,false); }
    if m == 0 {
        assert(exp == 0) by (bit_vector) requires exp == m >> 52, m == 0;
        proof { lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2); }
        assert(x&0xfffffffffffff==0) by(bit_vector) requires m==0,m==x&0x7fffffffffffffff;
        assert(dyadic64(x)==0);
        assert(exact_exp_reconstruction(dyadic64(x),dyadic64(x),0));
        return (x,Some(0),false);
    }
    assert(exp <= 2047) by (bit_vector)
      requires exp == (x & 0x7fffffffffffffffu64) >> 52;
    if exp == 0 {
        assert(m < 4503599627370496) by (bit_vector) requires exp == m >> 52, exp == 0;
        let (n,shift) = normalize64(m);
        let bits = sign | 0x3fe0000000000000 | (n & 0xfffffffffffff);
        assert((bits & 0x7fffffffffffffff) >> 52 == 1022 &&
            bits >> 63 == x >> 63 &&
            ((bits & 0xfffffffffffff) | 4503599627370496u64) == n) by (bit_vector)
            requires bits == (x & 0x8000000000000000u64) | 0x3fe0000000000000 | (n & 0xfffffffffffff),
                     4503599627370496 <= n < 9007199254740992;
        proof {
            exact_shift64(m,shift,n);
            assert(4503599627370496u64==1u64<<52u32 && 4503599627370496u64>>52u32==1u64) by(bit_vector);
            exact_shift64(1,52,4503599627370496);
            assert((bits&0xfffffffffffff) as int+4503599627370496==n as int)
              by(bit_vector) requires ((bits&0xfffffffffffff)|4503599627370496)==n;
            frexp_value(0,m as int,52,1023,2-1023-shift as int,shift as nat,n as int);
            assert(x&0xfffffffffffff==m) by(bit_vector)
              requires m==x&0x7fffffffffffffff,exp==m>>52,exp==0;
            assert(dyadic64(x)==m);
            assert(dyadic64(bits)==n as int*pow2(1021) as int);
            assert(exact_exp_reconstruction(dyadic64(x),dyadic64(bits),2-1023-shift as int));
            assert(normalized_fraction(dyadic64(bits),52,1023));
        }
        return (bits,Some(2 - 1023 - shift as i32),true);
    }
    let bits = sign | 0x3fe0000000000000 | (m & 0xfffffffffffff);
    assert((bits & 0x7fffffffffffffff) >> 52 == 1022 && bits >> 63 == x >> 63
        && bits & 0xfffffffffffff == x & 0xfffffffffffff) by (bit_vector)
        requires bits == (x & 0x8000000000000000u64) | 0x3fe0000000000000 | (m & 0xfffffffffffff),
                 m == x & 0x7fffffffffffffffu64;
    proof {
            assert(4503599627370496u64==1u64<<52u32 && 4503599627370496u64>>52u32==1u64) by(bit_vector);
            exact_shift64(1,52,4503599627370496);
        assert(x&0xfffffffffffff<4503599627370496) by(bit_vector);
        assert(pow2(52) as int==4503599627370496);
        let f=(x & 0xfffffffffffff) as int;
        frexp_value(exp as int,f,52,1023,exp as int-1022,0nat,f+4503599627370496);
        assert(dyadic64(bits)==(f+4503599627370496)*pow2(1021) as int);
        assert(exact_exp_reconstruction(dyadic64(x),dyadic64(bits),exp as int-1022));
        assert(normalized_fraction(dyadic64(bits),52,1023));
    }
    (bits,Some(exp as i32 - 1022),false)
}

#[inline(always)]
fn split_frac64(x: u64) -> (r: (u64, u64))
    ensures
      {
        let m = x & 0x7fffffffffffffff; let exp = m >> 52; let sign = x & 0x8000000000000000;
        r.0 >> 63 == x >> 63 && r.1 >> 63 == x >> 63 &&
        if exp >= 1075 {
            r.0 == x && r.1 == if m > 0x7ff0000000000000 {x} else {sign}
        } else if exp < 1023 {
            r == (sign,x)
        } else {
            let d = (1075u64 - exp) as u64;
            let rem = m & (1u64 << d).wrapping_sub(1);
            (r.0 & 0x7fffffffffffffff) as int == m as int - rem as int &&
             if rem == 0 {
                r.1 == sign
             } else {
                let rp = (r.1 & 0x7fffffffffffffff) >> 52;
                let shift = (exp as int - rp as int) as u32;
                1 <= shift <= 52 &&
                  (((r.1 & 0xfffffffffffff) | 4503599627370496u64) >> shift) == rem &&
                  (((r.1 & 0xfffffffffffff) | 4503599627370496u64) == rem << shift)
             }
        }
      },
      ((x&0x7fffffffffffffff)>>52)!=2047 ==>
         exact_truncation(dyadic64(x),dyadic64(r.0),dyadic64(r.1),unit(52,1023)),
{
    let sign = x & 0x8000000000000000u64;
    let m = x & 0x7fffffffffffffffu64;
    let exp = m >> 52;
    assert(sign >> 63 == x >> 63) by (bit_vector) requires sign == x & 0x8000000000000000u64;
    if exp >= 1075 {
        proof {
            if exp!=2047 {
                let f=(x&0xfffffffffffff) as int;
                assert(x&0xfffffffffffff<4503599627370496) by(bit_vector);
                assert(4503599627370496u64==1u64<<52u32 && 4503599627370496u64>>52u32==1u64) by(bit_vector);
                exact_shift64(1,52,4503599627370496);
                assert((sign&0x7fffffffffffffff)==0) by(bit_vector) requires sign==x&0x8000000000000000;
                assert(((sign&0x7fffffffffffffff)>>52)==0 && (sign&0xfffffffffffff)==0)
                  by(bit_vector) requires sign==x&0x8000000000000000;
                assert(dyadic64(sign)==0);
                assert(m<=0x7ff0000000000000) by(bit_vector) requires
                    m==x&0x7fffffffffffffff,exp==m>>52,exp!=2047;
                modf_tails(exp as int,f,52,1023);
                assert(exact_truncation(dyadic64(x),dyadic64(x),dyadic64(sign),unit(52,1023)));
            }
        }
        return (x,if m > 0x7ff0000000000000 {x} else {sign});
    }
    if exp < 1023 {
        proof {
            let f=(x&0xfffffffffffff) as int;
            assert(x&0xfffffffffffff<4503599627370496) by(bit_vector);
            assert(4503599627370496u64==1u64<<52u32 && 4503599627370496u64>>52u32==1u64) by(bit_vector);
            exact_shift64(1,52,4503599627370496);
            assert((sign&0x7fffffffffffffff)==0) by(bit_vector) requires sign==x&0x8000000000000000;
            assert(((sign&0x7fffffffffffffff)>>52)==0 && (sign&0xfffffffffffff)==0)
                  by(bit_vector) requires sign==x&0x8000000000000000;
                assert(dyadic64(sign)==0);
            modf_tails(exp as int,f,52,1023);
            assert(exact_truncation(dyadic64(x),dyadic64(sign),dyadic64(x),unit(52,1023)));
        }
        return (sign,x);
    }
    let d = 1075 - exp;
    assert(1 <= d <= 52);
    let lost = m & (1u64 << d).wrapping_sub(1);
    assert(lost < 4503599627370496 && lost <= m) by (bit_vector)
      requires lost == m & (1u64 << d).wrapping_sub(1), 1 <= d <= 52;
    let part = m - lost;
    assert(part <= m);
    assert(m <= 0x7fffffffffffffff) by (bit_vector) requires m == x & 0x7fffffffffffffffu64;
    let integral = sign | part;
    assert(integral >> 63 == x >> 63 && integral & 0x7fffffffffffffff == part) by (bit_vector)
         requires integral == (x & 0x8000000000000000u64) | part, part <= 0x7fffffffffffffff;
    proof {
        let f=x&0xfffffffffffff;
        assert(f<4503599627370496 && lost==(f&((1u64<<d).wrapping_sub(1))) && lost<=f &&
            (part>>52)==exp && (part&0xfffffffffffff)==f.wrapping_sub(lost)) by(bit_vector)
          requires
            m==x&0x7fffffffffffffff, exp==m>>52, f==x&0xfffffffffffff,
            part==m.wrapping_sub(lost),lost==m&(1u64<<d).wrapping_sub(1),1<=d<=52;
        assert((lost as u64)==((f as u64)&(1u64<<(d as u64)).wrapping_sub(1))) by(bit_vector)
          requires lost==f&(1u64<<d).wrapping_sub(1),d<=52;
        low_remainder(f as u64,d as u64,lost as u64);
        assert(4503599627370496u64==1u64<<52u32 && 4503599627370496u64>>52u32==1u64) by(bit_vector);
        exact_shift64(1,52,4503599627370496);
        modf_middle(exp as int,f as int,52,1023,lost as int);
        assert(((integral&0x7fffffffffffffff)>>52)==exp && integral&0xfffffffffffff==f.wrapping_sub(lost))
          by(bit_vector) requires (integral&0x7fffffffffffffff)==part,(part>>52)==exp,(part&0xfffffffffffff)==f.wrapping_sub(lost);
        assert((integral&0xfffffffffffff) as int==f as int-lost as int);
        assert(dyadic64(integral)==ieee_units(exp as int,f as int-lost as int,52));
        assert(exact_truncation(dyadic64(x),dyadic64(integral),
             lost as int*pow2((exp as int-1) as nat) as int,unit(52,1023)));
    }
    if lost == 0 {
        proof {
            assert((sign&0x7fffffffffffffff)==0) by(bit_vector) requires sign==x&0x8000000000000000;
            assert(((sign&0x7fffffffffffffff)>>52)==0 && (sign&0xfffffffffffff)==0)
                  by(bit_vector) requires sign==x&0x8000000000000000;
                assert(dyadic64(sign)==0);
            assert(exact_truncation(dyadic64(x),dyadic64(integral),dyadic64(sign),unit(52,1023)));
        }
        return (integral,sign);
    }
    let (normalized, shift) = normalize64(lost);
    let ep = exp - shift as u64;
    let fraction = sign | (ep << 52) | (normalized & 0xfffffffffffff);
    assert(fraction >> 63 == x >> 63 &&
        ((fraction & 0x7fffffffffffffff) >> 52) == ep &&
        (((fraction & 0xfffffffffffff) | 4503599627370496u64) == normalized)) by (bit_vector)
       requires fraction == (x & 0x8000000000000000u64) | (ep << 52) | (normalized & 0xfffffffffffff),
                ep < 1075, 4503599627370496 <= normalized < 9007199254740992;
    proof {
        exact_shift64(lost as u64,shift,normalized as u64);
        assert((fraction&0xfffffffffffff) as int+4503599627370496==normalized as int) by(bit_vector)
          requires ((fraction&0xfffffffffffff)|4503599627370496)==normalized;
        scaled_remainder(exp as int,shift as nat,lost as int,normalized as int);
        assert(dyadic64(fraction)==lost as int*pow2((exp as int-1) as nat) as int);
        assert(exact_truncation(dyadic64(x),dyadic64(integral),dyadic64(fraction),unit(52,1023)));
    }
    (integral,fraction)
}

// Restore an implicit leading one while retaining every original bit.
#[inline(always)]
fn normalize32(orig: u32) -> (r: (u32, u32))
    requires 0 < orig < 8388608
    ensures 8388608 <= r.0 < 16777216, 1 <= r.1 <= 23,
        r.0 >> r.1 == orig, r.0 == orig << r.1
{
    // Treat the intrinsic as a proposal, not as an unchecked proof axiom.
    // The bounded integer fallback handles any value failing the exact check.
    let lz = orig.leading_zeros();
    if 9 <= lz && lz < 32 {
        let s = lz - 8;
        let n = orig << s;
        if 8388608 <= n && n < 16777216 && (n >> s) == orig {
            return (n,s);
        }
    }
    let mut n = orig;
    let mut s: u32 = 0;
    assert(n >> s == orig && n == orig << s) by (bit_vector) requires n == orig, s == 0;
    assert(1 <= n < 8388608);
    let ghost prev = n;
    let ghost shift = s;
    if n < 256 {
        n <<= 16u32;
        s += 16;
    }
    assert(256 <= n < 16777216 && n >> s == orig &&
       n == orig << s && s <= 16) by (bit_vector)
       requires
           1 <= prev < 8388608, shift <= 0,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 256 { prev << 16u32 } else { prev },
           s == if prev < 256 { shift.wrapping_add(16) } else { shift };
    assert(256 <= n < 16777216);
    let ghost prev = n;
    let ghost shift = s;
    if n < 65536 {
        n <<= 8u32;
        s += 8;
    }
    assert(65536 <= n < 16777216 && n >> s == orig &&
       n == orig << s && s <= 23) by (bit_vector)
       requires
           256 <= prev < 16777216, shift <= 16,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 65536 { prev << 8u32 } else { prev },
           s == if prev < 65536 { shift.wrapping_add(8) } else { shift };
    assert(65536 <= n < 16777216);
    let ghost prev = n;
    let ghost shift = s;
    if n < 1048576 {
        n <<= 4u32;
        s += 4;
    }
    assert(1048576 <= n < 16777216 && n >> s == orig &&
       n == orig << s && s <= 23) by (bit_vector)
       requires
           65536 <= prev < 16777216, shift <= 23,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 1048576 { prev << 4u32 } else { prev },
           s == if prev < 1048576 { shift.wrapping_add(4) } else { shift };
    assert(1048576 <= n < 16777216);
    let ghost prev = n;
    let ghost shift = s;
    if n < 4194304 {
        n <<= 2u32;
        s += 2;
    }
    assert(4194304 <= n < 16777216 && n >> s == orig &&
       n == orig << s && s <= 23) by (bit_vector)
       requires
           1048576 <= prev < 16777216, shift <= 23,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 4194304 { prev << 2u32 } else { prev },
           s == if prev < 4194304 { shift.wrapping_add(2) } else { shift };
    assert(4194304 <= n < 16777216);
    let ghost prev = n;
    let ghost shift = s;
    if n < 8388608 {
        n <<= 1u32;
        s += 1;
    }
    assert(8388608 <= n < 16777216 && n >> s == orig &&
       n == orig << s && s <= 23) by (bit_vector)
       requires
           4194304 <= prev < 16777216, shift <= 23,
           prev >> shift == orig, prev == orig << shift,
           n == if prev < 8388608 { prev << 1u32 } else { prev },
           s == if prev < 8388608 { shift.wrapping_add(1) } else { shift };
    assert(s > 0) by (bit_vector) requires s <= 23, n >= 8388608, n >> s == orig, orig < 8388608;
    (n,s)
}

// Effect tags: 0 no FP operation, 1 native NaN add, 2 overflow, 3 tiny.
#[inline(always)]
fn step32(x: u32, y: u32) -> (r: (u32,u32))
    ensures
      {
        let a = x & 0x7fffffff; let b = y & 0x7fffffff;
        let negx = x >> 31; let negy = y >> 31;
        if a > 0x7f800000 || b > 0x7f800000 {
            r.1 == 1
        } else if x == y || (a == 0 && b == 0) {
            r == (y,0u32)
        } else if a == 0 {
            r.1 == 3 && (r.0 & 0x7fffffff) == 1 && r.0 >> 31 == negy
        } else {
            let toward_zero = negx != negy || b < a;
            r.0 >> 31 == negx &&
                (r.0 & 0x7fffffff) as int == (if toward_zero { a as int - 1 } else { a as int + 1 }) &&
                r.1 == if (r.0 & 0x7fffffff) == 0x7f800000 {2u32}
                    else if (r.0 & 0x7fffffff) < 8388608 {3u32} else {0u32}
        }
      },
{
    let a = x & 0x7fffffffu32; let b = y & 0x7fffffffu32;
    let xs = x & 0x80000000u32; let ys = y & 0x80000000u32;
    if a > 0x7f800000 || b > 0x7f800000 { return (0,1); }
    if x == y || (a == 0 && b == 0) { return (y,0); }
    if a == 0 {
        let result = ys | 1;
        assert((result & 0x7fffffff) == 1 && result >> 31 == y >> 31) by (bit_vector)
           requires result == (y & 0x80000000u32) | 1;
        return (result,3);
    }
    assert((xs == ys) == ((x >> 31) == (y >> 31))) by (bit_vector)
       requires xs == x & 0x80000000u32, ys == y & 0x80000000u32;
    let mag = if xs != ys || b < a { a - 1 } else { a + 1 };
    assert(mag <= 0x7f800000) by (bit_vector)
       requires a <= 0x7f800000, b <= 0x7f800000, a == x & 0x7fffffffu32,
         b == y & 0x7fffffffu32, a > 0, x != y, xs == x & 0x80000000u32,
         ys == y & 0x80000000u32, mag == if xs != ys || b < a {
            a.wrapping_sub(1)
         } else { a.wrapping_add(1) };
    let result = xs | mag;
    assert((result & 0x7fffffff) == mag && result >> 31 == x >> 31) by (bit_vector)
       requires result == (x & 0x80000000u32) | mag, mag <= 0x7f800000;
    let effect = if mag == 0x7f800000 {2} else if mag < 8388608 {3} else {0};
    (result,effect)
}

// Result bits, optional exponent store, subnormal input flag.
#[inline(always)]
fn split_exp32(x: u32) -> (r: (u32, Option<i32>, bool))
    ensures
        {
            let m = x & 0x7fffffff; let exp = m >> 23;
            if exp == 255 { r == (x,None,false) }
            else if m == 0 { r == (x,Some(0i32),false) }
            else {
                (r.0 & 0x7fffffff) >> 23 == 126 &&
                r.0 >> 31 == x >> 31 && r.1.is_some() && r.2 == (exp == 0) &&
                if exp == 0 {
                    let shift = (2i32 - 127 - r.1.unwrap()) as u32;
                    1 <= shift <= 23 &&
                    (((r.0 & 0x7fffff) | 8388608u32) >> shift) == m &&
                    (((r.0 & 0x7fffff) | 8388608u32) == m << shift)
                } else {
                    r.1 == Some((exp as int - 126) as i32)
                       && r.0 & 0x7fffff == x & 0x7fffff
                }
            }
        },
        ((x&0x7fffffff)>>23)!=255 ==> {
           r.1.is_some() &&
           exact_exp_reconstruction(dyadic32(x),dyadic32(r.0),r.1.unwrap() as int) &&
           ((x&0x7fffffff)!=0 ==> normalized_fraction(dyadic32(r.0),23,127))
        },
{
    let m = x & 0x7fffffffu32; let exp = m >> 23;
    let sign = x & 0x80000000u32;
    if exp == 255 { return (x,None,false); }
    if m == 0 {
        assert(exp == 0) by (bit_vector) requires exp == m >> 23, m == 0;
        proof { lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2); }
        assert(x&0x7fffff==0) by(bit_vector) requires m==0,m==x&0x7fffffff;
        assert(dyadic32(x)==0);
        assert(exact_exp_reconstruction(dyadic32(x),dyadic32(x),0));
        return (x,Some(0),false);
    }
    assert(exp <= 255) by (bit_vector)
      requires exp == (x & 0x7fffffffu32) >> 23;
    if exp == 0 {
        assert(m < 8388608) by (bit_vector) requires exp == m >> 23, exp == 0;
        let (n,shift) = normalize32(m);
        let bits = sign | 0x3f000000 | (n & 0x7fffff);
        assert((bits & 0x7fffffff) >> 23 == 126 &&
            bits >> 31 == x >> 31 &&
            ((bits & 0x7fffff) | 8388608u32) == n) by (bit_vector)
            requires bits == (x & 0x80000000u32) | 0x3f000000 | (n & 0x7fffff),
                     8388608 <= n < 16777216;
        proof {
            assert(n as u64 == (m as u64)<<shift && (n as u64)>>shift == m as u64) by(bit_vector)
              requires n==m<<shift,n>>shift==m,shift<=23;
            exact_shift64(m as u64,shift,n as u64);
            assert(8388608u64==1u64<<23u32 && 8388608u64>>23u32==1u64) by(bit_vector);
            exact_shift64(1,23,8388608);
            assert((bits&0x7fffff) as int+8388608==n as int)
              by(bit_vector) requires ((bits&0x7fffff)|8388608)==n;
            frexp_value(0,m as int,23,127,2-127-shift as int,shift as nat,n as int);
            assert(x&0x7fffff==m) by(bit_vector)
              requires m==x&0x7fffffff,exp==m>>23,exp==0;
            assert(dyadic32(x)==m);
            assert(dyadic32(bits)==n as int*pow2(125) as int);
            assert(exact_exp_reconstruction(dyadic32(x),dyadic32(bits),2-127-shift as int));
            assert(normalized_fraction(dyadic32(bits),23,127));
        }
        return (bits,Some(2 - 127 - shift as i32),true);
    }
    let bits = sign | 0x3f000000 | (m & 0x7fffff);
    assert((bits & 0x7fffffff) >> 23 == 126 && bits >> 31 == x >> 31
        && bits & 0x7fffff == x & 0x7fffff) by (bit_vector)
        requires bits == (x & 0x80000000u32) | 0x3f000000 | (m & 0x7fffff),
                 m == x & 0x7fffffffu32;
    proof {
            assert(8388608u64==1u64<<23u32 && 8388608u64>>23u32==1u64) by(bit_vector);
            exact_shift64(1,23,8388608);
        assert(x&0x7fffff<8388608) by(bit_vector);
        assert(pow2(23) as int==8388608);
        let f=(x & 0x7fffff) as int;
        frexp_value(exp as int,f,23,127,exp as int-126,0nat,f+8388608);
        assert(dyadic32(bits)==(f+8388608)*pow2(125) as int);
        assert(exact_exp_reconstruction(dyadic32(x),dyadic32(bits),exp as int-126));
        assert(normalized_fraction(dyadic32(bits),23,127));
    }
    (bits,Some(exp as i32 - 126),false)
}

#[inline(always)]
fn split_frac32(x: u32) -> (r: (u32, u32))
    ensures
      {
        let m = x & 0x7fffffff; let exp = m >> 23; let sign = x & 0x80000000;
        r.0 >> 31 == x >> 31 && r.1 >> 31 == x >> 31 &&
        if exp >= 150 {
            r.0 == x && r.1 == if m > 0x7f800000 {x} else {sign}
        } else if exp < 127 {
            r == (sign,x)
        } else {
            let d = (150u32 - exp) as u32;
            let rem = m & (1u32 << d).wrapping_sub(1);
            (r.0 & 0x7fffffff) as int == m as int - rem as int &&
             if rem == 0 {
                r.1 == sign
             } else {
                let rp = (r.1 & 0x7fffffff) >> 23;
                let shift = (exp as int - rp as int) as u32;
                1 <= shift <= 23 &&
                  (((r.1 & 0x7fffff) | 8388608u32) >> shift) == rem &&
                  (((r.1 & 0x7fffff) | 8388608u32) == rem << shift)
             }
        }
      },
      ((x&0x7fffffff)>>23)!=255 ==>
         exact_truncation(dyadic32(x),dyadic32(r.0),dyadic32(r.1),unit(23,127)),
{
    let sign = x & 0x80000000u32;
    let m = x & 0x7fffffffu32;
    let exp = m >> 23;
    assert(sign >> 31 == x >> 31) by (bit_vector) requires sign == x & 0x80000000u32;
    if exp >= 150 {
        proof {
            if exp!=255 {
                let f=(x&0x7fffff) as int;
                assert(x&0x7fffff<8388608) by(bit_vector);
                assert(8388608u64==1u64<<23u32 && 8388608u64>>23u32==1u64) by(bit_vector);
                exact_shift64(1,23,8388608);
                assert((sign&0x7fffffff)==0) by(bit_vector) requires sign==x&0x80000000;
                assert(((sign&0x7fffffff)>>23)==0 && (sign&0x7fffff)==0)
                  by(bit_vector) requires sign==x&0x80000000;
                assert(dyadic32(sign)==0);
                assert(m<=0x7f800000) by(bit_vector) requires
                    m==x&0x7fffffff,exp==m>>23,exp!=255;
                modf_tails(exp as int,f,23,127);
                assert(exact_truncation(dyadic32(x),dyadic32(x),dyadic32(sign),unit(23,127)));
            }
        }
        return (x,if m > 0x7f800000 {x} else {sign});
    }
    if exp < 127 {
        proof {
            let f=(x&0x7fffff) as int;
            assert(x&0x7fffff<8388608) by(bit_vector);
            assert(8388608u64==1u64<<23u32 && 8388608u64>>23u32==1u64) by(bit_vector);
            exact_shift64(1,23,8388608);
            assert((sign&0x7fffffff)==0) by(bit_vector) requires sign==x&0x80000000;
            assert(((sign&0x7fffffff)>>23)==0 && (sign&0x7fffff)==0)
                  by(bit_vector) requires sign==x&0x80000000;
                assert(dyadic32(sign)==0);
            modf_tails(exp as int,f,23,127);
            assert(exact_truncation(dyadic32(x),dyadic32(sign),dyadic32(x),unit(23,127)));
        }
        return (sign,x);
    }
    let d = 150 - exp;
    assert(1 <= d <= 23);
    let lost = m & (1u32 << d).wrapping_sub(1);
    assert(lost < 8388608 && lost <= m) by (bit_vector)
      requires lost == m & (1u32 << d).wrapping_sub(1), 1 <= d <= 23;
    let part = m - lost;
    assert(part <= m);
    assert(m <= 0x7fffffff) by (bit_vector) requires m == x & 0x7fffffffu32;
    let integral = sign | part;
    assert(integral >> 31 == x >> 31 && integral & 0x7fffffff == part) by (bit_vector)
         requires integral == (x & 0x80000000u32) | part, part <= 0x7fffffff;
    proof {
        let f=x&0x7fffff;
        assert(f<8388608 && lost==(f&((1u32<<d).wrapping_sub(1))) && lost<=f &&
            (part>>23)==exp && (part&0x7fffff)==f.wrapping_sub(lost)) by(bit_vector)
          requires
            m==x&0x7fffffff, exp==m>>23, f==x&0x7fffff,
            part==m.wrapping_sub(lost),lost==m&(1u32<<d).wrapping_sub(1),1<=d<=23;
        assert((lost as u64)==((f as u64)&(1u64<<(d as u64)).wrapping_sub(1))) by(bit_vector)
          requires lost==f&(1u32<<d).wrapping_sub(1),d<=23;
        low_remainder(f as u64,d as u64,lost as u64);
        assert(8388608u64==1u64<<23u32 && 8388608u64>>23u32==1u64) by(bit_vector);
        exact_shift64(1,23,8388608);
        modf_middle(exp as int,f as int,23,127,lost as int);
        assert(((integral&0x7fffffff)>>23)==exp && integral&0x7fffff==f.wrapping_sub(lost))
          by(bit_vector) requires (integral&0x7fffffff)==part,(part>>23)==exp,(part&0x7fffff)==f.wrapping_sub(lost);
        assert((integral&0x7fffff) as int==f as int-lost as int);
        assert(dyadic32(integral)==ieee_units(exp as int,f as int-lost as int,23));
        assert(exact_truncation(dyadic32(x),dyadic32(integral),
             lost as int*pow2((exp as int-1) as nat) as int,unit(23,127)));
    }
    if lost == 0 {
        proof {
            assert((sign&0x7fffffff)==0) by(bit_vector) requires sign==x&0x80000000;
            assert(((sign&0x7fffffff)>>23)==0 && (sign&0x7fffff)==0)
                  by(bit_vector) requires sign==x&0x80000000;
                assert(dyadic32(sign)==0);
            assert(exact_truncation(dyadic32(x),dyadic32(integral),dyadic32(sign),unit(23,127)));
        }
        return (integral,sign);
    }
    let (normalized, shift) = normalize32(lost);
    let ep = exp - shift;
    let fraction = sign | (ep << 23) | (normalized & 0x7fffff);
    assert(fraction >> 31 == x >> 31 &&
        ((fraction & 0x7fffffff) >> 23) == ep &&
        (((fraction & 0x7fffff) | 8388608u32) == normalized)) by (bit_vector)
       requires fraction == (x & 0x80000000u32) | (ep << 23) | (normalized & 0x7fffff),
                ep < 150, 8388608 <= normalized < 16777216;
    proof {
        assert(normalized as u64 == (lost as u64)<<shift && (normalized as u64)>>shift == lost as u64)
          by(bit_vector) requires normalized==lost<<shift,normalized>>shift==lost,shift<=23;
        exact_shift64(lost as u64,shift,normalized as u64);
        assert((fraction&0x7fffff) as int+8388608==normalized as int) by(bit_vector)
          requires ((fraction&0x7fffff)|8388608)==normalized;
        scaled_remainder(exp as int,shift as nat,lost as int,normalized as int);
        assert(dyadic32(fraction)==lost as int*pow2((exp as int-1) as nat) as int);
        assert(exact_truncation(dyadic32(x),dyadic32(integral),dyadic32(fraction),unit(23,127)));
    }
    (integral,fraction)
}
// The intrinsic proposes a position. Test the exact top-bit predicate
// before using it, with a bounded, proved cold fallback.
#[inline(always)]
fn logb_top64(f: u64) -> (k: u32)
    requires 0 < f < 4503599627370496
    ensures k < 52, f >> k == 1
{
    let lz=f.leading_zeros();
    if lz < 64 {
        let k=63-lz;
        if k < 52 && f >> k == 1 { return k; }
    }
    let mut k: u32 = 51;
    assert(f >> (k+1) == 0) by(bit_vector)
        requires k == 51, f < 4503599627370496;
    while f >> k == 0
        invariant 0 < f < 4503599627370496, k < 52, f >> (k+1) == 0
        decreases k,
    {
        assert(k != 0) by(bit_vector) requires f > 0, f >> k == 0;
        k -= 1;
    }
    assert(f >> k == 1) by(bit_vector)
      requires k < 52, f >> k != 0, f >> k.wrapping_add(1) == 0;
    k
}

// tag 0 is normal; 1 is nonzero subnormal; 2 is zero; 3 is infinity; 4 is NaN.
spec fn logb_plan64(bits: u64, out: (u8, i32)) -> bool {
    &&& out.0 <= 4
    &&& out.0 == if (bits >> 52) % 2048 == 0 {
        if bits % 4503599627370496 == 0 {2u8} else {1u8}
    } else if (bits >> 52) % 2048 == 2047 {
        if bits % 4503599627370496 == 0 {3u8} else {4u8}
    } else {0u8}
    &&& out.0 == 0 ==> out.1 as int == ((bits >> 52) % 2048) as int - 1023
    &&& out.0 == 1 ==> -1074 <= out.1 <= -1023
    &&& out.0 == 1 ==> {
        let top = (out.1+1074) as u32;
        (bits % 4503599627370496) >> top == 1
    }
    &&& out.0 == 3 ==> out.1 == i32::MAX
    &&& (out.0 == 2 || out.0 == 4) ==> out.1 == i32::MIN
}
#[inline(always)]
fn logb_bits64(bits: u64) -> (out: (u8, i32))
    ensures logb_plan64(bits, out),
{
    let e = (bits >> 52) & 2047;
    let f = bits & 0xfffffffffffff;
    assert((bits >> 52) & 2047 == (bits >> 52) % 2048 &&
           bits & 0xfffffffffffff == bits % 4503599627370496 &&
           ((bits >> 52) & 2047) <= 2047 &&
           bits & 0xfffffffffffff < 4503599627370496) by(bit_vector);
    if e == 0 {
        if f == 0 { return (2, i32::MIN); }
        let top = logb_top64(f);
        let exp = top as i32 - 1074;
        assert((exp+1074) as u32 == top);
        return (1, exp);
    }
    if e == 2047 {
        return if f == 0 { (3,i32::MAX) } else { (4,i32::MIN) };
    }
    (0, e as i32 - 1023)
}

// The intrinsic proposes a position. Test the exact top-bit predicate
// before using it, with a bounded, proved cold fallback.
#[inline(always)]
fn logb_top32(f: u32) -> (k: u32)
    requires 0 < f < 8388608
    ensures k < 23, f >> k == 1
{
    let lz=f.leading_zeros();
    if lz < 32 {
        let k=31-lz;
        if k < 23 && f >> k == 1 { return k; }
    }
    let mut k: u32 = 22;
    assert(f >> (k+1) == 0) by(bit_vector)
        requires k == 22, f < 8388608;
    while f >> k == 0
        invariant 0 < f < 8388608, k < 23, f >> (k+1) == 0
        decreases k,
    {
        assert(k != 0) by(bit_vector) requires f > 0, f >> k == 0;
        k -= 1;
    }
    assert(f >> k == 1) by(bit_vector)
      requires k < 23, f >> k != 0, f >> k.wrapping_add(1) == 0;
    k
}

spec fn logb_plan32(bits: u32, out: (u8, i32)) -> bool {
    &&& out.0 <= 4
    &&& out.0 == if (bits >> 23) % 256 == 0 {
        if bits % 8388608 == 0 {2u8} else {1u8}
    } else if (bits >> 23) % 256 == 255 {
        if bits % 8388608 == 0 {3u8} else {4u8}
    } else {0u8}
    &&& out.0 == 0 ==> out.1 as int == ((bits >> 23) % 256) as int - 127
    &&& out.0 == 1 ==> -149 <= out.1 <= -127
    &&& out.0 == 1 ==> {
        let top = (out.1+149) as u32;
        (bits % 8388608) >> top == 1
    }
    &&& out.0 == 3 ==> out.1 == i32::MAX
    &&& (out.0 == 2 || out.0 == 4) ==> out.1 == i32::MIN
}
#[inline(always)]
fn logb_bits32(bits: u32) -> (out: (u8, i32))
    ensures logb_plan32(bits, out),
{
    let e = (bits >> 23) & 255;
    let f = bits & 0x7fffff;
    assert((bits >> 23) & 255 == (bits >> 23) % 256 &&
           bits & 0x7fffff == bits % 8388608 &&
           ((bits >> 23) & 255) <= 255 &&
           bits & 0x7fffff < 8388608) by(bit_vector);
    if e == 0 {
        if f == 0 { return (2, i32::MIN); }
        let top = logb_top32(f);
        let exp = top as i32 - 149;
        assert((exp+149) as u32 == top);
        return (1, exp);
    }
    if e == 255 {
        return if f == 0 { (3,i32::MAX) } else { (4,i32::MIN) };
    }
    (0, e as i32 - 127)
}

pub closed spec fn trunc64(bits: u64, whole: u64, frac: u64) -> bool {
    exact_truncation(dyadic64(bits), dyadic64(whole), dyadic64(frac), unit(52, 1023))
}
pub closed spec fn trunc32(bits: u32, whole: u32, frac: u32) -> bool {
    exact_truncation(dyadic32(bits), dyadic32(whole), dyadic32(frac), unit(23, 127))
}

/// # Safety
/// `integral` must point to a valid writable floating-point object.
#[allow(improper_ctypes_definitions)] // The output right is erased (U3).
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn modf(x: f64, integral: *mut f64, Tracked(slot): Tracked<&mut PointsTo<f64>>) -> (r: f64)
    requires old(slot).ptr() == integral,
    ensures
        final(slot).ptr() == integral,
        final(slot).is_init(),
        {
            let bits = f64_to_bits(x);
            let whole = f64_to_bits(final(slot).value());
            let frac = f64_to_bits(r);
            let mag = bits & 0x7fff_ffff_ffff_ffff;
            whole >> 63 == bits >> 63 && frac >> 63 == bits >> 63 &&
                if mag >> 52 == 2047 {
                    whole == bits && frac == if mag == 0x7ff0_0000_0000_0000 {
                        bits & 0x8000_0000_0000_0000
                    } else { bits }
                } else {
                    trunc64(bits, whole, frac)
                }
        },
{
    let bits = encode_binary64(x);
    assert((bits & 0x7fff_ffff_ffff_ffff) >> 52 == 2047 ==>
        (bits & 0x7fff_ffff_ffff_ffff) >= 0x7ff0_0000_0000_0000) by (bit_vector);
    let (whole, frac) = split_frac64(bits);
    ptr_mut_write(integral, Tracked(slot), decode_binary64(whole));
    decode_binary64(frac)
}

/// # Safety
/// `integral` must point to a valid writable floating-point object.
#[allow(improper_ctypes_definitions)] // The output right is erased (U3).
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn modff(x: f32, integral: *mut f32, Tracked(slot): Tracked<&mut PointsTo<f32>>) -> (r: f32)
    requires old(slot).ptr() == integral,
    ensures
        final(slot).ptr() == integral,
        final(slot).is_init(),
        {
            let bits = f32_to_bits(x);
            let whole = f32_to_bits(final(slot).value());
            let frac = f32_to_bits(r);
            let mag = bits & 0x7fff_ffff;
            whole >> 31 == bits >> 31 && frac >> 31 == bits >> 31 &&
                if mag >> 23 == 255 {
                    whole == bits && frac == if mag == 0x7f80_0000 {
                        bits & 0x8000_0000
                    } else { bits }
                } else {
                    trunc32(bits, whole, frac)
                }
        },
{
    let bits = encode_binary32(x);
    assert((bits & 0x7fff_ffff) >> 23 == 255 ==>
        (bits & 0x7fff_ffff) >= 0x7f80_0000) by (bit_vector);
    let (whole, frac) = split_frac32(bits);
    ptr_mut_write(integral, Tracked(slot), decode_binary32(whole));
    decode_binary32(frac)
}

#[cfg(target_arch = "x86_64")]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn nextafter(x: f64, y: f64) -> (r: f64)
    ensures {
        let xb = f64_to_bits(x);
        let yb = f64_to_bits(y);
        let rb = f64_to_bits(r);
        let a = xb & 0x7fff_ffff_ffff_ffff;
        let b = yb & 0x7fff_ffff_ffff_ffff;
        if a > 0x7ff0_0000_0000_0000 || b > 0x7ff0_0000_0000_0000 {
            sse_response64(NAN_ADD, x, y, (r, 0))
        } else if xb == yb || (a == 0 && b == 0) {
            rb == yb
        } else if a == 0 {
            rb & 0x7fff_ffff_ffff_ffff == 1 && rb >> 63 == yb >> 63
        } else {
            rb >> 63 == xb >> 63 && (rb & 0x7fff_ffff_ffff_ffff) as int ==
                if xb >> 63 != yb >> 63 || b < a { a as int - 1 } else { a as int + 1 }
        }
    },
{
    let (bits, effect) = step64(encode_binary64(x), encode_binary64(y));
    let result = decode_binary64(bits);
    match effect {
        1 => return fp_effect64::<NAN_ADD>(x, y).0,
        2 => { fp_effect64::<OVERFLOW_ADD>(x, 0.0); }
        3 => { fp_effect64::<TINY_SQUARES>(x, result); }
        _ => (),
    }
    result
}

#[cfg(target_arch = "x86_64")]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn nextafterf(x: f32, y: f32) -> (r: f32)
    ensures {
        let xb = f32_to_bits(x);
        let yb = f32_to_bits(y);
        let rb = f32_to_bits(r);
        let a = xb & 0x7fff_ffff;
        let b = yb & 0x7fff_ffff;
        if a > 0x7f80_0000 || b > 0x7f80_0000 {
            sse_response32(NAN_ADD, x, y, (r, 0))
        } else if xb == yb || (a == 0 && b == 0) {
            rb == yb
        } else if a == 0 {
            rb & 0x7fff_ffff == 1 && rb >> 31 == yb >> 31
        } else {
            rb >> 31 == xb >> 31 && (rb & 0x7fff_ffff) as int ==
                if xb >> 31 != yb >> 31 || b < a { a as int - 1 } else { a as int + 1 }
        }
    },
{
    let (bits, effect) = step32(encode_binary32(x), encode_binary32(y));
    let result = decode_binary32(bits);
    match effect {
        1 => return fp_effect32::<NAN_ADD>(x, y).0,
        2 => { fp_effect32::<OVERFLOW_ADD>(x, 0.0); }
        3 => { fp_effect32::<TINY_SQUARES>(x, result); }
        _ => (),
    }
    result
}

#[cfg(target_arch = "x86_64")]
pub open spec fn frexp_finite64(bits: u64) -> bool {
    ((bits & 0x7fff_ffff_ffff_ffff) >> 52) != 2047
}

#[cfg(target_arch = "x86_64")]
pub open spec fn frexp_finite32(bits: u32) -> bool {
    ((bits & 0x7fff_ffff) >> 23) != 255
}

#[cfg(target_arch = "x86_64")]
pub closed spec fn frexp_split64(bits: u64, mantissa: u64, exp: i32) -> bool {
    mantissa >> 63 == bits >> 63 &&
    if bits & 0x7fff_ffff_ffff_ffff == 0 {
        mantissa == bits && exp == 0
    } else {
        normalized_fraction(dyadic64(mantissa), 52, 1023) &&
        exact_exp_reconstruction(dyadic64(bits), dyadic64(mantissa), exp as int)
    }
}

#[cfg(target_arch = "x86_64")]
pub closed spec fn frexp_split32(bits: u32, mantissa: u32, exp: i32) -> bool {
    mantissa >> 31 == bits >> 31 &&
    if bits & 0x7fff_ffff == 0 {
        mantissa == bits && exp == 0
    } else {
        normalized_fraction(dyadic32(mantissa), 23, 127) &&
        exact_exp_reconstruction(dyadic32(bits), dyadic32(mantissa), exp as int)
    }
}

/// # Safety
/// Only finite inputs require a writable C int at `expo`.
#[cfg(target_arch = "x86_64")]
#[allow(improper_ctypes_definitions)] // The optional output right is erased (U3).
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn frexp(x: f64, expo: *mut i32, Tracked(slot): Tracked<&mut Option<PointsTo<i32>>>) -> (r: f64)
    requires frexp_finite64(f64_to_bits(x)) ==> (*old(slot)) is Some && (*old(slot))->0.ptr() == expo,
    ensures
        if frexp_finite64(f64_to_bits(x)) {
            (*final(slot)) is Some && (*final(slot))->0.ptr() == expo && (*final(slot))->0.is_init() &&
                frexp_split64(f64_to_bits(x), f64_to_bits(r), (*final(slot))->0.value())
        } else {
            *final(slot) == *old(slot) && f64_to_bits(r) == f64_to_bits(x)
        },
{
    let (bits, e, subnormal) = split_exp64(encode_binary64(x));
    if subnormal {
        fp_effect64::<SCALE>(x, decode_binary64(0x43f0000000000000));
    }
    if let Some(value) = e {
        let tracked mut cell = slot.tracked_take();
        ptr_mut_write(expo, Tracked(&mut cell), value);
        proof { *slot = Some(cell); }
    }
    decode_binary64(bits)
}

/// # Safety
/// Only finite inputs require a writable C int at `expo`.
#[cfg(target_arch = "x86_64")]
#[allow(improper_ctypes_definitions)] // The optional output right is erased (U3).
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn frexpf(x: f32, expo: *mut i32, Tracked(slot): Tracked<&mut Option<PointsTo<i32>>>) -> (r: f32)
    requires frexp_finite32(f32_to_bits(x)) ==> (*old(slot)) is Some && (*old(slot))->0.ptr() == expo,
    ensures
        if frexp_finite32(f32_to_bits(x)) {
            (*final(slot)) is Some && (*final(slot))->0.ptr() == expo && (*final(slot))->0.is_init() &&
                frexp_split32(f32_to_bits(x), f32_to_bits(r), (*final(slot))->0.value())
        } else {
            *final(slot) == *old(slot) && f32_to_bits(r) == f32_to_bits(x)
        },
{
    let (bits, e, subnormal) = split_exp32(encode_binary32(x));
    if subnormal {
        fp_effect32::<SCALE>(x, decode_binary32(0x5f800000));
    }
    if let Some(value) = e {
        let tracked mut cell = slot.tracked_take();
        ptr_mut_write(expo, Tracked(&mut cell), value);
        proof { *slot = Some(cell); }
    }
    decode_binary32(bits)
}

#[cfg(target_arch = "x86_64")]
spec fn logb_observed64(x: f64, r: f64, plan: (u8, i32)) -> bool {
    if plan.0 >= 3 {
        sse_response64(SQUARE, x, 0.0, (r, 0))
    } else if plan.0 == 0 {
        float_cast_spec(plan.1, r)
    } else {
        (sse_response64(ZERO_TEST, x, 0.0, (0.0, 1)) &&
            sse_response64(NEG_RECIP_SQUARE, x, 0.0, (r, 0))) ||
        (sse_response64(ZERO_TEST, x, 0.0, (0.0, 0)) && float_cast_spec(plan.1, r))
    }
}

#[cfg(target_arch = "x86_64")]
spec fn logb_observed32(x: f32, r: f32, plan: (u8, i32)) -> bool {
    if plan.0 >= 3 {
        sse_response32(SQUARE, x, 0.0, (r, 0))
    } else if plan.0 == 0 {
        float_cast_spec(plan.1, r)
    } else {
        (sse_response32(ZERO_TEST, x, 0.0, (0.0, 1)) &&
            sse_response32(NEG_RECIP_SQUARE, x, 0.0, (r, 0))) ||
        (sse_response32(ZERO_TEST, x, 0.0, (0.0, 0)) && float_cast_spec(plan.1, r))
    }
}

#[cfg(target_arch = "x86_64")]
pub closed spec fn logb_result64(x: f64, r: f64) -> bool {
    exists|p: (u8, i32)| #[trigger] logb_plan64(f64_to_bits(x), p) && logb_observed64(x, r, p)
}

#[cfg(target_arch = "x86_64")]
pub closed spec fn logb_result32(x: f32, r: f32) -> bool {
    exists|p: (u8, i32)| #[trigger] logb_plan32(f32_to_bits(x), p) && logb_observed32(x, r, p)
}

#[cfg(target_arch = "x86_64")]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn logb(x: f64) -> (r: f64)
    ensures logb_result64(x, r),
{
    let (kind, exp) = logb_bits64(encode_binary64(x));
    let r = if kind >= 3 {
        fp_effect64::<SQUARE>(x, 0.0).0
    } else if kind == 0 {
        exp as f64
    } else {
        // The comparison observes MXCSR.DAZ before selecting the native division.
        let (_, zero) = fp_effect64::<ZERO_TEST>(x, 0.0);
        if zero != 0 { fp_effect64::<NEG_RECIP_SQUARE>(x, 0.0).0 }
        else { exp as f64 }
    };
    r
}

#[cfg(target_arch = "x86_64")]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn logbf(x: f32) -> (r: f32)
    ensures logb_result32(x, r),
{
    let (kind, exp) = logb_bits32(encode_binary32(x));
    let r = if kind >= 3 {
        fp_effect32::<SQUARE>(x, 0.0).0
    } else if kind == 0 {
        exp as f32
    } else {
        let (_, zero) = fp_effect32::<ZERO_TEST>(x, 0.0);
        if zero != 0 { fp_effect32::<NEG_RECIP_SQUARE>(x, 0.0).0 }
        else { exp as f32 }
    };
    r
}

}

#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn nextafter(x: f64, y: f64) -> f64 {
    let (bits, effect) = step64(x.to_bits(), y.to_bits());
    let result = f64::from_bits(bits);
    match effect {
        1 => return add64(x, y),
        2 => {
            add64(x, x);
        }
        3 => {
            add64(mul64(x, x), mul64(result, result));
        }
        _ => (),
    }
    result
}

#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// `expo` must be a valid writable C int when the input is finite.
pub unsafe extern "C" fn frexp(x: f64, expo: *mut i32) -> f64 {
    let (bits, e, subnormal) = split_exp64(x.to_bits());
    if subnormal {
        mul64(x, f64::from_bits(0x43f0000000000000));
    }
    if let Some(value) = e {
        unsafe {
            expo.write(value);
        }
    }
    f64::from_bits(bits)
}

#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn nextafterf(x: f32, y: f32) -> f32 {
    let (bits, effect) = step32(x.to_bits(), y.to_bits());
    let result = f32::from_bits(bits);
    match effect {
        1 => return add32(x, y),
        2 => {
            add32(x, x);
        }
        3 => {
            add32(mul32(x, x), mul32(result, result));
        }
        _ => (),
    }
    result
}

#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// `expo` must be a valid writable C int when the input is finite.
pub unsafe extern "C" fn frexpf(x: f32, expo: *mut i32) -> f32 {
    let (bits, e, subnormal) = split_exp32(x.to_bits());
    if subnormal {
        mul32(x, f32::from_bits(0x5f800000));
    }
    if let Some(value) = e {
        unsafe {
            expo.write(value);
        }
    }
    f32::from_bits(bits)
}

// Do not write MXCSR manually; a real operation preserves sticky flags and
// has the native enabled-exception behavior of the pinned implementation.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn raise_invalid_logb() {
    unsafe {
        asm!("divss {x}, {x}", x = inout(xmm_reg) 0.0f32 => _,
             options(nomem, nostack));
    }
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn raise_invalid_logb() {
    div32(0.0, 0.0);
}

#[cfg(target_arch = "aarch64")]
macro_rules! logb_exports {
    ($i:ident, $l:ident, $split:ident, $f:ty, $mul:ident, $zero:ident, $div:ident) => {
        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub extern "C" fn $i(x: $f) -> i32 {
            let (kind, exp) = $split(x.to_bits());
            if kind >= 2 {
                raise_invalid_logb();
            }
            exp
        }

        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub extern "C" fn $l(x: $f) -> $f {
            let (kind, exp) = $split(x.to_bits());
            if kind >= 3 {
                return $mul(x, x);
            }
            if kind != 0 && $zero(x) {
                return $div(-1.0, $mul(x, x));
            }
            exp as $f // always exactly representable
        }
    };
}

#[cfg(target_arch = "x86_64")]
macro_rules! ilogb_export {
    ($i:ident, $split:ident, $f:ty) => {
        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub extern "C" fn $i(x: $f) -> i32 {
            let (kind, exp) = $split(x.to_bits());
            if kind >= 2 {
                raise_invalid_logb();
            }
            exp
        }
    };
}
#[cfg(target_arch = "x86_64")]
ilogb_export!(ilogb, logb_bits64, f64);
#[cfg(target_arch = "x86_64")]
ilogb_export!(ilogbf, logb_bits32, f32);
#[cfg(target_arch = "aarch64")]
logb_exports!(ilogb, logb, logb_bits64, f64, mul64, zero64, div64);
#[cfg(target_arch = "aarch64")]
logb_exports!(ilogbf, logbf, logb_bits32, f32, mul32, zero32, div32);
