#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
mod checks;
use velc_base::errno;
mod fsmeta;

#[cfg(kani)]
#[path = "../../../verification/bounded/fsmeta.rs"]
mod bounded;
