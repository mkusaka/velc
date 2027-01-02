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

macro_rules! sample_byte {
    ($p:expr) => {{
        // Write a full register to avoid a partial-register dependency.
        let value: u32;
        core::arch::asm!("movzx {b:e}, byte ptr [{p}]", b = out(reg) value, p = in(reg) $p,
                         options(nostack, readonly, preserves_flags));
        value as u8
    }};
}
pub(super) use sample_byte;

/// Read the observed byte, without constructing a Rust reference to C padding.
#[inline(always)]
pub(super) unsafe fn byte(p: *const u8) -> u8 {
    // SAFETY: the caller has checked there is one byte remaining.
    unsafe { sample_byte!(p) }
}

#[inline(always)]
pub(super) unsafe fn odd16(a: *const u8, b: *const u8) -> u16 {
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

macro_rules! odd {
    ($name:ident, $r:literal, $ty:ty) => {
        /// The bytes of two words combined with XOR, the first one in the lowest bits.
        #[inline(always)]
        pub(super) unsafe fn $name(a: *const u8, b: *const u8) -> $ty {
            let bits: $ty;
            // SAFETY: the caller has checked both words.
            unsafe {
                asm!(concat!("mov {x:", $r, "}, [{a}]"),
                     concat!("xor {x:", $r, "}, [{b}]"),
                     x = out(reg) bits, a = in(reg) a, b = in(reg) b,
                     options(nostack, readonly));
            }
            bits
        }
    };
}
odd!(odd2, "x", u16);
odd!(odd4, "e", u32);
odd!(odd8, "r", u64);

/// The level that was found, or 255. No shared mutable data is published with it.
#[cfg(not(velc_sse2))]
pub(super) static LEVEL: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(255);

/// EAX, EBX and ECX.
#[cfg(not(velc_sse2))]
#[inline(always)]
pub(super) fn cpuid(leaf: u32) -> (u32, u32, u32) {
    let r = core::arch::x86_64::__cpuid_count(leaf, 0);
    (r.eax, r.ebx, r.ecx)
}

/// # Safety
/// The processor has XGETBV, and the kernel uses it.
#[cfg(not(velc_sse2))]
#[inline(always)]
pub(super) unsafe fn xcr0() -> u64 {
    unsafe { core::arch::x86_64::_xgetbv(0) }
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

/// One bit for each of 64 bytes, set where they differ, the first in the lowest bit.
#[inline(always)]
pub(super) unsafe fn zmm_odd64(a: *const u8, b: *const u8) -> u64 {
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
}

/// The same with AVX2, but in two halves and with the bits set where the bytes are equal.
#[inline(always)]
pub(super) unsafe fn ymm_same64(a: *const u8, b: *const u8) -> (u32, u32) {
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
    (lo, hi)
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
                bad |= odd16(a.add(i), b.add(i));
                i += 16;
            }
            bad == 0
        }
    }
}
