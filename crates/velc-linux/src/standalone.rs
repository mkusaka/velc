#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod checks;
mod linux;
mod locks;
mod path;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
