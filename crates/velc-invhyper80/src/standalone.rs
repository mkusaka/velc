#![no_std]
use vstd::prelude::*;
verus! {
extern "C" fn acosh_route(se:u16)->(r:u32)
 ensures r==if se<0x4000 {0u32}else if se<0x401f {1}else if se&0x8000!=0 {3}else{2},
{
    if se<0x4000 {0}else if se<0x401f {1}else if se&0x8000!=0 {3}else{2}
}
extern "C" fn asinh_route(se:u16)->(r:u32)
 ensures r==if se&0x7fff>=0x401f {3u32}
   else if se&0x7fff>=0x4000 {2}else if se&0x7fff>=0x3fdf {1}else{0},
{
    let e=se&0x7fff;
    if e>=0x401f {3}else if e>=0x4000 {2}else if e>=0x3fdf {1}else{0}
}
extern "C" fn atanh_route(se:u16)->(r:u32)
 ensures r==if se&0x7fff>=0x03fe {3u32}else if se&0x7fff>=0x03df {2}
    else if se&0x7fff==0 {1}else{0},
{
    // These encodings intentionally match pinned binary80 source, whose
    // branch uses the smaller bias constant rather than the binary80 bias.
    let e=se&0x7fff;
    if e>=0x03fe {3}else if e>=0x03df {2}else if e==0 {1}else{0}
}
}
core::arch::global_asm!(include_str!("invhyper80.S"), acosh_route=sym acosh_route, asinh_route=sym asinh_route, atanh_route=sym atanh_route);
