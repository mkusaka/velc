//! AArch64 machine operations on 16 bytes of text. LDR is used and not
//! LDP, see raw_aarch64.rs of velc-mem.
use core::arch::asm;

macro_rules! leading {
    ($name:ident, $test:literal, $what:literal) => {
        #[doc = concat!("Number of leading bytes ", $what, ", at most 16.")]
        ///
        /// # Safety
        /// The 16 bytes are in one page, and the first one is readable.
        #[inline(always)]
        pub(super) unsafe fn $name(p: *const u8) -> usize {
            let mask: u64;
            // SAFETY: a page is readable as a whole. The other bytes may belong
            // to anything; the compiler does not see the load.
            unsafe {
                asm!("ldr q0, [{p}]", $test, "shrn v0.8b, v0.8h, #4", "fmov {m}, d0",
                     p = in(reg) p, m = lateout(reg) mask, out("v0") _,
                     options(nostack, readonly, preserves_flags));
            }
            if mask == 0 { 16 } else { (mask.trailing_zeros() / 4) as usize }
        }
    };
}
leading!(ascii, "cmle v0.16b, v0.16b, #0", "from 1 to 127");
leading!(text, "cmeq v0.16b, v0.16b, #0", "that are not zero");

/// Store 16 bytes as 16 words. A byte above 127 becomes 0xdf00 plus the byte,
/// as unit() of lib.rs does: that is its sign extension to 16 bits without
/// bit 13.
///
/// # Safety
/// The source is readable for 16 bytes and the destination writable for 16
/// words that do not overlap it.
#[inline(always)]
pub(super) unsafe fn widen(d: *mut i32, p: *const u8) {
    // SAFETY: both extents are given by the caller.
    unsafe {
        asm!("ldr q0, [{p}]", "sshll2 v2.8h, v0.16b, #0", "sshll v0.8h, v0.8b, #0",
             "bic v2.8h, #0x20, lsl #8", "bic v0.8h, #0x20, lsl #8",
             "ushll2 v1.4s, v0.8h, #0", "ushll v0.4s, v0.4h, #0",
             "ushll2 v3.4s, v2.8h, #0", "ushll v2.4s, v2.4h, #0",
             "stp q0, q1, [{d}]", "stp q2, q3, [{d}, #32]",
             p = in(reg) p, d = in(reg) d,
             out("v0") _, out("v1") _, out("v2") _, out("v3") _, options(nostack, preserves_flags));
    }
}

/// As widen for 4 to 15 bytes, with two overlapping windows.
///
/// # Safety
/// As widen for n bytes and words.
#[inline(always)]
pub(super) unsafe fn widen_part(d: *mut i32, p: *const u8, n: usize) {
    if n >= 8 {
        // SAFETY: both windows of 8 are inside n.
        unsafe {
            asm!("ldr d0, [{p}]", "ldr d2, [{p}, {t}]",
                 "sshll v0.8h, v0.8b, #0", "sshll v2.8h, v2.8b, #0",
                 "bic v0.8h, #0x20, lsl #8", "bic v2.8h, #0x20, lsl #8",
                 "ushll2 v1.4s, v0.8h, #0", "ushll v0.4s, v0.4h, #0",
                 "ushll2 v3.4s, v2.8h, #0", "ushll v2.4s, v2.4h, #0",
                 "stp q0, q1, [{d}]", "stp q2, q3, [{e}]",
                 p = in(reg) p, d = in(reg) d, t = in(reg) n - 8, e = in(reg) d.add(n - 8),
                 out("v0") _, out("v1") _, out("v2") _, out("v3") _, options(nostack, preserves_flags));
        }
    } else {
        // SAFETY: both windows of 4 are inside n.
        unsafe {
            asm!("ldr s0, [{p}]", "ldr s1, [{p}, {t}]",
                 "sshll v0.8h, v0.8b, #0", "sshll v1.8h, v1.8b, #0",
                 "bic v0.8h, #0x20, lsl #8", "bic v1.8h, #0x20, lsl #8",
                 "ushll v0.4s, v0.4h, #0", "ushll v1.4s, v1.4h, #0",
                 "str q0, [{d}]", "str q1, [{e}]",
                 p = in(reg) p, d = in(reg) d, t = in(reg) n - 4, e = in(reg) d.add(n - 4),
                 out("v0") _, out("v1") _, options(nostack, preserves_flags));
        }
    }
}
