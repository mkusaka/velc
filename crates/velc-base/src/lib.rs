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
mod contracts;
pub mod environment;
pub mod errno;
pub mod files;
#[cfg(verus_keep_ghost)]
pub mod fp_round;
pub mod gate;
pub mod heap;
pub mod plain;
pub mod program_name;
pub mod raw;
pub mod raw_checks;
pub mod translate;
mod vdso;
pub mod words;
