#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod checks;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[path = "../../velc-contract/src/heap.rs"]
mod heap;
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
