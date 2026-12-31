//! `getdelim` and `fread`: from a stream to memory of the program.
#![allow(clippy::question_mark, clippy::type_complexity)] // as the verifier reads them
use super::buffer::{Buffer, Bytes, at, given, lent, store, wanted};
#[cfg(verus_keep_ghost)]
use super::buffer::{Contents, part, reachable, there};
use super::caller::{Cells, Room, cells_of, string};
#[cfg(verus_keep_ghost)]
use super::caller::{content, ends, holds, layouts, lendable, place, pointing, width};
#[cfg(target_arch = "aarch64")]
use super::caller::{head, tail};
use super::length;
use super::lines_math::{delimiter_span, fresh_equal, line_admits, line_growth, whole_lines};
use super::streams::{self, File};
#[cfg(verus_keep_ghost)]
use velc_base::words::own_errno;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::PointsTo;

#[cfg(not(verus_keep_ghost))]
pub(super) struct ByteCall;

verus! {

const EINVAL: i32 = 22;
const ENOMEM: i32 = 12;

/// The right to change the size of one block of the allocator, or to make one.
#[verifier::external_body]
tracked struct Block {}
impl Block {
    /// Where the block is, or null.
    uninterp spec fn at(self) -> *mut u8;
    /// As many of its bytes have a right, which goes away with the block.
    uninterp spec fn size(self) -> int;
}
/// The block of a line.
///
/// # Safety
/// `p` is null or a block of the allocator, which nobody else uses. The right is
/// made once for it. Nobody has or makes a right to a byte of it behind the first `room`.
#[verifier::external_body]
#[inline(always)]
unsafe fn block(p: *mut u8, Ghost(room): Ghost<int>) -> (r: Tracked<Block>)
    ensures r@.at() == p, r@.size() == room,
{
    let _ = p;
    Tracked::assume_new()
}
/// Element `i` of one block is that of the other.
spec fn same(now: Bytes, to: *mut u8, before: Bytes, from: *mut u8, i: int) -> bool {
    now.at[to@.addr + i].opt_value() == before.at[from@.addr + i].opt_value()
}
/// C `realloc`, for a block and the rights to all of its bytes that have one, the first
/// `room`. A failure gives null and keeps the old block. Otherwise the old one is gone
/// with these rights, and the new one has its contents.
#[verifier::external_body]
#[inline(always)]
fn resize(from: *mut u8, Ghost(room): Ghost<int>, size: usize, Tracked(block): Tracked<&mut Block>,
    Tracked(bytes): Tracked<&mut Bytes>) -> (r: *mut u8)
    requires
        old(block).at() == from, old(block).size() == room, old(bytes).holds(from, from@.addr as int, from@.addr + room),
        0 <= room <= size, 0 < size, from@.addr == 0 ==> room == 0,
    ensures
        r@.addr == 0 ==> *final(block) == *old(block) && *final(bytes) == *old(bytes),
        r@.addr != 0 ==> {
            &&& final(block).at() == r && final(block).size() == size && r@.addr + size <= usize::MAX
            &&& final(bytes).holds(r, r@.addr as int, r@.addr + size)
            &&& forall|i: int| 0 <= i < room ==> #[trigger] same(*final(bytes), r, *old(bytes), from, i)
        },
{
    // SAFETY: the block may be larger than `room`, but is not used any more.
    unsafe { streams::realloc(from.cast(), size) }.cast()
}

/// A line of `i` bytes in a block with `room`.
spec fn line_at(bytes: Bytes, p: *mut u8, i: int, room: int) -> bool {
    &&& p@.addr + room <= usize::MAX
    &&& bytes.holds(p, p@.addr as int, p@.addr + room)
    &&& bytes.filled(p@.addr as int, p@.addr + i)
}
/// None of its first `n` bytes is `d`.
pub(super) open spec fn without(bytes: Bytes, p: *mut u8, n: int, d: int) -> bool {
    forall|a: int| p@.addr <= a < p@.addr + n ==> (#[trigger] bytes.at[a]).value() != d
}
/// What was stored in a part was stored in more.
proof fn wider(old: Bytes, new: Bytes, from: int, to: int, end: int)
    requires new.stored(old, from, to), to <= end,
    ensures new.stored(old, from, end),
{}
/// Bytes from `i` to `j` were added, and those behind them may have changed.
proof fn longer(old: Bytes, new: Bytes, p: *mut u8, i: int, j: int, room: int)
    requires
        line_at(old, p, i, room), 0 <= i <= j <= room,
        new.stored(old, p@.addr + i, p@.addr + room), new.filled(p@.addr + i, p@.addr + j),
    ensures
        line_at(new, p, j, room),
        forall|n: int, d: int| n <= i && #[trigger] without(old, p, n, d) ==> without(new, p, n, d),
{
    let low = p@.addr as int;
    assert forall|a: int| low <= a < low + room implies
        #[trigger] new.at.dom().contains(a) && new.at[a].ptr() == there(p, a) by {
        assert(old.at.dom().contains(a));
    }
    assert forall|a: int| low <= a < low + i implies (#[trigger] new.at[a]) == old.at[a] by {
        assert(old.at.dom().contains(a));
        assert(new.at.dom().contains(a));
    }
    assert forall|a: int| low <= a < low + j implies (#[trigger] new.at[a]).is_init() by {
        if a < low + i { assert(old.at[a].is_init()); }
    }
}
/// The line is at another place.
proof fn moved(old: Bytes, new: Bytes, from: *mut u8, to: *mut u8, i: int, room: int, size: int)
    requires
        line_at(old, from, i, room), 0 <= i <= room <= size, to@.addr + size <= usize::MAX,
        new.holds(to, to@.addr as int, to@.addr + size),
        forall|k: int| 0 <= k < room ==> #[trigger] same(new, to, old, from, k),
    ensures line_at(new, to, i, size), forall|d: int| #[trigger] without(old, from, i, d) ==> without(new, to, i, d),
{
    assert forall|a: int| to@.addr <= a < to@.addr + i implies
        (#[trigger] new.at[a]).opt_value() == old.at[a - to@.addr + from@.addr].opt_value() by {
        assert(same(new, to, old, from, a - to@.addr));
        assert(old.at.dom().contains(a - to@.addr + from@.addr));
    }
}

/// Makes room for `wanted` bytes, or at least for `min`. Null and the line as it was if
/// there is no memory.
#[inline(always)]
fn enlarge(p: *mut u8, Ghost(i): Ghost<int>, Ghost(room): Ghost<int>, min: usize, wanted: usize,
    Tracked(owner): Tracked<&mut Block>, Tracked(bytes): Tracked<&mut Bytes>) -> (r: (*mut u8, usize))
    requires
        old(owner).at() == p, old(owner).size() == room, line_at(*old(bytes), p, i, room), 0 <= i <= room <= min <= wanted, 0 < min,
        p@.addr == 0 ==> room == 0,
    ensures
        r.0@.addr == 0 ==> *final(owner) == *old(owner) && *final(bytes) == *old(bytes),
        r.0@.addr != 0 ==> {
            &&& r.1 == min || r.1 == wanted
            &&& final(owner).at() == r.0 && final(owner).size() == r.1 && line_at(*final(bytes), r.0, i, r.1 as int)
            &&& forall|d: int| #[trigger] without(*old(bytes), p, i, d) ==> without(*final(bytes), r.0, i, d)
        },
{
    let mut size = wanted;
    let mut grown = resize(p, Ghost(room), size, Tracked(owner), Tracked(bytes));
    if grown.addr() == 0 {
        size = min;
        grown = resize(p, Ghost(room), size, Tracked(owner), Tracked(bytes));
    }
    proof { if grown@.addr != 0 { moved(*old(bytes), *bytes, p, grown, i, room, size as int); } }
    (grown, size)
}

/// Moves at most `n` unread bytes to `to`.
#[inline(always)]
fn take(f: &mut Stream<'_>, to: *mut u8, n: usize, Tracked(bytes): Tracked<Bytes>) -> (r: (usize, Tracked<Bytes>))
    requires bytes.holds(to, to@.addr as int, to@.addr + n),
    ensures
        r.0 <= n, r.1@.stored(bytes, to@.addr as int, to@.addr + r.0),
        r.1@.filled(to@.addr as int, to@.addr + r.0),
{
    // SAFETY: the right to the bytes.
    unsafe { f.buffer().take(to, n, Tracked(bytes)) }
}
/// Borrow just the bytes through the first zero. As for strlen, an aligned
/// vector may extend beyond them in the same page (I16), not the view.
proof fn scan_view(p: *const u8, n: int, tracked cells: &Cells<u8>) -> (view: Seq<u8>)
    requires holds(*cells, p as *mut u8, n + 1), ends(*cells, n),
    ensures length::scan_right(cells.map, p, view), length::covers(view, usize::MAX),
        view.len() == n + 1, forall|i: int| 0 <= i <= n ==> (#[trigger] view[i] == 0 <==> i == n),
{
    layouts();
    let view = content(*cells, n + 1);
    assert((n + 1) * width::<u8>() == n + 1) by (nonlinear_arith) requires width::<u8>() == 1;
    assert forall|i: int| 0 <= i < view.len() implies cells.map.dom().contains(i) &&
        cells.map[i].ptr() == place(p as *mut u8, i) && cells.map[i].is_init() &&
        cells.map[i].value() == #[trigger] view[i] by {
        assert(cells.map.dom().contains(i));
    }
    assert(view[n] == 0);
    view
}

#[inline(always)]
fn string_length(p: *const u8, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&Cells<u8>>) -> (r: usize)
    requires holds(*cells, p as *mut u8, n + 1), ends(*cells, n), n < isize::MAX,
    ensures r == n,
{
    let ghost view = scan_view(p, n, cells);
    // SAFETY: the same map and non-wrapping string as the caller supplied.
    let r = unsafe { length::length::<4, false>(p, usize::MAX, Tracked(&cells.map), Ghost(view)) };
    assert(view[r as int] == 0);
    r
}

/// Observations at the start and end of one byte operation, after admission.
#[cfg(verus_keep_ghost)]
pub(super) ghost struct ByteStep {
    pub before: Contents,
    pub after: Contents,
    // A read from the unread window or a write into a stream already in write mode.
    pub fast_path: bool,
    pub external: bool,
}

/// A verified caller could supply the right to its thread's errno cell as a proof premise.
/// Ordinary C callers cannot supply it. The only constructor here leaves it absent.
#[cfg(verus_keep_ghost)]
pub(super) tracked struct ByteCall {
    tracked errno: Option<PointsTo<i32>>,
    ghost step: Option<ByteStep>,
}

impl ByteCall {
    pub(super) closed spec fn legal(self) -> bool {
        self.errno matches Some(p) ==> p.is_init() && own_errno(p.ptr())
    }

    pub(super) closed spec fn snapshots(self, before: Contents, after: Contents) -> bool {
        self.step matches Some(step) && step.before == before && step.after == after
    }

    pub(super) closed spec fn same_slot(self, before: Self) -> bool {
        self.errno.is_some() == before.errno.is_some()
            && (self.errno matches Some(p) ==> p.ptr() == before.errno->0.ptr())
    }

    pub(super) closed spec fn read_step(self, before: Self, r: i32) -> bool {
        &&& -1 <= r <= 255
        &&& self.legal() && self.same_slot(before)
        &&& self.step matches Some(step) && {
            &&& step.fast_path == (step.before.unread.len() > 0)
            &&& step.external == !step.fast_path
            &&& step.fast_path ==> {
                &&& r == step.before.unread[0] as i32
                &&& step.after == (Contents {
                    unread: step.before.unread.skip(1), spare: step.before.spare + 1, ..step.before })
                &&& self.errno == before.errno
            }
        }
    }

    pub(super) closed spec fn write_step(self, before: Self, c: u8, r: i32) -> bool {
        &&& r == c as i32 || r == -1
        &&& self.legal() && self.same_slot(before)
        &&& self.step matches Some(step) && {
            &&& !step.external ==> self.errno == before.errno
            &&& step.fast_path ==> {
                &&& !step.external && r == c as i32
                &&& step.after == (Contents {
                    pending: step.before.pending.push(c), room: step.before.room - 1, ..step.before })
            }
        }
    }

    pub(super) proof fn unobserved() -> (tracked r: Self)
        ensures r.legal(),
    {
        Self { errno: None, step: None }
    }
}

/// A stream that nobody else uses, so that its buffer stays as this call leaves it.
#[verifier::external_body]
pub(super) struct Stream<'a>(&'a File);
impl Stream<'_> {
    /// What is in the buffer.
    pub(super) uninterp spec fn view(self) -> Contents;

    /// # Safety
    /// The caller has the stream: this thread has its lock, or the C caller promised that
    /// no other uses it. Only this makes a `Stream`, and nothing else gets at the `File`
    /// in verified code.
    #[verifier::external_body]
    #[inline(always)]
    pub(super) unsafe fn new(f: &File) -> Stream<'_> { Stream(f) }

    #[verifier::external_body]
    #[inline(always)]
    pub(super) fn buffer(&mut self) -> (r: &mut Buffer)
        ensures r@ == old(self)@, final(self)@ == final(r)@,
        opens_invariants none
        no_unwind
    {
        // SAFETY: the promise of `new`, and nothing here leads to the buffer meanwhile.
        unsafe { self.0.buffer() }
    }

    /// A byte from the file when nothing is unread, or a negative number and whether that is the
    /// end of the file. A window that was just filled has room for bytes to be put back.
    #[verifier::external_body]
    #[inline(always)]
    pub(super) fn underflow(&mut self, Tracked(call): Tracked<&mut ByteCall>) -> (r: (i32, bool))
        requires old(self)@.unread.len() == 0, old(call).legal(),
        ensures
            -1 <= r.0 <= 255, r.0 >= 0 ==> final(self)@.reading && final(self)@.spare >= 1,
            final(call).legal(), final(call).same_slot(*old(call)),
    { streams::underflow_and_eof(self.0) }

    /// The next byte, or a negative number and whether that is the end of the file.
    #[inline(always)]
    pub(super) fn next(&mut self) -> (r: (i32, bool))
        ensures
            -1 <= r.0 <= 255,
            r.0 >= 0 ==> final(self)@.reading && final(self)@.spare >= 1,
            old(self)@.unread.len() > 0 ==> {
                &&& r == (old(self)@.unread[0] as i32, false)
                &&& final(self)@ == (Contents {
                    unread: old(self)@.unread.skip(1), spare: old(self)@.spare + 1, ..old(self)@ })
            },
    {
        let tracked mut call = ByteCall::unobserved();
        self.next_with(Tracked(&mut call))
    }

    #[inline(always)]
    pub(super) fn next_with(&mut self, Tracked(call): Tracked<&mut ByteCall>) -> (r: (i32, bool))
        requires old(call).legal(),
        ensures
            -1 <= r.0 <= 255,
            final(call).read_step(*old(call), r.0),
            final(call).snapshots(old(self)@, final(self)@),
            old(self)@.unread.len() > 0 ==> !r.1,
            r.0 >= 0 ==> final(self)@.reading && final(self)@.spare >= 1,
    {
        let ghost before = self@;
        let (r, _fast_path) = match self.buffer().next() {
            Some(c) => ((c as i32, false), true),
            None => (self.underflow(Tracked(call)), false),
        };
        proof { call.step = Some(ByteStep { before, after: self@, fast_path: _fast_path, external: !_fast_path }); }
        r
    }

    /// Puts a byte back. The status stays, as in the reference.
    #[inline(always)]
    pub(super) fn unread(&mut self, c: u8)
        requires old(self)@.reading, old(self)@.spare >= 1,
        ensures final(self)@ == (Contents {
            unread: seq![c] + old(self)@.unread, spare: old(self)@.spare - 1, ..old(self)@ }),
    {
        let text = [c];
        self.buffer().push_back(&text);
        proof { assert(text@ =~= seq![c]); }
    }

    /// Commit the previous scan window. Include the byte delivered separately
    /// by underflow in the next window, even for an unbuffered stream.
    #[inline(always)]
    pub(super) fn scan_refill(&mut self, used: usize)
        ensures used < old(self)@.unread.len() ==>
            final(self)@.unread == old(self)@.unread.skip(used as int),
    {
        self.buffer().skip(used);
        if self.buffer().unread() == 0 {
            let tracked mut call = ByteCall::unobserved();
            let (c, _) = self.underflow(Tracked(&mut call));
            if c >= 0 { self.unread(c as u8); }
        }
    }

    /// Starts to write. False if the stream does not write.
    #[verifier::external_body]
    #[inline(always)]
    fn start(&mut self) -> bool
        opens_invariants none
        no_unwind
    { streams::to_write(self.0) }

    /// The same Cell load as for line buffering. No range or stability is
    /// assumed: starting or sending output may change the setting.
    #[verifier::external_body]
    #[inline(always)]
    fn line_byte(&self) -> i32
        opens_invariants none
        no_unwind
    { self.0.line_byte() }

    #[inline(always)]
    fn by_lines(&self) -> bool
        opens_invariants none
        no_unwind
    { self.line_byte() >= 0 }

    /// Sends the pending bytes and then these. Tells how many of these were taken.
    #[verifier::external_body]
    #[inline(always)]
    fn send(&mut self, p: *const u8, n: usize, Tracked(bytes): Tracked<&Bytes>, Tracked(call): Tracked<&mut ByteCall>) -> usize
        requires bytes.holds(p as *mut u8, p@.addr as int, p@.addr + n), bytes.filled(p@.addr as int, p@.addr + n), old(call).legal(),
        ensures final(call).legal(), final(call).same_slot(*old(call)),
        opens_invariants none
        no_unwind
    { self.0.write(p, n) }

    /// Writes `n` bytes. Tells how many of them were taken.
    #[inline(always)]
    pub(super) fn output(&mut self, p: *const u8, n: usize, Tracked(bytes): Tracked<&Bytes>) -> usize
        requires
            reachable(p as *mut u8, 0, n as int), bytes.holds(p as *mut u8, p@.addr as int, p@.addr + n),
            bytes.filled(p@.addr as int, p@.addr + n),
        opens_invariants none
        no_unwind
    {
        // Without a buffer, as before the first write, there is no room.
        // SAFETY: the right to the bytes.
        if n != 0 && !self.by_lines() && unsafe { self.buffer().append(p, n, Tracked(bytes)) } {
            return n;
        }
        self.output_any(p, n, Tracked(bytes))
    }
    #[inline(never)]
    fn output_any(&mut self, p: *const u8, n: usize, Tracked(bytes): Tracked<&Bytes>) -> usize
        requires
            reachable(p as *mut u8, 0, n as int), bytes.holds(p as *mut u8, p@.addr as int, p@.addr + n),
            bytes.filled(p@.addr as int, p@.addr + n),
        opens_invariants none
        no_unwind
    {
        if !self.buffer().writing() && !self.start() {
            return 0;
        }
        let tracked mut call = ByteCall::unobserved();
        if n > self.buffer().room() {
            return self.send(p, n, Tracked(bytes), Tracked(&mut call));
        }
        let mut lines = 0;
        if n != 0 && self.by_lines() {
            lines = whole_lines(lent(p, n, Tracked(bytes)));
            if lines != 0 {
                let sent = self.send(p, lines, Tracked(bytes), Tracked(&mut call));
                if sent < lines {
                    return sent;
                }
            }
        }
        let rest = at(p as *mut u8, lines) as *const u8;
        let left = n - lines;
        // SAFETY: the right to the bytes.
        if unsafe { self.buffer().append(rest, left, Tracked(bytes)) } {
            n
        } else {
            // setvbuf may have replaced the buffer by a smaller one.
            lines.wrapping_add(self.send(rest, left, Tracked(bytes), Tracked(&mut call)))
        }
    }
    /// The fast path of putc. A line boundary or a full buffer leaves the
    /// byte for overflow, with nothing appended yet.
    #[inline(always)]
    pub(super) fn put_buffered(&mut self, c: u8, line_byte: i32) -> (r: bool)
        ensures
            r == (old(self)@.room > 0 && c as i32 != line_byte),
            !r ==> final(self)@ == old(self)@,
            r ==> final(self)@ == (Contents {
                pending: old(self)@.pending.push(c), room: old(self)@.room - 1, ..old(self)@ }),
    {
        self.buffer().room() != 0 && c as i32 != line_byte && self.buffer().put(c)
    }

    /// A callback can report any count, including more than it was asked for.
    #[inline(always)]
    fn byte_result(c: u8, taken: usize) -> (r: i32)
        ensures r == if taken == 1 { c as int } else { -1int },
    {
        if taken == 1 { c as i32 } else { -1 }
    }

    /// Recheck the line byte after entering write mode.
    #[inline(always)]
    pub(super) fn send_byte(&mut self, c: u8, Tracked(call): Tracked<&mut ByteCall>) -> (r: i32)
        requires old(call).legal(),
        ensures r == c as i32 || r == -1, final(call).write_step(*old(call), c, r),
    {
        let ghost before = self@;
        let (r, _external) = if !self.buffer().writing() && !self.start() {
            (-1, false)
        } else if c as i32 != self.line_byte() && self.buffer().put(c) {
            (c as i32, false)
        } else {
            let one = [c];
            let (p, Tracked(cells)) = cells_of(&one);
            proof {
                layouts();
                assert(holds(*cells, p as *mut u8, 1));
            }
            // SAFETY: the local byte stays live and separate from the buffer during send.
            (Self::byte_result(c, self.send(p, 1, unsafe { given(p, 1) }, Tracked(call))), true)
        };
        proof { call.step = Some(ByteStep {
            before, after: self@, fast_path: false, external: _external,
        }); }
        r
    }

    #[inline(always)]
    pub(super) fn put_byte(self, c: u8) -> (r: i32)
        ensures r == c as i32 || r == -1,
    {
        let tracked mut call = ByteCall::unobserved();
        self.put_with(c, Tracked(&mut call))
    }

    #[inline(always)]
    pub(super) fn put_with(mut self, c: u8, Tracked(call): Tracked<&mut ByteCall>) -> (r: i32)
        requires old(call).legal(),
        ensures r == c as i32 || r == -1, final(call).write_step(*old(call), c, r),
    {
        let ghost before = self@;
        let line = self.line_byte();
        if self.put_buffered(c, line) {
            proof { call.step = Some(ByteStep {
                before, after: self@, fast_path: true, external: false,
            }); }
            c as i32
        } else {
            streams::overflow(self, c, Tracked(call))
        }
    }

    /// An empty buffer needs no call. Otherwise the backend signals failure
    /// by leaving write mode, not by the count of new bytes (there are none).
    #[inline(always)]
    pub(super) fn flush_pending(&mut self) -> (r: bool)
        ensures
            old(self)@.pending.len() == 0 ==> r && final(self)@ == old(self)@,
            old(self)@.pending.len() > 0 ==> r == final(self)@.writing,
    {
        if self.buffer().pending() == 0 { return true; }
        let p = core::ptr::null();
        // SAFETY: no bytes from the caller.
        let tracked mut call = ByteCall::unobserved();
        self.send(p, 0, unsafe { given(p, 0) }, Tracked(&mut call));
        self.buffer().writing()
    }

    /// # Safety
    /// The caller gives a string through its first zero, disjoint from the buffer.
    #[inline(always)]
    pub(super) unsafe fn put_string(&mut self, p: *const u8) -> (r: i32)
        requires pointing(p as *mut u8),
        ensures r == 0 || r == -1,
    {
        let (end, cells) = unsafe { string(p) };
        let n = string_length(p, end, cells);
        proof {
            layouts();
            assert((end@ + 1) * width::<u8>() == end@ + 1) by (nonlinear_arith)
                requires width::<u8>() == 1;
        }
        // SAFETY: exactly the bytes before the zero.
        if self.output(p, n, unsafe { given(p, n) }) == n { 0 } else { -1 }
    }

    /// # Safety
    /// As for put_string. Both operations use the same exclusive stream borrow.
    #[inline(always)]
    pub(super) unsafe fn put_line(mut self, p: *const u8) -> (r: i32)
        requires pointing(p as *mut u8),
        ensures r == 0 || r == -1,
    {
        if unsafe { self.put_string(p) } < 0 || self.put_byte(b'\n') < 0 { -1 } else { 0 }
    }

    /// Writes a slice. Tells how many bytes were taken.
    #[inline(always)]
    pub(super) fn text(&mut self, s: &[u8]) -> usize
        opens_invariants none
        no_unwind
    {
        let (p, Tracked(cells)) = cells_of(s);
        proof {
            layouts();
            assert(s.len() * width::<u8>() == s.len()) by (nonlinear_arith) requires width::<u8>() == 1;
        }
        // SAFETY: the bytes of the slice. No slice leads to the buffer that changes here.
        let Tracked(bytes) = unsafe { given(p, s.len()) };
        self.output(p, s.len(), Tracked(bytes))
    }

    /// Leaves an error in the stream and in errno.
    #[verifier::external_body]
    fn refuse(&mut self, e: i32) -> (r: isize)
        ensures r == -1,
    { streams::refuse(self.0, e) }
}

/// The block of the line and what is in it.
spec fn ready(owner: Block, bytes: Bytes, p: *mut u8, i: int, room: int) -> bool {
    &&& owner.at() == p && owner.size() == room && (p@.addr == 0 ==> room == 0)
    &&& line_at(bytes, p, i, room) && 0 <= i && (i < room || i == 0) && room <= isize::MAX
}
/// None of the first `n` bytes is the delimiter. One that is a negative `char` may be
/// missed, as in the reference.
pub(super) open spec fn before_end(bytes: Bytes, p: *mut u8, n: int, delim: i32) -> bool {
    0 <= delim < 128 ==> without(bytes, p, n, delim as int)
}
/// Compare a complete group at once so the compiler can use one vector load.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn match_group(bytes: &[u8], i: usize, d: u8) -> (found: bool)
    requires i + 16 <= bytes.len(),
    ensures !found ==> forall |j: int| i <= j < i + 16 ==> #[trigger] bytes[j] != d,
{
    let group = head(tail(bytes, i), 16);
    let found = (group[0] == d) | (group[1] == d) | (group[2] == d) | (group[3] == d)
        | (group[4] == d) | (group[5] == d) | (group[6] == d) | (group[7] == d)
        | (group[8] == d) | (group[9] == d) | (group[10] == d) | (group[11] == d)
        | (group[12] == d) | (group[13] == d) | (group[14] == d) | (group[15] == d);
    assert forall |j: int| !found && i <= j < i + 16 implies #[trigger] bytes[j] != d by {
        assert(bytes[j] == group[j - i]);
    }
    found
}

/// Share the long scan between the two readers; the first group is already clear.
#[cfg(target_arch = "aarch64")]
#[inline(never)]
fn long_line_span(bytes: &[u8], d: u8) -> (r: (usize, bool))
    requires 48 <= bytes.len(), forall |j: int| 0 <= j < 16 ==> #[trigger] bytes[j] != d,
    ensures r.0 <= bytes.len(),
        r.1 ==> 0 < r.0 && bytes[r.0 - 1] == d,
        !r.1 ==> r.0 == bytes.len(),
        forall |j: int| 0 <= j < (if r.1 { r.0 - 1 } else { r.0 as int }) ==> #[trigger] bytes[j] != d,
{
    let len = bytes.len();
    let mut i = 16;
    if len <= isize::MAX as usize {
        let last = len - 16;
        while i <= last
            invariant i <= len, last + 16 == len, len == bytes.len(), len <= isize::MAX,
                forall |j: int| 0 <= j < i ==> #[trigger] bytes[j] != d,
            decreases len - i,
        {
            if match_group(bytes, i, d) { break; }
            i += 16;
        }
    }
    let rest = tail(bytes, i);
    let (n, found) = delimiter_span(rest, d);
    proof {
        if found { assert(rest[n - 1] == bytes[i + n - 1]); }
        assert forall |j: int| 0 <= j < i + n - (if found { 1int } else { 0 }) implies
            #[trigger] bytes[j] != d by {
            if j >= i { assert(bytes[j] == rest[j - i]); }
        }
    }
    (i + n, found)
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn short_line_span(bytes: &[u8], d: u8) -> (r: (usize, bool))
    requires 8 < bytes.len() < 16,
    ensures r.0 <= bytes.len(),
        r.1 ==> 0 < r.0 && bytes[r.0 - 1] == d,
        !r.1 ==> r.0 == bytes.len(),
        forall |j: int| 0 <= j < (if r.1 { r.0 - 1 } else { r.0 as int }) ==> #[trigger] bytes[j] != d,
{
    let first = head(bytes, 8);
    let (n, found) = delimiter_span(first, d);
    if found {
        proof {
            assert(first[n - 1] == bytes[n - 1]);
            assert forall |j: int| 0 <= j < n - 1 implies #[trigger] bytes[j] != d by {
                assert(bytes[j] == first[j]);
            }
        }
        return (n, true);
    }
    // The first word is clear, so overlap it instead of scanning a byte tail.
    let start = bytes.len() - 8;
    let last = head(tail(bytes, start), 8);
    let (n, found) = delimiter_span(last, d);
    proof {
        if found { assert(last[n - 1] == bytes[start + n - 1]); }
        assert forall |j: int| 0 <= j < start + n - (if found { 1int } else { 0 }) implies
            #[trigger] bytes[j] != d by {
            if j < start { assert(bytes[j] == first[j]); }
            else { assert(bytes[j] == last[j - start]); }
        }
    }
    (start + n, found)
}

#[inline(always)]
pub(super) fn line_span(bytes: &[u8], d: u8) -> (r: (usize, bool))
    ensures r.0 <= bytes.len(),
        r.1 ==> 0 < r.0 && bytes[r.0 - 1] == d,
        !r.1 ==> r.0 == bytes.len(),
        forall |j: int| 0 <= j < (if r.1 { r.0 - 1 } else { r.0 as int }) ==> #[trigger] bytes[j] != d,
{
    #[cfg(not(target_arch = "aarch64"))]
    let r = delimiter_span(bytes, d);
    #[cfg(target_arch = "aarch64")]
    let r = {
        let len = bytes.len();
        if 8 < len && len < 16 { return short_line_span(bytes, d); }
        let first = head(bytes, if len < 48 { len } else { 16 });
        let (n, found) = delimiter_span(first, d);
        if found || n == len {
            proof {
                if found { assert(first[n - 1] == bytes[n - 1]); }
                assert forall |j: int| 0 <= j < n - (if found { 1int } else { 0 }) implies
                    #[trigger] bytes[j] != d by { assert(bytes[j] == first[j]); }
            }
            (n, found)
        } else {
            proof {
                assert forall |j: int| 0 <= j < 16 implies #[trigger] bytes[j] != d by {
                    assert(bytes[j] == first[j]);
                }
            }
            long_line_span(bytes, d)
        }
    };
    r
}

/// Adds the bytes of the buffer, through the delimiter. None if there is no memory for
/// them; then the buffer lost what there was room for.
///
/// # Safety
/// As for `read_delimited`.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
unsafe fn add_buffered(line: *mut *mut u8, cap: *mut usize, p: *mut u8, room: usize, i: usize, delim: i32,
    f: &mut Stream<'_>, Tracked(owner): Tracked<&mut Block>, Tracked(bytes): Tracked<Bytes>)
    -> (r: (Option<(*mut u8, usize, usize, bool)>, Tracked<Bytes>))
    requires
        ready(*old(owner), bytes, p, i as int, room as int), before_end(bytes, p, i as int, delim),
        lendable(line, 1), lendable(cap, 1),
    ensures r.0 matches Some((q, size, n, found)) ==> {
        &&& ready(*final(owner), r.1@, q, i + n, size as int) && i + n < size && (found ==> n > 0)
        &&& before_end(r.1@, q, i + n - (if found { 1int } else { 0 }), delim)
    },
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let (mut p, mut room) = (p, room);
    let tracked mut bytes = bytes;
    let buffer = f.buffer();
    let window = buffer.peek();
    let ghost all = window@;
    let (k, found) = line_span(window, delim as u8);
    let (min, wanted) = if cfg!(target_arch = "aarch64") && k < room - i {
        (0, 0)
    } else {
        match line_growth(i, k, room, found) { Some(x) => x, None => return (None, Tracked(bytes)) }
    };
    if min != 0 {
        let (grown, size) = enlarge(p, Ghost(i as int), Ghost(room as int), min, wanted,
            Tracked(owner), Tracked(&mut bytes));
        if grown.addr() == 0 {
            // As much as fits leaves the buffer.
            let to = p.with_addr(p.addr() + i);
            proof { part(bytes, p, p@.addr as int, p@.addr + room, p@.addr + i, room - i); }
            // SAFETY: the right to these bytes.
            let (_, now) = unsafe { buffer.take(to, room - i, Tracked(bytes)) };
            return (None, now);
        }
        p = grown;
        room = size;
        // SAFETY: the variables of the caller.
        let mut to = unsafe { Room::new(line, 1) };
        to.set(0, p);
        let mut to = unsafe { Room::new(cap, 1) };
        to.set(0, room);
    }
    let ghost before = bytes;
    proof { part(bytes, p, p@.addr as int, p@.addr + room, p@.addr + i, k as int); }
    // SAFETY: the right to these bytes.
    let (n, Tracked(now)) = unsafe { buffer.take(at(p, i), k, Tracked(bytes)) };
    proof {
        let low = p@.addr + i;
        wider(before, now, low, low + n, p@.addr + room);
        longer(before, now, p, i as int, i + n, room as int);
        assert forall|a: int| low <= a < low + n implies (#[trigger] now.at[a]).value() == all[a - low] by {
            assert(now.text(low, low + n)[a - low] == all.take(n as int)[a - low]);
        }
        let end = i + n - (if found { 1int } else { 0 });
        if 0 <= delim < 128 {
            assert(without(now, p, i as int, delim as int));
            assert forall|a: int| p@.addr <= a < p@.addr + end implies (#[trigger] now.at[a]).value() != delim by {
                if a >= low { assert(all[a - low] != delim as u8); }
            }
        }
    }
    (Some((p, room, n, found)), Tracked(now))
}
/// Stores the byte behind `i` others.
#[inline(always)]
fn add_byte(p: *mut u8, Ghost(room): Ghost<int>, i: usize, c: u8, Tracked(bytes): Tracked<&mut Bytes>)
    requires line_at(*old(bytes), p, i as int, room), i < room,
    ensures
        line_at(*final(bytes), p, i + 1, room), final(bytes).at[p@.addr + i].value() == c,
        forall|n: int, d: int| n <= i && #[trigger] without(*old(bytes), p, n, d) ==> without(*final(bytes), p, n, d),
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let ghost before = *bytes;
    proof { part(*bytes, p, p@.addr as int, p@.addr + room, p@.addr + i, 1); }
    store(at(p, i), c, Tracked(bytes));
    proof {
        wider(before, *bytes, p@.addr + i, p@.addr + i + 1, p@.addr + room);
        longer(before, *bytes, p, i as int, i + 1, room);
    }
}

/// Reads through the first `delim` and puts a zero behind it. `line` gets the block
/// of the line and `cap` its size whenever they change. Returns the number of bytes in
/// front of the zero, or -1.
///
/// # Safety
/// `p` is null, or a block of at least `room` bytes that nobody else uses. `line` and
/// `cap` are two variables.
#[inline(always)]
pub(super) unsafe fn read_delimited(line: *mut *mut u8, cap: *mut usize, p: *mut u8, room: usize, delim: i32, f: Stream<'_>)
    -> (r: (isize, Ghost<*mut u8>, Tracked<Bytes>))
    requires p@.addr == 0 ==> room == 0, room <= isize::MAX, lendable(p, room as int),
        lendable(line, 1), lendable(cap, 1),
    ensures r.0 == -1 || {
        let (n, at, bytes) = (r.0, r.1@, r.2@);
        &&& 0 < n < isize::MAX && bytes.filled(at@.addr as int, at@.addr + n + 1)
        &&& bytes.at[at@.addr + n].value() == 0 && before_end(bytes, at, n - 1, delim)
    },
{
    let (mut p, mut room) = (p, room);
    let mut f = f;
    proof { layouts(); }
    let Tracked(mut owner) = unsafe { block(p, Ghost(room as int)) };
    let Tracked(mut bytes) = unsafe { wanted(p, room) };
    let mut i = 0;
    let mut again = false;
    loop
        invariant_except_break before_end(bytes, p, i as int, delim),
        invariant ready(owner, bytes, p, i as int, room as int), lendable(line, 1), lendable(cap, 1),
        ensures 0 < i < room, before_end(bytes, p, i - 1, delim),
        decreases isize::MAX - i, if again { 0int } else { 1int },
    {
        let (step, Tracked(now)) = unsafe {
            add_buffered(line, cap, p, room, i, delim, &mut f, Tracked(&mut owner), Tracked(bytes))
        };
        proof { bytes = now; }
        let (q, size, n, found) = match step { Some(x) => x, None => return (f.refuse(ENOMEM), Ghost(p), Tracked(bytes)) };
        p = q;
        room = size;
        i += n;
        if found { break; }
        if again && n == 0 { return (f.refuse(EINVAL), Ghost(p), Tracked(bytes)); }
        let (c, eof) = f.next();
        if c < 0 {
            if i == 0 || !eof { return (-1, Ghost(p), Tracked(bytes)); }
            break;
        }
        if !line_admits(i, room) {
            // The next round makes room for it.
            f.unread(c as u8);
            again = true;
        } else {
            add_byte(p, Ghost(room as int), i, c as u8, Tracked(&mut bytes));
            proof { assert(before_end(bytes, p, i as int, delim)); }
            i += 1;
            again = false;
            if fresh_equal(c as u8, delim) { break; }
        }
    }
    add_byte(p, Ghost(room as int), i, 0, Tracked(&mut bytes));
    (i as isize, Ghost(p), Tracked(bytes))
}

/// Starts reading. False if the stream cannot give more bytes.
#[verifier::external_body]
#[inline(always)]
fn to_read(f: &mut Stream<'_>) -> bool { streams::to_read(f.0) }
/// The read function of the stream: some of `n` bytes, which it stores at `to`, or
/// none.
#[verifier::external_body]
#[inline(always)]
fn pull(f: &mut Stream<'_>, to: *mut u8, n: usize, Tracked(bytes): Tracked<&mut Bytes>) -> (r: usize)
    requires old(bytes).holds(to, to@.addr as int, to@.addr + n), 0 < n,
    ensures
        r <= n, final(bytes).stored(*old(bytes), to@.addr as int, to@.addr + n),
        final(bytes).filled(to@.addr as int, to@.addr + r),
{
    f.0.pull(to, n)
}
/// Reads `n` bytes, or as many as there are. The first ones have a value then.
///
/// # Safety
/// There are `n` bytes at `dst` that nobody else uses.
#[inline(always)]
pub(super) unsafe fn read_block(dst: *mut u8, n: usize, mut f: Stream<'_>) -> (r: (usize, Tracked<Bytes>))
    requires lendable(dst, n as int),
    ensures r.0 <= n, r.1@.filled(dst@.addr as int, dst@.addr + r.0),
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    proof { layouts(); }
    let bytes = unsafe { wanted(dst, n) };
    let ghost first = bytes@;
    let (mut used, Tracked(mut bytes)) = take(&mut f, dst, n, bytes);
    proof { if n > 0 { wider(first, bytes, dst@.addr as int, dst@.addr + used, dst@.addr + n); longer(first, bytes, dst, 0, used as int, n as int); } }
    while used < n
        invariant used <= n, n > 0 ==> line_at(bytes, dst, used as int, n as int),
        decreases n - used,
    {
        if !to_read(&mut f) { break; }
        let ghost before = bytes;
        proof { part(bytes, dst, dst@.addr as int, dst@.addr + n, dst@.addr + used, n - used); }
        let got = pull(&mut f, at(dst, used), n - used, Tracked(&mut bytes));
        proof { longer(before, bytes, dst, used as int, used + got, n as int); }
        if got == 0 { break; }
        used += got;
    }
    (used, Tracked(bytes))
}
}
impl<'a> Stream<'a> {
    /// For the trusted bodies of other files. Verified code cannot call it.
    #[inline(always)]
    pub(super) fn file(&self) -> &'a File {
        self.0
    }
}
