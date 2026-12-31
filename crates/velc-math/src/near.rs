//! Native Sun scalar near-one logarithm and exponential-minus-one.
#[cfg(target_arch = "aarch64")]
use super::fp::{
    add32, add64, bits32, bits64, div32, div64, mul32, mul64, narrow as tiny64, sub32, sub64,
    to_i32_32 as trunc32, to_i32_64 as trunc64,
};
use crate::defined;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
#[inline(always)]
fn log_path(h:u32,short:bool)->(r:u8)
    ensures {
        let a=if short {0x3ed413d0u32}else{0x3fda827a};
        let b=if short {0xbf800000u32}else{0xbff00000};
        let c=if short {0x33800000u32}else{0x3ca00000};
        let d=if short {0xbe95f619u32}else{0xbfd2bec4};
        let e=if short {0x7f800000u32}else{0x7ff00000};
        let m=h%0x80000000;
        r==(if h>=b {0u8}
          else if e<=h<0x80000000 {1}
          else if m<c {2}
          else if h<a || 0x80000000<=h<=d {3}
          else {4})
    },
{
    let (a,b,c,d,e)=if short {(0x3ed413d0u32,0xbf800000u32,0x33800000u32,0xbe95f619u32,0x7f800000u32)}
                       else {(0x3fda827a,0xbff00000,0x3ca00000,0xbfd2bec4,0x7ff00000)};
    assert(h&0x7fffffff==h%0x80000000 && (h>>31!=0)==(h>=0x80000000)) by(bit_vector);
    if h<a || h>>31!=0 {
      if h>=b {0} else if h&0x7fffffff<c {2} else if h<=d {3} else {4}
    } else if h>=e {1} else {4}
}

#[inline(always)]
fn log_reduce64(h:u32)->(r:(i32,u32))
    requires h<=0x7ff00000
    ensures r.0==(((h+0x95f62) as u32)>>20) as i32-1023,
      r.1==0x3fe6a09e+(h+0x95f62)%0x100000,
      -1023<=r.0<=1024, 0x3fe6a09e<=r.1<0x3ff6a09e
{
    let t=h+0x95f62;
    assert(t&0xfffff==t%0x100000 && t>>20<=2047) by(bit_vector)
      requires t<=0x7ff95f62;
    ((t>>20) as i32-1023,(t&0xfffff)+0x3fe6a09e)
}
#[inline(always)]
fn log_reduce32(h:u32)->(r:(i32,u32))
    requires h<=0x7f800000
    ensures r.0==(((h+0x4afb0d) as u32)>>23) as i32-127,
      r.1==0x3f3504f3+(h+0x4afb0d)%0x800000,
      -127<=r.0<=128, 0x3f3504f3<=r.1<0x3fb504f3
{
    let t=h+0x4afb0d;
    assert(t&0x7fffff==t%0x800000 && t>>23<=255) by(bit_vector)
      requires t<=0x7fcafb0d;
    ((t>>23) as i32-127,(t&0x7fffff)+0x3f3504f3)
}

#[inline(always)]
fn exp_path64(b:u64)->(r:u8)
    ensures {
      let m=b%0x8000000000000000;
      let h=(m>>32) as u32;
      r==(if m>0x7ff0000000000000 {0u8}
        else if b>>63!=0 && h>=0x4043687a {1}
        else if b>>63==0 && b>0x40862e42fefa39ef {2}
        else if h<0x3c900000 {3}
        else if h<=0x3fd62e42 {4}
        else if h<0x3ff0a2b2 {5}
        else {6})
    },
{
    let m=b&0x7fffffffffffffff;
    let h=(m>>32) as u32;
    assert(m==b%0x8000000000000000 && (b<0x8000000000000000 ==> b==m) &&
       (m>0x7ff0000000000000 ==> h>=0x4043687a) &&
       (b>>63==0 && b>0x40862e42fefa39ef ==> h>=0x4043687a))
      by(bit_vector) requires m==b&0x7fffffffffffffff, h==(m>>32) as u32;
    if h>=0x4043687a {
       if m>0x7ff0000000000000 {return 0;}
       if b>>63!=0 {return 1;}
       if b>0x40862e42fefa39ef {return 2;}
       #[cfg(target_arch = "x86_64")]
       return 6;
    }
    #[cfg(target_arch = "x86_64")]
    if h.wrapping_sub(0x3fd62e43)<0x3ff0a2b2u32-0x3fd62e43 {
       assert(0x3fd62e43<=h && h<0x3ff0a2b2) by(bit_vector)
          requires h.wrapping_sub(0x3fd62e43)<0x3ff0a2b2u32-0x3fd62e43;
       return 5;
    }
    if h<0x3c900000 {3} else if h<=0x3fd62e42 {4} else if h<0x3ff0a2b2 {5} else {6}
}
#[inline(always)]
fn exp_path32(b:u32)->(r:u8)
    ensures {
      let h=b&0x7fffffff;
      r==(if h>0x7f800000 {0u8}
        else if b>>31!=0 && h>=0x4195b844 {1}
        else if b>>31==0 && h>0x42b17217 {2}
        else if h<0x33000000 {3}
        else if h<=0x3eb17218 {4}
        else if h<0x3f851592 {5}
        else {6})
    },
{
    let h=b&0x7fffffff;
    assert(h==b%0x80000000 && (b<0x80000000 ==> b==h)) by(bit_vector)
      requires h==b&0x7fffffff;
    if h>=0x4195b844 {
       if h>0x7f800000 {return 0;}
       if b>>31!=0 {return 1;}
       if h>0x42b17217 {return 2;}
    }
    if h<0x33000000 {3} else if h<=0x3eb17218 {4} else if h<0x3f851592 {5} else {6}
}

#[inline(always)]
fn scale64(k:i32)->(r:u64)
    requires -1022<=k<=1024
    ensures r>>52==(1023+k) as u64, r%0x10000000000000==0
{
    let ef=(1023+k) as u64;
    assert((ef<<52)>>52==ef && (ef<<52)%0x10000000000000==0) by(bit_vector)
      requires ef<=2047;
    ef<<52
}
#[inline(always)]
fn scale32(k:i32)->(r:u32)
    requires -126<=k<=128
    ensures r>>23==(127+k) as u32, r%0x800000==0
{
    let ef=(127+k) as u32;
    assert((ef<<23)>>23==ef && (ef<<23)%0x800000==0) by(bit_vector)
      requires ef<=255;
    ef<<23
}
}

#[cfg(target_arch = "x86_64")]
macro_rules! op {
 ($n:ident,$t:ty,$i:literal)=>{#[inline(always)]fn $n(a:$t,b:$t)->$t{
    let r;
    unsafe { asm!(concat!($i," {a}, {b}"),a=inout(xmm_reg)a=>r,b=in(xmm_reg)b,options(nostack,nomem)); }
    r
 }};
}
#[cfg(target_arch = "x86_64")]
op!(add64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(sub64, f64, "subsd");
#[cfg(target_arch = "x86_64")]
op!(mul64, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
op!(div64, f64, "divsd");

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits64(x: f64) -> u64 {
    let r;
    unsafe {
        asm!("movq {r}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn trunc64(x: f64) -> i32 {
    let r;
    unsafe {
        asm!("cvttsd2si {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem));
    }
    r
}
#[cfg(target_arch = "x86_64")]
op!(add32, f32, "addss");
#[cfg(target_arch = "x86_64")]
op!(sub32, f32, "subss");
#[cfg(target_arch = "x86_64")]
op!(mul32, f32, "mulss");
#[cfg(target_arch = "x86_64")]
op!(div32, f32, "divss");

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits32(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn trunc32(x: f32) -> i32 {
    let r;
    unsafe {
        asm!("cvttss2si {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem));
    }
    r
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn tiny64(x: f64) {
    unsafe {
        asm!("cvtsd2ss {x}, {x}",x=inout(xmm_reg)x=>_,options(nostack,nomem));
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn log1p(x: f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let b = bits64(x);
    let h = (b >> 32) as u32;
    let (k, c, f) = match log_path(h, false) {
        0 => {
            return if b == 0xbff0000000000000 {
                d(x, 0.0)
            } else {
                d(s(x, x), 0.0)
            }
        }
        1 => return x,
        2 => {
            if h & 0x7ff00000 == 0 {
                tiny64(x);
            }
            return x;
        }
        3 => (0, 0.0, x),
        _ => {
            let u = a(1.0, x);
            let b = bits64(u);
            let h = (b >> 32) as u32;
            let (k, iu) = log_reduce64(h);
            let c = if k < 54 {
                d(
                    if k >= 2 {
                        s(1.0, s(u, x))
                    } else {
                        s(x, s(u, 1.0))
                    },
                    u,
                )
            } else {
                0.0
            };
            (
                k,
                c,
                s(
                    f64::from_bits(((iu as u64) << 32) | (bits64(u) & 0xffffffff)),
                    1.0,
                ),
            )
        }
    };
    let hf = m(m(0.5, f), f);
    let t = d(f, a(2.0, f));
    let z = m(t, t);
    let w = m(z, z);
    let r = a(
        m(
            z,
            a(
                f64::from_bits(0x3fe5555555555593),
                m(
                    w,
                    a(
                        f64::from_bits(0x3fd2492494229359),
                        m(
                            w,
                            a(
                                f64::from_bits(0x3fc7466496cb03de),
                                m(w, f64::from_bits(0x3fc2f112df3e5244)),
                            ),
                        ),
                    ),
                ),
            ),
        ),
        m(
            w,
            a(
                f64::from_bits(0x3fd999999997fa04),
                m(
                    w,
                    a(
                        f64::from_bits(0x3fcc71c51d8e78af),
                        m(w, f64::from_bits(0x3fc39a09d078c69f)),
                    ),
                ),
            ),
        ),
    );
    let dk = k as f64;
    a(
        a(
            s(
                a(
                    m(t, a(hf, r)),
                    a(m(dk, f64::from_bits(0x3dea39ef35793c76)), c),
                ),
                hf,
            ),
            f,
        ),
        m(dk, f64::from_bits(0x3fe62e42fee00000)),
    )
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn expm1(mut x: f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let b = bits64(x);
    let h = (b >> 32) as u32;
    let neg = b >> 63 != 0;
    let hi = f64::from_bits(0x3fe62e42fee00000);
    let lo = f64::from_bits(0x3dea39ef35793c76);
    let (k, c) = match exp_path64(b) {
        0 => return x,
        1 => return -1.0,
        2 => return m(x, f64::from_bits(0x7fe0000000000000)),
        3 => {
            if h & 0x7fffffff < 0x100000 {
                tiny64(x);
            }
            return x;
        }
        4 => (0, 0.0),
        path => {
            let (hi, lo, k) = if path == 5 {
                if neg {
                    (a(x, hi), -f64::from_bits(0x3dea39ef35793c76), -1)
                } else {
                    (s(x, hi), lo, 1)
                }
            } else {
                let k = trunc64(a(
                    m(f64::from_bits(0x3ff71547652b82fe), x),
                    if neg { -0.5 } else { 0.5 },
                ));
                let t = k as f64;
                (s(x, m(t, hi)), m(t, lo), k)
            };
            x = s(hi, lo);
            (k, s(s(hi, x), lo))
        }
    };
    let hfx = m(0.5, x);
    let hxs = m(x, hfx);
    let r1 = a(
        1.0,
        m(
            hxs,
            a(
                f64::from_bits(0xbfa11111111110f4),
                m(
                    hxs,
                    a(
                        f64::from_bits(0x3f5a01a019fe5585),
                        m(
                            hxs,
                            a(
                                f64::from_bits(0xbf14ce199eaadbb7),
                                m(
                                    hxs,
                                    a(
                                        f64::from_bits(0x3ed0cfca86e65239),
                                        m(hxs, f64::from_bits(0xbe8afdb76e09c32d)),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    );
    let t = s(3.0, m(r1, hfx));
    let mut e = m(hxs, d(s(r1, t), s(6.0, m(x, t))));
    if k == 0 {
        return s(x, s(m(x, e), hxs));
    }
    e = s(s(m(x, s(e, c)), c), hxs);
    if k == -1 {
        return s(m(0.5, s(x, e)), 0.5);
    }
    if k == 1 {
        if bits64(x) > 0xbfd0000000000000 {
            return m(-2.0, s(e, a(x, 0.5)));
        }
        return a(1.0, m(2.0, s(x, e)));
    }
    let scale = f64::from_bits(scale64(k));
    if !(0..=56).contains(&k) {
        let y = a(s(x, e), 1.0);
        let y = if k == 1024 {
            m(m(y, 2.0), f64::from_bits(0x7fe0000000000000))
        } else {
            m(y, scale)
        };
        return s(y, 1.0);
    }
    let inv = f64::from_bits(scale64(-k));
    if k < 20 {
        m(a(s(x, e), s(1.0, inv)), scale)
    } else {
        m(a(s(x, a(e, inv)), 1.0), scale)
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn log1pf(x: f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let b = bits32(x);
    let h = b;
    let (k, c, f) = match log_path(h, true) {
        0 => {
            return if b == 0xbf800000 {
                d(x, 0.0)
            } else {
                d(s(x, x), 0.0)
            }
        }
        1 => return x,
        2 => {
            if h & 0x7f800000 == 0 {
                let _ = m(x, x);
            }
            return x;
        }
        3 => (0, 0.0, x),
        _ => {
            let u = a(1.0, x);
            let b = bits32(u);
            let h = b;
            let (k, iu) = log_reduce32(h);
            let c = if k < 25 {
                d(
                    if k >= 2 {
                        s(1.0, s(u, x))
                    } else {
                        s(x, s(u, 1.0))
                    },
                    u,
                )
            } else {
                0.0
            };
            (k, c, s(f32::from_bits(iu), 1.0))
        }
    };
    let hf = m(m(0.5, f), f);
    let t = d(f, a(2.0, f));
    let z = m(t, t);
    let w = m(z, z);
    let r = a(
        m(
            z,
            a(f32::from_bits(0x3f2aaaaa), m(w, f32::from_bits(0x3e91e9ee))),
        ),
        m(
            w,
            a(f32::from_bits(0x3eccce13), m(w, f32::from_bits(0x3e789e26))),
        ),
    );
    let dk = k as f32;
    a(
        a(
            s(
                a(m(t, a(hf, r)), a(m(dk, f32::from_bits(0x3717f7d1)), c)),
                hf,
            ),
            f,
        ),
        m(dk, f32::from_bits(0x3f317180)),
    )
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn expm1f(mut x: f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let b = bits32(x);
    let h = b;
    let neg = b >> 31 != 0;
    let hi = f32::from_bits(0x3f317180);
    let lo = f32::from_bits(0x3717f7d1);
    let (k, c) = match exp_path32(b) {
        0 => return x,
        1 => return -1.0,
        2 => return m(x, f32::from_bits(0x7f000000)),
        3 => {
            if h & 0x7fffffff < 0x800000 {
                let _ = m(x, x);
            }
            return x;
        }
        4 => (0, 0.0),
        path => {
            let (hi, lo, k) = if path == 5 {
                if neg {
                    (a(x, hi), -f32::from_bits(0x3717f7d1), -1)
                } else {
                    (s(x, hi), lo, 1)
                }
            } else {
                let k = trunc32(a(
                    m(f32::from_bits(0x3fb8aa3b), x),
                    if neg { -0.5 } else { 0.5 },
                ));
                let t = k as f32;
                (s(x, m(t, hi)), m(t, lo), k)
            };
            x = s(hi, lo);
            (k, s(s(hi, x), lo))
        }
    };
    let hfx = m(0.5, x);
    let hxs = m(x, hfx);
    let r1 = a(
        1.0,
        m(
            hxs,
            a(
                f32::from_bits(0xbd088868),
                m(hxs, f32::from_bits(0x3acf3010)),
            ),
        ),
    );
    let t = s(3.0, m(r1, hfx));
    let mut e = m(hxs, d(s(r1, t), s(6.0, m(x, t))));
    if k == 0 {
        return s(x, s(m(x, e), hxs));
    }
    e = s(s(m(x, s(e, c)), c), hxs);
    if k == -1 {
        return s(m(0.5, s(x, e)), 0.5);
    }
    if k == 1 {
        if bits32(x) > 0xbe800000 {
            return m(-2.0, s(e, a(x, 0.5)));
        }
        return a(1.0, m(2.0, s(x, e)));
    }
    let scale = f32::from_bits(scale32(k));
    if !(0..=56).contains(&k) {
        let y = a(s(x, e), 1.0);
        let y = if k == 128 {
            m(m(y, 2.0), f32::from_bits(0x7f000000))
        } else {
            m(y, scale)
        };
        return s(y, 1.0);
    }
    let inv = f32::from_bits(scale32(-k));
    if k < 23 {
        m(a(s(x, e), s(1.0, inv)), scale)
    } else {
        m(a(s(x, a(e, inv)), 1.0), scale)
    }
}
defined! { expm1 expm1f }
