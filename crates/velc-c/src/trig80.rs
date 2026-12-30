//! The x87 entries and their private kernels share local assembly labels.
use core::arch::global_asm;
use velc_math::trig80::{quadrant80, reduce_chunks80, refine80, tan_odd80};

global_asm!(include_str!("trig80/large.S"), reduce=sym reduce_chunks80);
global_asm!(include_str!("trig80/medium.S"), refine=sym refine80);
global_asm!(include_str!("trig80/kernels.S"));
global_asm!(include_str!("trig80/outer.S"), quadrant=sym quadrant80, odd=sym tan_odd80);
global_asm!(include_str!("trig80/tangent.S"));
