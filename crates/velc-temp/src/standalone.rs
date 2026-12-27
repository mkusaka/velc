#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod checks;
mod entropy;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
mod tempfile;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
