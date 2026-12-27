#![no_std]
#[path = "lib.rs"]
mod multibyte;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[path = "../../velc-caller/src/lib.rs"]
mod caller;

#[path = "../../velc-contract/src/errno.rs"]
mod errno;
