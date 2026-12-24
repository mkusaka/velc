#![no_std]
#[path = "../../crates/velc-pleval/src/grammar.rs"]
mod grammar;
#[path = "../../crates/velc-pleval/src/value.rs"]
mod value;

// Verify the exact source compiled by the native candidates.
pub use grammar::{Parsed, Reject, evaluate};
