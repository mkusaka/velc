//! Native binary32 power. Scalar Arm MIT algorithm as pinned by musl 1.2.6.
//! Existing verified exp2 table is reused; no symbol forwarding to another libc.
use super::{add, addf, divf, exp_scale, float_bits, mul, mulf, narrow, sub, subf, widen};
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::bits64 as dbl_bits;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
const POW_LOG:[u64;32]=[0x3ff661ec79f8f3be, 0xbfdefec65b963019, 0x3ff571ed4aaf883d, 0xbfdb0b6832d4fca4, 0x3ff49539f0f010b0, 0xbfd7418b0a1fb77b, 0x3ff3c995b0b80385, 0xbfd39de91a6dcf7b, 0x3ff30d190c8864a5, 0xbfd01d9bf3f2b631, 0x3ff25e227b0b8ea0, 0xbfc97c1d1b3b7af0, 0x3ff1bb4a4a1a343f, 0xbfc2f9e393af3c9f, 0x3ff12358f08ae5ba, 0xbfb960cbbf788d5c, 0x3ff0953f419900a7, 0xbfaa6f9db6475fce, 0x3ff0000000000000, 0x0000000000000000, 0x3fee608cfd9a47ac, 0x3fb338ca9f24f53d, 0x3feca4b31f026aa0, 0x3fc476a9543891ba, 0x3feb2036576afce6, 0x3fce840b4ac4e4d2, 0x3fe9c2d163a1aa2d, 0x3fd40645f0c6651c, 0x3fe886e6037841ed, 0x3fd88e9c2c1b9ff8, 0x3fe767dcf5534862, 0x3fdce0a44eb17bcc];

#[inline(always)]
fn log_split_pow(x:u32)->(r:(i32,u32,u64,u64))
    ensures {
      let delta=x.wrapping_sub(0x3f330000);
      let j=(delta>>19)%16;
      r.0==(delta as i32)>>23 && 0x3f330000<=r.1<0x3fb30000 &&
      r.1==x.wrapping_sub(delta&0xff800000) &&
      r.1.wrapping_add((r.0 as u32)<<23)==x &&
      r.2==POW_LOG[(2*j) as int] && r.3==POW_LOG[(2*j+1) as int]
    },
{
    let d=x.wrapping_sub(0x3f330000);
    let k=(d as i32)>>23;
    let z=x.wrapping_sub(d&0xff800000);
    assert(((d>>19)&15)==(d>>19)%16 && ((d>>19)&15)<16) by(bit_vector);
    assert(0x3f330000<=z<0x3fb30000 && z.wrapping_add((k as u32)<<23)==x) by(bit_vector)
      requires d==x.wrapping_sub(0x3f330000),k==(d as i32)>>23,z==x.wrapping_sub(d&0xff800000);
    let i=2*((d>>19)&15) as usize;
    (k,z,POW_LOG[i],POW_LOG[i+1])
}

#[inline(always)]
fn parity(y:u32)->(r:u8)
    ensures {
        let e=(y>>23)&255;
        if e<127 {r==0} else if e>150 {r==2}
        else {
            let s=(150u32-e) as u32;
            let u=1u32<<s;
            r==if y%u!=0 {0u8}else if y&u!=0 {1u8}else{2u8}
        }
    },
{
    let e=y>>23&255;
    if e<127 {return 0;}
    if e>150 {return 2;}
    let s=150-e;
    let u=1u32<<s;
    assert(u>0) by(bit_vector) requires s<=23,u==1u32<<s;
    assert(y%(1u32<<s)==y&((1u32<<s).wrapping_sub(1))) by(bit_vector) requires s<=23;
    if y&(u-1)!=0 {0} else if y&u!=0 {1} else {2}
}

#[inline(always)]
fn special(x:u32,y:u32)->(r:u8)
    ensures {
      let a=x%0x80000000;
      let b=y%0x80000000;
      r==if b==0 {1u8}
         else if b>=0x7f800000 {
            if x==0x3f800000 {1}
            else if a>0x7f800000 || b>0x7f800000 {2}
            else if a==0x3f800000 {1}
            else if (a<0x3f800000)==(y<0x80000000) {3}
            else {4}
         } else if a==0 || a>=0x7f800000 {5}
         else {0}
    },
{
    let a=x&0x7fffffff;
    let b=y&0x7fffffff;
    assert(a==x%0x80000000 && b==y%0x80000000) by(bit_vector)
        requires a==x&0x7fffffff,b==y&0x7fffffff;
    if b==0 {1}
    else if b>=0x7f800000 {
       if x==0x3f800000 {1}
       else if a>0x7f800000 || b>0x7f800000 {2}
       else if a==0x3f800000 {1}
       else if (a<0x3f800000)==(y<0x80000000) {3}
       else {4}
    } else if a==0 || a>=0x7f800000 {5}
    else {0}
}
#[inline(always)]
fn pow_exponent(v:u64)->(r:u8)
    ensures {
       let a=v%0x8000000000000000;
       r==if (a>>47)<0x80bf {0u8}
        else if v<0x8000000000000000 && v>0x405fffffffd1d571 {1u8}
        else if v>=0xc062c00000000000 {2u8}
        else {0u8}
    },
{
    let a=(v>>47)&0xffff;
    assert(a==(v%0x8000000000000000)>>47) by(bit_vector) requires a==(v>>47)&0xffff;
    if a<0x80bf {0}
    else if v<0x8000000000000000 && v>0x405fffffffd1d571 {1}
    else if v>=0xc062c00000000000 {2}
    else {0}
}
#[inline(always)]
fn scale_key(x:u64,negative:bool)->(out:u64)
    ensures out%32==x%32, out<<47 == if negative{(x<<47)^0x8000000000000000}else{x<<47}
{
    let out=x.wrapping_add(if negative{65536}else{0});
    assert(out%32==x%32 && out<<47 == if negative{(x<<47)^0x8000000000000000}else{x<<47}) by(bit_vector)
      requires out==x.wrapping_add(if negative{65536}else{0});
    out
}
}

#[inline(always)]
fn log2_inline(x: u32) -> f64 {
    let (k, z, invc, logc) = log_split_pow(x);
    let r = sub(mul(widen(f32::from_bits(z)), f64::from_bits(invc)), 1.0);
    let base = add(f64::from_bits(logc), k as f64);
    let r2 = mul(r, r);
    let upper = add(
        mul(f64::from_bits(0x3fd27616c9496e0b), r),
        f64::from_bits(0xbfd71969a075c67a),
    );
    let middle = add(
        mul(f64::from_bits(0x3fdec70a6ca7badd), r),
        f64::from_bits(0xbfe7154748bef6c8),
    );
    let r4 = mul(r2, r2);
    let lower = add(mul(f64::from_bits(0x3ff71547652ab82b), r), base);
    add(mul(upper, r4), add(mul(middle, r2), lower))
}

#[inline(always)]
fn exp2_inline(x: f64, negative: bool) -> f32 {
    let shift = f64::from_bits(0x42e8000000000000);
    let kd = add(x, shift);
    let i = kd.to_bits();
    let z = sub(x, sub(kd, shift));
    let c0 = f64::from_bits(0x3fac6af84b912394);
    let c1 = f64::from_bits(0x3fcebfce50fac4f3);
    let c2 = f64::from_bits(0x3fe62e42ff0c52d6);
    let hi = add(mul(c0, z), c1);
    let z2 = mul(z, z);
    let lo = add(mul(c2, z), 1.0);
    let scale = f64::from_bits(exp_scale(scale_key(i, negative)));
    narrow(mul(add(mul(hi, z2), lo), scale))
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn dbl_bits(x: f64) -> u64 {
    let r;
    unsafe {
        asm!("movq {r}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn powf(x: f32, y: f32) -> f32 {
    let xk = float_bits(x);
    let yk = float_bits(y);
    match special(xk, yk) {
        1 => return 1.0,
        2 => return addf(x, y), // source operand order in the pinned ELF
        3 => return 0.0,
        4 => return mulf(y, y),
        5 => {
            let mut a = mulf(x, x);
            if xk >> 31 != 0 && parity(yk) == 1 {
                a = -a;
            }
            return if yk >> 31 != 0 { divf(1.0, a) } else { a };
        }
        _ => {}
    }
    let mut negative = false;
    if xk >> 31 != 0 {
        let n = parity(yk);
        if n == 0 {
            let z = subf(x, x);
            return divf(z, z);
        }
        negative = n == 1;
    }
    let mut a = xk & 0x7fffffff;
    if a < 0x00800000 {
        a = (float_bits(mulf(x, 8388608.0)) & 0x7fffffff).wrapping_sub(23 << 23);
    }
    let x = mul(widen(y), log2_inline(a));
    match pow_exponent(dbl_bits(x)) {
        1 => {
            let t = f32::from_bits(0x70000000);
            mulf(if negative { -t } else { t }, t)
        }
        2 => {
            let t = f32::from_bits(0x10000000);
            mulf(if negative { -t } else { t }, t)
        }
        _ => exp2_inline(x, negative),
    }
}
