//! Pure SysV GP cursor/argument representation decisions actually executed by
//! the formatted output runtime. Nothing here validates arbitrary va_list memory.
use super::format_grammar::{H, HH, PLAIN};
use vstd::prelude::*;

verus! {

#[cfg(target_arch = "x86_64")]
pub const GP_END:u32=48;
#[cfg(target_arch = "x86_64")]
pub const STEP:u32=8;

#[cfg(target_arch = "x86_64")]
#[inline(always)]
#[allow(clippy::manual_is_multiple_of)] // Solver-visible modulus, not a trusted intrinsic.
pub fn gp_slot(gp:u32)->(r:Option<(bool,usize,u32)>)
    ensures
        r.is_none() <==> gp>GP_END || gp%STEP!=0,
        r.is_some() ==> {
            let (use_stack,at,next)=r.unwrap();
            if use_stack {
                gp==GP_END && at==0 && next==GP_END
            } else {
                gp<GP_END && at==gp && next==gp+STEP &&
                at as int+8<=GP_END && next%STEP==0 && next<=GP_END
            }
        },
{
    if gp>GP_END || gp%STEP!=0 {return None}
    if gp==GP_END {Some((true,0,gp))}
    else {Some((false,gp as usize,gp+STEP))}
}

pub open spec fn narrow_mask(len:u8)->u64 {
    if len==HH {0xff}
    else if len==H {0xffff}
    else if len==PLAIN {0xffff_ffff}
    else{u64::MAX}
}
pub open spec fn narrow_sign(len:u8)->u64 {
    if len==HH {0x80}
    else if len==H {0x8000}
    else if len==PLAIN {0x8000_0000}
    else{0x8000_0000_0000_0000}
}

#[inline(always)]
pub fn narrow(len:u8, value:u64,signed:bool)->(r:u64)
    ensures
        (r & narrow_mask(len)) == (value & narrow_mask(len)),
        (r & !narrow_mask(len)) ==
           if signed && (value & narrow_sign(len))!=0 {!narrow_mask(len)}else{0},
{
    let (mask,sign)=match len{
        HH=>(0xffu64,0x80u64),
        H=>(0xffffu64,0x8000u64),
        PLAIN=>(0xffff_ffffu64,0x8000_0000u64),
        _=>(u64::MAX,0x8000_0000_0000_0000u64),
    };
    let lo=value & mask;
    let hi=if signed && value & sign!=0 {!mask}else{0};
    let result=lo | hi;
    proof{
        assert(result & mask == value & mask) by(bit_vector)
            requires result==(value & mask)|hi, hi==0||hi==!mask;
        assert(result & !mask == hi) by(bit_vector)
            requires result==(value & mask)|hi, hi==0||hi==!mask;
    }
    result
}

}
