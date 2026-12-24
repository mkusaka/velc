//! AArch64 machine accessors with the same contracts as raw.rs. Advanced SIMD
//! is part of the Linux AArch64 base ABI, so level() has a single value and no
//! feature probe is needed. Caller memory is never converted to references.
use core::arch::asm;

/// The first and last width bytes cover the interval. All loads precede
/// every store, including when the two windows coincide or partly overlap.
#[inline(always)]
pub(super) unsafe fn copy_pair(dst: *mut u8, src: *const u8, len: usize, width: usize) {
    let delta = len - width;
    macro_rules! small {
        ($load:literal, $store:literal, $r:literal) => {
            // SAFETY: both windows are entirely inside the checked ranges.
            unsafe {
                asm!(concat!($load, " {a:", $r, "}, [{s}]"),
                     concat!($load, " {b:", $r, "}, [{s}, {t}]"),
                     concat!($store, " {a:", $r, "}, [{d}]"),
                     concat!($store, " {b:", $r, "}, [{d}, {t}]"),
                     s = in(reg) src, d = in(reg) dst, t = in(reg) delta,
                     a = out(reg) _, b = out(reg) _, options(nostack, preserves_flags))
            }
        };
    }
    match width {
        1 => small!("ldrb", "strb", "w"),
        2 => small!("ldrh", "strh", "w"),
        4 => small!("ldr", "str", "w"),
        8 => small!("ldr", "str", "x"),
        // SAFETY: Q-register accesses permit unaligned normal memory.
        16 => unsafe {
            asm!("ldr q0, [{s}]", "ldr q1, [{s}, {t}]",
                 "str q0, [{d}]", "str q1, [{d}, {t}]",
                 s = in(reg) src, d = in(reg) dst, t = in(reg) delta,
                 out("v0") _, out("v1") _, options(nostack, preserves_flags))
        },
        // SAFETY: both 32-byte endpoint windows are in bounds.
        32 => unsafe {
            asm!("ldp q0, q1, [{s}]", "ldp q2, q3, [{e}]",
                 "stp q0, q1, [{d}]", "stp q2, q3, [{f}]",
                 s = in(reg) src, d = in(reg) dst,
                 e = in(reg) src.add(delta), f = in(reg) dst.add(delta),
                 out("v0") _, out("v1") _, out("v2") _, out("v3") _,
                 options(nostack, preserves_flags))
        },
        // SAFETY: both 64-byte endpoint windows are in bounds.
        _ => unsafe {
            asm!("ldp q0, q1, [{s}]", "ldp q2, q3, [{s}, #32]",
                 "ldp q4, q5, [{e}]", "ldp q6, q7, [{e}, #32]",
                 "stp q0, q1, [{d}]", "stp q2, q3, [{d}, #32]",
                 "stp q4, q5, [{f}]", "stp q6, q7, [{f}, #32]",
                 s = in(reg) src, d = in(reg) dst,
                 e = in(reg) src.add(delta), f = in(reg) dst.add(delta),
                 out("v0") _, out("v1") _, out("v2") _, out("v3") _,
                 out("v4") _, out("v5") _, out("v6") _, out("v7") _,
                 options(nostack, preserves_flags))
        },
    }
}

/// Bulk copy of disjoint ranges. An explicit loop cannot be recognized as a
/// memcpy idiom and lowered to a call to the symbol being implemented.
#[inline(always)]
pub(super) unsafe fn copy_rep(dst: *mut u8, src: *const u8, n: usize) {
    // SAFETY: verified disjoint windows cover n bytes each. Both residual
    // loops test the remaining count before every access.
    unsafe {
        asm!(
            "subs {n}, {n}, #64", "b.lo 3f",
            "2:",
            "ldp q0, q1, [{s}], #32", "ldp q2, q3, [{s}], #32",
            "stp q0, q1, [{d}], #32", "stp q2, q3, [{d}], #32",
            "subs {n}, {n}, #64", "b.hs 2b",
            "3:", "adds {n}, {n}, #64", "b.eq 5f",
            "4:", "ldrb {b:w}, [{s}], #1", "strb {b:w}, [{d}], #1",
            "subs {n}, {n}, #1", "b.ne 4b",
            "5:",
            s = inout(reg) src => _, d = inout(reg) dst => _, n = inout(reg) n => _,
            b = out(reg) _, out("v0") _, out("v1") _, out("v2") _, out("v3") _,
            options(nostack)
        );
    }
}

/// Write a repeated unsigned byte at the endpoints of a bounded interval.
#[inline(always)]
pub(super) unsafe fn set_pair(dst: *mut u8, len: usize, width: usize, value: u8) {
    let delta = len - width;
    let word = u64::from(value) * 0x0101_0101_0101_0101;
    macro_rules! small {
        ($store:literal, $r:literal) => {
            // SAFETY: both stores are within the checked extent.
            unsafe {
                asm!(concat!($store, " {v:", $r, "}, [{d}]"),
                     concat!($store, " {v:", $r, "}, [{d}, {t}]"),
                     d = in(reg) dst, t = in(reg) delta, v = in(reg) word,
                     options(nostack, preserves_flags))
            }
        };
    }
    macro_rules! wide {
        ($($line:literal),+) => {
            // SAFETY: both endpoint windows are in bounds; no alignment is assumed.
            unsafe {
                asm!("dup v0.2d, {v}", $($line,)+
                     d = in(reg) dst, e = in(reg) dst.add(delta), v = in(reg) word,
                     out("v0") _, options(nostack, preserves_flags))
            }
        };
    }
    match width {
        1 => small!("strb", "w"),
        2 => small!("strh", "w"),
        4 => small!("str", "w"),
        8 => small!("str", "x"),
        16 => wide!("str q0, [{d}]", "str q0, [{e}]"),
        32 => wide!("stp q0, q0, [{d}]", "stp q0, q0, [{e}]"),
        _ => wide!(
            "stp q0, q0, [{d}]",
            "stp q0, q0, [{d}, #32]",
            "stp q0, q0, [{e}]",
            "stp q0, q0, [{e}, #32]"
        ),
    }
}

#[inline(always)]
pub(super) unsafe fn set_rep(dst: *mut u8, n: usize, value: u8) {
    // SAFETY: the verified caller covers the full n-byte destination.
    unsafe {
        asm!(
            "dup v0.16b, {v:w}",
            "subs {n}, {n}, #64", "b.lo 3f",
            "2:", "stp q0, q0, [{d}], #32", "stp q0, q0, [{d}], #32",
            "subs {n}, {n}, #64", "b.hs 2b",
            "3:", "adds {n}, {n}, #64", "b.eq 5f",
            "4:", "strb {v:w}, [{d}], #1", "subs {n}, {n}, #1", "b.ne 4b",
            "5:",
            d = inout(reg) dst => _, n = inout(reg) n => _,
            v = in(reg) u32::from(value), out("v0") _, options(nostack)
        );
    }
}

/// Read exactly one byte as observed by the machine. Indeterminate C padding
/// may yield any byte; no reference to that padding is constructed.
#[inline(always)]
pub(super) unsafe fn byte(p: *const u8) -> u8 {
    let value: u32;
    // SAFETY: the caller has checked there is one byte remaining.
    unsafe {
        asm!("ldrb {b:w}, [{p}]", b = out(reg) value, p = in(reg) p,
             options(nostack, readonly, preserves_flags));
    }
    value as u8
}

/// Return the first unequal index, or the block width if all lanes match.
#[inline(always)]
pub(super) unsafe fn first(a: *const u8, b: *const u8, width: usize) -> usize {
    macro_rules! word {
        ($load:literal, $r:literal, $ty:ty) => {{
            let bits: $ty;
            // SAFETY: little-endian ordering puts earlier bytes at lower bits.
            unsafe {
                asm!(concat!($load, " {x:", $r, "}, [{a}]"),
                     concat!($load, " {y:", $r, "}, [{b}]"),
                     concat!("eor {x:", $r, "}, {x:", $r, "}, {y:", $r, "}"),
                     x = out(reg) bits, y = out(reg) _, a = in(reg) a, b = in(reg) b,
                     options(nostack, readonly, preserves_flags));
            }
            (bits.trailing_zeros() / 8) as usize
        }};
    }
    match width {
        // SAFETY: width bounds all pointer computations in this function.
        1 => unsafe { usize::from(byte(a) == byte(b)) },
        2 => word!("ldrh", "w", u16),
        4 => word!("ldr", "w", u32),
        8 => word!("ldr", "x", u64),
        16 => {
            let equal: u64;
            // SAFETY: both 16-byte blocks are complete. Narrowing by four
            // leaves one nibble per lane in ascending address order.
            unsafe {
                asm!("ldr q0, [{a}]", "ldr q1, [{b}]", "cmeq v0.16b, v0.16b, v1.16b",
                     "shrn v0.8b, v0.8h, #4", "fmov {e}, d0",
                     a = in(reg) a, b = in(reg) b, e = lateout(reg) equal,
                     out("v0") _, out("v1") _, options(nostack, readonly, preserves_flags));
            }
            ((!equal).trailing_zeros() / 4) as usize
        }
        // SAFETY: width is 64 here. No read outside the block.
        _ => unsafe { mismatch64(a, b, 0).trailing_zeros() as usize },
    }
}

/// Advanced SIMD is mandatory, so one level describes every supported CPU.
#[inline(always)]
pub(super) fn level() -> u8 {
    0
}

/// Read all 128 bytes before any store, regardless of direction.
#[inline(always)]
pub(super) unsafe fn copy128(dst: *mut u8, src: *const u8, _isa: u8) {
    // SAFETY: caller verifies 128-byte ranges; the two windows tile them.
    unsafe { copy_pair(dst, src, 128, 64) }
}

/// The least significant set bit identifies the earliest unequal byte.
#[inline(always)]
pub(super) unsafe fn mismatch64(a: *const u8, b: *const u8, _isa: u8) -> u64 {
    let equal: u64;
    // SAFETY: both 64-byte windows are readable. Each lane keeps its own bit
    // of 1,2,4,..,128; three pairwise additions pack them in address order.
    unsafe {
        asm!(
            "ldp q0, q1, [{a}]", "ldp q2, q3, [{a}, #32]",
            "ldp q4, q5, [{b}]", "ldp q6, q7, [{b}, #32]",
            "cmeq v0.16b, v0.16b, v4.16b", "cmeq v1.16b, v1.16b, v5.16b",
            "cmeq v2.16b, v2.16b, v6.16b", "cmeq v3.16b, v3.16b, v7.16b",
            "dup v4.2d, {bits}",
            "and v0.16b, v0.16b, v4.16b", "and v1.16b, v1.16b, v4.16b",
            "and v2.16b, v2.16b, v4.16b", "and v3.16b, v3.16b, v4.16b",
            "addp v0.16b, v0.16b, v1.16b", "addp v2.16b, v2.16b, v3.16b",
            "addp v0.16b, v0.16b, v2.16b", "addp v0.16b, v0.16b, v0.16b",
            "fmov {e}, d0",
            a = in(reg) a, b = in(reg) b, bits = in(reg) 0x8040_2010_0804_0201u64,
            e = lateout(reg) equal,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _,
            out("v4") _, out("v5") _, out("v6") _, out("v7") _,
            options(nostack, readonly, preserves_flags)
        );
    }
    !equal
}

/// Aggregate equality, localizing only if the entire group wasn't equal.
#[inline(always)]
pub(super) unsafe fn equal128(a: *const u8, b: *const u8, _isa: u8) -> bool {
    let different: u64;
    // SAFETY: both 128-byte windows are readable.
    unsafe {
        asm!(
            "ldp q0, q1, [{a}]", "ldp q2, q3, [{a}, #32]",
            "ldp q4, q5, [{b}]", "ldp q6, q7, [{b}, #32]",
            "eor v0.16b, v0.16b, v4.16b", "eor v1.16b, v1.16b, v5.16b",
            "eor v2.16b, v2.16b, v6.16b", "eor v3.16b, v3.16b, v7.16b",
            "orr v0.16b, v0.16b, v1.16b", "orr v2.16b, v2.16b, v3.16b",
            "orr v0.16b, v0.16b, v2.16b",
            "ldp q1, q2, [{a}, #64]", "ldp q3, q4, [{b}, #64]",
            "eor v1.16b, v1.16b, v3.16b", "eor v2.16b, v2.16b, v4.16b",
            "orr v0.16b, v0.16b, v1.16b", "orr v0.16b, v0.16b, v2.16b",
            "ldp q1, q2, [{a}, #96]", "ldp q3, q4, [{b}, #96]",
            "eor v1.16b, v1.16b, v3.16b", "eor v2.16b, v2.16b, v4.16b",
            "orr v0.16b, v0.16b, v1.16b", "orr v0.16b, v0.16b, v2.16b",
            "umaxp v0.4s, v0.4s, v0.4s", "fmov {r}, d0",
            a = in(reg) a, b = in(reg) b, r = lateout(reg) different,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _,
            out("v4") _, out("v5") _, out("v6") _, out("v7") _,
            options(nostack, readonly, preserves_flags)
        );
    }
    different == 0
}
