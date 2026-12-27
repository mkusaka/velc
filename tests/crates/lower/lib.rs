//! One example of each thing that has to cross the border of a crate.
#![no_std]
#![allow(dead_code)]
use vstd::prelude::*;

verus! {

// requires and ensures
pub fn half(x: u32) -> (r: u32)
    requires x % 2 == 0,
    ensures r * 2 == x,
{
    x / 2
}

// a type invariant
pub struct Even {
    n: u32,
}
impl Even {
    #[verifier::type_invariant]
    #[inline(always)]
    pub closed spec fn inv(self) -> bool {
        self.n % 2 == 0
    }
    #[inline(always)]
    pub closed spec fn view(self) -> u32 {
        self.n
    }
    #[inline(always)]
    pub proof fn known(tracked &self)
        ensures self.view() % 2 == 0,
    {
        use_type_invariant(self);
    }
    pub fn new(n: u32) -> (r: Even)
        requires n % 2 == 0,
        ensures r.view() == n,
    {
        Even { n }
    }
    #[inline(always)]
    pub fn get(&self) -> (r: u32)
        ensures r == self.view(),
    {
        self.n
    }
}

// a tracked type: it cannot be copied or made elsewhere
pub tracked struct Token {
    ghost id: int,
}
impl Token {
    #[inline(always)]
    pub closed spec fn id(self) -> int {
        self.id
    }
    #[inline(always)]
    pub proof fn new(id: int) -> (tracked t: Token)
        ensures t.id() == id,
    {
        Token { id }
    }
}
pub fn spend(Tracked(t): Tracked<Token>, Ghost(id): Ghost<int>)
    requires t.id() == id,
{
}

// a broadcast lemma and a group
#[inline(always)]
pub open spec fn heavy(x: int) -> bool {
    twice(x) > 10
}
#[inline(always)]
pub closed spec fn twice(x: int) -> int {
    2 * x
}
#[inline(always)]
pub broadcast proof fn twice_is_even(x: int)
    ensures #[trigger] twice(x) % 2 == 0,
{
}
pub broadcast group about_twice {
    twice_is_even,
}

// an opaque function
#[verifier::opaque]
#[inline(always)]
pub open spec fn secret(x: int) -> bool {
    x == 7
}

// trusted: what Verus knows is the contract only
#[verifier::external_body]
pub fn clear(p: &mut u8)
    ensures *final(p) == 0,
{
    *p = 0;
}
#[verifier::external_body]
pub struct Raw(*mut u8);

// generics
pub trait Size {
    spec fn size(&self) -> nat;
    fn get(&self) -> (r: usize)
        ensures r == self.size();
}
pub fn larger<T: Size>(a: T, b: T) -> (r: T)
    ensures r == a || r == b, r.size() >= a.size(), r.size() >= b.size(),
{
    if a.get() < b.get() { b } else { a }
}
pub fn apply<F: Fn(u32) -> u32>(f: F, x: u32) -> (r: u32)
    requires f.requires((x,)),
    ensures f.ensures((x,), r),
{
    f(x)
}

} // verus!
