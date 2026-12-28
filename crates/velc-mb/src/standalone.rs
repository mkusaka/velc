#![no_std]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
#[path = "lib.rs"]
mod multibyte;

use velc_base::caller;

use velc_base::errno;
