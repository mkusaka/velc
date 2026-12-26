#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod checks;
mod directory;
mod io;
mod lifecycle;
#[path = "../../velc-lock/src/lib.rs"]
mod lock;
mod scan;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
