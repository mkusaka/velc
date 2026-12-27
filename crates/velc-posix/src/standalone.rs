#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod checks;
mod posix;
mod vdso;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/posix.rs"]
mod bounded;
