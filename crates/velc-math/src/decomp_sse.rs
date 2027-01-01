//! Register-only effects used by the x86-64 decomposition entries (H2).
use core::arch::asm;
use vstd::prelude::*;

verus! {

pub const NAN_ADD: u8 = 0;
pub const OVERFLOW_ADD: u8 = 1;
pub const TINY_SQUARES: u8 = 2;
pub const SCALE: u8 = 3;
pub const SQUARE: u8 = 4;
pub const ZERO_TEST: u8 = 5;
pub const NEG_RECIP_SQUARE: u8 = 6;

// Only the selection and operands of a native result, not the instruction's
// numerical behavior, the active MXCSR state, or its exceptions, are modeled.
pub uninterp spec fn sse_response64(op: u8, x: f64, y: f64, r: (f64, u8)) -> bool;
pub uninterp spec fn sse_response32(op: u8, x: f32, y: f32, r: (f32, u8)) -> bool;

#[verifier::external_body]
#[inline(always)]
pub fn fp_effect64<const OP: u8>(x: f64, y: f64) -> (r: (f64, u8))
    requires OP <= NEG_RECIP_SQUARE,
    ensures sse_response64(OP, x, y, r),
        OP == ZERO_TEST ==> r.0 == 0.0f64 && r.1 <= 1,
        OP != ZERO_TEST ==> r.1 == 0,
{
    let mut y = y;
    // SAFETY: every instance performs only the stated register operations.
    unsafe {
        match OP {
            NAN_ADD => {
                asm!("addsd {y}, {x}", y = inout(xmm_reg) y, x = in(xmm_reg) x, options(nostack));
                (y, 0)
            }
            OVERFLOW_ADD => {
                asm!("addsd {x}, {x}", x = inout(xmm_reg) x => _, options(nostack));
                (0.0, 0)
            }
            TINY_SQUARES => {
                asm!("mulsd {x}, {x}", "mulsd {y}, {y}", "addsd {x}, {y}",
                     x = inout(xmm_reg) x => _, y = inout(xmm_reg) y => _, options(nostack));
                (0.0, 0)
            }
            SCALE => {
                asm!("mulsd {x}, {scale}", x = inout(xmm_reg) x => _, scale = in(xmm_reg) y, options(nostack));
                (0.0, 0)
            }
            SQUARE => {
                let z: f64;
                asm!("mulsd {x}, {x}", x = inout(xmm_reg) x => z, options(nomem, nostack));
                (z, 0)
            }
            ZERO_TEST => {
                let zero: u8;
                asm!("ucomisd {x}, {zero_fp}", "sete {zero}", x = in(xmm_reg) x,
                     zero_fp = in(xmm_reg) 0.0f64, zero = lateout(reg_byte) zero, options(nomem, nostack));
                (0.0, zero)
            }
            NEG_RECIP_SQUARE => {
                let sq: f64;
                let inf: f64;
                asm!("mulsd {x}, {x}", x = inout(xmm_reg) x => sq, options(nomem, nostack));
                asm!("divsd {n}, {sq}", n = inout(xmm_reg) -1.0f64 => inf, sq = in(xmm_reg) sq,
                     options(nomem, nostack));
                (inf, 0)
            }
            _ => (0.0, 0),
        }
    }
}

#[verifier::external_body]
#[inline(always)]
pub fn fp_effect32<const OP: u8>(x: f32, y: f32) -> (r: (f32, u8))
    requires OP <= NEG_RECIP_SQUARE,
    ensures sse_response32(OP, x, y, r),
        OP == ZERO_TEST ==> r.0 == 0.0f32 && r.1 <= 1,
        OP != ZERO_TEST ==> r.1 == 0,
{
    let mut y = y;
    // SAFETY: every instance performs only the stated register operations.
    unsafe {
        match OP {
            NAN_ADD => {
                asm!("addss {y}, {x}", y = inout(xmm_reg) y, x = in(xmm_reg) x, options(nostack));
                (y, 0)
            }
            OVERFLOW_ADD => {
                asm!("addss {x}, {x}", x = inout(xmm_reg) x => _, options(nostack));
                (0.0, 0)
            }
            TINY_SQUARES => {
                asm!("mulss {x}, {x}", "mulss {y}, {y}", "addss {x}, {y}",
                     x = inout(xmm_reg) x => _, y = inout(xmm_reg) y => _, options(nostack));
                (0.0, 0)
            }
            SCALE => {
                asm!("mulss {x}, {scale}", x = inout(xmm_reg) x => _, scale = in(xmm_reg) y, options(nostack));
                (0.0, 0)
            }
            SQUARE => {
                let z: f32;
                asm!("mulss {x}, {x}", x = inout(xmm_reg) x => z, options(nomem, nostack));
                (z, 0)
            }
            ZERO_TEST => {
                let zero: u8;
                asm!("ucomiss {x}, {zero_fp}", "sete {zero}", x = in(xmm_reg) x,
                     zero_fp = in(xmm_reg) 0.0f32, zero = lateout(reg_byte) zero, options(nomem, nostack));
                (0.0, zero)
            }
            NEG_RECIP_SQUARE => {
                let sq: f32;
                let inf: f32;
                asm!("mulss {x}, {x}", x = inout(xmm_reg) x => sq, options(nomem, nostack));
                asm!("divss {n}, {sq}", n = inout(xmm_reg) -1.0f32 => inf, sq = in(xmm_reg) sq,
                     options(nomem, nostack));
                (inf, 0)
            }
            _ => (0.0, 0),
        }
    }
}

}
