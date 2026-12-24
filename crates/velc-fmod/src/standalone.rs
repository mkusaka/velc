#![allow(clippy::manual_range_contains)] // Directly stating proved intervals.
#![no_std]
//! Exact binary remainder with checked modular arithmetic.
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{div32, div64, mul32, mul64};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
verus! {
#[allow(unused_imports)] // Proof-only imports are erased from ordinary Rust.
use vstd::bits::*;
#[allow(unused_imports)] // Proof-only imports are erased from ordinary Rust.
use vstd::arithmetic::{div_mod::*,power2::*};
#[inline(always)]
fn residue(x:u64,y:u64,shift:u32)->(r:u64)
    requires y>0, x < 0x20000000000000, y < 0x20000000000000, shift<=2046
    ensures r<y, r as int == (x as int * pow2(shift as nat)) % y as int
{
    let mut r=x%y;
    let mut done=0u32;
    proof { lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2); }
    while done<shift && r!=0
        invariant y>0, y<0x20000000000000, x<0x20000000000000, shift<=2046,
          done<=shift, r<y, r as int==(x as int * pow2(done as nat)) % y as int
        decreases shift-done
    {
        let n=if shift-done>=11 {11} else {shift-done};
        assert(0<n<=11);
        proof {
            lemma_pow2_adds(done as nat,n as nat);
        }
        assert(r <= u64::MAX >> n) by (bit_vector)
           requires n<=11, r<0x20000000000000;
        proof { lemma_u64_mul_pow2_le_max_iff_max_shr(r,n as u64,u64::MAX); lemma_u64_shl_is_mul(r,n as u64); }
        let v=r<<n;
        assert(v==r<<(n as u64)) by (bit_vector) requires v==r<<n;
        assert(v as int==r as int * pow2(n as nat));
        proof { lemma_mul_mod_noop_left(x as int * pow2(done as nat),pow2(n as nat) as int,y as int); }
        assert((r as int*pow2(n as nat)) % y as int ==
            ((x as int*pow2(done as nat))*pow2(n as nat)) % y as int);
        assert(x as int * (pow2(done as nat) * pow2(n as nat)) as int ==
            (x as int * pow2(done as nat))*pow2(n as nat)) by(nonlinear_arith);
        r=v%y;
        done+=n;
    }
    if done<shift {
        proof {
            lemma_pow2_adds(done as nat,(shift-done) as nat);
            lemma_mul_mod_noop_left(x as int * pow2(done as nat), pow2((shift-done) as nat) as int,y as int);
        }
        assert(x as int * (pow2(done as nat) * pow2((shift-done) as nat)) as int ==
             (x as int * pow2(done as nat)) * pow2((shift-done) as nat)) by(nonlinear_arith);
        assert(r==0);
        assert(r as int * pow2((shift-done) as nat)==0) by(nonlinear_arith) requires r==0;
        proof { lemma_small_mod(0,y as nat); }
        assert((r as int * pow2((shift-done) as nat)) % y as int == 0);
        assert((r as int * pow2((shift-done) as nat)) % y as int ==
           ((x as int * pow2(done as nat)) * pow2((shift-done) as nat)) % y as int);
        assert((x as int * pow2(shift as nat)) % y as int == 0);
    }
    r
}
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

#[inline(always)]
fn compute64(x:u64,y:u64)->(r:(u64,u32))
    ensures {
       let a=x & 0x7fffffffffffffff; let b=y & 0x7fffffffffffffff;
       if b==0 || b>0x7ff0000000000000 || a>=0x7ff0000000000000 { r.1==1 }
       else if a<b { r==(x,0u32) }
       else if a==b { r.1==2 }
       else {
          let ex=a>>52; let ey=b>>52;
          let ax=(a & 0xfffffffffffff) as int + if ex==0 {0int} else {4503599627370496int};
          let by=(b & 0xfffffffffffff) as int + if ey==0 {0int} else {4503599627370496int};
          let scale=((if ex==0 {0int} else {ex as int-1})-(if ey==0 {0int} else {ey as int-1})) as nat;
          let d=(ax*pow2(scale))%by;
          if d==0 {r.1==2}
          else {
            let out=r.0 & 0x7fffffffffffffff; let e=out>>52;
            r.1==0 && r.0>>63==x>>63 &&
            if e==0 {
               out as int == d*pow2((if ey==0 {0int} else {ey as int-1}) as nat)
            } else {
               let sh=(ey as int-e as int) as u32;
               ey>=e && sh<=52 &&
               (((out & 0xfffffffffffff) | 4503599627370496u64) >> sh) as int == d &&
               ((((out & 0xfffffffffffff) | 4503599627370496u64) as int) == d*pow2(sh as nat))
            }
          }
       }
    },
{
    let a=x & 0x7fffffffffffffffu64; let b=y & 0x7fffffffffffffffu64;
    if b==0 || b>0x7ff0000000000000 || a>=0x7ff0000000000000 {return (0,1);}
    if a<b {return (x,0);}
    if a==b {return (0,2);}
    let ex=a>>52; let ey=b>>52;
    assert(ex>=ey && ex<=2046) by (bit_vector)
      requires a>b, a<0x7ff0000000000000, ex==a>>52, ey==b>>52;
    let aa=if ex==0 {a} else {(a & 0xfffffffffffff) | 4503599627370496};
    let bb=if ey==0 {b} else {(b & 0xfffffffffffff) | 4503599627370496};
    assert(aa<9007199254740992 && 0<bb<9007199254740992 &&
       aa as int == (a & 0xfffffffffffff) as int + if ex==0 {0int} else {4503599627370496int} &&
       bb as int == (b & 0xfffffffffffff) as int + if ey==0 {0int} else {4503599627370496int}) by (bit_vector)
       requires ex==a>>52, ey==b>>52, b>0,
          aa==if ex==0 {a} else {(a & 0xfffffffffffff) | 4503599627370496},
          bb==if ey==0 {b} else {(b & 0xfffffffffffff) | 4503599627370496};
    let nx=ex.saturating_sub(1) as u32; let ny=ey.saturating_sub(1) as u32;
    let d=residue(aa,bb,nx-ny);
    if d==0 {return (0,2);}
    let (normal,shift)=if d<4503599627370496 {normalize64(d)} else {
       assert(d >> 0u32==d && d << 0u32==d) by (bit_vector);
       (d,0u32)
    };
    assert(normal==d<<shift && normal>>shift==d && shift<=52 && 4503599627370496<=normal<9007199254740992);
    assert(d <= u64::MAX >> shift) by (bit_vector)
       requires normal >> shift == d, shift <= 52;
    proof { lemma_u64_mul_pow2_le_max_iff_max_shr(d,shift as u64,u64::MAX); lemma_u64_shl_is_mul(d,shift as u64); }
    let sign=x & 0x8000000000000000u64;
    if ny<shift {
       // Output lies below the implicit-leading-bit threshold.
       assert(d <= u64::MAX >> ny) by (bit_vector) requires ny<shift, shift<=52, normal >> shift == d;
       proof { lemma_u64_mul_pow2_le_max_iff_max_shr(d,ny as u64,u64::MAX); lemma_u64_shl_is_mul(d,ny as u64); }
       let out=d<<ny;
       assert(out<4503599627370496) by (bit_vector)
         requires ny<shift, shift<=52, normal==d<<shift, normal<9007199254740992, normal>>shift==d, out==d<<ny;
       let bits=sign | out;
       assert(bits & 0x7fffffffffffffff==out && bits>>63==x>>63 && out>>52==0)
         by (bit_vector) requires out<4503599627370496, bits==(x & 0x8000000000000000u64) | out;
       return (bits,0);
    }
    assert(ey == 0 ==> b<4503599627370496) by (bit_vector) requires ey==b>>52;
    assert(ey == 0 ==> d<4503599627370496);
    assert(ey == 0 ==> ny==0 && shift>0);
    assert(ey!=0);
    let e=ny-shift+1;
    assert((ey as int-e as int) as nat==shift as nat);
    let out=(normal & 0xfffffffffffff) | ((e as u64)<<52);
    let bits=sign | out;
    assert(bits>>63==x>>63 && bits & 0x7fffffffffffffff == out &&
        out>>52==e as u64 && ((out & 0xfffffffffffff) | 4503599627370496) == normal) by (bit_vector)
      requires e<=2046, 4503599627370496<=normal<9007199254740992,
               out==(normal & 0xfffffffffffff) | ((e as u64)<<52), bits==(x & 0x8000000000000000u64) | out;
    assert((normal as int) == d as int*pow2(shift as nat));
    (bits,0)
}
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

#[inline(always)]
fn compute32(x:u32,y:u32)->(r:(u32,u32))
    ensures {
       let a=x & 0x7fffffff; let b=y & 0x7fffffff;
       if b==0 || b>0x7f800000 || a>=0x7f800000 { r.1==1 }
       else if a<b { r==(x,0u32) }
       else if a==b { r.1==2 }
       else {
          let ex=a>>23; let ey=b>>23;
          let ax=(a & 0x7fffff) as int + if ex==0 {0int} else {8388608int};
          let by=(b & 0x7fffff) as int + if ey==0 {0int} else {8388608int};
          let scale=((if ex==0 {0int} else {ex as int-1})-(if ey==0 {0int} else {ey as int-1})) as nat;
          let d=(ax*pow2(scale))%by;
          if d==0 {r.1==2}
          else {
            let out=r.0 & 0x7fffffff; let e=out>>23;
            r.1==0 && r.0>>31==x>>31 &&
            if e==0 {
               out as int == d*pow2((if ey==0 {0int} else {ey as int-1}) as nat)
            } else {
               let sh=(ey as int-e as int) as u32;
               ey>=e && sh<=23 &&
               (((out & 0x7fffff) | 8388608u32) >> sh) as int == d &&
               ((((out & 0x7fffff) | 8388608u32) as int) == d*pow2(sh as nat))
            }
          }
       }
    },
{
    let a=x & 0x7fffffffu32; let b=y & 0x7fffffffu32;
    if b==0 || b>0x7f800000 || a>=0x7f800000 {return (0,1);}
    if a<b {return (x,0);}
    if a==b {return (0,2);}
    let ex=a>>23; let ey=b>>23;
    assert(ex>=ey && ex<=254) by (bit_vector)
      requires a>b, a<0x7f800000, ex==a>>23, ey==b>>23;
    let aa=if ex==0 {a} else {(a & 0x7fffff) | 8388608};
    let bb=if ey==0 {b} else {(b & 0x7fffff) | 8388608};
    assert(aa<16777216 && 0<bb<16777216 &&
       aa as int == (a & 0x7fffff) as int + if ex==0 {0int} else {8388608int} &&
       bb as int == (b & 0x7fffff) as int + if ey==0 {0int} else {8388608int}) by (bit_vector)
       requires ex==a>>23, ey==b>>23, b>0,
          aa==if ex==0 {a} else {(a & 0x7fffff) | 8388608},
          bb==if ey==0 {b} else {(b & 0x7fffff) | 8388608};
    let nx=ex.saturating_sub(1); let ny=ey.saturating_sub(1);
    let d=residue(aa as u64,bb as u64,nx-ny) as u32;
    if d==0 {return (0,2);}
    let (normal,shift)=if d<8388608 {normalize32(d)} else {
       assert(d >> 0u32==d && d << 0u32==d) by (bit_vector);
       (d,0u32)
    };
    assert(normal==d<<shift && normal>>shift==d && shift<=23 && 8388608<=normal<16777216);
    assert(d <= u32::MAX >> shift) by (bit_vector)
       requires normal >> shift == d, shift <= 23;
    proof { lemma_u32_mul_pow2_le_max_iff_max_shr(d,shift,u32::MAX); lemma_u32_shl_is_mul(d,shift); }
    let sign=x & 0x80000000u32;
    if ny<shift {
       // Output lies below the implicit-leading-bit threshold.
       assert(d <= u32::MAX >> ny) by (bit_vector) requires ny<shift, shift<=23, normal >> shift == d;
       proof { lemma_u32_mul_pow2_le_max_iff_max_shr(d,ny,u32::MAX); lemma_u32_shl_is_mul(d,ny); }
       let out=d<<ny;
       assert(out<8388608) by (bit_vector)
         requires ny<shift, shift<=23, normal==d<<shift, normal<16777216, normal>>shift==d, out==d<<ny;
       let bits=sign | out;
       assert(bits & 0x7fffffff==out && bits>>31==x>>31 && out>>23==0)
         by (bit_vector) requires out<8388608, bits==(x & 0x80000000u32) | out;
       return (bits,0);
    }
    assert(ey == 0 ==> b<8388608) by (bit_vector) requires ey==b>>23;
    assert(ey == 0 ==> d<8388608);
    assert(ey == 0 ==> ny==0 && shift>0);
    assert(ey!=0);
    let e=ny-shift+1;
    assert((ey as int-e as int) as nat==shift as nat);
    let out=(normal & 0x7fffff) | (e<<23);
    let bits=sign | out;
    assert(bits>>31==x>>31 && bits & 0x7fffffff == out &&
        out>>23==e as u32 && ((out & 0x7fffff) | 8388608) == normal) by (bit_vector)
      requires e<=254, 8388608<=normal<16777216,
               out==(normal & 0x7fffff) | (e<<23), bits==(x & 0x80000000u32) | out;
    assert((normal as int) == d as int*pow2(shift as nat));
    (bits,0)
}

proof fn scaled_mod(u:int,v:int,k:int)
 requires v>0,k>0
 ensures (u*k)%(v*k)==(u%v)*k
{
 lemma_fundamental_div_mod(u,v);
 let q=u/v;
 let r=u%v;
 assert(k*v>0 && 0<=r*k<v*k && u*k==q*(v*k)+r*k) by(nonlinear_arith)
   requires v>0,k>0,0<=r<v,u==v*q+r;
 lemma_fundamental_div_mod_converse(u*k,v*k,q,r*k);
}
spec fn grid(e:int)->nat { if e==0 {0nat}else{(e-1) as nat} }
spec fn value(e:int,f:int,h:int)->int {
    (f+if e==0 {0int}else{h})*pow2(grid(e)) as int
}

proof fn order_value(e:int,f:int,g:int,j:int,h:int)
 requires 0<=e<=g, 0<=f<h, 0<=j<h, e==g ==> f<j
 ensures 0<=value(e,f,h)<value(g,j,h)
{
 lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2);
 let p=pow2(grid(e)) as int;
 let q=pow2(grid(g)) as int;
 lemma_pow2_pos(grid(e)); lemma_pow2_pos(grid(g));
 if e==g {
   assert(value(e,f,h)<value(g,j,h)) by(nonlinear_arith)
     requires f<j,p>0,q==p,value(e,f,h)==(f+if e==0 {0int}else{h})*p,value(g,j,h)==(j+if e==0 {0int}else{h})*p;
 } else if e==0 {
   assert(value(e,f,h)<value(g,j,h)) by(nonlinear_arith)
     requires 0<=f<h,j>=0,q>=1,value(e,f,h)==f*p,value(g,j,h)==(j+h)*q,p==1;
 } else {
   let d=(g-e) as nat;
   lemma_pow2_adds(grid(e),d);
   lemma_pow2_strictly_increases(0,d);
   assert(pow2(0)==1);
   assert(value(e,f,h)<value(g,j,h)) by(nonlinear_arith)
     requires 0<=f<h,j>=0,p>0,q==p*pow2(d) as int,pow2(d)>=2,value(e,f,h)==(f+h)*p,value(g,j,h)==(j+h)*q;
 }
 assert(value(e,f,h)>=0) by(nonlinear_arith)
   requires f>=0,h>0,p>0,value(e,f,h)==(f+if e==0 {0int}else{h})*p;
}
#[inline(always)]
fn semantic64(x:u64,y:u64)->(r:(u64,u32))
 ensures
   0<y&0x7fffffffffffffff<0x7ff0000000000000 && x&0x7fffffffffffffff<0x7ff0000000000000 ==> {
     let expected=value(((x&0x7fffffffffffffff)>>52) as int,(x&0xfffffffffffff) as int,4503599627370496)%value(((y&0x7fffffffffffffff)>>52) as int,(y&0xfffffffffffff) as int,4503599627370496);
     if expected==0 {if x&0x7fffffffffffffff==0 {r==(x,0u32)} else {r.1==2}}
     else {let bits=r.0; r.1==0 && r.0>>63==x>>63 && value(((bits&0x7fffffffffffffff)>>52) as int,(bits&0xfffffffffffff) as int,4503599627370496)==expected}
   },
{
 let r=compute64(x,y);
 proof {
   let a=x&0x7fffffffffffffff;
   let b=y&0x7fffffffffffffff;
   if a<b && 0<b<0x7ff0000000000000 {
     let e=a>>52; let g=b>>52;let f=a&0xfffffffffffff;let j=b&0xfffffffffffff;
     assert(e<=g && (e==g ==> f<j) && f<4503599627370496 && j<4503599627370496 && f==x&0xfffffffffffff && j==y&0xfffffffffffff) by(bit_vector)
        requires a<b,a==x&0x7fffffffffffffff,b==y&0x7fffffffffffffff,e==a>>52,g==b>>52,f==a&0xfffffffffffff,j==b&0xfffffffffffff;
     order_value(e as int,f as int,g as int,j as int,4503599627370496);
     let u=value(e as int,f as int,4503599627370496);let v=value(g as int,j as int,4503599627370496);
     lemma_fundamental_div_mod_converse(u,v,0,u);
     lemma_pow2_pos(grid(e as int));
     assert(a!=0 ==> e>0 || f>0) by(bit_vector) requires e==a>>52,f==a&0xfffffffffffff;
     assert(a!=0 ==> u>0) by(nonlinear_arith) requires a!=0 ==> e>0 || f>0, u==(f as int+if e==0 {0int}else{4503599627370496})*pow2(grid(e as int)) as int,pow2(grid(e as int))>0,f>=0;
   }
   if 0<b<=a<0x7ff0000000000000 {
     let ex=(a>>52) as int; let ey=(b>>52) as int;
     let ax=(a&0xfffffffffffff) as int+if ex==0 {0int}else{4503599627370496};
     let by=(b&0xfffffffffffff) as int+if ey==0 {0int}else{4503599627370496};
     assert((a>>52)>=(b>>52)) by(bit_vector) requires a>=b;
     assert(a&0xfffffffffffff==x&0xfffffffffffff && b&0xfffffffffffff==y&0xfffffffffffff && (b>>52==0 ==> b&0xfffffffffffff==b)) by(bit_vector) requires a==x&0x7fffffffffffffff,b==y&0x7fffffffffffffff;
     assert(by>0);
     let k=pow2(grid(ey)) as int;
     lemma_pow2_pos(grid(ey));
     let expected=value(ex,(a&0xfffffffffffff) as int,4503599627370496)%value(ey,(b&0xfffffffffffff) as int,4503599627370496);
     assert(by*k>0) by(nonlinear_arith) requires by>0,k>0;
     if a==b {
        lemma_fundamental_div_mod_converse(by*k,by*k,1,0);
        assert(expected==0 && r.1==2);
     } else {
       let j=(grid(ex) as int-grid(ey) as int) as nat;
       lemma_pow2_adds(j,grid(ey));
       let u=ax*pow2(j) as int;
       let d=u%by;
       assert(value(((x&0x7fffffffffffffff)>>52) as int,(x&0xfffffffffffff) as int,4503599627370496)==u*k) by(nonlinear_arith)
         requires value(((x&0x7fffffffffffffff)>>52) as int,(x&0xfffffffffffff) as int,4503599627370496)==ax*pow2(grid(ex)) as int,
                  u==ax*pow2(j) as int,pow2(grid(ex))==pow2(j)*pow2(grid(ey)),k==pow2(grid(ey)) as int;
       scaled_mod(u,by,k);
       assert(expected==d*k);
       if d==0 { assert(r.1==2); assert(expected==0) by(nonlinear_arith) requires d==0,expected==d*k; }
       else {
         assert(expected!=0) by(nonlinear_arith) requires d!=0,k>0,expected==d*k;
         let bits=r.0;let o=bits&0x7fffffffffffffff;let e=(o>>52) as int;
         assert(r.1==0 && r.0>>63==x>>63);
         if e==0 {
           assert(o as int==d*k);
           lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2);
           assert(pow2(0)==1);

           assert((bits&0xfffffffffffff)==o) by(bit_vector) requires o==bits&0x7fffffffffffffff,o>>52==0;
         } else {
           assert(e<=ey && r.1==0 && r.0>>63==x>>63);
           assert((o>>52)<= 2047) by(bit_vector) requires o==bits&0x7fffffffffffffff;
           assert(b>>52<=2047) by(bit_vector) requires b==y&0x7fffffffffffffff;
           let sh=(ey-e) as nat;
           assert(sh==((ey-e) as u32) as nat);
           assert(((o&0xfffffffffffff)|4503599627370496) as int==d*pow2(sh) as int);
           lemma_pow2_adds(sh,grid(e));
           assert(((o&0xfffffffffffff)|4503599627370496) as int==(bits&0xfffffffffffff) as int+4503599627370496)
             by(bit_vector) requires o==bits&0x7fffffffffffffff;
           assert(value(((bits&0x7fffffffffffffff)>>52) as int,(bits&0xfffffffffffff) as int,4503599627370496)==d*k) by(nonlinear_arith)
             requires value(((bits&0x7fffffffffffffff)>>52) as int,(bits&0xfffffffffffff) as int,4503599627370496)==((bits&0xfffffffffffff) as int+4503599627370496)*pow2(grid(e)) as int,
                (bits&0xfffffffffffff) as int+4503599627370496==d*pow2(sh) as int,k==pow2(sh) as int*pow2(grid(e)) as int;
         }
         assert(value(((bits&0x7fffffffffffffff)>>52) as int,(bits&0xfffffffffffff) as int,4503599627370496)==expected);
       }
     }
     assert(if expected==0 {r.1==2} else {
       r.1==0 && r.0>>63==x>>63 &&
       value(((r.0&0x7fffffffffffffff)>>52) as int,(r.0&0xfffffffffffff) as int,4503599627370496)==expected
     });
   }
 }
 r
}

#[inline(always)]
fn semantic32(x:u32,y:u32)->(r:(u32,u32))
 ensures
   0<y&0x7fffffff<0x7f800000 && x&0x7fffffff<0x7f800000 ==> {
     let expected=value(((x&0x7fffffff)>>23) as int,(x&0x7fffff) as int,8388608)%value(((y&0x7fffffff)>>23) as int,(y&0x7fffff) as int,8388608);
     if expected==0 {if x&0x7fffffff==0 {r==(x,0u32)} else {r.1==2}}
     else {let bits=r.0; r.1==0 && r.0>>31==x>>31 && value(((bits&0x7fffffff)>>23) as int,(bits&0x7fffff) as int,8388608)==expected}
   },
{
 let r=compute32(x,y);
 proof {
   let a=x&0x7fffffff;
   let b=y&0x7fffffff;
   if a<b && 0<b<0x7f800000 {
     let e=a>>23; let g=b>>23;let f=a&0x7fffff;let j=b&0x7fffff;
     assert(e<=g && (e==g ==> f<j) && f<8388608 && j<8388608 && f==x&0x7fffff && j==y&0x7fffff) by(bit_vector)
        requires a<b,a==x&0x7fffffff,b==y&0x7fffffff,e==a>>23,g==b>>23,f==a&0x7fffff,j==b&0x7fffff;
     order_value(e as int,f as int,g as int,j as int,8388608);
     let u=value(e as int,f as int,8388608);let v=value(g as int,j as int,8388608);
     lemma_fundamental_div_mod_converse(u,v,0,u);
     lemma_pow2_pos(grid(e as int));
     assert(a!=0 ==> e>0 || f>0) by(bit_vector) requires e==a>>23,f==a&0x7fffff;
     assert(a!=0 ==> u>0) by(nonlinear_arith) requires a!=0 ==> e>0 || f>0, u==(f as int+if e==0 {0int}else{8388608})*pow2(grid(e as int)) as int,pow2(grid(e as int))>0,f>=0;
   }
   if 0<b<=a<0x7f800000 {
     let ex=(a>>23) as int; let ey=(b>>23) as int;
     let ax=(a&0x7fffff) as int+if ex==0 {0int}else{8388608};
     let by=(b&0x7fffff) as int+if ey==0 {0int}else{8388608};
     assert((a>>23)>=(b>>23)) by(bit_vector) requires a>=b;
     assert(a&0x7fffff==x&0x7fffff && b&0x7fffff==y&0x7fffff && (b>>23==0 ==> b&0x7fffff==b)) by(bit_vector) requires a==x&0x7fffffff,b==y&0x7fffffff;
     assert(by>0);
     let k=pow2(grid(ey)) as int;
     lemma_pow2_pos(grid(ey));
     let expected=value(ex,(a&0x7fffff) as int,8388608)%value(ey,(b&0x7fffff) as int,8388608);
     assert(by*k>0) by(nonlinear_arith) requires by>0,k>0;
     if a==b {
        lemma_fundamental_div_mod_converse(by*k,by*k,1,0);
        assert(expected==0 && r.1==2);
     } else {
       let j=(grid(ex) as int-grid(ey) as int) as nat;
       lemma_pow2_adds(j,grid(ey));
       let u=ax*pow2(j) as int;
       let d=u%by;
       assert(value(((x&0x7fffffff)>>23) as int,(x&0x7fffff) as int,8388608)==u*k) by(nonlinear_arith)
         requires value(((x&0x7fffffff)>>23) as int,(x&0x7fffff) as int,8388608)==ax*pow2(grid(ex)) as int,
                  u==ax*pow2(j) as int,pow2(grid(ex))==pow2(j)*pow2(grid(ey)),k==pow2(grid(ey)) as int;
       scaled_mod(u,by,k);
       assert(expected==d*k);
       if d==0 { assert(r.1==2); assert(expected==0) by(nonlinear_arith) requires d==0,expected==d*k; }
       else {
         assert(expected!=0) by(nonlinear_arith) requires d!=0,k>0,expected==d*k;
         let bits=r.0;let o=bits&0x7fffffff;let e=(o>>23) as int;
         assert(r.1==0 && r.0>>31==x>>31);
         if e==0 {
           assert(o as int==d*k);
           lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2);
           assert(pow2(0)==1);

           assert((bits&0x7fffff)==o) by(bit_vector) requires o==bits&0x7fffffff,o>>23==0;
           assert(value(0,(bits&0x7fffff) as int,8388608)==d*k);
         } else {
           assert(e<=ey && r.1==0 && r.0>>31==x>>31);
           assert((o>>23)<= 255) by(bit_vector) requires o==bits&0x7fffffff;
           assert(b>>23<=255) by(bit_vector) requires b==y&0x7fffffff;
           let sh=(ey-e) as nat;
           assert(sh==((ey-e) as u32) as nat);
           assert(((o&0x7fffff)|8388608) as int==d*pow2(sh) as int);
           lemma_pow2_adds(sh,grid(e));
           assert(((o&0x7fffff)|8388608) as int==(bits&0x7fffff) as int+8388608)
             by(bit_vector) requires o==bits&0x7fffffff;
           assert(value(((bits&0x7fffffff)>>23) as int,(bits&0x7fffff) as int,8388608)==d*k) by(nonlinear_arith)
             requires value(((bits&0x7fffffff)>>23) as int,(bits&0x7fffff) as int,8388608)==((bits&0x7fffff) as int+8388608)*pow2(grid(e)) as int,
                (bits&0x7fffff) as int+8388608==d*pow2(sh) as int,k==pow2(sh) as int*pow2(grid(e)) as int;
         }
         assert(value(((bits&0x7fffffff)>>23) as int,(bits&0x7fffff) as int,8388608)==d*k);
         assert(value(((bits&0x7fffffff)>>23) as int,(bits&0x7fffff) as int,8388608)==expected);
       }
     }
     assert(if expected==0 {r.1==2} else {
       r.1==0 && r.0>>31==x>>31 &&
       value(((r.0&0x7fffffff)>>23) as int,(r.0&0x7fffff) as int,8388608)==expected
     });
   }
 }
 r
}
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fmod(x: f64, y: f64) -> f64 {
    let (r, action) = semantic64(x.to_bits(), y.to_bits());
    if action == 0 {
        return f64::from_bits(r);
    }
    #[cfg(target_arch = "aarch64")]
    if action == 2 {
        return mul64(0.0, x);
    }
    #[cfg(target_arch = "x86_64")]
    if action == 2 {
        let zero: f64 = 0.0;
        let out;
        unsafe {
            asm!("mulsd {o}, {x}",o=inout(xmm_reg)zero=>out,x=in(xmm_reg)x,
              options(nomem,nostack,preserves_flags));
        }
        return out;
    }
    #[cfg(target_arch = "x86_64")]
    let out;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        asm!("mulsd {v}, {y}","movapd {o}, {v}","divsd {o}, {v}",
        v=inout(xmm_reg)x=>_,y=in(xmm_reg)y,o=out(xmm_reg)out,
        options(nomem,nostack,preserves_flags));
    }
    #[cfg(target_arch = "aarch64")]
    let out = {
        let v = mul64(x, y);
        div64(v, v)
    };
    out
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fmodf(x: f32, y: f32) -> f32 {
    let (r, action) = semantic32(x.to_bits(), y.to_bits());
    if action == 0 {
        return f32::from_bits(r);
    }
    #[cfg(target_arch = "aarch64")]
    if action == 2 {
        return mul32(0.0, x);
    }
    #[cfg(target_arch = "x86_64")]
    if action == 2 {
        let zero: f32 = 0.0;
        let out;
        unsafe {
            asm!("mulss {o}, {x}",o=inout(xmm_reg)zero=>out,x=in(xmm_reg)x,
              options(nomem,nostack,preserves_flags));
        }
        return out;
    }
    #[cfg(target_arch = "x86_64")]
    let out;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        asm!("mulss {v}, {y}","movapd {o}, {v}","divss {o}, {v}",
        v=inout(xmm_reg)x=>_,y=in(xmm_reg)y,o=out(xmm_reg)out,
        options(nomem,nostack,preserves_flags));
    }
    #[cfg(target_arch = "aarch64")]
    let out = {
        let v = mul32(x, y);
        div32(v, v)
    };
    out
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
