#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::caller;
mod checks;
mod directory;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[path = "../../velc-regex/src/heap.rs"]
mod heap;
mod io;
mod lifecycle;
mod names;
mod scan;
