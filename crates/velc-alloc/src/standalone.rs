#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
mod allocator;
mod plan;
mod pool;
mod pool_logic;
mod resize_tx;
mod usable;

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __velc_malloc",
    ".weak malloc",
    ".type malloc, @function",
    ".set malloc, __velc_malloc"
);


#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
