#![no_std]
// AArch64 has a correctly rounded fused instruction, so the integer kernel is
// only compiled there, not reachable.
#![cfg_attr(target_arch = "aarch64", allow(dead_code))]
// Native Rust port of the generic musl 1.2.6 fma algorithm (MIT).
// Integer product and alignment retain sticky bits; explicit SSE2 arithmetic
// follows the pinned baseline x86-64 rounding/exception sequence.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
#[cfg(target_arch = "x86_64")]
unsafe extern "C" {
    fn scalbn(x: f64, n: i32) -> f64;
}
verus! {
#[allow(unused_imports)]
use vstd::bits::*;
#[allow(unused_imports)]
use vstd::arithmetic::power2::*;
#[allow(unused_imports)]
use vstd::arithmetic::div_mod::lemma_fundamental_div_mod;
proof fn jam_tail(x:u128,s:u32)
 requires 0<s<128,
 ensures (x<<(128u32-s))!=0 <==> (x as int)%(pow2(s as nat) as int)!=0,
{
    let sw=s as u128;
    let base=1u128<<sw;
    let mask=base.wrapping_sub(1);
    assert(base>>sw==1u128 && base>0) by(bit_vector)
        requires base==1u128<<sw, sw<128;
    lemma_u128_mul_pow2_le_max_iff_max_shr(1,sw,u128::MAX);
    assert((u128::MAX>>sw)>=1) by(bit_vector) requires sw<128;
    lemma_u128_shl_is_mul(1,sw);
    assert(base as int==pow2(s as nat) as int);
    lemma_u128_low_bits_mask_is_mod(x,s as nat);
    lemma_low_bits_mask_values();
    assert(mask as int==(pow2(s as nat) as int)-1);
    assert((x&mask)!=0 <==> (x<<128u32.wrapping_sub(s))!=0) by(bit_vector)
        requires 0<s<128, sw==s as u128, base==1u128<<sw, mask==base.wrapping_sub(1);
}

#[inline(always)]
fn mantissa(x:u64)->(r:u64)
 ensures 0x20000000000000<=r<0x40000000000000, r%2==0,
         r==(((x&0xfffffffffffff)+0x10000000000000)*2),
{
    let fraction=x&0xfffffffffffff;
    assert(fraction <= 0xfffffffffffff) by(bit_vector) requires fraction==x&0xfffffffffffff;
    let r=(fraction+0x10000000000000)*2;
    assert(r%2==0);
    r
}
#[inline(always)]
fn product(x:u64,y:u64)->(r:u128)
 requires 0x20000000000000<=x<0x40000000000000,0x20000000000000<=y<0x40000000000000,
 ensures r==(x as int)*(y as int),
         0x400000000000000000000000000<=r<0x1000000000000000000000000000,
{
    assert(0x400000000000000000000000000<=(x as int)*(y as int)<
            0x1000000000000000000000000000) by(nonlinear_arith)
       requires 0x20000000000000<=x<0x40000000000000,0x20000000000000<=y<0x40000000000000;
    (x as u128)*(y as u128)
}
#[inline(always)]
fn jam(x:u128,s:u32)->(r:u128)
 requires 0<s<128,
 ensures r>>1==(x>>s)>>1,
     r&1==if ((x>>s)&1!=0 || (x<<(128u32-s))!=0) {1u128} else {0u128},
     (r as int)*(pow2(s as nat) as int)-(pow2(s as nat) as int) < (x as int),
     (x as int) < (r as int)*(pow2(s as nat) as int)+(pow2(s as nat) as int),
     ((r as int)*(pow2(s as nat) as int)==x as int)
       <==> (x as int)%(pow2(s as nat) as int)==0,
     r as int=={
        let base=pow2(s as nat) as int;
        let q=(x as int)/base;
        if (x as int)%base!=0 && q%2==0 {q+1}else{q}
     },
{
    let q=x>>s;
    let sticky=((x<<(128-s))!=0) as u128;
    let r=q|sticky;
    assert((r>>1==q>>1) &&
      (r&1==if q&1!=0||sticky!=0 {1u128}else{0u128})) by(bit_vector)
       requires r==q|sticky,sticky<=1;
    proof {
        jam_tail(x,s);
        assert(x>>s==x>>(s as u128)) by(bit_vector);
        lemma_u128_shr_is_div(x,s as u128);
        assert(q as int==(x as int)/(pow2(s as nat) as int));
        assert(q&1==q%2) by(bit_vector);
        assert(r==if sticky!=0 && q&1==0 {q.wrapping_add(1)}else{q})
            by(bit_vector) requires r==q|sticky,sticky<=1;
        assert(q<u128::MAX) by(bit_vector) requires q==x>>s, 0<s<128;
        let base=pow2(s as nat) as int;
        let xi=x as int;
        let qi=q as int;
        let ri=r as int;
        let rem=xi%base;
        lemma_pow2_pos(s as nat);
        lemma_fundamental_div_mod(xi,base);
        assert(xi==qi*base+rem && 0<=rem<base);
        assert(ri==qi || (ri==qi+1 && rem>0));
        if ri==qi+1 {
            assert(ri*base==qi*base+base) by(nonlinear_arith)
                requires ri==qi+1;
        }

    }
    r
}
#[inline(always)]
fn min_subnormal_marker(x:u64)->(r:u64)
 requires 1u64<<62<=x<1u64<<63,
 ensures 1u64<<62<=r<1u64<<63, r&1==x&1|(x>>1)&1,
         (r&0x3ffffffffffffffe)==((x>>1)&0x3ffffffffffffffe),
{
    let r=x>>1|(x&1)|1u64<<62;
    assert(1u64<<62<=r<1u64<<63 && r&1==x&1|(x>>1)&1 &&
          r&0x3ffffffffffffffe==(x>>1)&0x3ffffffffffffffe) by(bit_vector)
        requires r==x>>1|(x&1)|1u64<<62, 1u64<<62<=x<1u64<<63;
    r
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! op { ($n:ident,$i:literal) => {
    #[inline(always)] fn $n(mut x:f64,y:f64)->f64{
        unsafe {asm!(concat!($i," {x},{y}"),x=inout(xmm_reg)x,y=in(xmm_reg)y,options(nostack,nomem,preserves_flags));}
        x
    }
};}
#[cfg(target_arch = "x86_64")]
op!(mul, "mulsd");
#[cfg(target_arch = "x86_64")]
op!(add, "addsd");
#[cfg(target_arch = "x86_64")]
op!(sub, "subsd");
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn cvt(x: i64) -> f64 {
    let r;
    unsafe {
        asm!("cvtsi2sd {r},{x}",r=lateout(xmm_reg)r,x=in(reg)x,options(nostack,nomem,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow_widen(x: f64) -> f64 {
    let mut r = x;
    unsafe {
        asm!("cvtsd2ss {r},{r}","cvtss2sd {r},{r}",r=inout(xmm_reg)r,options(nostack,nomem,preserves_flags));
    }
    r
}
struct Num {
    m: u64,
    e: i32,
    neg: bool,
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn norm(x: f64) -> Num {
    let mut w = x.to_bits();
    let neg = w >> 63 != 0;
    let mut e = ((w >> 52) & 2047) as i32;
    if e == 0 {
        w = mul(x, f64::from_bits(0x43e0000000000000)).to_bits();
        e = ((w >> 52) & 2047) as i32;
        e = if e == 0 { 2048 } else { e - 63 };
    }
    Num {
        m: mantissa(w),
        e: e - 1076,
        neg,
    }
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn with_sign(x: u64, negative: bool) -> i64 {
    let i = x as i64;
    if negative { i.wrapping_neg() } else { i }
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn fma(x: f64, y: f64, z: f64) -> f64 {
    let nx = norm(x);
    let ny = norm(y);
    let nz = norm(z);
    if nx.e >= 971 || ny.e >= 971 {
        return add(mul(x, y), z);
    }
    if nz.e >= 971 {
        return if nz.e > 971 { mul(x, y) } else { z };
    }
    let mut p = product(nx.m, ny.m);
    let mut e = nx.e + ny.e;
    let mut d = nz.e - e;
    let zh;
    if d > 0 {
        if d < 64 {
            zh = (nz.m as u128) << d;
        } else {
            zh = (nz.m as u128) << 64;
            e = nz.e - 64;
            d -= 64;
            if d >= 64 {
                p = 1;
            } else if d > 0 {
                p = jam(p, d as u32);
            }
        }
    } else {
        d = -d;
        zh = if d == 0 {
            nz.m as u128
        } else if d < 64 {
            jam(nz.m as u128, d as u32)
        } else {
            1
        };
    }
    let mut neg = nx.neg ^ ny.neg;
    let mut nonzero = true;
    if neg == nz.neg {
        p = p.wrapping_add(zh);
    } else {
        p = p.wrapping_sub(zh);
        if p >> 127 != 0 {
            p = p.wrapping_neg();
            neg = !neg;
        }
        nonzero = p >> 64 != 0;
    }
    let lo = p as u64;
    let hi = (p >> 64) as u64;
    let rounded = if nonzero {
        e += 64;
        d = hi.leading_zeros() as i32 - 1;
        hi.wrapping_shl(d as u32)
            | lo.wrapping_shr((64 - d) as u32)
            | ((lo.wrapping_shl(d as u32) != 0) as u64)
    } else if lo != 0 {
        d = lo.leading_zeros() as i32 - 1;
        if d < 0 { (lo >> 1) | (lo & 1) } else { lo << d }
    } else {
        return add(mul(x, y), z);
    };
    e -= d;
    let mut r = cvt(with_sign(rounded, neg));
    if e < -1084 {
        if e == -1085 {
            let c = if neg {
                -(0x8000000000000000u64 as f64)
            } else {
                0x8000000000000000u64 as f64
            };
            if r == c {
                let fmin = mul(f64::from_bits(0x341ffffff0000000), r);
                return mul(f64::from_bits(0x07f0000000000000), narrow_widen(fmin));
            }
            if rounded << 53 != 0 {
                r = cvt(with_sign(min_subnormal_marker(rounded), neg));
                r = sub(add(r, r), c);
                let t = mul(f64::from_bits(0x07f0000000000000), r);
                r = add(mul(mul(t, t), sub(r, r)), r);
            }
        } else {
            let i = ((rounded >> 10) | ((rounded << 54 != 0) as u64)) << 10;
            r = cvt(with_sign(i, neg));
        }
    }
    unsafe { scalbn(r, e) }
}

#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
pub extern "C" fn fma(x: f64, y: f64, z: f64) -> f64 {
    crate::arch::fp::fma64(x, y, z)
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
