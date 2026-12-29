#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::caller;
mod checks;
use velc_base::errno;
use velc_base::heap;
mod linux;
mod locks;
mod path;
use velc_lock::{seen, vm};
