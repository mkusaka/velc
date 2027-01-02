//! velc: independent, freestanding runtime targeting the Linux x86-64 LP64 ABI.
//! C entry points are available only in a release build, never interposed on
//! the Rust test runner. See verification/README.md for preconditions and scope.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![cfg_attr(test, allow(dead_code))]

#[cfg(not(all(
    any(target_arch = "x86_64", target_arch = "aarch64"),
    target_os = "linux",
    target_pointer_width = "64"
)))]
compile_error!("velc requires Linux x86_64 or AArch64 with LP64 pointers");

mod extent;
mod key_read;
#[cfg(target_arch = "aarch64")]
mod lanes;
#[cfg(target_arch = "x86_64")]
#[path = "lanes_x86_64.rs"]
mod lanes;

#[path = "../../velc-mem/src/lib.rs"]
mod memory;

#[path = "../../velc-string/src/lib.rs"]
mod strings;

#[path = "../../velc-ctype/src/lib.rs"]
mod ctype;

use velc_base::caller;
use velc_base::defined;

#[path = "../../velc-sort/src/lib.rs"]
mod sort;

#[path = "../../velc-integer/src/lib.rs"]
mod integer;

#[path = "../../velc-path/src/lib.rs"]
mod path;

#[cfg_attr(test, allow(dead_code))]
#[path = "../../velc-math/src/core.rs"]
mod math;

#[path = "../../velc-fnmatch/src/lib.rs"]
mod fnmatch;
