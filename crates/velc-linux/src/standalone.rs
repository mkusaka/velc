#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod checks;
mod linux;
mod locks;
mod path;
#[path = "../../velc-lock/src/proof.rs"]
mod proof;
#[path = "../../velc-lock/src/seen.rs"]
mod seen;
#[path = "../../velc-lock/src/vm.rs"]
mod vm;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
