#![no_std]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
#[path = "lib.rs"]
mod multibyte;

#[path = "../../velc-caller/src/lib.rs"]
mod caller;

#[path = "../../velc-contract/src/errno.rs"]
mod errno;
