//! The buffer of a stream: its memory, the bytes to read, the bytes to write.
//!
//! Verus proves that every access here stays in memory that the stream owns
//! and reads only bytes that have a value, for every order of calls: the safe
//! functions ask for nothing. Trusted are the promises of a C caller about its
//! memory, `memcpy`, `memmove`, `memset`, three system calls, and the read
//! function of a program.
use crate::buffer_math::{UNGET, read_front, read_split, write_step};
use core::{arch::asm, ffi::c_void, ptr, slice};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{MemContents, PointsTo, PtrData, ptr_mut_from_data};
use vstd::{
    prelude::*,
    raw_ptr::{ptr_mut_write, ptr_ref},
};

unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: i32, buf: *mut c_void, len: usize) -> isize;
    #[cfg_attr(not(test), link_name = "__velc_readv_plain")]
    fn readv(fd: i32, vec: *const Vector, n: i32) -> isize;
    #[cfg_attr(not(test), link_name = "__velc_writev_plain")]
    fn writev(fd: i32, vec: *const Vector, n: i32) -> isize;
}
#[repr(C)]
struct Vector {
    data: *mut u8,
    len: usize,
}

impl Reader {
    pub const fn new(
        read: Option<unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> isize>,
        data: *mut c_void,
    ) -> Self {
        Self { read, data }
    }
}

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Bytes;

verus! {

/// The right to use some bytes of memory, by address.
#[cfg(verus_keep_ghost)]
pub tracked struct Bytes {
    pub tracked at: Map<int, PointsTo<u8>>,
}

/// The pointer to address `a` in the object of `p`.
pub open spec fn there(p: *mut u8, a: int) -> *mut u8 {
    ptr_mut_from_data(PtrData { addr: a as usize, ..p@ })
}

#[cfg(verus_keep_ghost)]
impl Bytes {
    /// The bytes from address `from` to `to` in the object of `p` are here.
    pub open spec fn holds(self, p: *mut u8, from: int, to: int) -> bool {
        forall|a: int| from <= a < to ==> #[trigger] self.at.dom().contains(a) && self.at[a].ptr() == there(p, a)
    }

    /// They have a value.
    pub open spec fn filled(self, from: int, to: int) -> bool {
        forall|a: int| from <= a < to ==> (#[trigger] self.at[a]).is_init()
    }

    pub open spec fn text(self, from: int, to: int) -> Seq<u8> {
        Seq::new((to - from) as nat, |i: int| self.at[from + i].value())
    }

    /// Something was stored between `from` and `to` only. No byte moved and
    /// none lost its value.
    pub open spec fn stored(self, old: Bytes, from: int, to: int) -> bool {
        &&& self.at.dom() == old.at.dom()
        &&& forall|a: int| #![trigger self.at.dom().contains(a)] #![trigger self.at[a]]
            self.at.dom().contains(a) ==> {
            &&& self.at[a].ptr() == old.at[a].ptr()
            &&& old.at[a].is_init() ==> self.at[a].is_init()
            &&& !(from <= a < to) ==> self.at[a] == old.at[a]
        }
    }
}

/// The cursors. A window that is not in use is null.
#[cfg(kani)]
#[path = "../../../verification/bounded/stdio_image.rs"]
pub(crate) mod bounded_image;

#[repr(C)]
#[derive(Clone, Copy)]
struct Cursors {
    /// The unread bytes.
    rpos: *mut u8,
    rend: *mut u8,
    /// Lowest address `rpos` may take.
    floor: *mut u8,
    /// The end of the bytes that are not sent yet, their start, and the end of
    /// the room for more.
    wpos: *mut u8,
    wbase: *mut u8,
    wend: *mut u8,
    /// Where the next window starts, with `UNGET` bytes in front of it. After
    /// setvbuf the window in use may still be in the memory from before.
    buf: *mut u8,
    size: usize,
}

#[repr(C)]
pub struct Buffer {
    c: Cursors,
    /// Read by proofs only.
    #[allow(dead_code)]
    bytes: Tracked<Bytes>,
}

pub(super) const READ_POS_OFFSET: usize = 0;
pub(super) const READ_END_OFFSET: usize = 8;
#[cfg(not(verus_keep_ghost))] // rustc checks the actual layout of the compiled object.
const _: () = assert!(
    READ_POS_OFFSET == core::mem::offset_of!(Buffer, c) + core::mem::offset_of!(Cursors, rpos)
        && READ_END_OFFSET == core::mem::offset_of!(Buffer, c) + core::mem::offset_of!(Cursors, rend)
);

/// What a stream sees of its buffer.
#[cfg(verus_keep_ghost)]
pub ghost struct Contents {
    pub reading: bool,
    /// Read ahead or pushed back.
    pub unread: Seq<u8>,
    /// How many more bytes can be pushed back.
    pub spare: int,
    pub writing: bool,
    /// Written and not sent yet.
    pub pending: Seq<u8>,
    /// How many more bytes can be written.
    pub room: int,
    pub capacity: int,
}

impl Cursors {
    spec fn valid(self, bytes: Bytes) -> bool {
        &&& self.storage(bytes)
        &&& self.read_window(bytes)
        &&& self.write_window(bytes)
        &&& self.rpos@.addr == 0 || self.wbase@.addr == 0
    }

    spec fn storage(self, bytes: Bytes) -> bool {
        &&& self.buf@.addr > UNGET
        &&& self.buf@.addr + self.size <= usize::MAX
        &&& bytes.holds(self.buf, self.buf@.addr - UNGET, self.buf@.addr + self.size)
    }

    spec fn read_window(self, bytes: Bytes) -> bool {
        if self.rpos@.addr == 0 { self.rend@.addr == 0 } else {
            &&& 0 < self.floor@.addr <= self.rpos@.addr <= self.rend@.addr
            &&& bytes.holds(self.rpos, self.floor@.addr as int, self.rend@.addr as int)
            &&& bytes.filled(self.rpos@.addr as int, self.rend@.addr as int)
        }
    }

    spec fn write_window(self, bytes: Bytes) -> bool {
        if self.wbase@.addr == 0 { self.wpos@.addr == 0 && self.wend@.addr == 0 } else {
            &&& self.wbase@.addr <= self.wpos@.addr <= self.wend@.addr
            &&& self.wbase@.provenance == self.wpos@.provenance
            &&& bytes.holds(self.wpos, self.wbase@.addr as int, self.wend@.addr as int)
            &&& bytes.filled(self.wbase@.addr as int, self.wpos@.addr as int)
        }
    }

    /// Everything is as it was except the read window.
    spec fn reads(self, old: Self) -> bool {
        self == (Cursors { rpos: self.rpos, rend: self.rend, floor: self.floor, ..old })
    }
}

/// Bytes that are stored anywhere leave the windows as they are.
proof fn kept(c: Cursors, old: Bytes, from: int, to: int)
    requires c.valid(old),
    ensures forall|new: Bytes| #[trigger] new.stored(old, from, to) ==> c.valid(new),
{
}

/// The next window may start at the first byte.
proof fn first(c: Cursors, bytes: Bytes, n: int)
    requires c.valid(bytes), 0 <= n <= c.size,
    ensures bytes.holds(c.buf, c.buf@.addr as int, c.buf@.addr + n),
{
    assert(c.storage(bytes));
    assert(UNGET == 8);
}

/// The read window may start at any unread byte, or at its end.
proof fn moved(c: Cursors, bytes: Bytes, rpos: *mut u8)
    requires
        c.valid(bytes), c.rpos@.addr != 0,
        c.floor@.addr <= rpos@.addr <= c.rend@.addr, rpos == there(c.rpos, rpos@.addr as int),
        bytes.filled(rpos@.addr as int, c.rend@.addr as int),
    ensures (Cursors { rpos, ..c }).valid(bytes),
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let next = Cursors { rpos, ..c };
    assert(c.read_window(bytes));
    assert(bytes.holds(c.rpos, c.floor@.addr as int, c.rend@.addr as int));
    assert forall |a: int| c.floor@.addr <= a < c.rend@.addr implies
        #[trigger] bytes.at.dom().contains(a) && bytes.at[a].ptr() == there(rpos, a) by {
        assert(bytes.at.dom().contains(a));
        assert(bytes.at[a].ptr() == there(c.rpos, a));
        assert(there(c.rpos, a) == there(rpos, a));
    }
    assert(next.read_window(bytes));
}

/// The write window may reach any byte that has a value.
proof fn grown(c: Cursors, bytes: Bytes, wpos: *mut u8)
    requires
        c.valid(bytes), c.wbase@.addr != 0,
        c.wbase@.addr <= wpos@.addr <= c.wend@.addr, wpos == there(c.wpos, wpos@.addr as int),
        bytes.filled(c.wbase@.addr as int, wpos@.addr as int),
    ensures (Cursors { wpos, ..c }).valid(bytes),
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
}

/// This address is in a window or in the memory of the next one.
spec fn used(c: Cursors, a: int) -> bool {
    c.rpos@.addr != 0 && c.floor@.addr <= a < c.rend@.addr
        || c.wbase@.addr != 0 && c.wbase@.addr <= a < c.wend@.addr
        || c.buf@.addr - UNGET <= a < c.buf@.addr + c.size
}

/// The held bytes which are not of a window and not of the next one.
proof fn older(c: Cursors, bytes: Bytes) -> (r: Set<int>)
    requires c.valid(bytes),
    ensures r == bytes.at.dom().filter(|a: int| !used(c, a)), r.subset_of(bytes.at.dom()), c.valid(Bytes { at: bytes.at.remove_keys(r) }),
{
    let r = bytes.at.dom().filter(|a: int| !used(c, a));
    let rest = Bytes { at: bytes.at.remove_keys(r) };
    assert forall|a: int| #![trigger rest.at.dom().contains(a)] #![trigger rest.at[a]]
        bytes.at.dom().contains(a) && !r.contains(a) implies rest.at.dom().contains(a) && rest.at[a] == bytes.at[a] by {}
    assert(c.storage(rest));
    assert(c.read_window(rest));
    assert(c.write_window(rest));
    r
}

/// Held bytes with values stay so wherever something is stored.
pub proof fn stays(old: Bytes, p: *mut u8, low: int, high: int, from: int, to: int)
    requires old.holds(p, low, high), old.filled(low, high),
    ensures forall|new: Bytes| #[trigger] new.stored(old, from, to) ==> new.holds(p, low, high) && new.filled(low, high),
{
}

/// A part of bytes that are held.
pub proof fn part(bytes: Bytes, p: *mut u8, from: int, to: int, x: int, n: int)
    requires bytes.holds(p, from, to), from <= x, 0 <= n, x + n <= to, 0 <= x <= usize::MAX,
    ensures bytes.holds(there(p, x), x, x + n), there(p, x)@.addr == x,
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
}

/// What is left of two parts after `k` bytes, and what `more` of it add.
proof fn progress(one: Bytes, end: int, buffered: int, first: int, two: Bytes, p: int, n: int, second: int)
    requires 0 <= first <= buffered, 0 <= second <= n, first == 0 || second == n,
    ensures ({
        let all = one.text(end - buffered, end) + two.text(p, p + n);
        let k = buffered + n - first - second;
        let rest = one.text(end - first, end) + two.text(p + (n - second), p + n);
        &&& rest == all.skip(k)
        &&& all.take(k) + rest == all
        &&& forall|more: int| 0 <= more <= first + second ==>
            #[trigger] (all.take(k) + rest.take(more)) == all.take(k + more)
    }),
{
    let all = one.text(end - buffered, end) + two.text(p, p + n);
    let k = buffered + n - first - second;
    let rest = one.text(end - first, end) + two.text(p + (n - second), p + n);
    assert(rest =~= all.skip(k));
    assert(all.take(k) + rest =~= all);
    assert forall|more: int| 0 <= more <= first + second implies
        #[trigger] (all.take(k) + rest.take(more)) == all.take(k + more) by {
        assert(all.take(k) + rest.take(more) =~= all.take(k + more));
    }
}

/// `i` bytes after `p`.
#[inline(always)]
pub fn at(p: *mut u8, i: usize) -> (r: *mut u8)
    requires p@.addr + i <= usize::MAX,
    ensures r == there(p, p@.addr + i),
    opens_invariants none
    no_unwind
{
    p.with_addr(p.addr() + i)
}

/// `i` bytes before `p`.
#[inline(always)]
fn before(p: *mut u8, i: usize) -> (r: *mut u8)
    requires i <= p@.addr,
    ensures r == there(p, p@.addr - i),
    opens_invariants none
    no_unwind
{
    p.with_addr(p.addr() - i)
}

/// Memory can be here: `reserve` bytes in front of `p` and `n` from there.
pub open spec fn reachable(p: *mut u8, reserve: int, n: int) -> bool {
    reserve + n > 0 ==> p@.addr > reserve && p@.addr + n <= usize::MAX
}

/// What is held at these addresses is of the object that `p` points to.
spec fn agrees(held: Bytes, p: *mut u8, from: int, to: int) -> bool {
    forall|a: int| from <= a < to && #[trigger] held.at.dom().contains(a) ==> held.at[a].ptr() == there(p, a)
}

/// Memory that a C caller, the allocator or the owner of an array hands over:
/// `reserve` bytes in front of `p` and `n` from there. What was held before
/// stays as it is, also if it is the same memory.
///
/// # Safety
/// This is memory of one live object, which nobody else uses until the holder
/// is done with it.
#[verifier::external_body]
#[inline(always)]
const unsafe fn lend(p: *mut u8, reserve: usize, n: usize, Tracked(held): Tracked<&mut Bytes>)
    requires reachable(p, reserve as int, n as int), agrees(*old(held), p, p@.addr - reserve, p@.addr + n),
    ensures
        final(held).holds(p, p@.addr - reserve, p@.addr + n),
        forall|a: int| #![trigger final(held).at.dom().contains(a)] #![trigger final(held).at[a]]
            old(held).at.dom().contains(a) ==>
            final(held).at.dom().contains(a) && final(held).at[a] == old(held).at[a],
    opens_invariants none
    no_unwind
{
    let _ = (p, reserve, n);
}

/// The bytes of a C caller at `p`, which nobody changes during the call.
///
/// # Safety
/// They are readable, have a value and do not overlap the buffer.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn given<'a>(p: *const u8, n: usize) -> (r: Tracked<&'a Bytes>)
    requires reachable(p as *mut u8, 0, n as int),
    ensures
        r@.holds(p as *mut u8, p@.addr as int, p@.addr + n),
        r@.filled(p@.addr as int, p@.addr + n),
    opens_invariants none
    no_unwind
{
    let _ = (p, n);
    Tracked::assume_new()
}

/// The place where a C caller wants `n` bytes.
///
/// # Safety
/// They are writable, and nobody else uses them during the call.
#[inline(always)]
pub const unsafe fn wanted(p: *mut u8, n: usize) -> (r: Tracked<Bytes>)
    requires reachable(p, 0, n as int),
    ensures r@.holds(p, p@.addr as int, p@.addr + n),
    opens_invariants none
    no_unwind
{
    let tracked mut bytes = Bytes { at: Map::tracked_empty() };
    unsafe { lend(p, 0, n, Tracked(&mut bytes)) };
    Tracked(bytes)
}

/// Memory of the program that a stream reads and writes. C allows an array
/// without values there, and to read what lies in a gap, so the bytes get
/// values here: those that they have, unknown from here on.
///
/// # Safety
/// As for `wanted`, and the bytes may be read.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn valued(p: *mut u8, n: usize) -> (r: Tracked<Bytes>)
    requires reachable(p, 0, n as int),
    ensures r@.holds(p, p@.addr as int, p@.addr + n), r@.filled(p@.addr as int, p@.addr + n),
    opens_invariants none
    no_unwind
{
    let _ = n;
    // SAFETY: no instructions. For the compiler this may write the memory, so
    // each byte has a value from here on, whatever it is.
    unsafe { asm!("/* {0} */", in(reg) p, options(nostack, preserves_flags)) };
    Tracked::assume_new()
}

/// `memcpy`. The two parts do not overlap because the rights to them exist at
/// the same time.
#[verifier::external_body]
#[inline(always)]
unsafe fn copy(from: *const u8, to: *mut u8, n: usize, Tracked(source): Tracked<&Bytes>,
    Tracked(target): Tracked<&mut Bytes>)
    requires
        source.holds(from as *mut u8, from@.addr as int, from@.addr + n),
        source.filled(from@.addr as int, from@.addr + n),
        old(target).holds(to, to@.addr as int, to@.addr + n),
    ensures
        final(target).stored(*old(target), to@.addr as int, to@.addr + n),
        forall|a: int| to@.addr <= a < to@.addr + n ==>
            (#[trigger] final(target).at[a]).opt_value()
                == MemContents::Init(source.at[a - to@.addr + from@.addr].value()),
    opens_invariants none
    no_unwind
{
    // SAFETY: the precondition.
    unsafe { ptr::copy_nonoverlapping(from, to, n) }
}

/// The same with `memmove`, for a program that writes a part of the memory of a
/// stream to this stream. C does not allow it, and no proof uses it.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn copy_within(from: *const u8, to: *mut u8, n: usize, Tracked(source): Tracked<&Bytes>,
    Tracked(target): Tracked<&mut Bytes>)
    requires
        source.holds(from as *mut u8, from@.addr as int, from@.addr + n),
        source.filled(from@.addr as int, from@.addr + n),
        old(target).holds(to, to@.addr as int, to@.addr + n),
    ensures
        final(target).stored(*old(target), to@.addr as int, to@.addr + n),
        final(target).filled(to@.addr as int, to@.addr + n),
        final(target).text(to@.addr as int, to@.addr + n) == source.text(from@.addr as int, from@.addr + n),
    opens_invariants none
    no_unwind
{
    // SAFETY: the precondition.
    unsafe { ptr::copy(from, to, n) }
}

/// `memset` with zero.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn zero(to: *mut u8, n: usize, Tracked(target): Tracked<&mut Bytes>)
    requires old(target).holds(to, to@.addr as int, to@.addr + n),
    ensures
        final(target).stored(*old(target), to@.addr as int, to@.addr + n),
        final(target).filled(to@.addr as int, to@.addr + n),
        forall|a: int| to@.addr <= a < to@.addr + n ==> (#[trigger] final(target).at[a]).value() == 0,
    opens_invariants none
    no_unwind
{
    // SAFETY: the precondition.
    unsafe { to.write_bytes(0, n) }
}

/// read(2). The kernel stores as many bytes as it says. The second result is
/// what they are.
#[verifier::external_body]
#[inline(always)]
unsafe fn kernel_read(fd: i32, to: *mut u8, n: usize, Tracked(target): Tracked<&mut Bytes>)
    -> (r: (isize, Ghost<Seq<u8>>))
    requires old(target).holds(to, to@.addr as int, to@.addr + n),
    ensures
        final(target).stored(*old(target), to@.addr as int, to@.addr + n),
        0 < r.0 <= n ==> final(target).filled(to@.addr as int, to@.addr + r.0)
            && final(target).text(to@.addr as int, to@.addr + r.0) == r.1@,
    opens_invariants none
    no_unwind
{
    // SAFETY: the precondition.
    (unsafe { read(fd, to.cast(), n) }, Ghost::assume_new())
}

/// readv(2) with two parts. The second one gets what is left when the first
/// one is full.
#[verifier::external_body]
#[inline(always)]
unsafe fn kernel_readv(fd: i32, first: *mut u8, n: usize, second: *mut u8, m: usize,
    Tracked(one): Tracked<&mut Bytes>, Tracked(two): Tracked<&mut Bytes>) -> (r: (isize, Ghost<Seq<u8>>))
    requires
        old(one).holds(first, first@.addr as int, first@.addr + n),
        old(two).holds(second, second@.addr as int, second@.addr + m),
    ensures
        final(one).stored(*old(one), first@.addr as int, first@.addr + n),
        final(two).stored(*old(two), second@.addr as int, second@.addr + m),
        0 < r.0 <= n ==> final(one).filled(first@.addr as int, first@.addr + r.0)
            && final(one).text(first@.addr as int, first@.addr + r.0) == r.1@,
        n < r.0 <= n + m ==> final(one).filled(first@.addr as int, first@.addr + n)
            && final(two).filled(second@.addr as int, second@.addr + (r.0 - n))
            && final(one).text(first@.addr as int, first@.addr + n)
                + final(two).text(second@.addr as int, second@.addr + (r.0 - n)) == r.1@,
    opens_invariants none
    no_unwind
{
    let vec = [Vector { data: first, len: n }, Vector { data: second, len: m }];
    // SAFETY: the precondition.
    (unsafe { readv(fd, vec.as_ptr(), 2) }, Ghost::assume_new())
}

/// writev(2) with two parts, or with the second one alone. `offered` names
/// their contents. Nothing is said about how much of them was taken.
#[verifier::external_body]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn kernel_writev(fd: i32, both: bool, first: *mut u8, n: usize, second: *mut u8, m: usize,
    Tracked(one): Tracked<&Bytes>, Tracked(two): Tracked<&Bytes>, Ghost(offered): Ghost<Seq<u8>>) -> isize
    requires
        both || n == 0,
        one.holds(first, first@.addr as int, first@.addr + n),
        one.filled(first@.addr as int, first@.addr + n),
        two.holds(second, second@.addr as int, second@.addr + m),
        two.filled(second@.addr as int, second@.addr + m),
        offered == one.text(first@.addr as int, first@.addr + n) + two.text(second@.addr as int, second@.addr + m),
    opens_invariants none
    no_unwind
{
    let vec = [Vector { data: first, len: n }, Vector { data: second, len: m }];
    let skip = usize::from(!both);
    // SAFETY: the precondition.
    unsafe { writev(fd, vec.as_ptr().add(skip), 2 - skip as i32) }
}

/// Stores `value` at `p`.
#[inline(always)]
pub fn store(p: *mut u8, value: u8, Tracked(bytes): Tracked<&mut Bytes>)
    requires old(bytes).holds(p, p@.addr as int, p@.addr + 1),
    ensures
        final(bytes).stored(*old(bytes), p@.addr as int, p@.addr + 1),
        final(bytes).at[p@.addr as int].opt_value() == MemContents::Init(value),
    opens_invariants none
    no_unwind
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let ghost old = *bytes;
    assert(bytes.at.dom().contains(p@.addr as int));
    let tracked one = bytes.at.tracked_borrow_mut(p@.addr as int);
    ptr_mut_write(p, Tracked(one), value);
    proof { assert(bytes.at.dom() =~= old.at.dom()); }
}

/// What came from the file. After `Some` there may be more in the buffer.
pub enum Received {
    Some,
    End,
    Failure,
}

impl Received {
    /// For a result that is not a number of bytes.
    #[inline(always)]
    fn without(got: isize) -> (r: Self)
        ensures r is End == (got == 0), r is Failure == (got != 0),
    {
        if got == 0 { Received::End } else { Received::Failure }
    }
}

/// A read function may not claim more than it was asked for: the excess would
/// be taken from outside the buffer. Errors are not positive.
#[inline(always)]
fn received(got: isize, n: usize) -> (r: bool)
    ensures r == (0 < got <= n),
{
    got > 0 && got as usize <= n
}

/// The read function of a program, if it has one.
#[verifier::external_body]
pub struct Reader {
    read: Option<unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> isize>,
    data: *mut c_void,
}

impl Reader {
    /// Call it. The function stores as many bytes as it says, and nowhere else.
    #[verifier::external_body]
    #[inline(always)]
    unsafe fn call(&self, to: *mut u8, n: usize, Tracked(target): Tracked<&mut Bytes>) -> (r: isize)
        requires old(target).holds(to, to@.addr as int, to@.addr + n),
        ensures
            final(target).stored(*old(target), to@.addr as int, to@.addr + n),
            0 < r <= n ==> final(target).filled(to@.addr as int, to@.addr + r),
        opens_invariants none
        no_unwind
    {
        // SAFETY: the promise of the program that opened the stream.
        self.read.map_or(-1, |read| unsafe { read(self.data, to, n) })
    }
}

/// Bytes that have a value, as a slice.
///
/// Trusted: the pinned vstd has nothing for `from_raw_parts`. No object is larger than
/// `isize::MAX`. The right is borrowed, so nobody changes the bytes meanwhile.
#[verifier::external_body]
#[inline(always)]
pub fn lent(p: *const u8, n: usize, Tracked(bytes): Tracked<&Bytes>) -> (r: &[u8])
    requires
        p@.addr != 0,
        bytes.holds(p as *mut u8, p@.addr as int, p@.addr + n),
        bytes.filled(p@.addr as int, p@.addr + n),
    ensures r@ == bytes.text(p@.addr as int, p@.addr + n),
    opens_invariants none
    no_unwind
{
    // SAFETY: the precondition.
    unsafe { slice::from_raw_parts(p, n) }
}

impl Buffer {
    /// Holds for every buffer between two calls.
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.c.valid(self.bytes@)
    }

    pub closed spec fn view(self) -> Contents {
        let (c, bytes) = (self.c, self.bytes@);
        let reading = c.rpos@.addr != 0;
        Contents {
            reading,
            unread: bytes.text(c.rpos@.addr as int, c.rend@.addr as int),
            spare: if reading { c.rpos@.addr - c.floor@.addr } else { 0 },
            writing: c.wbase@.addr != 0,
            pending: bytes.text(c.wbase@.addr as int, c.wpos@.addr as int),
            room: c.wend@.addr - c.wpos@.addr,
            capacity: c.size as int,
        }
    }

    /// A buffer of `size` bytes at `buf`.
    ///
    /// # Safety
    /// These and the `UNGET` bytes in front of them belong to the buffer.
    pub const unsafe fn new(buf: *mut u8, size: usize) -> (r: Self)
        requires reachable(buf, UNGET as int, size as int),
        ensures
            !r@.reading && !r@.writing && r@.capacity == size,
            r@.unread.len() == 0 && r@.pending.len() == 0 && r@.spare == 0 && r@.room == 0,
            r.backing() == buf,
        no_unwind
    {
        let tracked mut bytes = Bytes { at: Map::tracked_empty() };
        unsafe { lend(buf, UNGET, size, Tracked(&mut bytes)) };
        let no = ptr::null_mut();
        Self { c: Cursors { rpos: no, rend: no, floor: no, wpos: no, wbase: no, wend: no, buf, size }, bytes: Tracked(bytes) }
    }

    /// Where this memory overlaps what is in use, it is of the same object.
    pub closed spec fn joins(self, buf: *mut u8, size: int) -> bool {
        forall|a: int| buf@.addr - UNGET <= a < buf@.addr + size && #[trigger] self.bytes@.at.dom().contains(a)
            && used(self.c, a) ==> self.bytes@.at[a].ptr() == there(buf, a)
    }

    pub closed spec fn backing(self) -> *mut u8 {
        self.c.buf
    }

    /// Memory for the next window, as setvbuf gives it. The one in use stays.
    ///
    /// # Safety
    /// As for `new`. If a window is in use, its memory and the last one given
    /// are still there.
    pub unsafe fn replace(&mut self, buf: *mut u8, size: usize)
        requires reachable(buf, UNGET as int, size as int), old(self).joins(buf, size as int),
        ensures final(self)@ == (Contents { capacity: size as int, ..old(self)@ }),
            final(self).backing() == buf,
        no_unwind
    {
        proof {
            use_type_invariant(&*self);
            // Older memory may be freed, and `buf` may be there.
            let gone = older(self.c, self.bytes@);
            self.bytes.borrow_mut().at.tracked_remove_keys(gone);
        }
        if self.c.rpos.addr() == 0 && self.c.wbase.addr() == 0 {
            *self = unsafe { Buffer::new(buf, size) };
            proof {
                assert(self@.unread =~= old(self)@.unread);
                assert(self@.pending =~= old(self)@.pending);
            }
            return;
        }
        unsafe { lend(buf, UNGET, size, Tracked(self.bytes.borrow_mut())) };
        self.c = Cursors { buf, size, ..self.c };
        proof {
            assert(self@.unread =~= old(self)@.unread);
            assert(self@.pending =~= old(self)@.pending);
        }
    }

    /// Without room, so that every byte goes to the file at once.
    pub fn unbuffered(&mut self)
        ensures final(self)@ == (Contents { capacity: 0, ..old(self)@ }),
            final(self).backing() == old(self).backing(),
            old(self)@.capacity == 0 ==> *final(self) == *old(self),
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        self.c = Cursors { size: 0, ..self.c };
    }

    #[inline(always)]
    pub fn capacity(&self) -> (r: usize)
        ensures r == self@.capacity,
        no_unwind
    {
        self.c.size
    }

    #[inline(always)]
    pub fn reading(&self) -> (r: bool)
        ensures r == self@.reading,
        no_unwind
    {
        self.c.rpos.addr() != 0
    }

    #[inline(always)]
    pub fn writing(&self) -> (r: bool)
        ensures r == self@.writing,
        opens_invariants none
        no_unwind
    {
        proof { use_type_invariant(self); }
        self.c.wend.addr() != 0
    }

    #[inline(always)]
    pub fn unread(&self) -> (r: usize)
        ensures r == self@.unread.len(),
        no_unwind
    {
        proof { use_type_invariant(self); }
        self.c.rend.addr() - self.c.rpos.addr()
    }

    #[inline(always)]
    pub fn pending(&self) -> (r: usize)
        ensures r == self@.pending.len(),
        no_unwind
    {
        proof { use_type_invariant(self); }
        self.c.wpos.addr() - self.c.wbase.addr()
    }

    #[inline(always)]
    pub fn room(&self) -> (r: usize)
        ensures r == self@.room,
        opens_invariants none
        no_unwind
    {
        proof { use_type_invariant(self); }
        self.c.wend.addr() - self.c.wpos.addr()
    }

    pub closed spec fn front_ptr(self) -> *mut u8 { self.c.rpos }

    /// Where the unread bytes start, for a C program that looks at them.
    pub fn front(&self) -> *mut u8 {
        self.c.rpos
    }

    /// The pending bytes, which are not pending any more. They stay where they
    /// are until something is written or read.
    pub fn hand_over(&mut self) -> (r: (*const u8, usize))
        ensures
            r.1 == old(self)@.pending.len(),
            final(self)@ == (Contents { pending: Seq::empty(), room: old(self)@.room + r.1, ..old(self)@ }),
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let n = self.c.wpos.addr() - self.c.wbase.addr();
        let start = self.c.wbase;
        self.c = Cursors { wpos: start, ..self.c };
        proof {
            assert(self@.pending =~= Seq::<u8>::empty());
            assert(self@.unread =~= old(self)@.unread);
        }
        (start as *const u8, n)
    }

    #[inline(always)]
    pub fn stop_reading(&mut self)
        ensures
            !final(self)@.reading,
            final(self).front_ptr() == ptr::null_mut::<u8>(),
            final(self)@ == (Contents { reading: false, unread: Seq::empty(), spare: 0, ..old(self)@ }),
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        self.c = Cursors { rpos: ptr::null_mut(), rend: ptr::null_mut(), ..self.c };
        proof { assert(self@.unread =~= Seq::<u8>::empty()); }
    }

    #[inline(always)]
    pub fn stop_writing(&mut self)
        ensures final(self)@ == (Contents { writing: false, pending: Seq::empty(), room: 0, ..old(self)@ }),
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        self.c = Cursors { wpos: ptr::null_mut(), wbase: ptr::null_mut(), wend: ptr::null_mut(), ..self.c };
        proof { assert(self@.pending =~= Seq::<u8>::empty()); }
    }

    /// Start to read. Nothing is unread, and bytes can be pushed back into the
    /// end of the buffer.
    pub fn start_reading(&mut self)
        ensures
            final(self)@ == (Contents { reading: true, unread: Seq::empty(), spare: UNGET + old(self)@.capacity,
                writing: false, pending: Seq::empty(), room: 0, capacity: old(self)@.capacity }),
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        let end = at(self.c.buf, self.c.size);
        self.window(end, end);
        proof { assert(self@.unread =~= Seq::<u8>::empty()); }
    }

    /// Make the bytes from `rpos` to `rend` the unread ones.
    #[inline(always)]
    fn window(&mut self, rpos: *mut u8, rend: *mut u8)
        requires
            old(self).c.buf@.addr <= rpos@.addr <= rend@.addr <= old(self).c.buf@.addr + old(self).c.size,
            rpos@.provenance == old(self).c.buf@.provenance,
            old(self).bytes@.filled(rpos@.addr as int, rend@.addr as int),
        ensures
            final(self).bytes == old(self).bytes, final(self).c.buf == old(self).c.buf,
            final(self).c.rpos == rpos, final(self).c.floor@.addr == old(self).c.buf@.addr - UNGET,
            final(self)@ == (Contents { reading: true,
                unread: old(self).bytes@.text(rpos@.addr as int, rend@.addr as int),
                spare: UNGET + rpos@.addr - old(self).c.buf@.addr,
                writing: false, pending: Seq::empty(), room: 0, capacity: old(self)@.capacity }),
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let floor = before(self.c.buf, UNGET);
        self.c = Cursors {
            rpos, rend, floor, wpos: ptr::null_mut(), wbase: ptr::null_mut(), wend: ptr::null_mut(), ..self.c
        };
        proof { assert(self@.pending =~= Seq::<u8>::empty()); }
    }

    /// Start to write, with the whole buffer as room.
    #[inline(always)]
    pub fn start_writing(&mut self)
        ensures
            final(self)@ == (Contents { reading: false, unread: Seq::empty(), spare: 0,
                writing: true, pending: Seq::empty(), room: old(self)@.capacity, capacity: old(self)@.capacity }),
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        let buf = self.c.buf;
        let wend = at(buf, self.c.size);
        self.c = Cursors { rpos: ptr::null_mut(), rend: ptr::null_mut(), wpos: buf, wbase: buf, wend, ..self.c };
        proof {
            assert(self@.pending =~= Seq::<u8>::empty());
            assert(self@.unread =~= Seq::<u8>::empty());
        }
    }

    /// The next unread byte.
    #[inline(always)]
    pub fn next(&mut self) -> (r: Option<u8>)
        ensures
            match r {
                None => old(self)@.unread.len() == 0 && final(self)@ == old(self)@,
                Some(b) => {
                    &&& old(self)@.reading && old(self)@.spare >= 0
                    &&& old(self)@.unread.len() > 0 && b == old(self)@.unread[0]
                    &&& final(self)@ == (Contents {
                        unread: old(self)@.unread.skip(1), spare: old(self)@.spare + 1, ..old(self)@ })
                },
            },
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let from = self.c.rpos;
        if from.addr() == self.c.rend.addr() {
            return None;
        }
        let rpos = at(from, 1);
        proof { moved(self.c, self.bytes@, rpos); }
        self.c = Cursors { rpos, ..self.c };
        proof {
            assert(self.bytes@.at.dom().contains(from@.addr as int));
            assert(there(from, from@.addr as int) == from);
            assert(self@.unread =~= old(self)@.unread.skip(1));
        }
        Some(*ptr_ref(from, Tracked(self.bytes.borrow().at.tracked_borrow(from@.addr as int))))
    }

    /// Go over at most `n` unread bytes.
    pub fn skip(&mut self, n: usize)
        ensures ({
            let k = if n < old(self)@.unread.len() { n as int } else { old(self)@.unread.len() as int };
            &&& final(self)@ == (Contents { unread: old(self)@.unread.skip(k), spare: old(self)@.spare + k, ..old(self)@ })
            &&& final(self).front_ptr() == there(old(self).front_ptr(), old(self).front_ptr()@.addr + k)
        }),
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let left = self.c.rend.addr() - self.c.rpos.addr();
        let n = if n < left { n } else { left };
        if n != 0 {
            let rpos = at(self.c.rpos, n);
            proof { moved(self.c, self.bytes@, rpos); }
            self.c = Cursors { rpos, ..self.c };
        }
        proof { assert(self@.unread =~= old(self)@.unread.skip(n as int)); }
    }

    /// Move unread bytes to `dst`, as many as there are but at most `n`.
    ///
    /// # Safety
    /// `to` is the right to write `n` bytes at `dst`.
    #[inline(always)]
    pub unsafe fn take(&mut self, dst: *mut u8, n: usize, Tracked(to): Tracked<Bytes>) -> (r: (usize, Tracked<Bytes>))
        requires to.holds(dst, dst@.addr as int, dst@.addr + n),
        ensures
            r.0 == if n < old(self)@.unread.len() { n as int } else { old(self)@.unread.len() as int },
            final(self)@ == (Contents { unread: old(self)@.unread.skip(r.0 as int), spare: old(self)@.spare + r.0, ..old(self)@ }),
            r.1@.stored(to, dst@.addr as int, dst@.addr + r.0),
            r.1@.filled(dst@.addr as int, dst@.addr + r.0),
            r.1@.text(dst@.addr as int, dst@.addr + r.0) == old(self)@.unread.take(r.0 as int),
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let left = self.c.rend.addr() - self.c.rpos.addr();
        let n = if n < left { n } else { left };
        let tracked mut to = to;
        if n != 0 {
            let from = self.c.rpos;
            // SAFETY: the unread bytes have a value and are not more than `n`.
            unsafe { copy(from, dst, n, Tracked(self.bytes.borrow()), Tracked(&mut to)) };
            let rpos = at(from, n);
            proof { moved(self.c, self.bytes@, rpos); }
            self.c = Cursors { rpos, ..self.c };
        }
        proof {
            assert(self@.unread =~= old(self)@.unread.skip(n as int));
            assert(to.text(dst@.addr as int, dst@.addr + n) =~= old(self)@.unread.take(n as int));
        }
        (n, Tracked(to))
    }

    #[inline(always)]
    fn push_one(&mut self, b: u8)
        requires old(self)@.reading, old(self)@.spare > 0,
        ensures final(self)@ == (Contents { unread: seq![b] + old(self)@.unread, spare: old(self)@.spare - 1, ..old(self)@ }),
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let to = before(self.c.rpos, 1);
        proof {
            kept(self.c, self.bytes@, to@.addr as int, to@.addr + 1);
            assert(self.bytes@.at.dom().contains(to@.addr as int));
        }
        store(to, b, Tracked(self.bytes.borrow_mut()));
        proof { moved(self.c, self.bytes@, to); }
        self.c = Cursors { rpos: to, ..self.c };
        proof {
            assert(self@.unread =~= seq![b] + old(self)@.unread);
            assert(self@.pending =~= old(self)@.pending);
        }
    }

    /// Put bytes back in front of the unread ones: all of them or none.
    pub fn push_back(&mut self, text: &[u8]) -> (r: bool)
        ensures
            r == (old(self)@.reading && text@.len() <= old(self)@.spare),
            !r ==> final(self)@ == old(self)@,
            r ==> final(self)@ == (Contents { unread: text@ + old(self)@.unread,
                spare: old(self)@.spare - text@.len(), ..old(self)@ }),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        if self.c.rpos.addr() == 0 || text.len() > self.c.rpos.addr() - self.c.floor.addr() {
            return false;
        }
        let ghost before = self@;
        let mut n = text.len();
        while n > 0
            invariant
                n <= text@.len(), text@.len() - n + self@.spare == before.spare, n <= self@.spare,
                self@.reading,
                self@ == (Contents { unread: text@.skip(n as int) + before.unread, spare: self@.spare, ..before }),
            decreases n,
        {
            n -= 1;
            let ghost last = self@;
            self.push_one(text[n]);
            proof { assert(seq![text@[n as int]] + last.unread =~= text@.skip(n as int) + before.unread); }
        }
        proof { assert(text@.skip(0) =~= text@); }
        true
    }

    /// Add one byte to those that are not sent yet. False without room.
    #[inline(always)]
    pub fn put(&mut self, b: u8) -> (r: bool)
        ensures
            r == (old(self)@.room > 0),
            !r ==> final(self)@ == old(self)@,
            r ==> final(self)@ == (Contents { pending: old(self)@.pending.push(b), room: old(self)@.room - 1, ..old(self)@ }),
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let to = self.c.wpos;
        if to.addr() == self.c.wend.addr() {
            return false;
        }
        proof {
            kept(self.c, self.bytes@, to@.addr as int, to@.addr + 1);
            assert(self.bytes@.at.dom().contains(to@.addr as int));
        }
        store(to, b, Tracked(self.bytes.borrow_mut()));
        let wpos = at(to, 1);
        proof { grown(self.c, self.bytes@, wpos); }
        self.c = Cursors { wpos, ..self.c };
        proof {
            assert(self@.pending =~= old(self)@.pending.push(b));
            assert(self@.unread =~= old(self)@.unread);
        }
        true
    }

    /// Add `n` bytes to those that are not sent yet. False without room for
    /// all of them.
    ///
    /// # Safety
    /// `from` is the right to read `n` bytes at `p`.
    #[inline(always)]
    pub unsafe fn append(&mut self, p: *const u8, n: usize, Tracked(from): Tracked<&Bytes>) -> (r: bool)
        requires
            from.holds(p as *mut u8, p@.addr as int, p@.addr + n),
            from.filled(p@.addr as int, p@.addr + n),
        ensures
            r == (n <= old(self)@.room),
            !r ==> final(self)@ == old(self)@,
            r ==> final(self)@ == (Contents { pending: old(self)@.pending + from.text(p@.addr as int, p@.addr + n),
                room: old(self)@.room - n, ..old(self)@ }),
        opens_invariants none
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let to = self.c.wpos;
        if n > self.c.wend.addr() - to.addr() {
            return false;
        }
        if n != 0 {
            proof { kept(self.c, self.bytes@, to@.addr as int, to@.addr + n); }
            // SAFETY: there is room for `n` bytes.
            unsafe { copy(p, to, n, Tracked(from), Tracked(self.bytes.borrow_mut())) };
            let wpos = at(to, n);
            proof { grown(self.c, self.bytes@, wpos); }
            self.c = Cursors { wpos, ..self.c };
        }
        proof {
            assert(self@.pending =~= old(self)@.pending + from.text(p@.addr as int, p@.addr + n));
            assert(self@.unread =~= old(self)@.unread);
        }
        true
    }

    /// Read from a descriptor. A buffer with a size gets the last requested
    /// byte, which is then the caller's, and what comes after it. The last
    /// result is what the kernel gave: the caller has the first of it and the
    /// buffer the rest.
    ///
    /// # Safety
    /// `to` is the right to write `n` bytes at `dst`.
    #[inline(always)]
    pub unsafe fn receive(&mut self, fd: i32, dst: *mut u8, n: usize, Tracked(to): Tracked<Bytes>)
        -> (r: (Received, usize, Tracked<Bytes>, Ghost<Seq<u8>>))
        requires to.holds(dst, dst@.addr as int, dst@.addr + n), 0 < n, dst@.addr + n <= usize::MAX,
        ensures
            r.1 <= n, r.0 is Some == (0 < r.1),
            r.0 is Some ==> {
                &&& r.2@.filled(dst@.addr as int, dst@.addr + r.1)
                &&& old(self)@.unread.len() == 0 ==>
                    r.2@.text(dst@.addr as int, dst@.addr + r.1) + final(self)@.unread =~= r.3@
            },
            final(self)@.capacity == old(self)@.capacity,
            r.2@.stored(to, dst@.addr as int, dst@.addr + n),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let tracked mut to = to;
        let (buf, cap) = (self.c.buf, self.c.size);
        let front = read_front(n, cap);
        proof {
            kept(self.c, self.bytes@, buf@.addr as int, buf@.addr + cap);
            first(self.c, self.bytes@, cap as int);
        }
        // SAFETY: the caller's memory and the memory of the buffer.
        let (got, Ghost(data)) = if front == 0 {
            unsafe { kernel_read(fd, buf, cap, Tracked(self.bytes.borrow_mut())) }
        } else {
            unsafe { kernel_readv(fd, dst, front, buf, cap, Tracked(&mut to), Tracked(self.bytes.borrow_mut())) }
        };
        if got <= 0 {
            return (Received::without(got), 0, Tracked(to), Ghost(data));
        }
        // The kernel never returns more than it was asked for.
        let Some((direct, cached)) = read_split(n, cap, got as usize) else {
            return (Received::Failure, 0, Tracked(to), Ghost(data));
        };
        if cached != 0 {
            proof {
                use_type_invariant(&*self);
                assert(self.bytes@.at.dom().contains(buf@.addr as int));
                assert(to.at.dom().contains(dst@.addr + n - 1));
            }
            self.window(at(buf, 1), at(buf, cached));
            let first = *ptr_ref(buf, Tracked(self.bytes.borrow().at.tracked_borrow(buf@.addr as int)));
            store(at(dst, n - 1), first, Tracked(&mut to));
        }
        (Received::Some, direct, Tracked(to), Ghost(data))
    }

    /// Send the pending bytes and then `n` more, and have an empty buffer to
    /// write. If the descriptor fails the buffer is not in use any more, and
    /// the result is how many of the `n` were sent. The last result is what
    /// was offered and taken, as far as the kernel says. As in the reference
    /// this does not end while the kernel takes nothing and reports no error,
    /// so nothing is claimed about that.
    ///
    /// # Safety
    /// `from` is the right to read `n` bytes at `p`.
    #[verifier::exec_allows_no_decreases_clause]
    pub unsafe fn send(&mut self, fd: i32, p: *const u8, n: usize, Tracked(from): Tracked<&Bytes>)
        -> (r: (Result<(), usize>, Ghost<Seq<u8>>))
        requires
            from.holds(p as *mut u8, p@.addr as int, p@.addr + n),
            from.filled(p@.addr as int, p@.addr + n),
            p@.addr + n <= usize::MAX,
        ensures
            final(self)@.pending.len() == 0, final(self)@.writing == r.0 is Ok,
            final(self)@.capacity == old(self)@.capacity,
            match r.0 {
                Ok(_) => r.1@ == old(self)@.pending + from.text(p@.addr as int, p@.addr + n),
                Err(0) => r.1@.is_prefix_of(old(self)@.pending),
                Err(sent) => sent < n && r.1@ == old(self)@.pending + from.text(p@.addr as int, p@.addr + sent),
            },
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let buffered = self.c.wpos.addr() - self.c.wbase.addr();
        let end = self.c.wpos;
        let (mut both, mut first, mut second) = (buffered != 0, buffered, n);
        let ghost all = old(self)@.pending + from.text(p@.addr as int, p@.addr + n);
        let ghost mut out = Seq::<u8>::empty();
        loop
            invariant
                *self == *old(self), self.c.valid(self.bytes@),
                end == self.c.wpos, buffered == end@.addr - self.c.wbase@.addr,
                self.bytes@.holds(end, end@.addr - buffered, end@.addr as int),
                self.bytes@.filled(end@.addr - buffered, end@.addr as int),
                first <= buffered, second <= n, both ==> second == n, !both ==> first == 0,
                both || second > 0 || n == 0,
                from.holds(p as *mut u8, p@.addr as int, p@.addr + n),
                from.filled(p@.addr as int, p@.addr + n),
                p@.addr + n <= usize::MAX,
                all == old(self)@.pending + from.text(p@.addr as int, p@.addr + n),
                out == all.take(buffered + n - first - second),
        {
            proof {
                part(self.bytes@, end, end@.addr - buffered, end@.addr as int, end@.addr - first, first as int);
                part(*from, p as *mut u8, p@.addr as int, p@.addr + n, p@.addr + (n - second), second as int);
            }
            // SAFETY: what is left of the pending bytes and of the caller's.
            let ghost offered = self.bytes@.text(end@.addr - first, end@.addr as int)
                + from.text(p@.addr + (n - second), p@.addr + n);
            let sent = unsafe {
                kernel_writev(fd, both, before(end, first), first, at(p as *mut u8, n - second), second,
                    Tracked(self.bytes.borrow()), Tracked(from), Ghost(offered))
            };
            if sent < 0 {
                self.stop_writing();
                proof {
                    if both { assert(out =~= old(self)@.pending.take(out.len() as int)); }
                    else { assert(out =~= old(self)@.pending + from.text(p@.addr as int, p@.addr + (n - second))); }
                    if both || second == n { assert(out =~= old(self)@.pending.take(out.len() as int)); }
                }
                return (Err(if both { 0 } else { n - second }), Ghost(out));
            }
            proof {
                progress(self.bytes@, end@.addr as int, buffered as int, first as int,
                    *from, p@.addr as int, n as int, second as int);
            }
            let Some(left) = write_step(both, first, second, sent as usize) else {
                self.start_writing();
                return (Ok(()), Ghost(out + offered));
            };
            proof {
                out = out + offered.take(sent as int);
            }
            both = left.0;
            first = left.1;
            second = left.2;
        }
    }

    /// Read by a function of the program, in the same way, except that it is
    /// asked for the last byte only if it gave all others.
    ///
    /// # Safety
    /// `read` is the read function of the stream, and `to` is the right to
    /// write `n` bytes at `dst`.
    pub unsafe fn receive_from(&mut self, read: &Reader, dst: *mut u8, n: usize, Tracked(to): Tracked<Bytes>)
        -> (r: (Received, usize, Tracked<Bytes>))
        requires to.holds(dst, dst@.addr as int, dst@.addr + n), 0 < n, dst@.addr + n <= usize::MAX,
        ensures
            r.1 <= n, r.2@.filled(dst@.addr as int, dst@.addr + r.1),
            r.0 is Some ==> 0 < r.1,
            !(r.0 is Some) ==> final(self)@.unread.len() == 0,
            final(self)@.capacity == old(self)@.capacity,
            r.2@.stored(to, dst@.addr as int, dst@.addr + n),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let tracked mut to = to;
        let (buf, cap) = (self.c.buf, self.c.size);
        let front = read_front(n, cap);
        if front != 0 {
            // SAFETY: the caller's memory.
            let got = unsafe { read.call(dst, front, Tracked(&mut to)) };
            if !received(got, front) {
                self.window(buf, buf);
                return (Received::without(got), 0, Tracked(to));
            }
            if got as usize != front || front == n {
                return (Received::Some, got as usize, Tracked(to));
            }
        }
        proof {
            kept(self.c, self.bytes@, buf@.addr as int, buf@.addr + cap);
            first(self.c, self.bytes@, cap as int);
        }
        // SAFETY: the memory of the buffer.
        let got = unsafe { read.call(buf, cap, Tracked(self.bytes.borrow_mut())) };
        proof { use_type_invariant(&*self); }
        if !received(got, cap) {
            self.window(buf, buf);
            return (Received::without(got), front, Tracked(to));
        }
        proof {
            assert(self.bytes@.at.dom().contains(buf@.addr as int));
            assert(to.at.dom().contains(dst@.addr + n - 1));
        }
        self.window(at(buf, 1), at(buf, got as usize));
        let first = *ptr_ref(buf, Tracked(self.bytes.borrow().at.tracked_borrow(buf@.addr as int)));
        store(at(dst, n - 1), first, Tracked(&mut to));
        (Received::Some, n, Tracked(to))
    }

    /// Copy up to `n` bytes into the buffer, as many as fit, and make them the
    /// unread ones.
    ///
    /// # Safety
    /// `from` is the right to read `n` bytes at `p`.
    pub unsafe fn load(&mut self, p: *const u8, n: usize, Tracked(from): Tracked<&Bytes>) -> (r: usize)
        requires
            from.holds(p as *mut u8, p@.addr as int, p@.addr + n),
            from.filled(p@.addr as int, p@.addr + n),
        ensures
            r == if n < old(self)@.capacity { n as int } else { old(self)@.capacity },
            final(self)@ == (Contents { reading: true, unread: from.text(p@.addr as int, p@.addr + r), spare: UNGET as int,
                writing: false, pending: Seq::empty(), room: 0, capacity: old(self)@.capacity }),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let (buf, cap) = (self.c.buf, self.c.size);
        let n = if n < cap { n } else { cap };
        if n != 0 {
            proof {
                kept(self.c, self.bytes@, buf@.addr as int, buf@.addr + n);
                first(self.c, self.bytes@, n as int);
            }
            // SAFETY: `n` is not more than the buffer has.
            unsafe { copy(p, buf, n, Tracked(from), Tracked(self.bytes.borrow_mut())) };
        }
        self.window(buf, at(buf, n));
        proof { assert(self@.unread =~= from.text(p@.addr as int, p@.addr + n)); }
        n
    }

    /// The unread bytes start where the buffer does.
    pub closed spec fn at_start(self) -> bool {
        self.c.rpos@.addr == self.c.buf@.addr && self.c.floor@.addr < self.c.rpos@.addr
    }

    /// Have nothing unread, at the start of the buffer.
    #[inline(always)]
    pub fn clear(&mut self)
        ensures
            final(self)@ == (Contents { reading: true, unread: Seq::empty(), spare: UNGET as int,
                writing: false, pending: Seq::empty(), room: 0, capacity: old(self)@.capacity }),
            final(self).at_start(),
    {
        self.window(self.c.buf, self.c.buf);
        proof { assert(self@.unread =~= Seq::<u8>::empty()); }
    }

    #[inline(always)]
    fn add_one(&mut self, b: u8)
        requires
            old(self).at_start(),
            old(self).c.rend@.addr < old(self).c.buf@.addr + old(self).c.size,
        ensures
            final(self).c == (Cursors { rend: final(self).c.rend, ..old(self).c }),
            final(self).c.rend@.addr == old(self).c.rend@.addr + 1,
            final(self)@ == (Contents { unread: old(self)@.unread.push(b), ..old(self)@ }),
        no_unwind
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let to = self.c.buf.with_addr(self.c.rend.addr());
        proof {
            // The byte in front is of the object of both pointers.
            let one = self.c.buf@.addr - 1;
            assert(self.bytes@.at.dom().contains(one));
            assert(there(self.c.buf, one)@ == there(self.c.rpos, one)@);
            kept(self.c, self.bytes@, to@.addr as int, to@.addr + 1);
            assert(self.bytes@.at.dom().contains(to@.addr as int));
        }
        store(to, b, Tracked(self.bytes.borrow_mut()));
        self.c = Cursors { rend: at(to, 1), ..self.c };
        proof {
            assert(self@.unread =~= old(self)@.unread.push(b));
            assert(self@.pending =~= old(self)@.pending);
        }
    }

    /// Add bytes after the unread ones, which start where the buffer does.
    /// False if they do not, or if there is no room.
    #[inline(always)]
    pub fn extend(&mut self, text: &[u8]) -> (r: bool)
        ensures
            !r ==> final(self)@ == old(self)@,
            r ==> final(self)@ == (Contents { unread: old(self)@.unread + text@, ..old(self)@ }),
            r == (old(self).at_start() && old(self)@.unread.len() + text@.len() <= old(self)@.capacity),
            final(self).at_start() == old(self).at_start(),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let n = text.len();
        let c = self.c;
        if c.rpos.addr() != c.buf.addr() || c.floor.addr() >= c.rpos.addr()
            || c.rend.addr() - c.rpos.addr() > c.size || n > c.size - (c.rend.addr() - c.rpos.addr()) {
            return false;
        }
        let ghost old = self@;
        let mut i = 0;
        while i < n
            invariant
                n == text@.len(), i <= n, self@.reading,
                self@ == (Contents { unread: old.unread + text@.take(i as int), ..old }),
                self.at_start(), self.c.rend@.addr + (n - i) <= self.c.buf@.addr + self.c.size,
            decreases n - i,
        {
            self.add_one(text[i]);
            i += 1;
            proof { assert(old.unread + text@.take(i as int) =~= (old.unread + text@.take(i - 1)).push(text@[i - 1])); }
        }
        proof { assert(text@.take(n as int) =~= text@); }
        true
    }

    /// The unread bytes.
    #[inline(always)]
    pub fn peek(&self) -> (r: &[u8])
        ensures r@ == self@.unread,
    {
        proof { use_type_invariant(self); }
        let n = self.c.rend.addr() - self.c.rpos.addr();
        // A window that is not in use is null, which no slice may be.
        let r: &[u8] = if n == 0 { &[] } else { lent(self.c.rpos, n, Tracked(self.bytes.borrow())) };
        proof { assert(r@ =~= self@.unread); }
        r
    }
}

}
