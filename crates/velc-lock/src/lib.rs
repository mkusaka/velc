//! The lock protocols of the library and their proofs.
//!
//! Every unit imports this crate. `proof` is still a part of `sleeping`, from the time when units
//! included these files by path.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod locked;
pub mod pocket;
pub mod seen;
pub mod sleeping;
pub mod threads;
pub mod vm;

pub use sleeping::proof;
pub use velc_base::alone;
