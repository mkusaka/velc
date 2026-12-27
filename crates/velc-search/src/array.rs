//! The array of `lsearch` and `lfind`, which belongs to the program: only its own function
//! reads an element, and the only write is that of a new one.
use super::{checked_span, errno::set_errno};
use core::{ffi::c_void, ptr::null_mut};
use vstd::prelude::*;

/// The bytes of an element; a byte may have no value.
pub type Element = Seq<Option<u8>>;
pub type Cmp = unsafe extern "C" fn(*const c_void, *const c_void) -> i32;

verus! {

/// So many bytes of the program can be here.
pub open spec fn lendable(base: *mut u8, size: int) -> bool {
    0 <= size <= isize::MAX && (size == 0 || base@.addr != 0 && base@.addr + size <= usize::MAX + 1)
}

/// Elements of the program, of `width` bytes each. The first of them are there, and there
/// may be room for more.
#[allow(dead_code)] // The ghost fields.
pub struct Array {
    base: *mut u8,
    width: usize,
    room: Ghost<int>,
    items: Ghost<Seq<Element>>,
}

impl Array {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.items@.len() <= self.room@ && lendable(self.base, self.room@ * self.width)
        &&& self.base@.addr + self.room@ * self.width <= usize::MAX + 1
    }

    pub closed spec fn room(self) -> int {
        self.room@
    }

    /// The elements that are there.
    pub closed spec fn items(self) -> Seq<Element> {
        self.items@
    }

    pub closed spec fn base(self) -> *mut u8 {
        self.base
    }

    pub closed spec fn width(self) -> int {
        self.width as int
    }

    /// The address of element `i`.
    pub closed spec fn spot(self, i: int) -> *mut u8 {
        self.base.with_addr((self.base@.addr + i * self.width) as usize)
    }

    /// # Safety
    /// `base` has room for so many elements, of which the first `n` are there, and nobody else
    /// changes them meanwhile. If `n` is less than `room`, the others may be written.
    #[verifier::external_body]
    #[inline(always)]
    unsafe fn lend(base: *mut u8, width: usize, room: usize, Ghost(n): Ghost<int>) -> (r: Self)
        requires 0 <= n <= room, lendable(base, room * width),
        ensures r.room() == room, r.items().len() == n, r.base() == base, r.width() == width,
    {
        let _ = room;
        Self { base, width, room: Ghost::assume_new(), items: Ghost::assume_new() }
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

    /// The function may be called with the key and each element of the array of the program
    /// that is here.
    pub uninterp spec fn takes(self, base: *mut u8, width: int) -> bool;

    /// The key is an object of so many bytes, which nobody else changes meanwhile.
    pub uninterp spec fn sized(self, width: int) -> bool;

    /// These bytes, as they were when the program made the call.
    pub uninterp spec fn content(self) -> Element;

    /// Whether element `i`, which is there, is equal.
    #[verifier::external_body]
    #[inline(always)]
    fn matches(&self, a: &Array, Ghost(i): Ghost<int>, at: *mut u8) -> (r: bool)
        requires 0 <= i < a.items().len(), at == a.spot(i), self.takes(a.base(), a.width()),
        ensures self.steady() ==> r == self.equal(at),
    {
        let _ = a;
        // SAFETY: an element that is there, for the function that the program gave for it.
        unsafe { (self.cmp)(self.key, at.cast()) == 0 }
    }

    /// Copies the key behind the elements. They stay as they are, and there is one more. The
    /// key may lie in the array, so this is its last use.
    #[verifier::external_body]
    #[inline(always)]
    fn store(self, a: &mut Array, at: *mut u8)
        requires
            old(a).items().len() < old(a).room(), at == old(a).spot(old(a).items().len() as int),
            self.sized(old(a).width()),
        ensures
            final(a).items() == old(a).items().push(self.content()), final(a).room() == old(a).room(),
            final(a).base() == old(a).base(), final(a).width() == old(a).width(),
    {
        if a.width != 0 {
            // SAFETY: the room of an element that may be written, and a key of the same size.
            unsafe { core::ptr::copy(self.key.cast::<u8>(), at, a.width) }
        }
    }
}

/// The first of `n` elements that is equal, or null.
#[inline(always)]
fn first(a: &Array, n: usize, test: &Test) -> (r: (*mut u8, bool, Ghost<int>))
    requires n <= a.items().len(), a.items().len() <= a.room(), test.takes(a.base(), a.width()),
    ensures
        r.1 ==> 0 <= r.2@ < n && r.0 == a.spot(r.2@) && (test.steady() ==> test.equal(r.0)),
        !r.1 ==> r.2@ == n && r.0@.addr == 0,
        test.steady() ==> forall|j: int| 0 <= j < r.2@ ==> !test.equal(#[trigger] a.spot(j)),
{
    let mut i = 0;
    while i < n
        invariant
            i <= n <= a.items().len() <= a.room(), test.takes(a.base(), a.width()), test.steady() ==> forall|j: int| 0 <= j < i ==> !test.equal(#[trigger] a.spot(j)),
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
/// `base` has them, and nobody changes them meanwhile.
#[inline(always)]
pub unsafe fn find(base: *mut u8, n: usize, width: usize, test: Test) -> *mut u8
    requires test.takes(base, width as int), n * width <= isize::MAX ==> lendable(base, n * width),
{
    if checked_span(n, width).is_none() {
        set_errno(75);
        return null_mut();
    }
    first(&unsafe { Array::lend(base, width, n, Ghost(n as int)) }, n, &test).0
}

/// lsearch for `n` elements. Returns whether there is one more now.
///
/// # Safety
/// As for `find`, and there is room for one more element, which may be written.
#[inline(always)]
pub unsafe fn enter(base: *mut u8, n: usize, width: usize, test: Test) -> (r: (*mut u8, bool))
    requires
        test.takes(base, width as int), test.sized(width as int),
        (n + 1) * width <= isize::MAX ==> lendable(base, (n + 1) * width),
    ensures r.1 ==> n < usize::MAX,
{
    if n == usize::MAX || checked_span(n + 1, width).is_none() {
        set_errno(75);
        return (null_mut(), false);
    }
    let mut a = unsafe { Array::lend(base, width, n + 1, Ghost(n as int)) };
    let (at, found, _) = first(&a, n, &test);
    if found {
        return (at, false);
    }
    let at = a.at(n);
    test.store(&mut a, at);
    // What the program counts from now on.
    assert(a.items().len() == n + 1);
    (at, true)
}

}
