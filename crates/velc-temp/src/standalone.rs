#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::caller;
mod checks;
mod entropy;
use velc_base::errno;
mod tempfile;

#[cfg(kani)]
#[path = "../../../verification/bounded/temp.rs"]
mod bounded;
