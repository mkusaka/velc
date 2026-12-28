#![no_std]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
#[path = "lib.rs"]
mod scanner;

use velc_base::caller;
