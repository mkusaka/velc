//! The names of the C library: a file for each header, and in it one function for each name.
//!
//! An entry only calls the function of a lower crate. The rules are in docs/structure.md.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

mod auxv;
mod errno;
mod fcntl;
mod fenv;
mod math;
mod netdb;
mod pthread;
mod setjmp;
mod signal;
mod stdlib;
mod string;
mod threads;
mod unistd;
mod wchar;

#[cfg(kani)]
#[path = "../../../verification/bounded/velc-c.rs"]
mod bounded;
