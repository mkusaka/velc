//! A prototype and no part of the library: can the state behind a lock be in a `PCell` of
//! vstd, so that `Inside`, `Locked::new` and `Locked::open` of `velc-lock/src/locked.rs`
//! need no trust? Ordinary modules of one crate, a lock that only spins, one static and one
//! user. `check.sh` proves it, tries wrong versions and compares the object with that of
//! `plain.rs`.
#![no_std]
use vstd::prelude::*;
#[cfg(not(plain))]
mod locked;
#[cfg(plain)]
#[path = "plain.rs"]
mod locked;
#[cfg(not(plain))]
mod word;
use locked::Locked;
#[cfg(not(plain))]
use locked::Rule;

verus! {

struct Range {
    next: u32,
    end: u32,
}

#[cfg(not(plain))]
impl Rule for Range {
    closed spec fn good(self) -> bool { self.next <= self.end }
}

exec static RANGE: Locked<Range> = Locked::new(Range { next: 5, end: 900 });

/// The next number, or 0 at the end. Without the rule the subtraction may overflow.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn next_number() -> u32 {
    let mut held = RANGE.enter();
    let range = held.state_mut();
    let mut r = 0;
    if range.end - range.next != 0 {
        range.next += 1;
        r = range.next;
    }
    held.leave();
    r
}

}
