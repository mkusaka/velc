#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod checks;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
mod fsmeta;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/fsmeta.rs"]
mod bounded;
