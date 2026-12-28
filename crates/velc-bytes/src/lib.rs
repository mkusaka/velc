//! Memory, strings, bytes of characters, sorting, integers and the formats of numbers: no system call.
//!
//! A function that only one entry of `velc-c` uses is `#[inline]`, so its body stands in the entry
//! (docs/structure.md).
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod wmem;
