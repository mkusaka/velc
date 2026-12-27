#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod checks;
mod directory;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[path = "../../velc-regex/src/heap.rs"]
mod heap;
mod io;
mod lifecycle;
#[path = "../../velc-lock/src/lib.rs"]
mod lock;
mod names;
mod scan;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
