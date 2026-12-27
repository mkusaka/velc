//! hooks: stdio crates/velc-stdio/src/float_fmt.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    fn feclearexcept(which: i32) -> i32;
    fn fetestexcept(which: i32) -> i32;
    fn fesetround(mode: i32) -> i32;
}
const INTEL: bool = cfg!(target_arch = "x86_64");
const ALL: i32 = if INTEL { 0x3f } else { 0x1f };
const INVALID: i32 = 1;
const DENORMAL: i32 = 2;
const INEXACT: i32 = if INTEL { 0x20 } else { 0x10 };

check!(float_rounding, 1000, |d| {
    // Nearest, down, up and to zero.
    let mode = d.size(0, 3);
    let c = if INTEL { [0, 0x400, 0x800, 0xc00] } else { [0, 0x80_0000, 0x40_0000, 0xc0_0000] };
    ensure!(fesetround(c[mode]) == 0);
    let r = rounding();
    fesetround(0);
    ensure!(usize::from(r) == mode && rounding() == 0);
});

check!(float_exceptions, 1000, |d| {
    let (denormal, fraction) = (d.bool(), d.bool());
    feclearexcept(ALL);
    raise_hex_flags_masked(denormal, fraction);
    let want = if denormal && INTEL { DENORMAL } else { 0 } | if fraction { INEXACT } else { 0 };
    ensure!(fetestexcept(ALL) == want);
    feclearexcept(ALL);
    raise80_invalid();
    ensure!(fetestexcept(ALL) == INVALID);
    feclearexcept(ALL);
    // A NaN that signals.
    wide_signaling_load(0x7ff0_0000_0000_0000 | d.size(1, (1 << 51) - 1) as u64);
    ensure!(fetestexcept(ALL) == INVALID);
    feclearexcept(ALL);
});
