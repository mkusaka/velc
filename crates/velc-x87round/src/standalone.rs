#![no_std]
// Every export here is a binary80 `long double` function.
#![cfg_attr(target_arch = "aarch64", allow(dead_code))]
#[cfg(target_arch = "x86_64")]
use core::arch::global_asm;
use vstd::prelude::*;
verus! {
pub extern "C" fn __velc_x87word(old:u16, mode:u16)->(r:u16)
    ensures r&255==old&255, r>>8==(match mode {1=>7u16,2=>11u16,_=>15u16}),
        (r>>10)&3 == if mode==1 {1u16}else if mode==2 {2u16}else{3u16}
{
    let h=match mode{1=>7u16,2=>11u16,_=>15u16};
    assert(h>>2 == if mode==1 {1u16}else if mode==2 {2u16}else{3u16}) by(bit_vector) requires h==(match mode {1=>7u16,2=>11u16,_=>15u16});
    let r=(old&255)|(h<<8);
    assert(r&255==old&255 && r>>8==h && ((r>>10)&3)==(h>>2))
       by(bit_vector) requires h==7||h==11||h==15, r==(old&255)|(h<<8);
    r
}
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("x87round.S"), word=sym __velc_x87word);
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("atan80.S"));
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("complex80-compat.S"));
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("clogl.S"));
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("invtrig80.S"));
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("cpowl.S"));
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("catan80.S"));
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("casin80.S"));
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("cacos80.S"));
