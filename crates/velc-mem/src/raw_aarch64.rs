//! AArch64 machine accessors with the same contracts as raw.rs. Advanced SIMD
//! is part of the Linux AArch64 base ABI, so level() has a single value and no
//! feature probe is needed. Caller memory is never converted to references.
//!
//! Vector loads use LDR and never LDP of two Q registers. The pair form is ten
//! times slower on some Apple cores, and no core loses by two single loads.
//! STP of Q registers has no such cost.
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
            asm!("ldp {a}, {b}, [{s}]", "ldp {c}, {g}, [{s}, #16]",
                 "ldp {h}, {i}, [{e}]", "ldp {j}, {k}, [{e}, #16]",
                 "stp {a}, {b}, [{d}]", "stp {c}, {g}, [{d}, #16]",
                 "stp {h}, {i}, [{f}]", "stp {j}, {k}, [{f}, #16]",
                 s = in(reg) src, d = in(reg) dst,
                 e = in(reg) src.add(delta), f = in(reg) dst.add(delta),
                 a = out(reg) _, b = out(reg) _, c = out(reg) _, g = out(reg) _,
                 h = out(reg) _, i = out(reg) _, j = out(reg) _, k = out(reg) _,
                 options(nostack, preserves_flags))
        },
        // SAFETY: both 64-byte endpoint windows are in bounds.
        _ => unsafe {
            asm!("ldr q0, [{s}]", "ldr q1, [{s}, #16]",
                 "ldr q2, [{s}, #32]", "ldr q3, [{s}, #48]",
                 "ldr q4, [{e}]", "ldr q5, [{e}, #16]",
                 "ldr q6, [{e}, #32]", "ldr q7, [{e}, #48]",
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

/// Bulk copy of disjoint ranges of at least 128 bytes. Stores are aligned after
/// the first 16 bytes, and the last 64 bytes are copied by their own window.
#[inline(always)]
pub(super) unsafe fn copy_rep(dst: *mut u8, src: *const u8, n: usize) {
    // SAFETY: verified disjoint windows cover n bytes each. The loop runs only
    // while more than 64 bytes remain, and the final window ends at n.
    unsafe {
        asm!(
            "ldr q0, [{s}]", "and {t}, {d}, #15", "sub {t}, {t}, #16", "str q0, [{d}]",
            "sub {s}, {s}, {t}", "sub {d}, {d}, {t}", "add {n}, {n}, {t}",
            "subs {n}, {n}, #64", "b.ls 3f",
            "2:",
            "ldr q0, [{s}]", "ldr q1, [{s}, #16]", "ldr q2, [{s}, #32]", "ldr q3, [{s}, #48]",
            "add {s}, {s}, #64",
            "stp q0, q1, [{d}]", "stp q2, q3, [{d}, #32]",
            "add {d}, {d}, #64",
            "subs {n}, {n}, #64", "b.hi 2b",
            "3:",
            "ldr q0, [{e}]", "ldr q1, [{e}, #16]", "ldr q2, [{e}, #32]", "ldr q3, [{e}, #48]",
            "stp q0, q1, [{f}]", "stp q2, q3, [{f}, #32]",
            s = inout(reg) src => _, d = inout(reg) dst => _, n = inout(reg) n => _,
            e = in(reg) src.add(n - 64), f = in(reg) dst.add(n - 64), t = out(reg) _,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _,
            options(nostack)
        );
    }
}

/// Write a repeated unsigned byte at the endpoints of a bounded interval.
#[inline(always)]
pub(super) unsafe fn set_pair(dst: *mut u8, len: usize, width: usize, value: u8) {
    macro_rules! windows {
        ($($line:literal),+) => {
            // SAFETY: both endpoint windows are in bounds; no alignment is assumed.
            unsafe {
                asm!("dup v0.16b, {v:w}", $($line,)+
                     d = in(reg) dst, e = in(reg) dst.add(len - width), v = in(reg) u32::from(value),
                     out("v0") _, options(nostack, preserves_flags))
            }
        };
    }
    match width {
        1 => windows!("str b0, [{d}]", "str b0, [{e}]"),
        2 => windows!("str h0, [{d}]", "str h0, [{e}]"),
        4 => windows!("str s0, [{d}]", "str s0, [{e}]"),
        8 => windows!("str d0, [{d}]", "str d0, [{e}]"),
        16 => windows!("str q0, [{d}]", "str q0, [{e}]"),
        32 => windows!("stp q0, q0, [{d}]", "stp q0, q0, [{e}]"),
        _ => windows!(
            "stp q0, q0, [{d}]",
            "stp q0, q0, [{d}, #32]",
            "stp q0, q0, [{e}]",
            "stp q0, q0, [{e}, #32]"
        ),
    }
}

/// Zeroing by cache line has a high fixed cost on some machines.
const ZERO_LINES: usize = 1 << 16;

/// Clear at least 128 bytes with DC ZVA between two endpoint windows.
#[cold]
unsafe fn zero_lines(dst: *mut u8, n: usize) {
    // SAFETY: the 64 bytes from dst and the last 64 bytes have their own
    // stores. The loop clears whole aligned lines while more than 64 bytes
    // remain, so no line reaches the end.
    unsafe {
        asm!(
            "movi v0.16b, #0", "stp q0, q0, [{d}]", "stp q0, q0, [{d}, #32]",
            "and {t}, {d}, #63", "sub {t}, {t}, #64", "sub {d}, {d}, {t}", "add {n}, {n}, {t}",
            "subs {n}, {n}, #64", "b.ls 3f",
            "2:", "dc zva, {d}", "add {d}, {d}, #64", "subs {n}, {n}, #64", "b.hi 2b",
            "3:", "stp q0, q0, [{f}]", "stp q0, q0, [{f}, #32]",
            d = inout(reg) dst => _, n = inout(reg) n => _, f = in(reg) dst.add(n - 64),
            t = out(reg) _, out("v0") _, options(nostack)
        );
    }
}

/// Fill at least 128 bytes with aligned stores between two endpoint windows.
#[inline(always)]
pub(super) unsafe fn set_rep(dst: *mut u8, n: usize, value: u8) {
    if n >= ZERO_LINES && value == 0 {
        core::hint::cold_path();
        let id: u64;
        // SAFETY: the register is readable in user mode.
        unsafe {
            asm!("mrs {0}, dczid_el0", out(reg) id, options(nomem, nostack, preserves_flags))
        };
        // Lines of 64 bytes, and the instruction is not prohibited.
        if id & 31 == 4 {
            // SAFETY: the same extent.
            return unsafe { zero_lines(dst, n) };
        }
    }
    // SAFETY: the verified caller covers the full n-byte destination. The loop
    // runs only while more than 64 bytes remain, and the final window ends at n.
    unsafe {
        asm!(
            "dup v0.16b, {v:w}", "and {t}, {d}, #15", "sub {t}, {t}, #16", "str q0, [{d}]",
            "sub {d}, {d}, {t}", "add {n}, {n}, {t}",
            "subs {n}, {n}, #64", "b.ls 3f",
            "2:", "stp q0, q0, [{d}]", "stp q0, q0, [{d}, #32]", "add {d}, {d}, #64",
            "subs {n}, {n}, #64", "b.hi 2b",
            "3:", "stp q0, q0, [{f}]", "stp q0, q0, [{f}, #32]",
            d = inout(reg) dst => _, n = inout(reg) n => _, f = in(reg) dst.add(n - 64),
            t = out(reg) _, v = in(reg) u32::from(value), out("v0") _, options(nostack)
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
            "ldr q0, [{a}]", "ldr q1, [{a}, #16]", "ldr q2, [{a}, #32]", "ldr q3, [{a}, #48]",
            "ldr q4, [{b}]", "ldr q5, [{b}, #16]", "ldr q6, [{b}, #32]", "ldr q7, [{b}, #48]",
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
            "ldr q0, [{a}]", "ldr q1, [{a}, #16]", "ldr q2, [{a}, #32]", "ldr q3, [{a}, #48]",
            "ldr q4, [{b}]", "ldr q5, [{b}, #16]", "ldr q6, [{b}, #32]", "ldr q7, [{b}, #48]",
            "eor v0.16b, v0.16b, v4.16b", "eor v1.16b, v1.16b, v5.16b",
            "eor v2.16b, v2.16b, v6.16b", "eor v3.16b, v3.16b, v7.16b",
            "orr v0.16b, v0.16b, v1.16b", "orr v2.16b, v2.16b, v3.16b",
            "orr v0.16b, v0.16b, v2.16b",
            "ldr q1, [{a}, #64]", "ldr q2, [{a}, #80]", "ldr q3, [{b}, #64]", "ldr q4, [{b}, #80]",
            "eor v1.16b, v1.16b, v3.16b", "eor v2.16b, v2.16b, v4.16b",
            "orr v0.16b, v0.16b, v1.16b", "orr v0.16b, v0.16b, v2.16b",
            "ldr q1, [{a}, #96]", "ldr q2, [{a}, #112]", "ldr q3, [{b}, #96]", "ldr q4, [{b}, #112]",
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

/// Load 16 bytes and return four mask bits per byte,
/// set where the byte equals key, with the first byte in the lowest bits.
///
/// The caller owns all of them, or passes an aligned block: that lies in one
/// page. If any byte of it is readable the load
/// cannot fault, whatever the other bytes belong to.
#[inline(always)]
pub(super) unsafe fn equal_mask16(block: *const u8, key: u8) -> u64 {
    let mask: u64;
    // SAFETY: the caller has checked the extent, or alignment and one readable byte.
    unsafe {
        asm!("dup v1.16b, {k:w}", "ldr q0, [{p}]", "cmeq v0.16b, v0.16b, v1.16b",
             "shrn v0.8b, v0.8h, #4", "fmov {m}, d0",
             p = in(reg) block, k = in(reg) u32::from(key), m = lateout(reg) mask,
             out("v0") _, out("v1") _, options(nostack, readonly, preserves_flags));
    }
    mask
}
