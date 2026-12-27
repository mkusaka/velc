#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! The names that C sees. An entry has the type of the C function and calls the Rust
//! function of the crate that does the work. Nothing else is here.
//!
//! Where musl has a strong `__name` and a weak `name`, this crate has the same two.

pub mod cond;
pub mod inner;
pub mod mutex;
pub mod sync;
pub mod thread;
pub mod tsd;
