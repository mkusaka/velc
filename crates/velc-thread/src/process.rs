//! Ordinary and quick registration share a gate, but not the ordinary callback stack.
use core::sync::atomic::AtomicU32;

// Keep the gate out of the drain's unit: neither fork nor quick exit needs that stack.
core::arch::global_asm!(
    ".hidden __velc_exit_registry_state",
    ".pushsection .text.__velc_run_exit_hooks_default,\"ax\",@progbits",
    ".weak __velc_run_exit_hooks",
    ".hidden __velc_run_exit_hooks",
    ".type __velc_run_exit_hooks,@function",
    "__velc_run_exit_hooks:",
    "ret",
    ".size __velc_run_exit_hooks,.-__velc_run_exit_hooks",
    ".popsection",
);
#[unsafe(export_name = "__velc_exit_registry_state")]
pub static EXIT_GATE: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" {
    fn __velc_run_exit_hooks();
}

/// # Safety
/// Only the thread that won process exit may drain the stack, once.
#[inline(never)] // The caller and its weak default must be emitted together.
pub unsafe fn run_exit_hooks() {
    unsafe { __velc_run_exit_hooks() }
}
