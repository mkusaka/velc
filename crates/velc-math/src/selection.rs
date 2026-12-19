//! Native binary32 and binary64 min/max and positive difference.
//! IEEE representation dispatch preserves the pinned raw NaN and sign rules.
use core::arch::asm;
use vstd::prelude::*;
verus! {

#[inline(always)]
fn choose64(x:u64,y:u64,op:u8)->(r:u8)
    requires op<3
    ensures {
        let xnan=(x%0x8000000000000000)>0x7ff0000000000000;
        let ynan=(y%0x8000000000000000)>0x7ff0000000000000;
        let xneg=x>=0x8000000000000000;let yneg=y>=0x8000000000000000;
        r==if xnan {if op==2 {0u8} else {1u8}}
           else if ynan {if op==2 {1u8} else {0u8}}
           else if op!=2 && xneg!=yneg {if xneg==(op==0) {1u8} else {0u8}}
           else {2u8}
    },
{
    let a=x&0x7fffffffffffffff;let b=y&0x7fffffffffffffff;let sx=x>>63!=0;let sy=y>>63!=0;
    assert(a==x%0x8000000000000000 && b==y%0x8000000000000000 && sx==(x>=0x8000000000000000) && sy==(y>=0x8000000000000000)) by(bit_vector)
      requires a==x&0x7fffffffffffffff, b==y&0x7fffffffffffffff, sx==(x>>63!=0), sy==(y>>63!=0);
    if a>0x7ff0000000000000 {if op==2{0}else{1}}
    else if b>0x7ff0000000000000 {if op==2{1}else{0}}
    else if op!=2 && sx!=sy {if sx==(op==0){1}else{0}}
    else{2}
}

#[inline(always)]
fn choose32(x:u32,y:u32,op:u8)->(r:u8)
    requires op<3
    ensures {
        let xnan=(x%0x80000000)>0x7f800000;
        let ynan=(y%0x80000000)>0x7f800000;
        let xneg=x>=0x80000000;let yneg=y>=0x80000000;
        r==if xnan {if op==2 {0u8} else {1u8}}
           else if ynan {if op==2 {1u8} else {0u8}}
           else if op!=2 && xneg!=yneg {if xneg==(op==0) {1u8} else {0u8}}
           else {2u8}
    },
{
    let a=x&0x7fffffff;let b=y&0x7fffffff;let sx=x>>31!=0;let sy=y>>31!=0;
    assert(a==x%0x80000000 && b==y%0x80000000 && sx==(x>=0x80000000) && sy==(y>=0x80000000)) by(bit_vector)
      requires a==x&0x7fffffff, b==y&0x7fffffff, sx==(x>>31!=0), sy==(y>>31!=0);
    if a>0x7f800000 {if op==2{0}else{1}}
    else if b>0x7f800000 {if op==2{1}else{0}}
    else if op!=2 && sx!=sy {if sx==(op==0){1}else{0}}
    else{2}
}
}

#[inline(always)]
fn bits64(x: f64) -> u64 {
    let r;
    unsafe {
        asm!("movq {r}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fmax(x: f64, y: f64) -> f64 {
    match choose64(bits64(x), bits64(y), 0) {
        0 => x,
        1 => y,
        _ => {
            let r;
            unsafe {
                asm!("maxsd {y}, {x}",y=inout(xmm_reg)y=>r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags));
            }
            r
        }
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fmin(x: f64, y: f64) -> f64 {
    match choose64(bits64(x), bits64(y), 1) {
        0 => x,
        1 => y,
        _ => {
            let r;
            unsafe {
                asm!("minsd {x}, {y}",x=inout(xmm_reg)x=>r,y=in(xmm_reg)y,options(nostack,nomem,preserves_flags));
            }
            r
        }
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fdim(x: f64, y: f64) -> f64 {
    match choose64(bits64(x), bits64(y), 2) {
        0 => x,
        1 => y,
        _ => {
            let r;
            unsafe {
                asm!("comisd {x}, {y}","jbe 2f","subsd {x}, {y}","jmp 3f","2:","xorpd {x}, {x}","3:",x=inout(xmm_reg)x=>r,y=in(xmm_reg)y,options(nostack,nomem));
            }
            r
        }
    }
}

#[inline(always)]
fn bits32(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fmaxf(x: f32, y: f32) -> f32 {
    match choose32(bits32(x), bits32(y), 0) {
        0 => x,
        1 => y,
        _ => {
            let r;
            unsafe {
                asm!("maxss {y}, {x}",y=inout(xmm_reg)y=>r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags));
            }
            r
        }
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fminf(x: f32, y: f32) -> f32 {
    match choose32(bits32(x), bits32(y), 1) {
        0 => x,
        1 => y,
        _ => {
            let r;
            unsafe {
                asm!("minss {x}, {y}",x=inout(xmm_reg)x=>r,y=in(xmm_reg)y,options(nostack,nomem,preserves_flags));
            }
            r
        }
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fdimf(x: f32, y: f32) -> f32 {
    match choose32(bits32(x), bits32(y), 2) {
        0 => x,
        1 => y,
        _ => {
            let r;
            unsafe {
                asm!("comiss {x}, {y}","jbe 2f","subss {x}, {y}","jmp 3f","2:","xorps {x}, {x}","3:",x=inout(xmm_reg)x=>r,y=in(xmm_reg)y,options(nostack,nomem));
            }
            r
        }
    }
}
