//! What `mutation.py test` changes: contracts whose use the name of a function does not show.
#![no_std]
use vstd::prelude::*;

macro_rules! doubled {
    ($n:expr) => { double($n) };
}

verus! {

/// `both` calls it and does not need what it gives, so its `ensures` survives.
fn one() -> (r: u8)
    ensures r == 1,
{
    1
}

fn double(n: u8) -> (r: u8)
    requires n < 128,
    ensures r == 2 * n,
{
    n + n
}

/// Fails without the `ensures` of `double`, but names only `one`.
fn both() -> (r: u8)
    ensures r == 4,
{
    let _ = one();
    doubled!(2)
}

fn six() -> (r: u8)
    ensures r == 6,
{
    double(3)
}

/// Its `requires` is not needed in a run that also takes away the one of `double`.
fn outer(n: u8) -> (r: u8)
    requires n < 128,
    ensures r == 2 * n,
{
    double(n)
}

fn triple(n: u8) -> (r: u8)
    requires n < 86,
    ensures r == 3 * n,
{
    n + n + n
}

macro_rules! tripled {
    ($n:expr) => { triple($n) };
}

/// The only use of `triple`, and no function has its name in the text. Without its own
/// `ensures` it needs nothing.
fn nine() -> (r: u8)
    ensures r == 9,
{
    tripled!(3)
}

} // verus!
