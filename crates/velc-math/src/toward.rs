#![allow(clippy::manual_range_contains)]
//! Native x86 mixed-precision adjacency and exception transport.
use core::arch::{asm, global_asm};
use vstd::prelude::*;
global_asm!(include_str!("toward.S"));

verus! {
#[inline(always)]
fn y_nan(m: u64, se: u16) -> (nan: bool)
    ensures nan == ((se & 0x7fff == 0x7fff && m != 0x8000000000000000) ||
        (se & 0x7fff != 0 && m < 0x8000000000000000))
{
    let e = se & 0x7fff;
    if e == 0x7fff { m != 0x8000000000000000 }
    else { e != 0 && m < 0x8000000000000000 }
}

#[inline(always)]
fn toward64(x: u64, zero: bool, y_negative: bool, greater: bool) -> (r: (u64,u8))
    ensures
        r.0 == if zero { if y_negative {(1u64 << 63) | 1} else {1u64} }
            else if (x >> 63 != 0) != greater {x.wrapping_add(1)} else {x.wrapping_sub(1)},
        r.1 == if (r.0 >> 52) & 2047 == 0 {1u8}
          else if (r.0 >> 52) & 2047 == 2047 {2u8} else {0u8}
{
    let bits = if zero {
        if y_negative { (1u64 << 63) | 1 } else { 1 }
    } else if (x >> 63 != 0) != greater {
        x.wrapping_add(1)
    } else {
        x.wrapping_sub(1)
    };
    let e = (bits >> 52) & 2047;
    (bits, if e == 0 {1} else if e == 2047 {2} else {0})
}
#[inline(always)]
fn x_nan64(bits: u64) -> (r: bool)
    ensures r == (bits % 9223372036854775808 > 0x7ff0000000000000)
{
    assert(bits & 0x7fffffffffffffff == bits % 9223372036854775808) by(bit_vector);
    bits & 0x7fffffffffffffff > 0x7ff0000000000000
}

#[inline(always)]
fn toward32(x: u32, zero: bool, y_negative: bool, greater: bool) -> (r: (u32,u8))
    ensures
        r.0 == if zero { if y_negative {(1u32 << 31) | 1} else {1u32} }
            else if (x >> 31 != 0) != greater {x.wrapping_add(1)} else {x.wrapping_sub(1)},
        r.1 == if (r.0 >> 23) & 255 == 0 {1u8}
          else if (r.0 >> 23) & 255 == 255 {2u8} else {0u8}
{
    let bits = if zero {
        if y_negative { (1u32 << 31) | 1 } else { 1 }
    } else if (x >> 31 != 0) != greater {
        x.wrapping_add(1)
    } else {
        x.wrapping_sub(1)
    };
    let e = (bits >> 23) & 255;
    (bits, if e == 0 {1} else if e == 255 {2} else {0})
}
#[inline(always)]
fn x_nan32(bits: u32) -> (r: bool)
    ensures r == (bits % 2147483648 > 0x7f800000)
{
    assert(bits & 0x7fffffff == bits % 2147483648) by(bit_vector);
    bits & 0x7fffffff > 0x7f800000
}
}

// The wrappers receive an initialized 10-byte binary80 representation; the
// other six bytes in the SysV stack slot are not read. These routines preserve
// the native x87 load, compare, NaN arithmetic and narrowing effects.
macro_rules! mixed_toward {
    ($export:ident,$core:ident,$isnan:ident,$f:ty,$size:literal,$zero:literal,$mov:literal,$add:literal,$mul:literal) => {
        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $export(x: $f, y: *const u8) -> $f {
            let (m,se) = unsafe {
                (y.cast::<u64>().read_unaligned(),y.add(8).cast::<u16>().read_unaligned())
            };
            let ox = x.to_bits();
            let mut temp = x;
            if $isnan(ox) || y_nan(m,se) {
                // The pinned reference adds y in ST0 to x as a memory operand.
                unsafe {
                    asm!("fld tbyte ptr [{y}]",concat!("fadd ",$size," ptr [{out}]"),
                         concat!("fstp ",$size," ptr [{out}]"),
                         y=in(reg)y,out=in(reg)&mut temp,
                         out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                         out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
                         options(nostack));
                }
                return temp;
            }
            let equal:u8;
            let greater:u8;
            unsafe {
                asm!(concat!("fld ",$size," ptr [{x}]"),"fld tbyte ptr [{y}]",
                     "fucomi st(0), st(1)","sete {eq}","seta {gt}","fstp st(0)","fstp st(0)",
                     x=in(reg)&temp,y=in(reg)y,eq=lateout(reg_byte)equal,gt=lateout(reg_byte)greater,
                     out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                     out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
                     options(nostack,readonly));
            }
            if equal != 0 {
                unsafe {
                    asm!("fld tbyte ptr [{y}]",concat!("fstp ",$size," ptr [{out}]"),
                         y=in(reg)y,out=in(reg)&mut temp,
                         out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                         out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
                         options(nostack));
                }
                return temp;
            }
            let zero:u8;
            // Use the native zero comparison, including MXCSR.DAZ and denormal status.
            unsafe {
                asm!(concat!($zero," {x}, {fzero}"),"sete {zero}",x=in(xmm_reg)x,
                     fzero=in(xmm_reg)(0.0 as $f),zero=lateout(reg_byte)zero,options(nostack,nomem));
            }
            // Both operands have been classified as non-NaN. Reuse the
            // ordered result: another x87 load/compare of the same values could
            // only repeat already-raised denormal status, not change the order.
            let (result,flags)=$core(ox,zero!=0,se>>15!=0,greater!=0);
            let z=<$f>::from_bits(result);
            if flags==1 {
                unsafe {
                    asm!(concat!($mov," {q}, {z}"),concat!($mul," {q}, {z}"),
                         concat!($mul," {u}, {u}"),concat!($add," {u}, {q}"),
                         q=out(xmm_reg) _, z=in(xmm_reg)z,u=inout(xmm_reg)x=>_,
                         options(nostack,nomem));
                }
            } else if flags==2 {
                unsafe {
                    asm!(concat!($add," {u}, {u}"),u=inout(xmm_reg)x=>_,
                         options(nostack,nomem));
                }
            }
            z
        }
    };
}
mixed_toward!(
    __velc_next_toward64,
    toward64,
    x_nan64,
    f64,
    "qword",
    "ucomisd",
    "movapd",
    "addsd",
    "mulsd"
);
mixed_toward!(
    __velc_next_toward32,
    toward32,
    x_nan32,
    f32,
    "dword",
    "ucomiss",
    "movaps",
    "addss",
    "mulss"
);
