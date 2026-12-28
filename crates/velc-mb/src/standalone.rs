#![no_std]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
#[path = "lib.rs"]
mod multibyte;

use velc_base::caller;

#[path = "../../velc-contract/src/errno.rs"]
mod errno;
