#![no_std]
#![allow(dead_code)]
#[path = "../../crates/velc-dirfd/src/checks.rs"]
mod checks;

/// # Safety
/// buf is a readable window of n bytes. The header is untrusted test data.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn velc_test_dir_record(
    buf: *const u8,
    n: usize,
    pos: usize,
    filled: usize,
) -> usize {
    let slice = unsafe { core::slice::from_raw_parts(buf, n) };
    checks::record(slice, pos, filled).map_or(0, |plan| plan.next)
}
