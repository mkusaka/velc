#![no_std]
use vstd::prelude::*;
verus! {
spec fn below(e:u16,w:u32,cut:u16,m:u32)->bool {
    e<cut || e==cut&&w<m
}
fn lower(e:u16,w:u32,cut:u16,m:u32)->(r:bool)
 ensures r==below(e,w,cut,m),
{ e<cut || e==cut&&w<m }
extern "C" fn sinh_route(se:u16,w:u32)->(r:u32)
 ensures r=={
    let e=se&0x7fff;
    if !below(e,w,0x400c,0xb17217f7) {3u32} else if e>=0x3fff {2}
    else if e>=0x3fdf {1}else{0}
 },
{
    let e=se&0x7fff;
    if !lower(e,w,0x400c,0xb17217f7) {3} else if e>=0x3fff {2}
    else if e>=0x3fdf {1}else{0}
}
extern "C" fn cosh_route(se:u16,w:u32)->(r:u32)
 ensures r=={
    let e=se&0x7fff;
    if below(e,w,0x3ffe,0xb17217f7) {if e<0x3fdf {0u32}else{1}}
    else if below(e,w,0x400c,0xb17217f7) {2}else{3}
 },
{
    let e=se&0x7fff;
    if lower(e,w,0x3ffe,0xb17217f7) {if e<0x3fdf {0}else{1}}
    else if lower(e,w,0x400c,0xb17217f7) {2}else{3}
}
extern "C" fn tanh_route(se:u16,w:u32)->(r:u32)
 ensures r=={
    let e=se&0x7fff;
    if e>0x3ffe || e==0x3ffe&&w>0x8c9f53d5 {if e>=0x4004 {3u32}else{2}}
    else if e>0x3ffd || e==0x3ffd&&w>0x82c577d4 {1}else{0}
 },
{
    let e=se&0x7fff;
    if e>0x3ffe || e==0x3ffe&&w>0x8c9f53d5 {if e>=0x4004 {3}else{2}}
    else if e>0x3ffd || e==0x3ffd&&w>0x82c577d4 {1}else{0}
}
}
core::arch::global_asm!(
    include_str!("hyper80.S"),
    sinh_route=sym sinh_route,
    cosh_route=sym cosh_route,
    tanh_route=sym tanh_route
);
