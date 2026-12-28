//! The lock protocols of the library and their proofs.
//!
//! The units still include most of these files by path and compile them again. Until none does, a file
//! finds the others in the module above it, here and in a unit: so `proof` stays a part of
//! `sleeping`, as in those units. `threads.rs` has no unit that could import it yet.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod alone;
pub mod locked;
pub mod seen;
pub mod sleeping;
pub mod vm;

pub use sleeping::proof;
