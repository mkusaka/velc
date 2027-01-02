//! Wide characters in memory: `wchar_t` is 32 bits wide.
use core::{ffi::c_void, ptr};
use velc_base::caller::{Cells, put};
#[cfg(verus_keep_ghost)]
use velc_base::caller::{holds, inside, layouts, lendable, place};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{MemContents, PointsTo};
use vstd::{prelude::*, raw_ptr::ptr_ref};

#[cfg(not(verus_keep_ghost))]
pub struct Words<'a>(core::marker::PhantomData<&'a i32>);
unsafe extern "C" {
    fn memcpy(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void;
    fn memmove(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void;
}
verus! {
// A single shared permission per address also covers overlapping read spans.
#[cfg(verus_keep_ghost)]
pub tracked struct Words<'a> {
    pub tracked cells: Map<*mut i32, &'a PointsTo<i32>>,
}

#[inline(always)]
pub open spec fn active(n: usize) -> bool { 0 < n && 4 * n <= isize::MAX }

#[inline(always)]
pub open spec fn readable(words: Words<'_>, data: *const i32, n: int) -> bool {
    &&& lendable(data as *mut i32, n)
    &&& forall |i: int| #![trigger words.cells.dom().contains(place(data as *mut i32, i))]
        0 <= i < n ==> {
        let at = place(data as *mut i32, i);
        &&& words.cells.dom().contains(at)
        &&& words.cells[at].ptr() == at && words.cells[at].is_init()
    }
}

#[inline(always)]
pub open spec fn word(words: Words<'_>, data: *const i32, i: int) -> i32 {
    words.cells[place(data as *mut i32, i)].value()
}

#[inline(always)]
fn read_word(data: *const i32, i: usize, Ghost(n): Ghost<int>, Tracked(words): Tracked<&Words<'_>>) -> (r: i32)
    requires readable(*words, data, n), i < n,
    ensures r == word(*words, data, i as int),
{
    proof { inside::<i32>(data@.addr as int, i as int, n); }
    let p = data.with_addr(data.addr() + i * size_of::<i32>());
    let ghost at = place(data as *mut i32, i as int);
    assert(words.cells.dom().contains(at));
    let tracked loan = words.cells.tracked_borrow(at);
    *ptr_ref(p, Tracked(*loan))
}

#[inline(always)]
fn span(n:usize)->(sz:Option<usize>)
    ensures (sz.is_some() <==> 4*n as int<=isize::MAX as int),
            sz.is_some() ==> sz.unwrap() as int == 4*n as int,
{if n <= (isize::MAX as usize)/4 {Some(n*4)} else {None}}

/// The first of the `n` words at `at` that is `key`.
#[inline(always)]
fn first(at:*const i32,n:usize,key:i32,Tracked(words):Tracked<&Words<'_>>)->(r:Option<usize>)
    requires readable(*words, at, n as int),
    ensures match r {Some(i) => i<n && word(*words, at, i as int)==key &&
                forall|j:int| 0<=j<i ==> #[trigger] word(*words, at, j)!=key,
            None => forall|j:int| 0<=j<n ==> #[trigger] word(*words, at, j)!=key},
{
    let mut i=0;
    while i<n
     invariant i<=n,forall|j:int| 0<=j<i ==> #[trigger] word(*words, at, j)!=key,
      readable(*words, at, n as int),
     decreases n-i
    {
      if read_word(at,i,Ghost(n as int),Tracked(words))==key{return Some(i);}
      i+=1;
    }
    None
}
// wchar_t is signed on x86_64 and unsigned on AArch64.
#[cfg(not(target_arch="aarch64"))]
spec fn below(a:i32,b:i32)->bool {a<b}
#[cfg(target_arch="aarch64")]
spec fn below(a:i32,b:i32)->bool {(a as u32)<(b as u32)}
#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
fn less(a:i32,b:i32)->(r:bool)
    ensures r==below(a,b)
{a<b}
#[cfg(target_arch="aarch64")]
#[inline(always)]
fn less(a:i32,b:i32)->(r:bool)
    ensures r==below(a,b)
{(a as u32)<(b as u32)}
#[inline(always)]
spec fn ordering(words: Words<'_>, a: *const i32, b: *const i32, n: usize, out: i32) -> bool {
    &&& out == 0 <==> (forall |j: int| 0 <= j < n ==> #[trigger] word(words, a, j) == word(words, b, j))
    &&& out != 0 ==> exists |i: int| 0 <= i < n &&
        (forall |j: int| 0 <= j < i ==> #[trigger] word(words, a, j) == word(words, b, j)) &&
        word(words, a, i) != word(words, b, i) &&
        out == if below(#[trigger] word(words, a, i), word(words, b, i)) { -1i32 } else { 1i32 }
}

#[inline(always)]
fn cmp(a:*const i32,b:*const i32,n:usize,Tracked(words):Tracked<&Words<'_>>)->(out:i32)
    requires readable(*words, a, n as int), readable(*words, b, n as int),
    ensures ordering(*words, a, b, n, out),
{
    let mut i=0;
    while i<n
     invariant i<=n,forall|j:int|0<=j<i ==> #[trigger] word(*words, a, j)==word(*words, b, j),
      readable(*words, a, n as int), readable(*words, b, n as int),
     decreases n-i
    {
      let p=read_word(a,i,Ghost(n as int),Tracked(words)); let q=read_word(b,i,Ghost(n as int),Tracked(words));
      assert(p==word(*words, a, i as int) && q==word(*words, b, i as int));
      if p!=q {return if less(p,q) {-1}else{1};}
      i+=1;
    }
    0
}
#[inline(always)]
pub open spec fn filled(to: Cells<i32>, d: *mut i32, v: i32, n: usize) -> bool {
    &&& holds(to, d, n as int)
    &&& forall |i: int| 0 <= i < n ==> (#[trigger] to.map[i]).opt_value() == MemContents::Init(v)
}

/// Stores `v` in every element.
#[inline(always)]
fn fill(d: *mut i32, v: i32, n: usize, Tracked(to): Tracked<&mut Cells<i32>>)
    requires holds(*old(to), d, n as int),
    ensures filled(*final(to), d, v, n),
{
    let mut i = 0;
    while i < n
        invariant i <= n, holds(*to, d, n as int),
            forall |j: int| 0 <= j < i ==> (#[trigger] to.map[j]).opt_value() == MemContents::Init(v),
        decreases n - i,
    {
        put(d, i, v, Ghost(n as int), Tracked(&mut *to));
        i += 1;
    }
}

#[inline(always)]
fn uniform(bits:u32)->(answer:Option<u8>)
 ensures match answer {
    Some(byte)=>bits as int==byte as int*16843009 && byte as int==bits as int%256,
    None=>bits as int!=(bits as int%256)*16843009
 },
{
 let byte=(bits%256) as u8;
 if (byte as u32)*16843009==bits {Some(byte)} else {None}
}
}
verus! {
global layout i32 is size == 4, align == 4;

#[inline(always)]
pub closed spec fn search_result(source: *const i32, key: i32, n: usize, words: Option<&Words<'_>>, r: *mut i32) -> bool {
    if !active(n) { r@.addr == 0 } else {
        let w = *words->0;
        ||| r@.addr == 0 && (forall |j: int| 0 <= j < n ==> #[trigger] word(w, source, j) != key)
        ||| exists |i: int| 0 <= i < n && #[trigger] word(w, source, i) == key &&
            (forall |j: int| 0 <= j < i ==> #[trigger] word(w, source, j) != key) &&
            r == place(source as *mut i32, i)
    }
}

#[inline(always)]
pub closed spec fn compare_result(a: *const i32, b: *const i32, n: usize, words: Option<&Words<'_>>, r: i32) -> bool {
    if !active(n) { r == 0 } else { ordering(*words->0, a, b, n, r) }
}

/// # Safety
/// A nonempty span must contain initialized and stable native words.
#[inline]
pub unsafe fn wmemchr(source: *const i32, key: i32, n: usize, Tracked(loan): Tracked<Option<&Words<'_>>>) -> (r: *mut i32)
    requires active(n) ==> loan is Some && readable(*loan->0, source, n as int),
    ensures search_result(source, key, n, loan, r),
{
    if n == 0 || span(n).is_none() {
        return ptr::null_mut();
    }
    let tracked words = loan.tracked_unwrap();
    match first(source, n, key, Tracked(words)) {
        Some(i) => (source as *mut i32).with_addr(source.addr() + i * 4),
        None => ptr::null_mut(),
    }
}
/// # Safety
/// Both nonempty spans contain initialized and stable native words and may overlap.
#[inline]
pub unsafe fn wmemcmp(a: *const i32, b: *const i32, n: usize, Tracked(loan): Tracked<Option<&Words<'_>>>) -> (r: i32)
    requires active(n) ==> loan is Some && readable(*loan->0, a, n as int) && readable(*loan->0, b, n as int),
    ensures compare_result(a, b, n, loan, r),
{
    if n == 0 || span(n).is_none() {
        return 0;
    }
    let tracked words = loan.tracked_unwrap();
    cmp(a, b, n, Tracked(words))
}
}
/// # Safety
/// The source and destination spans are valid nonoverlapping arrays of n native words.
#[inline]
pub unsafe fn wmemcpy(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    if n != 0
        && let Some(bytes) = span(n)
    {
        unsafe { memcpy(d.cast(), s.cast(), bytes) };
    }
    d
}
/// # Safety
/// The source and destination span n native words; they may overlap.
#[inline]
pub unsafe fn wmemmove(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    if n != 0
        && let Some(bytes) = span(n)
    {
        unsafe { memmove(d.cast(), s.cast(), bytes) };
    }
    d
}
unsafe extern "C" {
    fn memset(d: *mut c_void, b: i32, n: usize) -> *mut c_void;
}
verus! {
/// V19: the owned byte fill initializes each native word to the repeated byte.
#[verifier::external_body]
#[inline(always)]
unsafe fn fill_uniform(d: *mut i32, b: u8, bytes: usize, Ghost(v): Ghost<i32>,
    Ghost(n): Ghost<usize>, Tracked(to): Tracked<&mut Cells<i32>>)
    requires active(n), bytes == 4 * n, v as u32 as int == b as int * 16843009,
        holds(*old(to), d, n as int),
    ensures filled(*final(to), d, v, n),
    opens_invariants none
{
    unsafe { memset(d.cast(), b as i32, bytes) };
}

/// # Safety
/// Destination has writable storage for n words; its elements need not already be initialized.
#[inline]
pub unsafe fn wmemset(d: *mut i32, v: i32, n: usize, Tracked(to): Tracked<&mut Cells<i32>>)
    -> (r: *mut i32)
    requires active(n) ==> holds(*old(to), d, n as int),
    ensures r == d, active(n) ==> filled(*final(to), d, v, n), !active(n) ==> *final(to) == *old(to),
{
    if n == 0 {
        return d;
    }
    let Some(bytes) = span(n) else {
        return d;
    };
    if let Some(b) = uniform(v as u32) {
        unsafe { fill_uniform(d, b, bytes, Ghost(v), Ghost(n), Tracked(&mut *to)) };
        return d;
    }
    fill(d, v, n, Tracked(&mut *to));
    d
}
}
