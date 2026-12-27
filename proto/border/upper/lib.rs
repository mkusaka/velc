//! Uses each thing of the lower crate. All of it is proved with its contracts only.
#![no_std]
use lower::*;
use vstd::prelude::*;

verus! {

pub fn quarter(x: u32) -> (r: u32)
    requires x % 4 == 0,
    ensures r * 4 == x,
{
    half(half(x))
}
pub fn halved(e: &Even) -> (r: u32)
    ensures r * 2 == e.view(),
{
    proof { e.known(); }
    half(e.get())
}
pub fn token() {
    let tracked t = Token::new(3);
    spend(Tracked(t), Ghost(3));
}
proof fn from_the_group(x: int)
    ensures twice(x) != 5,
{
    broadcast use about_twice;
    assert(twice(x) % 2 == 0);
}
proof fn from_an_open_body(x: int)
    requires heavy(x),
    ensures twice(x) > 10,
{
}
proof fn revealed()
    ensures secret(7),
{
    reveal(secret);
}
pub fn cleared() -> (r: u8)
    ensures r == 0,
{
    let mut b = 1u8;
    clear(&mut b);
    b
}
#[derive(Clone, Copy)]
pub struct Bytes(pub usize);
impl Size for Bytes {
    #[inline(always)]
    open spec fn size(&self) -> nat {
        self.0 as nat
    }
    fn get(&self) -> usize {
        self.0
    }
}
pub fn largest(a: Bytes, b: Bytes, c: Bytes) -> (r: Bytes)
    ensures r.0 >= a.0, r.0 >= b.0, r.0 >= c.0,
{
    larger(larger(a, b), c)
}
pub fn next(x: u32) -> (r: u32)
    requires x < 100,
    ensures r == x + 1,
{
    apply(|y: u32| -> (z: u32) requires y < 100 ensures z == y + 1 { y + 1 }, x)
}

} // verus!
