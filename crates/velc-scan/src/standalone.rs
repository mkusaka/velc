#![no_std]
#[path = "lib.rs"]
mod scanner;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[path = "../../velc-caller/src/lib.rs"]
mod caller;
