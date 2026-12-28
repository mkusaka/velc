#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::caller;
mod checks;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[path = "../../velc-contract/src/heap.rs"]
mod heap;
mod linux;
mod locks;
mod path;
use velc_lock::{seen, vm};
