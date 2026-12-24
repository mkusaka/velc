#![no_std]
// Native Rust precision-2 Payne-Hanek reducer plus x87 binary80 C ABI.
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// See LICENSE-SUN and UPSTREAM-SHA256 for numerical provenance.
use core::arch::asm;
use vstd::prelude::*;
verus! {
#[inline(always)]
fn split_exponent(exp:u16)->(r:(i32,usize,i32))
    requires 0x4018<=exp<=0x7ffe
    ensures r.0 as int==exp as int-16406, r.1<=681,
        -22<=r.2<=2, r.2 as int==r.0 as int-24*(r.1 as int+1),
{
    let e=exp as i32-16406;
    let j=((e-3)/24).max(0);
    (e,j as usize,e-24*(j+1))
}
#[inline(always)]
fn source_index(base:usize,jx:usize,i:usize)->(r:Option<usize>)
    requires base<=681,jx<=2,i<=6
    ensures if base+i<jx {r.is_none()} else {
        r==Some((base+i-jx) as usize) && r.unwrap()<690
    },
{
    if base+i<jx {None}else{Some(base+i-jx)}
}
#[inline(always)]
fn product_end(i:usize,jx:usize)->(r:usize)
    requires i<=17,jx<=2
    ensures r==i+jx, r<20,
{i+jx}
#[inline(always)]
fn grow(_jx:usize,jz:usize,k:usize,_base:usize)->(r:Option<usize>)
    requires _jx<=2,jz<=19,k<=4,_base<=681
    ensures if jz+k<=8 {
      r==Some((jz+k) as usize) && r.unwrap()+_base<690 && r.unwrap()+_jx<20
    } else {r.is_none()},
{
    let end=jz+k;
    if end<=8 {Some(end)}else{None}
}

#[inline(always)]
fn accepted_chunks(a:u32,b:u32,c:u32)->(r:bool)
    ensures r==(0x800000<=a<0x1000000 && b<=0x1000000
        && c<=0xffff00 && c%256==0 && (b==0x1000000 ==> c==0)),
{
    assert((c&255==0)==(c%256==0) && (a>>23==1)==(0x800000<=a&&a<0x1000000)) by(bit_vector);
    a>>23==1 && b<=0x1000000 && c<=0xffff00
        && c&255==0 && (b!=0x1000000 || c==0)
}
extern "C" fn refine80(input:u16,reduced:u16,second:bool)->(r:bool)
    ensures r==((input&0x7fff) as int - (reduced&0x7fff) as int > if second {61int}else{22int}),
{
    let a=(input&0x7fff) as i32;
    let b=(reduced&0x7fff) as i32;
    let threshold=if second {61}else{22};
    a-b>threshold
}
extern "C" fn tan_odd80(n:i32)->(r:u32)
    ensures r==(n as u32)%2,r<=1,
{
    assert(((n as u32)&1)==(n as u32)%2) by(bit_vector);
    (n as u32)&1
}
extern "C" fn quadrant80(n:i32)->(r:u32)
    ensures r == (n as u32)%4, r<4,
{
    assert((n as u32)&3==(n as u32)%4) by(bit_vector);
    (n as u32)&3
}
}
const IPIO2: [i32; 690] = [
    0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041, 0xFE5163,
    0xABDEBB, 0xC561B7, 0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C, 0xFE1DEB, 0x1CB129,
    0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C, 0x7026B4, 0x5F7E41, 0x3991D6, 0x398353, 0x39F49C,
    0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F, 0xEF2F11, 0x8B5A0A, 0x6D1F6D, 0x367ECF,
    0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D, 0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7, 0x8A5292,
    0xEA6BFB, 0x5FB11F, 0x8D5D08, 0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3,
    0x91615E, 0xE61B08, 0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA,
    0x73A8C9, 0x60E27B, 0xC08C6B, 0x47C419, 0xC367CD, 0xDCE809, 0x2A8359, 0xC4768B, 0x961CA6,
    0xDDAF44, 0xD15719, 0x053EA5, 0xFF0705, 0x3F7E33, 0xE832C2, 0xDE4F98, 0x327DBB, 0xC33D26,
    0xEF6B1E, 0x5EF89F, 0x3A1F35, 0xCAF27F, 0x1D87F1, 0x21907C, 0x7C246A, 0xFA6ED5, 0x772D30,
    0x433B15, 0xC614B5, 0x9D19C3, 0xC2C4AD, 0x414D2C, 0x5D000C, 0x467D86, 0x2D71E3, 0x9AC69B,
    0x006233, 0x7CD2B4, 0x97A7B4, 0xD55537, 0xF63ED7, 0x1810A3, 0xFC764D, 0x2A9D64, 0xABD770,
    0xF87C63, 0x57B07A, 0xE71517, 0x5649C0, 0xD9D63B, 0x3884A7, 0xCB2324, 0x778AD6, 0x23545A,
    0xB91F00, 0x1B0AF1, 0xDFCE19, 0xFF319F, 0x6A1E66, 0x615799, 0x47FBAC, 0xD87F7E, 0xB76522,
    0x89E832, 0x60BFE6, 0xCDC4EF, 0x09366C, 0xD43F5D, 0xD7DE16, 0xDE3B58, 0x929BDE, 0x2822D2,
    0xE88628, 0x4D58E2, 0x32CAC6, 0x16E308, 0xCB7DE0, 0x50C017, 0xA71DF3, 0x5BE018, 0x34132E,
    0x621283, 0x014883, 0x5B8EF5, 0x7FB0AD, 0xF2E91E, 0x434A48, 0xD36710, 0xD8DDAA, 0x425FAE,
    0xCE616A, 0xA4280A, 0xB499D3, 0xF2A606, 0x7F775C, 0x83C2A3, 0x883C61, 0x78738A, 0x5A8CAF,
    0xBDD76F, 0x63A62D, 0xCBBFF4, 0xEF818D, 0x67C126, 0x45CA55, 0x36D9CA, 0xD2A828, 0x8D61C2,
    0x77C912, 0x142604, 0x9B4612, 0xC459C4, 0x44C5C8, 0x91B24D, 0xF31700, 0xAD43D4, 0xE54929,
    0x10D5FD, 0xFCBE00, 0xCC941E, 0xEECE70, 0xF53E13, 0x80F1EC, 0xC3E7B3, 0x28F8C7, 0x940593,
    0x3E71C1, 0xB3092E, 0xF3450B, 0x9C1288, 0x7B20AB, 0x9FB52E, 0xC29247, 0x2F327B, 0x6D550C,
    0x90A772, 0x1FE76B, 0x96CB31, 0x4A1679, 0xE27941, 0x89DFF4, 0x9794E8, 0x84E6E2, 0x973199,
    0x6BED88, 0x365F5F, 0x0EFDBB, 0xB49A48, 0x6CA467, 0x427271, 0x325D8D, 0xB8159F, 0x09E5BC,
    0x25318D, 0x3974F7, 0x1C0530, 0x010C0D, 0x68084B, 0x58EE2C, 0x90AA47, 0x02E774, 0x24D6BD,
    0xA67DF7, 0x72486E, 0xEF169F, 0xA6948E, 0xF691B4, 0x5153D1, 0xF20ACF, 0x339820, 0x7E4BF5,
    0x6863B2, 0x5F3EDD, 0x035D40, 0x7F8985, 0x295255, 0xC06437, 0x10D86D, 0x324832, 0x754C5B,
    0xD4714E, 0x6E5445, 0xC1090B, 0x69F52A, 0xD56614, 0x9D0727, 0x50045D, 0xDB3BB4, 0xC576EA,
    0x17F987, 0x7D6B49, 0xBA271D, 0x296996, 0xACCCC6, 0x5414AD, 0x6AE290, 0x89D988, 0x50722C,
    0xBEA404, 0x940777, 0x7030F3, 0x27FC00, 0xA871EA, 0x49C266, 0x3DE064, 0x83DD97, 0x973FA3,
    0xFD9443, 0x8C860D, 0xDE4131, 0x9D3992, 0x8C70DD, 0xE7B717, 0x3BDF08, 0x2B3715, 0xA0805C,
    0x93805A, 0x921110, 0xD8E80F, 0xAF806C, 0x4BFFDB, 0x0F9038, 0x761859, 0x15A562, 0xBBCB61,
    0xB989C7, 0xBD4010, 0x04F2D2, 0x277549, 0xF6B6EB, 0xBB22DB, 0xAA140A, 0x2F2689, 0x768364,
    0x333B09, 0x1A940E, 0xAA3A51, 0xC2A31D, 0xAEEDAF, 0x12265C, 0x4DC26D, 0x9C7A2D, 0x9756C0,
    0x833F03, 0xF6F009, 0x8C402B, 0x99316D, 0x07B439, 0x15200C, 0x5BC3D8, 0xC492F5, 0x4BADC6,
    0xA5CA4E, 0xCD37A7, 0x36A9E6, 0x9492AB, 0x6842DD, 0xDE6319, 0xEF8C76, 0x528B68, 0x37DBFC,
    0xABA1AE, 0x3115DF, 0xA1AE00, 0xDAFB0C, 0x664D64, 0xB705ED, 0x306529, 0xBF5657, 0x3AFF47,
    0xB9F96A, 0xF3BE75, 0xDF9328, 0x3080AB, 0xF68C66, 0x15CB04, 0x0622FA, 0x1DE4D9, 0xA4B33D,
    0x8F1B57, 0x09CD36, 0xE9424E, 0xA4BE13, 0xB52333, 0x1AAAF0, 0xA8654F, 0xA5C1D2, 0x0F3F0B,
    0xCD785B, 0x76F923, 0x048B7B, 0x721789, 0x53A6C6, 0xE26E6F, 0x00EBEF, 0x584A9B, 0xB7DAC4,
    0xBA66AA, 0xCFCF76, 0x1D02D1, 0x2DF1B1, 0xC1998C, 0x77ADC3, 0xDA4886, 0xA05DF7, 0xF480C6,
    0x2FF0AC, 0x9AECDD, 0xBC5C3F, 0x6DDED0, 0x1FC790, 0xB6DB2A, 0x3A25A3, 0x9AAF00, 0x9353AD,
    0x0457B6, 0xB42D29, 0x7E804B, 0xA707DA, 0x0EAA76, 0xA1597B, 0x2A1216, 0x2DB7DC, 0xFDE5FA,
    0xFEDB89, 0xFDBE89, 0x6C76E4, 0xFCA906, 0x70803E, 0x156E85, 0xFF87FD, 0x073E28, 0x336761,
    0x86182A, 0xEABD4D, 0xAFE7B3, 0x6E6D8F, 0x396795, 0x5BBF31, 0x48D784, 0x16DF30, 0x432DC7,
    0x356125, 0xCE70C9, 0xB8CB30, 0xFD6CBF, 0xA200A4, 0xE46C05, 0xA0DD5A, 0x476F21, 0xD21262,
    0x845CB9, 0x496170, 0xE0566B, 0x015299, 0x375550, 0xB7D51E, 0xC4F133, 0x5F6E13, 0xE4305D,
    0xA92E85, 0xC3B21D, 0x3632A1, 0xA4B708, 0xD4B1EA, 0x21F716, 0xE4698F, 0x77FF27, 0x80030C,
    0x2D408D, 0xA0CD4F, 0x99A520, 0xD3A2B3, 0x0A5D2F, 0x42F9B4, 0xCBDA11, 0xD0BE7D, 0xC1DB9B,
    0xBD17AB, 0x81A2CA, 0x5C6A08, 0x17552E, 0x550027, 0xF0147F, 0x8607E1, 0x640B14, 0x8D4196,
    0xDEBE87, 0x2AFDDA, 0xB6256B, 0x34897B, 0xFEF305, 0x9EBFB9, 0x4F6A68, 0xA82A4A, 0x5AC44F,
    0xBCF82D, 0x985AD7, 0x95C7F4, 0x8D4D0D, 0xA63A20, 0x5F57A4, 0xB13F14, 0x953880, 0x0120CC,
    0x86DD71, 0xB6DEC9, 0xF560BF, 0x11654D, 0x6B0701, 0xACB08C, 0xD0C0B2, 0x485551, 0x0EFB1E,
    0xC37295, 0x3B06A3, 0x3540C0, 0x7BDC06, 0xCC45E0, 0xFA294E, 0xC8CAD6, 0x41F3E8, 0xDE647C,
    0xD8649B, 0x31BED9, 0xC397A4, 0xD45877, 0xC5E369, 0x13DAF0, 0x3C3ABA, 0x461846, 0x5F7555,
    0xF5BDD2, 0xC6926E, 0x5D2EAC, 0xED440E, 0x423E1C, 0x87C461, 0xE9FD29, 0xF3D6E7, 0xCA7C22,
    0x35916F, 0xC5E008, 0x8DD7FF, 0xE26A6E, 0xC6FDB0, 0xC10893, 0x745D7C, 0xB2AD6B, 0x9D6ECD,
    0x7B723E, 0x6A11C6, 0xA9CFF7, 0xDF7329, 0xBAC9B5, 0x5100B7, 0x0DB2E2, 0x24BA74, 0x607DE5,
    0x8AD874, 0x2C150D, 0x0C1881, 0x94667E, 0x162901, 0x767A9F, 0xBEFDFD, 0xEF4556, 0x367ED9,
    0x13D9EC, 0xB9BA8B, 0xFC97C4, 0x27A831, 0xC36EF1, 0x36C594, 0x56A8D8, 0xB5A8B4, 0x0ECCCF,
    0x2D8912, 0x34576F, 0x89562C, 0xE3CE99, 0xB920D6, 0xAA5E6B, 0x9C2A3E, 0xCC5F11, 0x4A0BFD,
    0xFBF4E1, 0x6D3B8E, 0x2C86E2, 0x84D4E9, 0xA9B4FC, 0xD1EEEF, 0xC9352E, 0x61392F, 0x442138,
    0xC8D91B, 0x0AFC81, 0x6A4AFB, 0xD81C2F, 0x84B453, 0x8C994E, 0xCC2254, 0xDC552A, 0xD6C6C0,
    0x96190B, 0xB8701A, 0x649569, 0x605A26, 0xEE523F, 0x0F117F, 0x11B5F4, 0xF5CBFC, 0x2DBC34,
    0xEEBC34, 0xCC5DE8, 0x605EDD, 0x9B8E67, 0xEF3392, 0xB817C9, 0x9B5861, 0xBC57E1, 0xC68351,
    0x103ED8, 0x4871DD, 0xDD1C2D, 0xA118AF, 0x462C21, 0xD7F359, 0x987AD9, 0xC0549E, 0xFA864F,
    0xFC0656, 0xAE79E5, 0x362289, 0x22AD38, 0xDC9367, 0xAAE855, 0x382682, 0x9BE7CA, 0xA40D51,
    0xB13399, 0x0ED7A9, 0x480569, 0xF0B265, 0xA7887F, 0x974C88, 0x36D1F9, 0xB39221, 0x4A827B,
    0x21CF98, 0xDC9F40, 0x5547DC, 0x3A74E1, 0x42EB67, 0xDF9DFE, 0x5FD45E, 0xA4677B, 0x7AACBA,
    0xA2F655, 0x23882B, 0x55BA41, 0x086E59, 0x862A21, 0x834739, 0xE6E389, 0xD49EE5, 0x40FB49,
    0xE956FF, 0xCA0F1C, 0x8A59C5, 0x2BFA94, 0xC5C1D3, 0xCFC50F, 0xAE5ADB, 0x86C547, 0x624385,
    0x3B8621, 0x94792C, 0x876110, 0x7B4C2A, 0x1A2C80, 0x12BF43, 0x902688, 0x893C78, 0xE4C4A8,
    0x7BDBE5, 0xC23AC4, 0xEAF426, 0x8A67F7, 0xBF920D, 0x2BA365, 0xB1933D, 0x0B7CBD, 0xDC51A4,
    0x63DD27, 0xDDE169, 0x19949A, 0x9529A8, 0x28CE68, 0xB4ED09, 0x209F44, 0xCA984E, 0x638270,
    0x237C7E, 0x32B90F, 0x8EF5A7, 0xE75614, 0x08F121, 0x2A9DB5, 0x4D7E6F, 0x5119A5, 0xABF9B5,
    0xD6DF82, 0x61DD96, 0x023616, 0x9F3AC4, 0xA1A283, 0x6DED72, 0x7A8D39, 0xA9B882, 0x5C326B,
    0x5B2746, 0xED3400, 0x7700D2, 0x55F4FC, 0x4D5901, 0x8071E0,
];
// Every table coefficient is exactly representable, so this conversion
// is independent of MXCSR direction and cannot raise arithmetic status.
const fn binary64_table() -> [f64; 690] {
    let mut out = [0.0; 690];
    let mut i = 0;
    while i < 690 {
        assert!(IPIO2[i] >= 0 && IPIO2[i] < 0x1000000);
        out[i] = IPIO2[i] as f64;
        i += 1;
    }
    out
}
const IPIO2_F64: [f64; 690] = binary64_table();

const PIO2: [f64; 5] = [
    f64::from_bits(0x3ff921fb40000000),
    f64::from_bits(0x3e74442d00000000),
    f64::from_bits(0x3cf8469880000000),
    f64::from_bits(0x3b78cc5160000000),
    f64::from_bits(0x39f01b8380000000),
];

#[inline(always)]
fn add(x: f64, y: f64) -> f64 {
    let r;
    unsafe {
        asm!("addsd {a}, {b}",a=inout(xmm_reg)x=>r,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    r
}

#[inline(always)]
fn sub(x: f64, y: f64) -> f64 {
    let r;
    unsafe {
        asm!("subsd {a}, {b}",a=inout(xmm_reg)x=>r,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    r
}

#[inline(always)]
fn mul(x: f64, y: f64) -> f64 {
    let r;
    unsafe {
        asm!("mulsd {a}, {b}",a=inout(xmm_reg)x=>r,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    r
}

#[inline(always)]
fn to_int(x: f64) -> i32 {
    let r;
    unsafe {
        asm!("cvttsd2si {r:e}, {x}",r=out(reg)r,x=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    r
}
#[inline(always)]
fn wide_int(x: f64) -> i64 {
    let r;
    unsafe {
        asm!("cvttsd2si {r}, {x}",r=out(reg)r,x=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    r
}
#[inline(always)]
fn neg(x: f64) -> f64 {
    f64::from_bits(x.to_bits() ^ (1u64 << 63))
}
#[inline(always)]
fn scale(x: f64, e: i32) -> f64 {
    mul(x, f64::from_bits(((1023 + e) as u64) << 52))
}
// Keep every addition, including the initial +0, and preserve the
// original x[0], x[1], x[2] order under the current rounding direction.
#[inline(always)]
fn product(x: &[f64; 3], f: &[f64; 20], jx: usize, i: usize) -> Option<f64> {
    Some(match jx {
        0 => add(0.0, mul(x[0], *f.get(i)?)),
        1 => {
            let a = add(0.0, mul(x[0], *f.get(product_end(i, 1))?));
            add(a, mul(x[1], *f.get(i)?))
        }
        2 => {
            let a = add(0.0, mul(x[0], *f.get(product_end(i, 2))?));
            let a = add(a, mul(x[1], *f.get(product_end(i, 1))?));
            add(a, mul(x[2], *f.get(i)?))
        }
        _ => return None,
    })
}

#[inline(always)]
fn finish_reduction(
    iq: &[i32; 20],
    q: &mut [f64; 20],
    count: usize,
    q0: i32,
) -> Option<(f64, f64)> {
    let jz = count;
    let mut power = scale(1.0, q0);
    for i in (0..=jz).rev() {
        *q.get_mut(i)? = mul(power, f64::from(*iq.get(i)?));
        power = scale(power, -24);
    }
    let mut fq = [0.0; 20];
    for i in (0..=jz).rev() {
        let mut sum = 0.0;
        for k in 0..=4.min(jz - i) {
            sum = add(sum, mul(*PIO2.get(k)?, *q.get(i + k)?));
        }
        *fq.get_mut(jz - i)? = sum;
    }
    let mut hi = 0.0;
    for i in (0..=jz).rev() {
        hi = add(hi, *fq.get(i)?);
    }
    let mut lo = sub(fq[0], hi);
    for i in 1..=jz {
        lo = add(lo, *fq.get(i)?);
    }
    Some((hi, lo))
}

#[inline(never)]
fn large(xx: [f64; 3], jx: usize, exp: u16) -> Option<(i32, f64, f64)> {
    let (_, base, mut q0) = split_exponent(exp);
    let mut f = [0.0; 20];
    let mut q = [0.0; 20];
    let mut iq = [0i32; 20];
    for i in 0..=jx + 4 {
        *f.get_mut(i)? = if let Some(j) = source_index(base, jx, i) {
            *IPIO2_F64.get(j)?
        } else {
            0.0
        };
    }
    for i in 0..=4 {
        *q.get_mut(i)? = product(&xx, &f, jx, i)?;
    }
    let mut jz = 4usize;
    let (n, ih, mut z) = loop {
        let mut zz = *q.get(jz)?;
        for i in 0..jz {
            let carry = f64::from(to_int(scale(zz, -24)));
            *iq.get_mut(i)? = to_int(sub(zz, scale(carry, 24)));
            zz = add(*q.get(jz - i - 1)?, carry);
        }
        zz = scale(zz, q0);
        let eighth = mul(zz, 0.125);
        // The range here is nonnegative; native truncation has exact floor value.
        zz = sub(zz, mul(8.0, wide_int(eighth) as f64));
        let mut n = to_int(zz);
        zz = sub(zz, f64::from(n));
        let mut ih = 0;
        if q0 > 0 {
            let last = iq.get_mut(jz - 1)?;
            let part = *last >> (24 - q0);
            n += part;
            *last -= part << (24 - q0);
            ih = *last >> (23 - q0);
        } else if q0 == 0 {
            ih = *iq.get(jz - 1)? >> 23;
        } else if zz >= 0.5 {
            ih = 2;
        }
        if ih > 0 {
            n += 1;
            let mut carry = false;
            for i in 0..jz {
                let v = iq.get_mut(i)?;
                if carry {
                    *v = 0xffffff - *v;
                } else if *v != 0 {
                    *v = 0x1000000 - *v;
                    carry = true;
                }
            }
            if q0 >= 1 {
                *iq.get_mut(jz - 1)? &= if q0 == 1 { 0x7fffff } else { 0x3fffff };
            }
            if ih == 2 {
                zz = sub(1.0, zz);
                if carry {
                    zz = sub(zz, scale(1.0, q0));
                }
            }
        }
        let mut aggregate = 0;
        if zz == 0.0 {
            for i in 4..jz {
                aggregate |= *iq.get(i)?;
            }
        }
        if zz != 0.0 || aggregate != 0 {
            break (n, ih, zz);
        }
        let mut k = 1;
        while *iq.get(4usize.checked_sub(k)?)? == 0 {
            k += 1;
        }
        let end = grow(jx, jz, k, base)?;
        for i in jz + 1..=end {
            *f.get_mut(jx + i)? = *IPIO2_F64.get(base + i)?;
            *q.get_mut(i)? = product(&xx, &f, jx, i)?;
        }
        jz = end;
    };
    if z == 0.0 {
        jz = jz.checked_sub(1)?;
        q0 -= 24;
        while *iq.get(jz)? == 0 {
            jz = jz.checked_sub(1)?;
            q0 -= 24;
        }
    } else {
        z = scale(z, -q0);
        if z >= 16777216.0 {
            let carry = f64::from(to_int(scale(z, -24)));
            *iq.get_mut(jz)? = to_int(sub(z, scale(carry, 24)));
            jz += 1;
            q0 += 24;
            *iq.get_mut(jz)? = to_int(carry);
        } else {
            *iq.get_mut(jz)? = to_int(z);
        }
    }
    let (hi, lo) = finish_reduction(&iq, &mut q, jz, q0)?;
    Some((
        n & 7,
        if ih == 0 { hi } else { neg(hi) },
        if ih == 0 { lo } else { neg(lo) },
    ))
}

// Read a radix limb as an integer, without changing MXCSR/x87 state.
// Limb domain is a binary64 exact integer in [0, 2^24]; signed zero
// is permitted and original float chunks are still passed to the core.
fn chunk_word(x: f64) -> Option<u32> {
    let bits = x.to_bits();
    if bits << 1 == 0 {
        return Some(0);
    }
    let e = ((bits >> 52) & 2047) as u32;
    if bits >> 63 != 0 || !(1023..=1047).contains(&e) {
        return None;
    }
    let m = (bits & 0x000f_ffff_ffff_ffff) | (1u64 << 52);
    let shift = 1075 - e;
    if m & ((1u64 << shift) - 1) != 0 {
        return None;
    }
    Some((m >> shift) as u32)
}
unsafe extern "C" fn reduce_chunks80(
    src: *const f64,
    out: *mut f64,
    e: i32,
    len: i32,
    prec: i32,
) -> i32 {
    if !(2..=16360).contains(&e) || !(1..=3).contains(&len) || prec != 2 {
        return -3;
    }
    let a = unsafe { src.read() };
    let b = if len >= 2 {
        unsafe { src.add(1).read() }
    } else {
        0.0
    };
    let c = if len >= 3 {
        unsafe { src.add(2).read() }
    } else {
        0.0
    };
    let (Some(i), Some(j), Some(k)) = (chunk_word(a), chunk_word(b), chunk_word(c)) else {
        return -3;
    };
    if !accepted_chunks(i, j, k) {
        return -3;
    }
    let Some((n, h, l)) = large([a, b, c], (len - 1) as usize, (e + 16406) as u16) else {
        return -2;
    };
    unsafe {
        out.write(h);
        out.add(1).write(l);
    }
    n
}

core::arch::global_asm!(include_str!("large.S"), reduce=sym reduce_chunks80);
core::arch::global_asm!(include_str!("medium.S"), refine=sym refine80);
core::arch::global_asm!(include_str!("kernels.S"));
core::arch::global_asm!(include_str!("outer.S"), quadrant=sym quadrant80, odd=sym tan_odd80);
core::arch::global_asm!(include_str!("tangent.S"));
