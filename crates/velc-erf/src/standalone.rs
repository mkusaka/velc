#![no_std]
//! Native Sun scalar error functions, pinned musl v1.2.6 algorithm.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp::{add32, add64, bits32, bits64, div32, div64, mul32, mul64, sub32, sub64};
use vstd::prelude::*;
unsafe extern "C" {
    fn exp(x: f64) -> f64;
    fn expf(x: f32) -> f32;
}
verus! {
fn regions(h:u32,sg:bool,short:bool,complement:bool)->(r:u8)
 ensures {
   let (inf,small,tiny,tinyc,quarter,mid,end)=if short
     {(0x7f800000u32,0x3f580000u32,0x31800000u32,0x23800000u32,0x3e800000u32,0x40c00000u32,0x41e00000u32)}
   else {(0x7ff00000u32,0x3feb0000u32,0x3e300000u32,0x3c700000u32,0x3fd00000u32,0x40180000u32,0x403c0000u32)};
   r==if h>=inf {0u8}
       else if h<small {if h<(if complement{tinyc}else{tiny}) {1} else if complement && !(sg||h<quarter) {3}else{2}}
       else if h<(if complement{end}else{mid}) {4}else{5}
 },
{
   let (inf,small,tiny,tinyc,quarter,mid,end)=if short
     {(0x7f800000u32,0x3f580000u32,0x31800000u32,0x23800000u32,0x3e800000u32,0x40c00000u32,0x41e00000u32)}
   else {(0x7ff00000u32,0x3feb0000u32,0x3e300000u32,0x3c700000u32,0x3fd00000u32,0x40180000u32,0x403c0000u32)};
   #[cfg(target_arch = "x86_64")]
   if complement && !short && h>=end {
      return if h>=inf {0} else {5};
   }
   if h>=inf {0}
   else if h<small {
      if h<(if complement{tinyc}else{tiny}) {1}
      else if complement && !sg && h>=quarter {3}
      else {2}
   } else if h<(if complement{end}else{mid}) {4}else{5}
}
fn tail_region(h:u32,short:bool)->(r:u8)
 ensures r==if h<(if short{0x3fa00000u32}else{0x3ff40000}){0u8}
            else if h<(if short{0x4036db6du32}else{0x4006db6d}){1}
            else{2}
{
 let(a,b)=if short {(0x3fa00000u32,0x4036db6du32)}else{(0x3ff40000,0x4006db6d)};
 if h<a {0}else if h<b{1}else{2}
}
fn split32(x:u32)->(r:u32)
 ensures r==x-x%8192,r<=x,x-r<=8191
{
 let r=x&0xffffe000;
 assert(r==x-x%8192 && r<=x && x-r<=8191) by(bit_vector) requires r==x&0xffffe000;
 r
}
fn split64(x:u64)->(r:u64)
 ensures r==x-x%0x100000000,r<=x,x-r<=0xffffffff
{
 let r=x&0xffffffff00000000;
 assert(r==x-x%0x100000000 && r<=x && x-r<=0xffffffff) by(bit_vector) requires r==x&0xffffffff00000000;
 r
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! op {
    ($n:ident,$t:ty,$i:literal)=>{
      #[inline(always)]
      fn $n(a:$t,b:$t)->$t {
       let r;
       unsafe{asm!(concat!($i," {a}, {b}"),a=inout(xmm_reg)a=>r,b=in(xmm_reg)b,options(nostack,nomem));}
       r
      }
    }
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
#[inline(always)]
fn near64(x: f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m};
    let z = m(x, x);
    d(
        a(
            f64::from_bits(0x3fc06eba8214db68),
            m(
                z,
                a(
                    f64::from_bits(0xbfd4cd7d691cb913),
                    m(
                        z,
                        a(
                            f64::from_bits(0xbf9d2a51dbd7194f),
                            m(
                                z,
                                a(
                                    f64::from_bits(0xbf77a291236668e4),
                                    m(z, f64::from_bits(0xbef8ead6120016ac)),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
        a(
            1.0,
            m(
                z,
                a(
                    f64::from_bits(0x3fd97779cddadc09),
                    m(
                        z,
                        a(
                            f64::from_bits(0x3fb0a54c5536ceba),
                            m(
                                z,
                                a(
                                    f64::from_bits(0x3f74d022c4d36b0f),
                                    m(
                                        z,
                                        a(
                                            f64::from_bits(0x3f215dc9221c1a10),
                                            m(z, f64::from_bits(0xbed09c4342a26120)),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    )
}
// Outline the x86-64 tail to save size without adding a call on Arm's faster tails.
#[cfg_attr(target_arch = "x86_64", inline(never))]
#[cfg_attr(target_arch = "aarch64", inline(always))]
fn tail64(b: u64, h: u32) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let x = f64::from_bits(b & 0x7fffffffffffffff);
    let region = tail_region(h, false);
    if region == 0 {
        let z = s(x, 1.0);
        return s(
            s(1.0, f64::from_bits(0x3feb0ac160000000)),
            d(
                a(
                    f64::from_bits(0xbf6359b8bef77538),
                    m(
                        z,
                        a(
                            f64::from_bits(0x3fda8d00ad92b34d),
                            m(
                                z,
                                a(
                                    f64::from_bits(0xbfd7d240fbb8c3f1),
                                    m(
                                        z,
                                        a(
                                            f64::from_bits(0x3fd45fca805120e4),
                                            m(
                                                z,
                                                a(
                                                    f64::from_bits(0xbfbc63983d3e28ec),
                                                    m(
                                                        z,
                                                        a(
                                                            f64::from_bits(0x3fa22a36599795eb),
                                                            m(
                                                                z,
                                                                f64::from_bits(0xbf61bf380a96073f),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
                a(
                    1.0,
                    m(
                        z,
                        a(
                            f64::from_bits(0x3fbb3e6618eee323),
                            m(
                                z,
                                a(
                                    f64::from_bits(0x3fe14af092eb6f33),
                                    m(
                                        z,
                                        a(
                                            f64::from_bits(0x3fb2635cd99fe9a7),
                                            m(
                                                z,
                                                a(
                                                    f64::from_bits(0x3fc02660e763351f),
                                                    m(
                                                        z,
                                                        a(
                                                            f64::from_bits(0x3f8bedc26b51dd1c),
                                                            m(
                                                                z,
                                                                f64::from_bits(0x3f888b545735151d),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        );
    }
    let q = d(1.0, m(x, x));
    let r = if region == 1 {
        d(
            a(
                f64::from_bits(0xbf843412600d6435),
                m(
                    q,
                    a(
                        f64::from_bits(0xbfe63416e4ba7360),
                        m(
                            q,
                            a(
                                f64::from_bits(0xc0251e0441b0e726),
                                m(
                                    q,
                                    a(
                                        f64::from_bits(0xc04f300ae4cba38d),
                                        m(
                                            q,
                                            a(
                                                f64::from_bits(0xc0644cb184282266),
                                                m(
                                                    q,
                                                    a(
                                                        f64::from_bits(0xc067135cebccabb2),
                                                        m(
                                                            q,
                                                            a(
                                                                f64::from_bits(0xc054526557e4d2f2),
                                                                m(
                                                                    q,
                                                                    f64::from_bits(
                                                                        0xc023a0efc69ac25c,
                                                                    ),
                                                                ),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
            a(
                1.0,
                m(
                    q,
                    a(
                        f64::from_bits(0x4033a6b9bd707687),
                        m(
                            q,
                            a(
                                f64::from_bits(0x4061350c526ae721),
                                m(
                                    q,
                                    a(
                                        f64::from_bits(0x407b290dd58a1a71),
                                        m(
                                            q,
                                            a(
                                                f64::from_bits(0x40842b1921ec2868),
                                                m(
                                                    q,
                                                    a(
                                                        f64::from_bits(0x407ad02157700314),
                                                        m(
                                                            q,
                                                            a(
                                                                f64::from_bits(0x405b28a3ee48ae2c),
                                                                m(
                                                                    q,
                                                                    a(
                                                                        f64::from_bits(
                                                                            0x401a47ef8e484a93,
                                                                        ),
                                                                        m(
                                                                            q,
                                                                            f64::from_bits(
                                                                                0xbfaeeff2ee749a62,
                                                                            ),
                                                                        ),
                                                                    ),
                                                                ),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        )
    } else {
        d(
            a(
                f64::from_bits(0xbf84341239e86f4a),
                m(
                    q,
                    a(
                        f64::from_bits(0xbfe993ba70c285de),
                        m(
                            q,
                            a(
                                f64::from_bits(0xc031c209555f995a),
                                m(
                                    q,
                                    a(
                                        f64::from_bits(0xc064145d43c5ed98),
                                        m(
                                            q,
                                            a(
                                                f64::from_bits(0xc083ec881375f228),
                                                m(
                                                    q,
                                                    a(
                                                        f64::from_bits(0xc09004616a2e5992),
                                                        m(q, f64::from_bits(0xc07e384e9bdc383f)),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
            a(
                1.0,
                m(
                    q,
                    a(
                        f64::from_bits(0x403e568b261d5190),
                        m(
                            q,
                            a(
                                f64::from_bits(0x40745cae221b9f0a),
                                m(
                                    q,
                                    a(
                                        f64::from_bits(0x409802eb189d5118),
                                        m(
                                            q,
                                            a(
                                                f64::from_bits(0x40a8ffb7688c246a),
                                                m(
                                                    q,
                                                    a(
                                                        f64::from_bits(0x40a3f219cedf3be6),
                                                        m(
                                                            q,
                                                            a(
                                                                f64::from_bits(0x407da874e79fe763),
                                                                m(
                                                                    q,
                                                                    f64::from_bits(
                                                                        0xc03670e242712d62,
                                                                    ),
                                                                ),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        )
    };
    let z = f64::from_bits(split64(b & 0x7fffffffffffffff));
    let p = unsafe { exp(s(m(-z, z), 0.5625)) };
    let k = unsafe { exp(a(m(s(z, x), a(z, x)), r)) };
    d(m(p, k), x)
}
#[unsafe(no_mangle)]
pub extern "C" fn erf(x: f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let b = bits64(x);
    let h = ((b >> 32) as u32) & 0x7fffffff;
    let n = b >> 63 != 0;
    match regions(h, n, false, false) {
        0 => a(if n { -1.0 } else { 1.0 }, d(1.0, x)),
        1 => m(
            0.125,
            a(m(8.0, x), m(f64::from_bits(0x3ff06eba8214db69), x)),
        ),
        2 => a(x, m(x, near64(x))),
        k => {
            let y = s(
                1.0,
                if k == 4 {
                    tail64(b, h)
                } else {
                    f64::from_bits(0x0010000000000000)
                },
            );
            if n { -y } else { y }
        }
    }
}
// Keep the sign adjustment in the tail so the central entry stays a leaf.
#[cfg(target_arch = "aarch64")]
#[inline(never)]
fn erfc_tail64(b: u64, h: u32) -> f64 {
    let y = tail64(b, h);
    if b >> 63 != 0 { sub64(2.0, y) } else { y }
}

#[unsafe(no_mangle)]
pub extern "C" fn erfc(x: f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let b = bits64(x);
    let h = ((b >> 32) as u32) & 0x7fffffff;
    let n = b >> 63 != 0;
    let tiny = f64::from_bits(0x0010000000000000);
    match regions(h, n, false, true) {
        0 => a(if n { 2.0 } else { 0.0 }, d(1.0, x)),
        1 => s(1.0, x),
        2 => s(1.0, a(x, m(x, near64(x)))),
        3 => s(0.5, a(s(x, 0.5), m(x, near64(x)))),
        #[cfg(target_arch = "aarch64")]
        4 => erfc_tail64(b, h),
        #[cfg(target_arch = "x86_64")]
        4 => {
            let y = tail64(b, h);
            if n { s(2.0, y) } else { y }
        }
        _ => {
            if n {
                s(2.0, tiny)
            } else {
                m(tiny, tiny)
            }
        }
    }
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
#[inline(always)]
fn near32(x: f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m};
    let z = m(x, x);
    d(
        a(
            f32::from_bits(0x3e0375d4),
            m(
                z,
                a(
                    f32::from_bits(0xbea66beb),
                    m(
                        z,
                        a(
                            f32::from_bits(0xbce9528f),
                            m(
                                z,
                                a(f32::from_bits(0xbbbd1489), m(z, f32::from_bits(0xb7c756b1))),
                            ),
                        ),
                    ),
                ),
            ),
        ),
        a(
            1.0,
            m(
                z,
                a(
                    f32::from_bits(0x3ecbbbce),
                    m(
                        z,
                        a(
                            f32::from_bits(0x3d852a63),
                            m(
                                z,
                                a(
                                    f32::from_bits(0x3ba68116),
                                    m(
                                        z,
                                        a(
                                            f32::from_bits(0x390aee49),
                                            m(z, f32::from_bits(0xb684e21a)),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    )
}
#[inline(always)]
fn tail32(b: u32, h: u32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let x = f32::from_bits(b & 0x7fffffff);
    let region = tail_region(h, true);
    if region == 0 {
        let z = s(x, 1.0);
        return s(
            s(1.0, f32::from_bits(0x3f58560b)),
            d(
                a(
                    f32::from_bits(0xbb1acdc6),
                    m(
                        z,
                        a(
                            f32::from_bits(0x3ed46805),
                            m(
                                z,
                                a(
                                    f32::from_bits(0xbebe9208),
                                    m(
                                        z,
                                        a(
                                            f32::from_bits(0x3ea2fe54),
                                            m(
                                                z,
                                                a(
                                                    f32::from_bits(0xbde31cc2),
                                                    m(
                                                        z,
                                                        a(
                                                            f32::from_bits(0x3d1151b3),
                                                            m(z, f32::from_bits(0xbb0df9c0)),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
                a(
                    1.0,
                    m(
                        z,
                        a(
                            f32::from_bits(0x3dd9f331),
                            m(
                                z,
                                a(
                                    f32::from_bits(0x3f0a5785),
                                    m(
                                        z,
                                        a(
                                            f32::from_bits(0x3d931ae7),
                                            m(
                                                z,
                                                a(
                                                    f32::from_bits(0x3e013307),
                                                    m(
                                                        z,
                                                        a(
                                                            f32::from_bits(0x3c5f6e13),
                                                            m(z, f32::from_bits(0x3c445aa3)),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        );
    }
    let q = d(1.0, m(x, x));
    let r = if region == 1 {
        d(
            a(
                f32::from_bits(0xbc21a093),
                m(
                    q,
                    a(
                        f32::from_bits(0xbf31a0b7),
                        m(
                            q,
                            a(
                                f32::from_bits(0xc128f022),
                                m(
                                    q,
                                    a(
                                        f32::from_bits(0xc2798057),
                                        m(
                                            q,
                                            a(
                                                f32::from_bits(0xc322658c),
                                                m(
                                                    q,
                                                    a(
                                                        f32::from_bits(0xc3389ae7),
                                                        m(
                                                            q,
                                                            a(
                                                                f32::from_bits(0xc2a2932b),
                                                                m(q, f32::from_bits(0xc11d077e)),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
            a(
                1.0,
                m(
                    q,
                    a(
                        f32::from_bits(0x419d35ce),
                        m(
                            q,
                            a(
                                f32::from_bits(0x4309a863),
                                m(
                                    q,
                                    a(
                                        f32::from_bits(0x43d9486f),
                                        m(
                                            q,
                                            a(
                                                f32::from_bits(0x442158c9),
                                                m(
                                                    q,
                                                    a(
                                                        f32::from_bits(0x43d6810b),
                                                        m(
                                                            q,
                                                            a(
                                                                f32::from_bits(0x42d9451f),
                                                                m(
                                                                    q,
                                                                    a(
                                                                        f32::from_bits(0x40d23f7c),
                                                                        m(
                                                                            q,
                                                                            f32::from_bits(
                                                                                0xbd777f97,
                                                                            ),
                                                                        ),
                                                                    ),
                                                                ),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        )
    } else {
        d(
            a(
                f32::from_bits(0xbc21a092),
                m(
                    q,
                    a(
                        f32::from_bits(0xbf4c9dd4),
                        m(
                            q,
                            a(
                                f32::from_bits(0xc18e104b),
                                m(
                                    q,
                                    a(
                                        f32::from_bits(0xc320a2ea),
                                        m(
                                            q,
                                            a(
                                                f32::from_bits(0xc41f6441),
                                                m(
                                                    q,
                                                    a(
                                                        f32::from_bits(0xc480230b),
                                                        m(q, f32::from_bits(0xc3f1c275)),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
            a(
                1.0,
                m(
                    q,
                    a(
                        f32::from_bits(0x41f2b459),
                        m(
                            q,
                            a(
                                f32::from_bits(0x43a2e571),
                                m(
                                    q,
                                    a(
                                        f32::from_bits(0x44c01759),
                                        m(
                                            q,
                                            a(
                                                f32::from_bits(0x4547fdbb),
                                                m(
                                                    q,
                                                    a(
                                                        f32::from_bits(0x451f90ce),
                                                        m(
                                                            q,
                                                            a(
                                                                f32::from_bits(0x43ed43a7),
                                                                m(q, f32::from_bits(0xc1b38712)),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        )
    };
    let z = f32::from_bits(split32(b & 0x7fffffff));
    let p = unsafe { expf(s(m(-z, z), 0.5625)) };
    let k = unsafe { expf(a(m(s(z, x), a(z, x)), r)) };
    d(m(p, k), x)
}
#[unsafe(no_mangle)]
pub extern "C" fn erff(x: f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let b = bits32(x);
    let h = b & 0x7fffffff;
    let n = b >> 31 != 0;
    match regions(h, n, true, false) {
        0 => a(if n { -1.0 } else { 1.0 }, d(1.0, x)),
        1 => m(0.125, a(m(8.0, x), m(f32::from_bits(0x3f8375d4), x))),
        2 => a(x, m(x, near32(x))),
        k => {
            let y = s(
                1.0,
                if k == 4 {
                    tail32(b, h)
                } else {
                    f32::from_bits(0x03800000)
                },
            );
            if n { -y } else { y }
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn erfcf(x: f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let b = bits32(x);
    let h = b & 0x7fffffff;
    let n = b >> 31 != 0;
    let tiny = f32::from_bits(0x03800000);
    match regions(h, n, true, true) {
        0 => a(if n { 2.0 } else { 0.0 }, d(1.0, x)),
        1 => s(1.0, x),
        2 => s(1.0, a(x, m(x, near32(x)))),
        3 => s(0.5, a(s(x, 0.5), m(x, near32(x)))),
        4 => {
            let y = tail32(b, h);
            if n { s(2.0, y) } else { y }
        }
        _ => {
            if n {
                s(2.0, tiny)
            } else {
                m(tiny, tiny)
            }
        }
    }
}

// `erfl` and `erfcl` are x87 code; AArch64 needs a binary128 version.
#[cfg(target_arch = "x86_64")]
verus! {
extern "C" fn erf80_key(se:u16,m:u64)->(r:u32)
 ensures r>>16==(se&0x7fff) as u32, r&0xffff==(m>>48) as u32,
{
    let r=((se as u32&0x7fff)<<16)|((m>>48) as u32);
    assert(r>>16==(se&0x7fff) as u32 && r&0xffff==(m>>48) as u32) by(bit_vector)
        requires r==((se as u32&0x7fff)<<16)|((m>>48) as u32);
    r
}
}
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("erf80.S"),key=sym erf80_key);
