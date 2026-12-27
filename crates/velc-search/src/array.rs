//! The array of `lsearch` and `lfind`, which belongs to the program: only its own function
//! reads an element, and the only write is that of a new one.
use super::{checked_span, table::set_err};
use core::{ffi::c_void, ptr::null_mut};
use vstd::prelude::*;

pub type Cmp = unsafe extern "C" fn(*const c_void, *const c_void) -> i32;

verus! {

/// Elements of the program, of `width` bytes each.
#[allow(dead_code)] // The ghost field.
pub struct Array {
    base: *mut u8,
    width: usize,
    room: Ghost<int>,
}

impl Array {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& 0 <= self.room@ && self.room@ * self.width <= isize::MAX
        &&& self.base@.addr + self.room@ * self.width <= usize::MAX + 1
    }

    pub closed spec fn room(self) -> int {
        self.room@
    }

    /// The address of element `i`.
    pub closed spec fn spot(self, i: int) -> *mut u8 {
        self.base.with_addr((self.base@.addr + i * self.width) as usize)
    }

    /// # Safety
    /// `base` has room for so many elements, which do not go around the address space, and
    /// nobody else changes them meanwhile.
    #[verifier::external_body]
    #[inline(always)]
    unsafe fn lend(base: *mut u8, width: usize, room: usize) -> (r: Self)
        requires room * width <= isize::MAX,
        ensures r.room() == room,
    {
        let _ = room;
        Self { base, width, room: Ghost::assume_new() }
    }

    #[inline(always)]
    fn at(&self, i: usize) -> (r: *mut u8)
        requires i < self.room(),
        ensures r == self.spot(i as int),
    {
        proof { use_type_invariant(self); }
        assert(i * self.width + self.width <= self.room@ * self.width) by (nonlinear_arith)
            requires i + 1 <= self.room@, 0 <= self.width;
        assert(0 <= i * self.width && (self.width == 0 ==> i * self.width == 0)) by (nonlinear_arith);
        self.base.with_addr(self.base.addr() + i * self.width)
    }
}

/// What the program looks for, and its function that compares.
#[verifier::external_body]
pub struct Test {
    pub key: *const c_void,
    pub cmp: Cmp,
}

impl Test {
    /// The function gives the same answer whenever it is asked. C asks for that, but no
    /// memory depends on it.
    pub uninterp spec fn steady(self) -> bool;

    /// The element at this address is equal.
    pub uninterp spec fn equal(self, at: *mut u8) -> bool;

    #[verifier::external_body]
    #[inline(always)]
    fn matches(&self, a: &Array, Ghost(i): Ghost<int>, at: *mut u8) -> (r: bool)
        requires 0 <= i < a.room(), at == a.spot(i),
        ensures self.steady() ==> r == self.equal(at),
    {
        let _ = a;
        // SAFETY: an element of the array, for the function that the program gave for it.
        unsafe { (self.cmp)(self.key, at.cast()) == 0 }
    }

    /// Copies it into an element.
    #[verifier::external_body]
    #[inline(always)]
    fn store(&self, a: &mut Array, Ghost(i): Ghost<int>, at: *mut u8)
        requires 0 <= i < old(a).room(), at == old(a).spot(i),
        ensures *final(a) == *old(a),
    {
        if a.width != 0 {
            // SAFETY: the room of an element, and a key of the same size.
            unsafe { core::ptr::copy(self.key.cast::<u8>(), at, a.width) }
        }
    }
}

/// The first of `n` elements that is equal, or null.
#[inline(always)]
fn first(a: &Array, n: usize, test: &Test) -> (r: (*mut u8, bool, Ghost<int>))
    requires n <= a.room(),
    ensures
        r.1 ==> 0 <= r.2@ < n && r.0 == a.spot(r.2@) && (test.steady() ==> test.equal(r.0)),
        !r.1 ==> r.2@ == n && r.0@.addr == 0,
        test.steady() ==> forall|j: int| 0 <= j < r.2@ ==> !test.equal(#[trigger] a.spot(j)),
{
    let mut i = 0;
    while i < n
        invariant
            i <= n <= a.room(), test.steady() ==> forall|j: int| 0 <= j < i ==> !test.equal(#[trigger] a.spot(j)),
        decreases n - i,
    {
        let at = a.at(i);
        if test.matches(a, Ghost(i as int), at) {
            return (at, true, Ghost(i as int));
        }
        i += 1;
    }
    (null_mut(), false, Ghost(n as int))
}

/// lfind for `n` elements.
///
/// # Safety
/// `base` has them, and the test takes each.
#[inline(always)]
pub unsafe fn find(base: *mut u8, n: usize, width: usize, test: Test) -> *mut u8 {
    if checked_span(n, width).is_none() {
        set_err(75);
        return null_mut();
    }
    first(&unsafe { Array::lend(base, width, n) }, n, &test).0
}

/// lsearch for `n` elements. Returns whether there is one more now.
///
/// # Safety
/// As for `find`, and there is room for one more element, which may be written.
#[inline(always)]
pub unsafe fn enter(base: *mut u8, n: usize, width: usize, test: Test) -> (r: (*mut u8, bool))
    ensures r.1 ==> n < usize::MAX,
{
    if n == usize::MAX || checked_span(n + 1, width).is_none() {
        set_err(75);
        return (null_mut(), false);
    }
    let mut a = unsafe { Array::lend(base, width, n + 1) };
    let (at, found, _) = first(&a, n, &test);
    if found {
        return (at, false);
    }
    let at = a.at(n);
    test.store(&mut a, Ghost(n as int), at);
    (at, true)
}

}
