//! What every other crate stands on: system calls, errno, the clock, the memory of a C caller
//! and the data of the process. They move here one after the other; see docs/structure.md.
#![no_std]
use vstd::prelude::*;
verus! {}

pub mod alone;
#[cfg(target_arch = "aarch64")]
pub mod arch;
pub mod auxv;
pub mod block;
pub mod buffer;
pub mod caller;
pub mod clock;
pub mod environment;
#[path = "../../velc-contract/src/errno.rs"]
pub mod errno;
pub mod gate;
pub mod heap;
pub mod translate;
mod vdso;
