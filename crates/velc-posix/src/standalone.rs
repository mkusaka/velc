#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod checks;
mod posix;
mod vdso;

#[cfg(kani)]
#[path = "../../../verification/bounded/posix.rs"]
mod bounded;
