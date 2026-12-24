//! Machine accessors. Caller memory is never converted to references or
//! unconditionally initialized Rust objects. A call to an LLVM memory
//! intrinsic here could be lowered back to the symbol we are implementing.
use core::arch::asm;

/// The first and last width bytes cover the interval. All loads precede
/// every store, including when the two windows coincide or partly overlap.
#[inline(always)]
pub(super) unsafe fn copy_pair(dst: *mut u8, src: *const u8, len: usize, width: usize) {
    let delta = len - width;
    macro_rules! small {
        ($a:literal, $b:literal) => {
            // SAFETY: both windows are entirely inside the checked ranges.
            unsafe {
                asm!(concat!("mov ", $a, ", [{s}]"), concat!("mov ", $b, ", [{s}+{t}]"),
                     concat!("mov [{d}], ", $a), concat!("mov [{d}+{t}], ", $b),
                     s = in(reg) src, d = in(reg) dst, t = in(reg) delta,
                     out("rax") _, out("rcx") _, options(nostack, preserves_flags))
            }
        };
    }
    macro_rules! wide {
        ($(($a:tt, $b:tt, $o:literal)),+) => {
            // SAFETY: x86-64 provides SSE2. Registers are disjoint, and
            // movdqu does not assume alignment for the memory operands.
            unsafe {
                asm!(
                    $(concat!("movdqu ",$a,", [{s}+", $o, "]"),
                      concat!("movdqu ",$b,", [{s}+{t}+", $o, "]"),)+
                    $(concat!("movdqu [{d}+", $o, "], ", $a),
                      concat!("movdqu [{d}+{t}+", $o, "], ",$b),)+
                    s = in(reg) src, d = in(reg) dst, t = in(reg) delta,
                    $(out($a) _, out($b) _,)+ options(nostack, preserves_flags)
                )
            }
        };
    }
    match width {
        1 => small!("al", "cl"),
        2 => small!("ax", "cx"),
        4 => small!("eax", "ecx"),
        8 => small!("rax", "rcx"),
        16 => wide!(("xmm0", "xmm1", "0")),
        32 => wide!(("xmm0", "xmm2", "0"), ("xmm1", "xmm3", "16")),
        _ => wide!(
            ("xmm0", "xmm4", "0"),
            ("xmm1", "xmm5", "16"),
            ("xmm2", "xmm6", "32"),
            ("xmm3", "xmm7", "48")
        ),
    }
}

/// REP MOVSB is used only for disjoint ranges; the ABI has DF clear.
#[inline(always)]
pub(super) unsafe fn copy_rep(dst: *mut u8, src: *const u8, n: usize) {
    // SAFETY: verified disjoint windows cover n bytes each.
    unsafe {
        asm!("rep movsb", inout("rdi") dst => _, inout("rsi") src => _,
             inout("rcx") n => _, options(nostack, preserves_flags));
    }
}

/// Write a repeated unsigned byte at the endpoints of a bounded interval.
#[inline(always)]
pub(super) unsafe fn set_pair(dst: *mut u8, len: usize, width: usize, value: u8) {
    let delta = len - width;
    let word = u64::from(value) * 0x0101_0101_0101_0101;
    macro_rules! small {
        ($size:literal) => {
            // SAFETY: both stores are within the checked extent.
            unsafe {
                asm!(
                    concat!("mov [{d}], {v:", $size, "}"),
                    concat!("mov [{d}+{t}], {v:", $size, "}"),
                    d = in(reg) dst, t = in(reg) delta, v = in(reg) word,
                    options(nostack, preserves_flags)
                )
            }
        };
    }
    macro_rules! wide {
        ($($offset:literal),*) => {
            // SAFETY: duplicate the word to 16 bytes without assuming alignment.
            unsafe {
                asm!(
                    "movq xmm0, {v}", "punpcklqdq xmm0, xmm0",
                    $(concat!("movdqu [{d}+", $offset, "], xmm0"),
                      concat!("movdqu [{d}+{t}+", $offset, "], xmm0"),)*
                    d = in(reg) dst, t = in(reg) delta, v = in(reg) word,
                    out("xmm0") _, options(nostack, preserves_flags)
                )
            }
        };
    }
    match width {
        1 => small!("l"),
        2 => small!("x"),
        4 => small!("e"),
        8 => small!("r"),
        16 => wide!("0"),
        32 => wide!("0", "16"),
        _ => wide!("0", "16", "32", "48"),
    }
}

#[inline(always)]
pub(super) unsafe fn set_rep(dst: *mut u8, n: usize, value: u8) {
    // SAFETY: the verified caller covers the full n-byte destination.
    unsafe {
        asm!("rep stosb", inout("rdi") dst => _, inout("rcx") n => _,
             in("al") value, options(nostack, preserves_flags));
    }
}

/// Read exactly one byte as observed by the machine. Indeterminate C padding
/// may yield any byte; no reference to that padding is constructed.
#[inline(always)]
pub(super) unsafe fn byte(p: *const u8) -> u8 {
    let value: u8;
    // SAFETY: the caller has checked there is one byte remaining.
    unsafe {
        asm!("mov {b}, [{p}]", b = out(reg_byte) value, p = in(reg) p,
             options(nostack, readonly, preserves_flags));
    }
    value
}

#[inline(always)]
unsafe fn mismatch16(a: *const u8, b: *const u8) -> u16 {
    let equal: u32;
    // SAFETY: both ranges contain a complete unaligned 16-byte block.
    unsafe {
        asm!(
            "movdqu xmm0, [{a}]", "movdqu xmm1, [{b}]",
            "pcmpeqb xmm0, xmm1", "pmovmskb {eq:e}, xmm0",
            a = in(reg) a, b = in(reg) b, eq = lateout(reg) equal,
            out("xmm0") _, out("xmm1") _, options(nostack, readonly, preserves_flags)
        );
    }
    !equal as u16
}

use vstd::prelude::*;
verus! {
// Preserve the exact low-to-high byte order of four independent SSE2 masks.
#[inline(always)]
fn sse_mask(m0:u64,m1:u64,m2:u64,m3:u64)->(r:u64)
 requires m0<=0xffff,m1<=0xffff,m2<=0xffff,m3<=0xffff,
 ensures r&0xffff==m0, (r>>16)&0xffff==m1,
         (r>>32)&0xffff==m2, r>>48==m3,
{
 let r=m0|(m1<<16)|(m2<<32)|(m3<<48);
 assert(r&0xffff==m0 && (r>>16)&0xffff==m1 &&
        (r>>32)&0xffff==m2 && r>>48==m3) by(bit_vector)
   requires m0<=0xffff,m1<=0xffff,m2<=0xffff,m3<=0xffff,
     r==m0|(m1<<16)|(m2<<32)|(m3<<48);
 r
}
// Invert the equality masks without exchanging the two AVX2 vectors.
#[inline(always)]
fn avx_mask(lo:u32,hi:u32)->(r:u64)
 ensures r as u32==!lo, (r>>32) as u32==!hi,
{
 let r=!((lo as u64)|((hi as u64)<<32));
 assert(r as u32==!lo && (r>>32) as u32==!hi) by(bit_vector)
    requires r==!((lo as u64)|((hi as u64)<<32));
 r
}
}

/// Return the first unequal index, or the block width if all lanes match.
#[inline(always)]
pub(super) unsafe fn first(a: *const u8, b: *const u8, width: usize) -> usize {
    macro_rules! word {
        ($r:literal, $ty:ty) => {{
            let bits: $ty;
            // SAFETY: little-endian ordering puts earlier bytes at lower bits.
            unsafe {
                asm!(concat!("mov {x:", $r, "}, [{a}]"),
                     concat!("xor {x:", $r, "}, [{b}]"),
                     x = out(reg) bits, a = in(reg) a, b = in(reg) b,
                     options(nostack, readonly));
            }
            (bits.trailing_zeros() / 8) as usize
        }};
    }
    match width {
        // SAFETY: width bounds all pointer computations in this function.
        1 => unsafe { usize::from(byte(a) == byte(b)) },
        2 => word!("x", u16),
        4 => word!("e", u32),
        8 => word!("r", u64),
        // SAFETY: width is 16 or 64 here.
        16 => unsafe { mismatch16(a, b).trailing_zeros() as usize },
        // SAFETY: four complete 16-byte groups. No read outside the block.
        _ => unsafe { sse_mismatch64(a, b).trailing_zeros() as usize },
    }
}

#[inline(always)]
unsafe fn sse_mismatch64(a: *const u8, b: *const u8) -> u64 {
    unsafe {
        let m0 = u64::from(mismatch16(a, b));
        let m1 = u64::from(mismatch16(a.add(16), b.add(16)));
        let m2 = u64::from(mismatch16(a.add(32), b.add(32)));
        let m3 = u64::from(mismatch16(a.add(48), b.add(48)));
        sse_mask(m0, m1, m2, m3)
    }
}

/// Return a *capability level* rather than assuming the build host ISA.
/// 0: SSE2; 1: AVX2 with XMM/YMM state; 2: also AVX-512F+BW with masks/ZMM.
/// The process's visible CPU features must be uniform and stable. A racing
/// first caller may repeat CPUID; no shared mutable data is published.
#[inline(always)]
pub(super) fn level() -> u8 {
    #[cfg(velc_sse2)]
    {
        0
    }
    #[cfg(not(velc_sse2))]
    {
        use core::sync::atomic::{AtomicU8, Ordering};
        static STATE: AtomicU8 = AtomicU8::new(255);
        match STATE.load(Ordering::Relaxed) {
            255 => detect(&STATE),
            n => n,
        }
    }
}

#[cold]
#[cfg(not(velc_sse2))]
fn detect(state: &core::sync::atomic::AtomicU8) -> u8 {
    use core::arch::x86_64::{__cpuid, __cpuid_count, _xgetbv};
    const XSAVE: u32 = (1 << 26) | (1 << 27) | (1 << 28);
    const F_BW: u32 = (1 << 16) | (1 << 30);
    let mut selected = 0;
    if __cpuid(0).eax >= 7 && __cpuid(1).ecx & XSAVE == XSAVE {
        // SAFETY: XGETBV requires XSAVE and OSXSAVE, tested before use.
        let xcr0 = unsafe { _xgetbv(0) };
        let flags = __cpuid_count(7, 0).ebx;
        if xcr0 & 6 == 6 && flags & (1 << 5) != 0 {
            selected = 1;
            if !cfg!(velc_avx2_max) && xcr0 & 0xe6 == 0xe6 && flags & F_BW == F_BW {
                selected = 2;
            }
        }
    }
    state.store(selected, core::sync::atomic::Ordering::Relaxed);
    selected
}

/// Read the first and second half before any store, regardless of direction.
/// AVX-512 uses only high registers to avoid disturbing low-register state.
#[inline(always)]
pub(super) unsafe fn copy128(dst: *mut u8, src: *const u8, isa: u8) {
    // SAFETY: caller verifies 128-byte ranges and the CPU capability bound.
    unsafe {
        if isa == 2 {
            asm!(
                "vmovdqu64 zmm16, [{s}]", "vmovdqu64 zmm17, [{s}+64]",
                "vmovdqu64 [{d}], zmm16", "vmovdqu64 [{d}+64], zmm17",
                s=in(reg) src, d=in(reg) dst, out("zmm16") _, out("zmm17") _,
                options(nostack, preserves_flags));
        } else if isa == 1 {
            asm!(
                "vmovdqu ymm0, [{s}]", "vmovdqu ymm1, [{s}+32]",
                "vmovdqu ymm2, [{s}+64]", "vmovdqu ymm3, [{s}+96]",
                "vmovdqu [{d}], ymm0", "vmovdqu [{d}+32], ymm1",
                "vmovdqu [{d}+64], ymm2", "vmovdqu [{d}+96], ymm3",
                "vzeroupper",
                s=in(reg) src, d=in(reg) dst,
                out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _,
                out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _,
                out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _,
                out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
                options(nostack, preserves_flags));
        } else {
            copy_pair(dst, src, 128, 64);
        }
    }
}

/// The least significant set bit identifies the earliest unequal byte.
/// No overread or conditional masked fault suppression is needed.
#[inline(always)]
pub(super) unsafe fn mismatch64(a: *const u8, b: *const u8, isa: u8) -> u64 {
    if isa == 2 {
        let neq: u64;
        // SAFETY: 64-byte windows; AVX-512F, AVX-512BW and OS state checked.
        unsafe {
            asm!(
                "vmovdqu64 zmm16, [{a}]", "vpcmpneqb k1, zmm16, [{b}]",
                "kmovq {neq}, k1",
                a=in(reg) a, b=in(reg) b, neq=lateout(reg) neq,
                out("zmm16") _, out("k1") _, options(nostack, readonly, preserves_flags)
            );
        }
        neq
    } else if isa == 1 {
        let lo: u32;
        let hi: u32;
        // SAFETY: two bounded AVX2 lanes, XCR0 contains both XMM and YMM.
        unsafe {
            asm!(
                "vmovdqu ymm0, [{a}]", "vmovdqu ymm1, [{a}+32]",
                "vpcmpeqb ymm0, ymm0, [{b}]", "vpcmpeqb ymm1, ymm1, [{b}+32]",
                "vpmovmskb {lo:e}, ymm0", "vpmovmskb {hi:e}, ymm1", "vzeroupper",
                a=in(reg) a, b=in(reg) b, lo=lateout(reg) lo, hi=lateout(reg) hi,
                out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _,
                out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _,
                out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _,
                out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
                options(nostack, readonly, preserves_flags)
            );
        }
        avx_mask(lo, hi)
    } else {
        // SAFETY: caller has checked both 64-byte windows.
        unsafe { sse_mismatch64(a, b) }
    }
}

/// Aggregate equality, localizing only if the entire group wasn't equal.
#[inline(always)]
pub(super) unsafe fn equal128(a: *const u8, b: *const u8, isa: u8) -> bool {
    if isa == 2 {
        let yes: u8;
        // SAFETY: use high ZMM registers and complete 64-byte windows.
        unsafe {
            asm!(
                "vmovdqu64 zmm16, [{a}]", "vmovdqu64 zmm17, [{a}+64]",
                "vpxorq zmm16, zmm16, [{b}]", "vpxorq zmm17, zmm17, [{b}+64]",
                "vporq zmm16, zmm16, zmm17", "vptestmq k1, zmm16, zmm16",
                "kortestw k1, k1", "setz {yes}",
                a=in(reg) a, b=in(reg) b, yes=lateout(reg_byte) yes,
                out("zmm16") _, out("zmm17") _, out("k1") _, options(nostack,readonly)
            );
        }
        yes != 0
    } else if isa == 1 {
        let yes: u8;
        // SAFETY: both 128-byte windows are readable and AVX2 is available.
        unsafe {
            asm!(
                "vmovdqu ymm0, [{a}]", "vmovdqu ymm1, [{a}+32]",
                "vmovdqu ymm2, [{a}+64]", "vmovdqu ymm3, [{a}+96]",
                "vpxor ymm0, ymm0, [{b}]", "vpxor ymm1, ymm1, [{b}+32]",
                "vpxor ymm2, ymm2, [{b}+64]", "vpxor ymm3, ymm3, [{b}+96]",
                "vpor ymm0, ymm0, ymm1", "vpor ymm2, ymm2, ymm3",
                "vpor ymm0, ymm0, ymm2", "vptest ymm0, ymm0", "setz {yes}",
                "vzeroupper",
                a=in(reg) a, b=in(reg) b, yes=lateout(reg_byte) yes,
                out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _,
                out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _,
                out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _,
                out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
                options(nostack, readonly)
            );
        }
        yes != 0
    } else {
        // SAFETY: all eight unaligned blocks fit within both 128-byte spans.
        unsafe {
            let mut bad = 0u16;
            let mut i = 0usize;
            while i < 128 {
                bad |= mismatch16(a.add(i), b.add(i));
                i += 16;
            }
            bad == 0
        }
    }
}
