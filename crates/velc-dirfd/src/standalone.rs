#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::caller;
mod checks;
mod directory;
use velc_base::errno;
use velc_base::heap;
mod io;
mod lifecycle;
mod names;
mod scan;
