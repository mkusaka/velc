#![no_std]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
#[path = "lib.rs"]
mod scanner;

#[path = "../../velc-caller/src/lib.rs"]
mod caller;
