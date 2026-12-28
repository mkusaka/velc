//! What every other crate stands on: system calls, errno, the clock, the memory of a C caller
//! and the data of the process. They move here one after the other; see docs/structure.md.
#![no_std]
use vstd::prelude::*;
verus! {}

/// Until its last unit imports it, the folder stays where the other units include it.
#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
pub mod arch;
