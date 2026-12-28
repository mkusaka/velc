//! What a mapped file has to keep before anything of it is used.
//!
//! musl believes a file. Here every number that leads to an address is checked
//! once: that the tables of the dynamic section lie in readable segments, that
//! their chains end and their names are strings, and that each relocation writes
//! into a writable segment and into none of these tables. Verus proves that the
//! checks read only bytes of readable segments, and that a file which passes them
//! keeps what `Image::describes` says. That an address belongs to the memory of
//! the file comes from `Memory` alone, which knows the headers of this file.
//!
//! What is asked after the relocations, for instance whether a constructor is code,
//! is answered from the segments that were found here, not from the headers again.
#![allow(clippy::manual_is_multiple_of)] // Verus does not know the method.
use super::machine::{COPY, DTPMOD, DTPREL, PC32, TLSDESC, TPREL};
#[cfg(verus_keep_ghost)]
use super::machine::{bare, meaning};
use super::mapping::{Mapped, PT_LOAD, Survey, file_size};
#[cfg(verus_keep_ghost)]
use super::memory::place;
use super::memory::{Row, cell, get};
use super::object::{Chain, Dso, dt, pointer};
use super::plan::{ceil, floor};
use super::records::{HEADER, Pairs, Phdr, Table, Tags, Words, search};
#[cfg(verus_keep_ghost)]
use super::records::{first, last};
#[cfg(verus_keep_ghost)]
use super::relr::{relr_names, relr_place};
use super::shelf::Shelf;
use super::state::{STATE, release};
use super::stores::{ABS64, GLOB_DAT, JUMP_SLOT, RELATIVE};
#[cfg(verus_keep_ghost)]
use super::stores::{Meaning, width};
#[cfg(verus_keep_ghost)]
use super::tables::{Image, buckets};
use super::tables::{Sym, Tables};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::IsExposed;
use vstd::raw_ptr::with_exposed_provenance;

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Memory;
#[cfg(not(verus_keep_ghost))]
use super::tables::Image;

verus! {

const PT_PHDR: u32 = 6;

/// The loaded segments of an object, in ascending order.
pub type Spans = Shelf<Span>;

pub const fn no_spans() -> Spans {
    Shelf::none()
}

pub open spec fn describes(s: Span, base: usize, p: Phdr) -> bool {
    &&& p.kind == PT_LOAD && s.lo == base.wrapping_add(p.vaddr) && s.lo > 0 && s.flags == p.flags
    &&& s.there == s.lo + extent(p) && s.end == s.lo + p.memsz
}

/// Every span is one of the segments, and none reaches into a later one.
pub open spec fn lists(all: Seq<Span>, base: usize, headers: Seq<Phdr>) -> bool {
    &&& forall|k: int| 0 <= k < all.len() ==> exists|i: int| 0 <= i < headers.len() && describes(#[trigger] all[k], base, #[trigger] headers[i])
    &&& ordered(all)
}

pub open spec fn ordered(all: Seq<Span>) -> bool {
    &&& forall|k: int| 0 <= k < all.len() ==> (#[trigger] all[k]).lo <= all[k].end
    &&& forall|k: int, l: int| 0 <= k < l < all.len() ==> (#[trigger] all[k]).end <= (#[trigger] all[l]).lo
}

/// Find the segments. False if they are not in ascending order, or without memory
/// for the list.
fn collect(base: usize, table: &Table, out: &mut Spans) -> (r: bool)
    ensures r ==> lists(final(out).list(), base, table.list()),
{
    let mut n: usize = 0;
    let mut i: usize = 0;
    while i < table.len()
        invariant n <= i <= table.list().len(),
        decreases table.list().len() - i,
    {
        if table.header(i).kind == PT_LOAD { n += 1; }
        i += 1;
    }
    // A span of zeros is one, and needs an alignment of eight.
    *out = unsafe { Shelf::fresh(n) };
    let mut least: usize = 1;
    i = 0;
    while i < table.len()
        invariant
            i <= table.list().len(), lists(out.list(), base, table.list()), least >= 1,
            forall|k: int| 0 <= k < out.list().len() ==> (#[trigger] out.list()[k]).end <= least,
        decreases table.list().len() - i,
    {
        let p = table.header(i);
        i += 1;
        if p.kind != PT_LOAD || p.memsz == 0 { continue; }
        let lo = base.wrapping_add(p.vaddr);
        if lo < least || p.memsz > usize::MAX - lo { return false; }
        let s = Span { lo, there: lo + extent_of(&p), end: lo + p.memsz, flags: p.flags };
        let ghost before = out.list();
        if !out.push(s) { return false; }
        least = s.end;
        proof {
            let all = out.list();
            assert(all == before.push(s));
            assert forall|k: int| 0 <= k < all.len() implies
                exists|j: int| 0 <= j < table.list().len() && describes(#[trigger] all[k], base, #[trigger] table.list()[j]) by {
                if k == before.len() { assert(describes(all[k], base, table.list()[i - 1])); } else { assert(all[k] == before[k]); }
            }
        }
    }
    true
}

/// The last span that starts at or before this address.
fn locate(spans: &Spans, at: usize) -> (r: Option<Span>)
    ensures
        r matches Some(s) ==> s.lo <= at && exists|k: int| 0 <= k < spans.list().len() && s == #[trigger] spans.list()[k],
        // If one has the address, it is this one.
        ordered(spans.list()) ==> forall|k: int| 0 <= k < spans.list().len() && (#[trigger] spans.list()[k]).lo <= at < spans.list()[k].end
            ==> r == Some(spans.list()[k]),
{
    let (mut lo, mut hi) = (0usize, spans.len());
    while lo < hi
        invariant
            lo <= hi <= spans.list().len(),
            lo > 0 ==> spans.list()[lo - 1].lo <= at,
            hi < spans.list().len() ==> at < spans.list()[hi as int].lo,
        decreases hi - lo,
    {
        let mid = lo + (hi - lo) / 2;
        let s = spans.item(mid)?;
        if s.lo <= at { lo = mid + 1; } else { hi = mid; }
    }
    proof {
        let all = spans.list();
        if ordered(all) {
            assert forall|k: int| 0 <= k < all.len() && (#[trigger] all[k]).lo <= at < all[k].end implies k == lo - 1 by {
                if k < lo - 1 { assert(all[k].end <= all[lo - 1].lo); }
                if k > lo { assert(all[lo as int].end <= all[k].lo); }
            }
        }
    }
    if lo == 0 { None } else { spans.item(lo - 1) }
}

/// Whether one segment with these flags has these bytes.
fn covers(spans: &Spans, at: usize, n: usize, flags: u32) -> (r: bool)
    ensures r ==> exists|k: int| 0 <= k < spans.list().len() && {
        let s = #[trigger] spans.list()[k];
        s.lo <= at && at + n <= s.there && s.flags & flags == flags
    },
{
    match locate(spans, at) {
        Some(s) => s.flags & flags == flags && at <= s.there && n <= s.there - at,
        None => false,
    }
}

/// An object in memory, and the segment that was used last.
#[allow(dead_code)] // The ghost fields.
pub struct Object<'a> {
    base: usize,
    spans: &'a Spans,
    /// All segments were made writable, because relocations change the code.
    opened: bool,
    lo: usize,
    hi: usize,
    write: bool,
    memory: Tracked<&'a Memory>,
}

impl<'a> Object<'a> {
    pub closed spec fn valid(self) -> bool {
        &&& self.lo <= self.hi && self.memory@.readable(self.lo as int, self.hi - self.lo)
        &&& self.write ==> self.memory@.writable(self.lo as int, self.hi - self.lo)
        &&& lists(self.spans.list(), self.base, self.memory@.headers())
        &&& self.memory@.base() == self.base && self.memory@.opened() == self.opened
    }

    pub closed spec fn memory(self) -> Memory {
        *self.memory@
    }

    pub closed spec fn base(self) -> usize {
        self.base
    }

    /// The same object, perhaps with another segment at hand.
    pub open spec fn follows(self, before: Self) -> bool {
        self.valid() && self.memory() == before.memory() && self.base() == before.base()
    }

    /// The object that this memory is of, with its segments.
    fn new(base: usize, spans: &'a Spans, opened: bool, Tracked(memory): Tracked<&'a Memory>) -> (r: Self)
        requires lists(spans.list(), base, memory.headers()), memory.base() == base, memory.opened() == opened,
        ensures r.valid(), r.base() == base, r.memory() == *memory,
    {
        Self { base, spans, opened, lo: 0, hi: 0, write: false, memory: Tracked(memory) }
    }

    /// Whether one readable segment has these bytes.
    fn has(&mut self, at: usize, n: usize) -> (r: bool)
        requires old(self).valid(),
        ensures
            final(self).follows(*old(self)),
            r ==> final(self).memory().readable(at as int, n as int) && at + n <= final(self).end(),
    {
        if at >= self.lo && at <= self.hi && n <= self.hi - at { return true; }
        self.search(at, n)
    }

    pub closed spec fn end(self) -> int {
        self.hi as int
    }

    fn search(&mut self, at: usize, n: usize) -> (r: bool)
        requires old(self).valid(),
        ensures
            final(self).follows(*old(self)),
            r ==> final(self).lo <= at && at + n <= final(self).hi,
    {
        let Some(s) = locate(self.spans, at) else { return false; };
        if s.flags & 4 == 0 || at > s.there || n > s.there - at { return false; }
        proof {
            let memory = *self.memory@;
            let k = choose|k: int| 0 <= k < self.spans.list().len() && s == #[trigger] self.spans.list()[k];
            assert(s == self.spans.list()[k]);
            let i = choose|i: int| 0 <= i < memory.headers().len() && describes(self.spans.list()[k], self.base, #[trigger] memory.headers()[i]);
            assert forall|p: int| s.lo <= p < s.there implies #[trigger] memory.reads(p) by { assert(memory.covers(i, p)); }
            if self.opened || s.flags & 2 != 0 {
                assert forall|p: int| s.lo <= p < s.there implies #[trigger] memory.writes(p) by { assert(memory.covers(i, p)); }
            }
        }
        self.lo = s.lo;
        self.hi = s.there;
        self.write = self.opened || s.flags & 2 != 0;
        true
    }

    /// Whether these bytes can be written.
    fn takes(&mut self, at: usize, n: usize) -> (r: bool)
        requires old(self).valid(),
        ensures
            final(self).follows(*old(self)),
            r ==> final(self).memory().writable(at as int, n as int),
    {
        self.has(at, n) && self.write && at >= self.lo && at <= self.hi && n <= self.hi - at
    }

    /// `n` cells at `p`, if a readable segment has them.
    fn cells<T: Word>(&mut self, p: *const T, n: usize) -> (r: Option<Tracked<&'a Row<T>>>)
        requires old(self).valid(),
        ensures
            final(self).follows(*old(self)),
            r matches Some(row) ==> row@.holds(p, n as int) && tied(final(self).memory(), *row@, p, n as int),
    {
        let bytes = n.checked_mul(size_of::<T>())?;
        let align = align_of::<T>();
        if align == 0 || p.addr() % align != 0 || !self.has(p.addr(), bytes) { return None; }
        let tracked memory: &'a Memory = *self.memory.borrow();
        let tracked row = memory.row(p, n as int);
        Some(Tracked(row))
    }
}

/// Types of which every pattern of bits is a value.
pub trait Word: Copy {}
impl Word for u8 {}
impl Word for i16 {}
impl Word for u32 {}
impl Word for u64 {}
impl Word for usize {}
impl Word for Sym {}

/// The memory of one object, whose headers are these.
#[cfg(verus_keep_ghost)]
#[verifier::external_body]
pub tracked struct Memory {}

#[cfg(verus_keep_ghost)]
impl Memory {
    /// What was added to the addresses of the file.
    pub uninterp spec fn base(self) -> usize;

    /// The program headers.
    pub uninterp spec fn headers(self) -> Seq<Phdr>;

    /// All segments can be written.
    pub uninterp spec fn opened(self) -> bool;

    /// What is at an address before the relocations.
    pub uninterp spec fn value<T>(self, address: int) -> T;

    /// Segment `i` can be read and has this byte.
    pub open spec fn covers(self, i: int, p: int) -> bool {
        let h = self.headers()[i];
        let lo = self.base().wrapping_add(h.vaddr);
        0 <= i < self.headers().len() && h.kind == PT_LOAD && h.flags & 4 != 0 && lo <= p < lo + extent(h)
    }

    /// The byte can be read. Only the linker writes to it before the object is
    /// used, and only where a relocation says so. Nothing is at address zero.
    pub open spec fn reads(self, p: int) -> bool {
        p > 0 && exists|i: int| #[trigger] self.covers(i, p)
    }

    /// The byte can be written as well.
    pub open spec fn writes(self, p: int) -> bool {
        p > 0 && exists|i: int| #[trigger] self.covers(i, p) && (self.opened() || self.headers()[i].flags & 2 != 0)
    }

    pub open spec fn readable(self, at: int, n: int) -> bool {
        0 <= n && at + n <= usize::MAX && forall|p: int| at <= p < at + n ==> #[trigger] self.reads(p)
    }

    pub open spec fn writable(self, at: int, n: int) -> bool {
        0 <= n && at + n <= usize::MAX && forall|p: int| at <= p < at + n ==> #[trigger] self.writes(p)
    }

    /// Bytes that can be read are cells of every type without invalid values.
    #[verifier::external_body]
    pub proof fn row<T: Word>(tracked &self, p: *const T, n: int) -> (tracked r: &Row<T>)
        requires
            0 <= n, self.readable(p@.addr as int, n * vstd::layout::size_of::<T>()),
            p@.addr as int % vstd::layout::align_of::<T>() as int == 0,
        ensures r.holds(p, n), tied(*self, *r, p, n),
    {
        unimplemented!()
    }
}

/// The first `n` cells of the row have the values that are at `p`.
pub open spec fn tied<T>(memory: Memory, row: Row<T>, p: *const T, n: int) -> bool {
    forall|i: int| 0 <= i < n ==> #[trigger] row.at(i) == memory.value::<T>(p@.addr + i * vstd::layout::size_of::<T>())
}

/// How many bytes of a segment are there. Behind the bytes of the file only a
/// writable segment has more.
pub open spec fn extent(p: Phdr) -> usize {
    if p.flags & 2 != 0 || p.memsz < p.filesz { p.memsz } else { p.filesz }
}

fn extent_of(p: &Phdr) -> (r: usize)
    ensures r == extent(*p),
{
    if p.flags & 2 != 0 || p.memsz < p.filesz { p.memsz } else { p.filesz }
}

/// How many bytes the file has to give.
pub open spec fn used(p: Phdr) -> int {
    if p.memsz < p.filesz { p.memsz as int } else { p.filesz as int }
}

/// The segments can be mapped from a file of `size` bytes, counted in whole pages,
/// so that each of their bytes is there: a page of the file goes where the header
/// has it, and no segment lies in a page of an earlier one. A writable segment without
/// bytes of the file starts in a page of it too, unless it starts with a page: the rest
/// of that page is cleared.
pub open spec fn arranged(h: Seq<Phdr>, size: int, page: int) -> bool {
    &&& page > 0
    &&& forall|i: int| 0 <= i < h.len() && (#[trigger] h[i]).kind == PT_LOAD ==> sits(h[i], size, page)
    &&& forall|i: int, j: int| 0 <= i < j < h.len() && (#[trigger] h[i]).kind == PT_LOAD && (#[trigger] h[j]).kind == PT_LOAD
        ==> precedes(h[i], h[j], page)
}

pub open spec fn sits(p: Phdr, size: int, page: int) -> bool {
    &&& p.vaddr + p.memsz <= usize::MAX
    &&& used(p) != 0 ==> p.vaddr as int % page == p.offset as int % page && p.offset + used(p) <= size
    &&& used(p) == 0 && p.memsz != 0 && p.flags & 2 != 0 && p.vaddr as int % page != 0 ==> p.offset < size
}

pub open spec fn precedes(a: Phdr, b: Phdr, page: int) -> bool {
    exists|m: int| #[trigger] (m % page) == 0 && a.vaddr + a.memsz <= m <= b.vaddr
}

/// Whether the loaded segments of a file of `size` bytes are `arranged`.
fn fits(table: &Table, size: usize, page: usize) -> (r: bool)
    ensures r ==> arranged(table.list(), size as int, page as int),
{
    if page == 0 { return false; }
    let mut end: usize = 0;
    let mut i: usize = 0;
    while i < table.len()
        invariant
            i <= table.list().len(), page > 0,
            forall|j: int| 0 <= j < i && (#[trigger] table.list()[j]).kind == PT_LOAD ==>
                sits(table.list()[j], size as int, page as int) && table.list()[j].vaddr + table.list()[j].memsz <= end,
            forall|j: int, k: int| 0 <= j < k < i && (#[trigger] table.list()[j]).kind == PT_LOAD
                && (#[trigger] table.list()[k]).kind == PT_LOAD ==> precedes(table.list()[j], table.list()[k], page as int),
        decreases table.list().len() - i,
    {
        let p = table.header(i);
        i += 1;
        if p.kind != PT_LOAD { continue; }
        let start = floor(p.vaddr, page);
        let Some(stop) = p.vaddr.checked_add(p.memsz) else { return false; };
        let Some(stop) = ceil(stop, page) else { return false; };
        if start < end { return false; }
        proof {
            assert forall|j: int| 0 <= j < i - 1 && (#[trigger] table.list()[j]).kind == PT_LOAD implies
                precedes(table.list()[j], p, page as int) by { assert(start as int % page as int == 0); }
        }
        end = stop;
        let used = if p.memsz < p.filesz { p.memsz } else { p.filesz };
        if used != 0 && (p.vaddr % page != p.offset % page || p.offset > size || used > size - p.offset) { return false; }
        if used == 0 && p.memsz != 0 && p.flags & 2 != 0 && p.vaddr % page != 0 && p.offset >= size { return false; }
    }
    true
}

/// The end of the readable segment that has the address `at` of the file.
fn segment_end(table: &Table, at: usize) -> Option<usize> {
    let mut i: usize = 0;
    while i < table.len()
        decreases table.list().len() - i,
    {
        let p = table.header(i);
        i += 1;
        if p.kind == PT_LOAD && p.flags & 4 != 0 && at >= p.vaddr && at - p.vaddr < extent_of(&p) {
            return p.vaddr.checked_add(extent_of(&p));
        }
    }
    None
}

/// Bytes that no relocation may change.
pub struct Guards {
    spans: [(usize, usize); 12],
    n: usize,
}

impl Guards {
    pub closed spec fn valid(self) -> bool {
        self.n <= 12
    }

    pub closed spec fn has(self, lo: int, hi: int) -> bool {
        exists|i: int| 0 <= i < self.n && #[trigger] self.spans[i].0 == lo && self.spans[i].1 == hi
    }

    /// None of these bytes is guarded.
    pub closed spec fn free(self, at: int, n: int) -> bool {
        forall|i: int| 0 <= i < self.n ==> at + n <= (#[trigger] self.spans[i]).0 || self.spans[i].1 <= at
    }

    fn new() -> (r: Self)
        ensures r.valid(),
    {
        Self { spans: [(0, 0); 12], n: 0 }
    }

    fn add(&mut self, lo: usize, hi: usize) -> (r: bool)
        requires old(self).valid(),
        ensures final(self).valid(), r ==> final(self).has(lo as int, hi as int),
            r ==> forall|a: int, b: int| old(self).has(a, b) ==> #[trigger] final(self).has(a, b),
    {
        if self.n >= 12 { return false; }
        self.spans[self.n] = (lo, hi);
        self.n += 1;
        proof {
            assert(self.spans[self.n - 1].0 == lo);
            assert forall|a: int, b: int| old(self).has(a, b) implies #[trigger] self.has(a, b) by {
                let i = choose|i: int| 0 <= i < old(self).n && #[trigger] old(self).spans[i].0 == a && old(self).spans[i].1 == b;
                assert(self.spans[i].0 == a);
            }
        }
        true
    }

    fn spares(&self, at: usize, n: usize) -> (r: bool)
        requires self.valid(), at + n <= usize::MAX,
        ensures r == self.free(at as int, n as int),
    {
        let mut i: usize = 0;
        while i < 12 && i < self.n
            invariant self.valid(), i <= self.n, at + n <= usize::MAX,
                forall|j: int| 0 <= j < i ==> at + n <= (#[trigger] self.spans[j]).0 || self.spans[j].1 <= at,
            decreases self.n - i,
        {
            let (lo, hi) = self.spans[i];
            if at + n > lo && hi > at {
                assert(!(at + n <= self.spans[i as int].0 || self.spans[i as int].1 <= at));
                return false;
            }
            i += 1;
        }
        true
    }
}

/// From symbol `i` the chain of a System V table with `n` buckets and `m`
/// symbols ends after at most `k` more.
pub open spec fn ends(row: Row<u32>, n: int, m: int, i: int, k: nat) -> bool
    decreases k,
{
    i == 0 || k > 0 && 0 < i < m && ends(row, n, m, row.at(2 + n + i) as int, (k - 1) as nat)
}

/// How many symbols follow.
pub open spec fn depth(row: Row<u32>, n: int, m: int, i: int, k: nat) -> nat
    decreases k,
{
    if i == 0 || k == 0 { 0 } else { 1 + depth(row, n, m, row.at(2 + n + i) as int, (k - 1) as nat) }
}

proof fn one_depth(row: Row<u32>, n: int, m: int, i: int, j: nat, k: nat)
    requires ends(row, n, m, i, j), ends(row, n, m, i, k),
    ensures depth(row, n, m, i, j) == depth(row, n, m, i, k),
    decreases j,
{
    if i != 0 { one_depth(row, n, m, row.at(2 + n + i) as int, (j - 1) as nat, (k - 1) as nat); }
}

pub open spec fn linked(row: Row<u32>, n: int, m: int, i: int) -> bool {
    i != 0 && exists|k: nat| ends(row, n, m, i, k)
}

pub open spec fn rank(row: Row<u32>, n: int, m: int, i: int) -> nat {
    depth(row, n, m, i, choose|k: nat| ends(row, n, m, i, k))
}

proof fn falls(row: Row<u32>, n: int, m: int, i: int)
    requires linked(row, n, m, i),
    ensures
        0 < i < m,
        ({
            let next = row.at(2 + n + i) as int;
            next == 0 || linked(row, n, m, next) && rank(row, n, m, next) < rank(row, n, m, i)
        }),
{
    let k = choose|k: nat| ends(row, n, m, i, k);
    let next = row.at(2 + n + i) as int;
    assert(ends(row, n, m, next, (k - 1) as nat));
    if next != 0 {
        let j = choose|j: nat| ends(row, n, m, next, j);
        one_depth(row, n, m, next, j, (k - 1) as nat);
    }
}

/// The bounds of a table and how many symbols it speaks of.
#[allow(dead_code)] // The ghost fields.
struct Hash {
    cells: usize,
    count: usize,
    row: Ghost<Row<u32>>,
}

/// The chain that starts at `start` ends, and has at most `left` symbols. What
/// is left of them.
fn chain(p: *const u32, start: usize, n: usize, m: usize, left: usize, Ghost(cells): Ghost<int>, Tracked(row): Tracked<&Row<u32>>)
    -> (r: Option<usize>)
    requires row.holds(p, cells), 2 + n + m <= cells, cells <= usize::MAX,
    ensures r is Some ==> start == 0 || linked(*row, n as int, m as int, start as int),
{
    let mut i = start;
    let mut left = left;
    let ghost mut done: nat = 0;
    while i != 0
        invariant
            row.holds(p, cells), 2 + n + m <= cells, cells <= usize::MAX,
            forall|k: nat| #[trigger] ends(*row, n as int, m as int, i as int, k) ==>
                ends(*row, n as int, m as int, start as int, k + done),
        decreases left,
    {
        if i >= m || left == 0 { return None; }
        left -= 1;
        let next = get(p, 2 + n + i, Ghost(cells), Tracked(row)) as usize;
        proof {
            let before = done;
            done = done + 1;
            assert forall|k: nat| #[trigger] ends(*row, n as int, m as int, next as int, k) implies
                ends(*row, n as int, m as int, start as int, k + done) by {
                assert(ends(*row, n as int, m as int, i as int, k + 1));
                assert(k + 1 + before == k + done);
            }
        }
        i = next;
    }
    proof { assert(ends(*row, n as int, m as int, 0, 0)); }
    Some(left)
}

/// The System V table at `p`.
fn sysv(o: &mut Object, p: *const u32) -> (r: Option<Hash>)
    requires old(o).valid(),
    ensures
        final(o).follows(*old(o)),
        r matches Some(h) ==> {
            let (row, n, m) = (h.row@, h.row@.at(0) as int, h.row@.at(1) as int);
            &&& row.holds(p, h.cells as int) && 2 + buckets(row.at(0)) <= h.cells && 2 + n + m <= h.cells
            &&& tied(final(o).memory(), row, p, h.cells as int)
            &&& m == h.count
            &&& forall|b: int| 2 <= b < 2 + buckets(row.at(0)) ==> #[trigger] row.at(b) == 0 || linked(row, n, m, row.at(b) as int)
        },
{
    let head = o.cells(p, 2)?;
    let n = get(p, 0, Ghost(2), head) as usize;
    let m = get(p, 1, Ghost(2), head) as usize;
    let all = if n == 0 { 1 } else { n };
    let cells = if n == 0 && m == 0 { 3 } else { 2 + n + m };
    let row = o.cells(p, cells)?;
    // The file could change between the two reads as far as the proof knows.
    if get(p, 0, Ghost(cells as int), row) as usize != n || get(p, 1, Ghost(cells as int), row) as usize != m { return None; }
    let mut left = m;
    let mut b: usize = 0;
    while b < all
        invariant
            o.follows(*old(o)), row@.holds(p, cells as int), tied(o.memory(), *row@, p, cells as int),
            n == row@.at(0), m == row@.at(1), all == buckets(row@.at(0)),
            2 + all <= cells, 2 + n + m <= cells, b <= all,
            forall|j: int| 2 <= j < 2 + b ==> #[trigger] row@.at(j) == 0
                || linked(*row@, n as int, m as int, row@.at(j) as int),
        decreases all - b,
    {
        let start = get(p, 2 + b, Ghost(cells as int), row) as usize;
        left = chain(p, start, n, m, left, Ghost(cells as int), row)?;
        b += 1;
    }
    Some(Hash { cells, count: m, row: Ghost(*row@) })
}

/// The GNU table at `p`. The chain that starts last ends where the table ends,
/// so all chains end.
fn gnu(o: &mut Object, p: *const u32) -> (r: Option<(Hash, Ghost<Row<u64>>)>)
    requires old(o).valid(),
    ensures
        final(o).follows(*old(o)),
        r matches Some((h, bloom)) ==> {
            let row = h.row@;
            let first = 4 + 2 * row.at(2);
            &&& tied(final(o).memory(), row, p, h.cells as int)
            &&& tied(final(o).memory(), bloom@, place(p, 4) as *const u64, row.at(2) as int)
            &&& row.holds(p, h.cells as int) && row.at(2) > 0 && bloom@.holds(place(p, 4) as *const u64, row.at(2) as int)
            &&& first + buckets(row.at(0)) <= h.cells
            &&& h.count <= 0x1_0000_0000
            &&& forall|b: int| first <= b < first + buckets(row.at(0)) ==> #[trigger] row.at(b) == 0 || {
                let at = first + row.at(0) + (h.count - 1) - row.at(1);
                row.at(1) <= row.at(b) < h.count && at < h.cells && row.at(at) & 1 != 0
            }
        },
{
    let cells = o.rest(p.addr())? / 4;
    let row = o.cells(p, cells)?;
    let ghost all = cells as int;
    if cells < 4 { return None; }
    let n = get(p, 0, Ghost(all), row) as usize;
    let first = get(p, 1, Ghost(all), row);
    let words = get(p, 2, Ghost(all), row) as usize;
    let table = 4 + 2 * words;
    if n == 0 || words == 0 || table + n > cells { return None; }
    let bloom = cell(p, 4, Ghost(all), row) as *const u64;
    let _filter = o.cells(bloom, words)?;
    let mut last: u32 = 0;
    let mut b: usize = 0;
    while b < n
        invariant
            o.follows(*old(o)), row@.holds(p, all), tied(o.memory(), *row@, p, all), all == cells, table + n <= cells, b <= n, n == row@.at(0), first == row@.at(1),
            last == 0 || first <= last,
            forall|j: int| table <= j < table + b ==> #[trigger] row@.at(j) == 0 || first <= row@.at(j) <= last,
        decreases n - b,
    {
        let start = get(p, table + b, Ghost(all), row);
        if start != 0 && start < first { return None; }
        if start > last { last = start; }
        b += 1;
    }
    let ghost most = last;
    if last == 0 {
        proof { fewer(*row@, p, all, table + n); }
        return Some((Hash { cells: table + n, count: 0, row: Ghost(*row@) }, Ghost(*_filter@)));
    }
    let hashes = table + n;
    loop
        invariant
            o.follows(*old(o)), row@.holds(p, all), tied(o.memory(), *row@, p, all), all == cells, first == row@.at(1), first <= most <= last, hashes <= 0x4_0000_0000,
        ensures hashes + (last - first) < cells && row@.at(hashes + (last - first)) & 1 != 0,
        decreases u32::MAX - last,
    {
        let at = hashes + (last - first) as usize;
        if at >= cells { return None; }
        if get(p, at, Ghost(all), row) & 1 != 0 { break; }
        if last == u32::MAX { return None; }
        last += 1;
    }
    let used = hashes + (last - first) as usize + 1;
    proof { fewer(*row@, p, all, used as int); }
    Some((Hash { cells: used, count: last as usize + 1, row: Ghost(*row@) }, Ghost(*_filter@)))
}

impl<'a> Object<'a> {
    /// How many bytes there are up to the end of the segment.
    fn rest(&mut self, at: usize) -> (r: Option<usize>)
        requires old(self).valid(),
        ensures final(self).follows(*old(self)),
    {
        if !self.has(at, 1) || at > self.hi { return None; }
        Some(self.hi - at)
    }
}

/// A loaded segment of an object.
#[derive(Clone, Copy)]
pub struct Span {
    pub lo: usize,
    /// The end of the bytes that are there.
    pub there: usize,
    /// The end that the header says.
    pub end: usize,
    pub flags: u32,
}

/// The numbers of a dynamic section that lead to addresses of the object.
#[derive(Clone, Copy)]
pub struct Section {
    pub at: usize,
    pub bytes: usize,
    pub tables: Tables,
    pub strings: usize,
    /// The stages use them one after the other. Address, bytes, and whether the entries have an addend.
    pub relocations: [(usize, usize, bool); 3],
    pub packed: (usize, usize),
    /// Address and bytes of the program headers in memory and of the path of the
    /// interpreter.
    pub headers: (usize, usize),
    pub path: (usize, usize),
}

/// The largest symbol that a table of relocations names.
fn largest(o: &mut Object, table: (usize, usize, bool)) -> (r: Option<usize>)
    requires old(o).valid(),
    ensures
        final(o).follows(*old(o)),
        r matches Some(m) ==> m <= u32::MAX,
{
    let (at, bytes, addends) = table;
    let p = exposed::<usize>(at);
    let row = o.cells(p, bytes / 8)?;
    let step = if addends { 3 } else { 2 };
    let n = bytes / 8 / step;
    let ghost cells = bytes as int / 8;
    let mut most: usize = 0;
    let mut k: usize = 0;
    while k < n
        invariant
            o.follows(*old(o)), row@.holds(p, cells), n * step <= cells <= usize::MAX, k <= n, step == if addends { 3int } else { 2 },
            most <= u32::MAX,
        decreases n - k,
    {
        assert(k * step + step <= n * step) by (nonlinear_arith) requires k < n, 0 < step;
        let info = get(p, k * step + 1, Ghost(cells), row);
        let index = info >> 32;
        assert(index <= u32::MAX) by (bit_vector) requires index == info >> 32;
        if index > most { most = index; }
        k += 1;
    }
    Some(most)
}

/// No relocation of the table names a symbol after `most`.
pub open spec fn names_up_to(row: Row<usize>, table: (usize, usize, bool), most: int) -> bool {
    let step = if table.2 { 3int } else { 2 };
    forall|j: int| 0 <= j < table.1 as int / 8 / step ==> #[trigger] row.at(j * step + 1) as u64 >> 32 <= most
}

/// Where a relocation of this type writes, all bytes may be written and none is
/// guarded. Nothing is read or written for an unknown type.
pub open spec fn admitted(memory: Memory, guards: Guards, base: usize, offset: usize, kind: u32, size: Option<usize>)
    -> bool
{
    let (at, n) = (base.wrapping_add(offset) as int, width(kind, size));
    ||| kind == 0
    ||| meaning(kind) is Unknown
    ||| memory.writable(at, n) && guards.free(at, n)
}

/// The size of the symbol that a relocation names.
pub open spec fn size_named(syms: Row<Sym>, index: usize) -> Option<usize> {
    if index == 0 { None } else { Some(syms.at(index as int).size) }
}

pub open spec fn all_admitted(memory: Memory, guards: Guards, base: usize, row: Row<usize>, table: (usize, usize, bool), syms: Row<Sym>)
    -> bool
{
    let step = if table.2 { 3int } else { 2 };
    forall|j: int| 0 <= j < table.1 as int / 8 / step ==> {
        let info = #[trigger] row.at(j * step + 1);
        admitted(memory, guards, base, row.at(j * step), info as u32, size_named(syms, info >> 32))
    }
}

/// What no linker writes, and what musl would jump into or lose: a local symbol
/// without a definition, a copy that is not at its own symbol, and an import with
/// an addend.
pub open spec fn apt(base: usize, offset: usize, kind: u32, addend: usize, index: usize, sym: Sym) -> bool {
    &&& index != 0 ==> sym.shndx != 0 || sym.info >> 4 != 0
    &&& index != 0 && sym.shndx != 0 && meaning(kind) is Copy ==> base.wrapping_add(sym.value) == base.wrapping_add(offset)
    &&& bare(kind) ==> addend == 0
}

pub open spec fn all_apt(base: usize, row: Row<usize>, table: (usize, usize, bool), syms: Row<Sym>) -> bool {
    let step = if table.2 { 3int } else { 2 };
    forall|j: int| 0 <= j < table.1 as int / 8 / step ==> {
        let info = #[trigger] row.at(j * step + 1);
        ||| info as u32 == 0
        ||| meaning(info as u32) is Unknown
        ||| apt(base, row.at(j * step), info as u32, if table.2 { row.at(j * step + 2) } else { 0 }, info >> 32, syms.at((info >> 32) as int))
    }
}

/// The words at the address of the table.
pub open spec fn words_at(memory: Memory, row: Row<usize>, at: usize, bytes: usize) -> bool {
    exists|p: *const usize| p@.addr == at && #[trigger] tied(memory, row, p, bytes as int / 8)
}

/// Each relocation of a table names one of the symbols and writes where it may.
pub open spec fn relocates(memory: Memory, guards: Guards, base: usize, table: (usize, usize, bool), syms: Row<Sym>, count: int) -> bool {
    &&& table.1 % (if table.2 { 24usize } else { 16 }) == 0
    &&& exists|row: Row<usize>| words_at(memory, row, table.0, table.1) && names_up_to(row, table, count - 1)
        && all_apt(base, row, table, syms)
        && #[trigger] all_admitted(memory, guards, base, row, table, syms)
}

/// How many bytes a relocation of this type names, or none for an unknown type.
fn width_of(kind: u32, size: Option<usize>) -> (r: Option<usize>)
    ensures r matches Some(n) ==> n == width(kind, size), r is None <==> meaning(kind) is Unknown,
{
    match kind {
        TLSDESC => Some(16),
        COPY => Some(size.unwrap_or(0)),
        ABS64 | GLOB_DAT | JUMP_SLOT | RELATIVE | DTPMOD | DTPREL | TPREL => Some(8),
        _ => match PC32 {
            Some(k) if k == kind => Some(4),
            _ => None,
        },
    }
}

/// Whether all relocations of a table write where they may. Each names one of
/// the `count` symbols.
fn targets(o: &mut Object, table: (usize, usize, bool), syms: *const Sym, count: usize, Tracked(symbols): Tracked<&Row<Sym>>,
    guards: &Guards) -> (r: bool)
    requires old(o).valid(), symbols.holds(syms, count as int), guards.valid(),
    ensures
        final(o).follows(*old(o)),
        r ==> relocates(final(o).memory(), *guards, final(o).base(), table, *symbols, count as int),
{
    let (at, bytes, addends) = table;
    if bytes % (if addends { 24 } else { 16 }) != 0 { return false; }
    let p = exposed::<usize>(at);
    let Some(row) = o.cells(p, bytes / 8) else { return false; };
    let step = if addends { 3 } else { 2 };
    let n = bytes / 8 / step;
    let base = o.base;
    let ghost cells = bytes as int / 8;
    let ghost memory = o.memory();
    proof { assert(p@.addr == at && tied(memory, *row@, p, bytes as int / 8)); assert(words_at(memory, *row@, at, bytes)); }
    let mut k: usize = 0;
    while k < n
        invariant
            o.valid(), o.memory() == memory, o.base() == base, memory == old(o).memory(), base == old(o).base(),
            words_at(memory, *row@, at, bytes), at == table.0, bytes == table.1,
            symbols.holds(syms, count as int), guards.valid(),
            row@.holds(p, cells), n * step <= cells <= usize::MAX, k <= n, step == if addends { 3int } else { 2 },
            forall|j: int| 0 <= j < k ==> (#[trigger] row@.at(j * step + 1)) as u64 >> 32 < count,
            forall|j: int| 0 <= j < k ==> {
                let info = #[trigger] row@.at(j * step + 1);
                admitted(memory, *guards, base, row@.at(j * step), info as u32, size_named(*symbols, info >> 32))
            },
            forall|j: int| 0 <= j < k ==> {
                let info = #[trigger] row@.at(j * step + 1);
                ||| info as u32 == 0
                ||| meaning(info as u32) is Unknown
                ||| apt(base, row@.at(j * step), info as u32, if addends { row@.at(j * step + 2) } else { 0 }, info >> 32,
                    symbols.at((info >> 32) as int))
            },
        decreases n - k,
    {
        assert(k * step + step <= n * step) by (nonlinear_arith) requires k < n, 0 < step;
        let offset = get(p, k * step, Ghost(cells), row);
        let info = get(p, k * step + 1, Ghost(cells), row);
        let more = if addends { get(p, k * step + 2, Ghost(cells), row) } else { 0 };
        k += 1;
        let (kind, index) = (info as u32, info >> 32);
        assert(index == info as u64 >> 32) by (bit_vector) requires index == info >> 32;
        if index >= count { return false; }
        if kind == 0 { continue; }
        let sym = get(syms, index, Ghost(count as int), Tracked(symbols));
        let size = if index == 0 { None } else { Some(sym.size) };
        let Some(room) = width_of(kind, size) else { continue; };
        let to = base.wrapping_add(offset);
        if !o.takes(to, room) || !guards.spares(to, room) { return false; }
        if index != 0 && sym.shndx == 0 && sym.bind() == 0 { return false; }
        if index != 0 && sym.shndx != 0 && kind == COPY && base.wrapping_add(sym.value) != to { return false; }
        if (kind == GLOB_DAT || kind == JUMP_SLOT) && more != 0 { return false; }
    }
    proof {
        assert(all_apt(o.base(), *row@, table, *symbols));
        assert(names_up_to(*row@, table, count - 1));
        assert(all_admitted(o.memory(), *guards, o.base(), *row@, table, *symbols));
    }
    true
}

/// Whether the packed relocations write only where they may. The places are
/// those of `relr.rs`.
fn packed(o: &mut Object, table: (usize, usize), guards: &Guards) -> (r: bool)
    requires old(o).valid(), guards.valid(),
    ensures
        final(o).follows(*old(o)),
        r ==> packs(final(o).memory(), *guards, final(o).base(), table),
{
    let (at, bytes) = table;
    let n = bytes / 8;
    let p = exposed::<usize>(at);
    let Some(row) = o.cells(p, n) else { return false; };
    let base = o.base;
    let ghost memory = o.memory();
    proof { assert(p@.addr == at && tied(memory, *row@, p, bytes as int / 8)); assert(words_at(memory, *row@, at, bytes)); }
    let mut place: usize = 0;
    let mut k: usize = 0;
    while k < n
        invariant
            o.valid(), o.memory() == memory, o.base() == base, memory == old(o).memory(), base == old(o).base(), guards.valid(),
            words_at(memory, *row@, at, bytes), at == table.0, bytes == table.1, n == bytes / 8,
            row@.holds(p, n as int), k <= n, place == relr_place(*row@, base, k as int),
            forall|j: int, b: usize, to: usize| 0 <= j < k && #[trigger] relr_names(*row@, base, j, b, to) ==>
                word_free(memory, *guards, to),
        decreases n - k,
    {
        let word = get(p, k, Ghost(n as int), row);
        if word & 1 == 0 {
            place = base.wrapping_add(word);
            if !o.takes(place, 8) || !guards.spares(place, 8) { return false; }
            place = place.wrapping_add(8);
        } else {
            let mut b: usize = 0;
            while b < 63
                invariant
                    o.valid(), o.memory() == memory, o.base() == base, guards.valid(), b <= 63,
                    memory == old(o).memory(), base == old(o).base(),
                    forall|c: usize| c < b && (word >> ((c + 1) as usize)) & 1 != 0 ==>
                        word_free(memory, *guards, #[trigger] place.wrapping_add((8 * c) as usize)),
                decreases 63 - b,
            {
                if (word >> (b + 1)) & 1 != 0 {
                    let to = place.wrapping_add(8 * b);
                    if !o.takes(to, 8) || !guards.spares(to, 8) { return false; }
                }
                b += 1;
            }
            place = place.wrapping_add(504);
        }
        k += 1;
    }
    proof { assert(all_packed(o.memory(), *guards, o.base(), *row@, table)); }
    true
}

pub open spec fn word_free(memory: Memory, guards: Guards, at: usize) -> bool {
    memory.writable(at as int, 8) && guards.free(at as int, 8)
}

/// The row has the words of this table, and each place that they name may be written.
pub open spec fn all_packed(memory: Memory, guards: Guards, base: usize, row: Row<usize>, table: (usize, usize)) -> bool {
    &&& words_at(memory, row, table.0, table.1)
    &&& forall|j: int, b: usize, to: usize| 0 <= j < table.1 as int / 8 && #[trigger] relr_names(row, base, j, b, to) ==>
        word_free(memory, guards, to)
}

/// The packed relocations write only where they may.
pub open spec fn packs(memory: Memory, guards: Guards, base: usize, table: (usize, usize)) -> bool {
    exists|row: Row<usize>| #[trigger] all_packed(memory, guards, base, row, table)
}

/// The rows of the image are the cells at the addresses of the tables.
pub open spec fn found(memory: Memory, image: Image, t: Tables) -> bool {
    &&& tied(memory, image.syms, t.syms, image.count) && tied(memory, image.strings, t.strings, image.bytes)
    &&& t.hash@.addr != 0 ==> tied(memory, image.hash, t.hash, image.cells)
    &&& t.ghash@.addr != 0 ==> tied(memory, image.ghash, t.ghash, image.gcells)
        && tied(memory, image.bloom, place(t.ghash, 4) as *const u64, image.ghash.at(2) as int)
    &&& t.versym@.addr != 0 ==> tied(memory, image.versym, t.versym, image.count)
}

/// What the tables of an object are after the checks.
#[allow(dead_code)] // The ghost fields.
pub struct Known<'a> {
    count: usize,
    hash: usize,
    ghash: usize,
    symbols: Tracked<&'a Row<Sym>>,
    image: Ghost<Image>,
}

/// The symbols, names, hash tables and versions. The relocations need more
/// symbols than `least`, unless it is zero.
fn tables<'a>(o: &mut Object<'a>, s: &Section, least: usize) -> (r: Option<Known<'a>>)
    requires old(o).valid(), least <= u32::MAX,
    ensures
        final(o).follows(*old(o)),
        r matches Some(k) ==> {
            &&& found(final(o).memory(), k.image@, s.tables)
            &&& k.image@.describes(s.tables) && k.image@.count == k.count && k.image@.syms == *k.symbols@
            &&& k.image@.bytes == s.strings && k.count > least
            &&& s.tables.hash@.addr != 0 ==> k.hash == 4 * k.image@.cells
            &&& s.tables.ghash@.addr != 0 ==> k.ghash == 4 * k.image@.gcells
        },
{
    let t = &s.tables;
    let mut count = least + 1;
    let ghost mut hash: Row<u32> = arbitrary();
    let ghost mut ghash: Row<u32> = arbitrary();
    let ghost mut bloom: Row<u64> = arbitrary();
    let (mut cells, mut gcells) = (0usize, 0usize);
    let ghost mut m = 0int;
    if t.hash.addr() != 0 {
        let h = sysv(o, t.hash)?;
        cells = h.cells;
        if h.count > count { count = h.count; }
        proof { hash = h.row@; m = h.count as int; }
    }
    let ghost mut end = 0int;
    if t.ghash.addr() != 0 {
        let (h, _filter) = gnu(o, t.ghash)?;
        gcells = h.cells;
        if h.count > count { count = h.count; }
        proof { ghash = h.row@; bloom = _filter@; end = h.count - 1; }
    }
    let symbols = o.cells(t.syms, count)?;
    let strings = o.cells(t.strings, s.strings)?;
    if s.strings == 0 || get(t.strings, s.strings - 1, Ghost(s.strings as int), strings) != 0 { return None; }
    let ghost mut versym: Row<i16> = arbitrary();
    if t.versym.addr() != 0 {
        let _row = o.cells(t.versym, count)?;
        proof { versym = *_row@; }
    }
    let mut i: usize = 0;
    while i < count
        invariant
            o.follows(*old(o)), symbols@.holds(t.syms, count as int), tied(o.memory(), *symbols@, t.syms, count as int), i <= count,
            forall|j: int| 0 <= j < i ==> (#[trigger] symbols@.at(j)).name < s.strings,
        decreases count - i,
    {
        if get(t.syms, i, Ghost(count as int), symbols).name as usize >= s.strings { return None; }
        i += 1;
    }
    let ghost image = Image {
        syms: *symbols@, strings: *strings@, hash, ghash, bloom, versym,
        count: count as int, bytes: s.strings as int, cells: cells as int, gcells: gcells as int,
        linked: |i: int| linked(hash, hash.at(0) as int, m, i),
        rank: |i: int| rank(hash, hash.at(0) as int, m, i),
        end: |i: int| end,
    };
    proof {
        if t.hash@.addr != 0 {
            assert forall|i: int| #[trigger] (image.linked)(i) implies 0 < i < image.hash.at(1) && {
                let next = image.hash.at(2 + image.hash.at(0) + i) as int;
                next == 0 || (image.linked)(next) && (image.rank)(next) < (image.rank)(i)
            } by {
                falls(hash, hash.at(0) as int, m, i);
            }
            assert(image.sysv(*t));
        }
        if t.ghash@.addr != 0 { assert(image.gnu(*t)); }
    }
    let (hash, ghash) = (cells.checked_mul(4)?, gcells.checked_mul(4)?);
    Some(Known { count, hash, ghash, symbols, image: Ghost(image) })
}

/// The dynamic section, if it ends where it can be read: how many pairs there are
/// before the tag of zero.
fn section<'a>(o: &mut Object<'a>, p: *const usize) -> (r: Option<(usize, Tracked<&'a Row<usize>>)>)
    requires old(o).valid(),
    ensures
        final(o).follows(*old(o)),
        r matches Some((n, row)) ==> {
            &&& 16 * n + 8 <= usize::MAX && row@.holds(p, 2 * n + 1) && row@.at(2 * n) == 0
            &&& tied(final(o).memory(), *row@, p, 2 * n + 1)
        },
{
    let cells = o.rest(p.addr())? / 8;
    let row = o.cells(p, cells)?;
    let mut i: usize = 0;
    while i < cells
        invariant
            o.follows(*old(o)), row@.holds(p, cells as int), tied(o.memory(), *row@, p, cells as int),
            i % 2 == 0, cells <= usize::MAX / 8,
        decreases cells - i,
    {
        if get(p, i, Ghost(cells as int), row) == 0 {
            proof {
                fewer(*row@, p, cells as int, i + 1);
                assert(2 * (i as int / 2) == i);
            }
            return Some((i / 2, row));
        }
        if cells - i < 2 { return None; }
        i += 2;
    }
    None
}

/// The first cells of a row are a row.
proof fn fewer<T>(row: Row<T>, p: *const T, n: int, k: int)
    requires row.holds(p, n), 0 <= k <= n,
    ensures row.holds(p, k),
{
    let w = vstd::layout::size_of::<T>() as int;
    assert(k * w <= n * w) by (nonlinear_arith) requires 0 <= k <= n, 0 <= w;
}

/// What the checks establish: the tables keep what the searches need, and every
/// relocation names a symbol and writes where nothing of all this is.
pub open spec fn sound(memory: Memory, base: usize, s: Section, image: Image, guards: Guards) -> bool {
    &&& image.describes(s.tables) && found(memory, image, s.tables)
    &&& guards.has(s.at as int, s.at + s.bytes)
    &&& guards.has(s.tables.syms@.addr as int, s.tables.syms@.addr + 24 * image.count)
    &&& guards.has(s.tables.strings@.addr as int, s.tables.strings@.addr + image.bytes)
    &&& s.tables.hash@.addr != 0 ==> guards.has(s.tables.hash@.addr as int, s.tables.hash@.addr + 4 * image.cells)
    &&& s.tables.ghash@.addr != 0 ==> guards.has(s.tables.ghash@.addr as int, s.tables.ghash@.addr + 4 * image.gcells)
    &&& s.tables.versym@.addr != 0 ==> guards.has(s.tables.versym@.addr as int, s.tables.versym@.addr + 2 * image.count)
    &&& forall|i: int| 0 <= i < 3 ==> {
        let table = #[trigger] s.relocations[i];
        &&& guards.has(table.0 as int, table.0 + table.1)
        &&& relocates(memory, guards, base, table, image.syms, image.count)
    }
    &&& guards.has(s.packed.0 as int, s.packed.0 + s.packed.1)
    &&& packs(memory, guards, base, s.packed)
    &&& guards.has(s.headers.0 as int, s.headers.0 + s.headers.1)
    &&& guards.has(s.path.0 as int, s.path.0 + s.path.1)
}

/// Guard a table that can be read.
fn guard(o: &mut Object, guards: &mut Guards, at: usize, n: usize) -> (r: bool)
    requires old(o).valid(), old(guards).valid(),
    ensures
        final(o).follows(*old(o)), final(guards).valid(),
        r ==> final(guards).has(at as int, at + n),
        r ==> forall|a: int, b: int| old(guards).has(a, b) ==> #[trigger] final(guards).has(a, b),
{
    o.has(at, n) && guards.add(at, at + n)
}

/// Whether the tables and the relocations of an object can be used.
fn object(o: &mut Object, s: &Section) -> (r: bool)
    requires old(o).valid(),
    ensures
        final(o).follows(*old(o)),
        r ==> exists|image: Image, guards: Guards| #[trigger] sound(final(o).memory(), final(o).base(), *s, image, guards),
{
    let t = &s.tables;
    let mut least: usize = 0;
    let mut i: usize = 0;
    while i < 3
        invariant o.follows(*old(o)), least <= u32::MAX,
        decreases 3 - i,
    {
        let Some(most) = largest(o, s.relocations[i]) else { return false; };
        if most > least { least = most; }
        i += 1;
    }
    let Some(known) = tables(o, s, least) else { return false; };
    let ghost image = known.image@;
    let mut guards = Guards::new();
    let Some(bytes) = known.count.checked_mul(24) else { return false; };
    if !guard(o, &mut guards, s.at, s.bytes) || !guard(o, &mut guards, t.syms.addr(), bytes)
        || !guard(o, &mut guards, t.strings.addr(), s.strings)
        || t.hash.addr() != 0 && !guard(o, &mut guards, t.hash.addr(), known.hash)
        || t.ghash.addr() != 0 && !guard(o, &mut guards, t.ghash.addr(), known.ghash)
        || t.versym.addr() != 0 && !guard(o, &mut guards, t.versym.addr(), known.count * 2)
        || !guard(o, &mut guards, s.relocations[0].0, s.relocations[0].1)
        || !guard(o, &mut guards, s.relocations[1].0, s.relocations[1].1)
        || !guard(o, &mut guards, s.relocations[2].0, s.relocations[2].1)
        || !guard(o, &mut guards, s.packed.0, s.packed.1)
        || !guard(o, &mut guards, s.headers.0, s.headers.1) || !guard(o, &mut guards, s.path.0, s.path.1)
    {
        return false;
    }
    let mut i: usize = 0;
    while i < 3
        invariant
            o.follows(*old(o)), guards.valid(),
            known.symbols@.holds(t.syms, known.count as int), image.syms == *known.symbols@, image.count == known.count,
            forall|j: int| 0 <= j < i ==> relocates(o.memory(), guards, o.base(), #[trigger] s.relocations[j], image.syms, image.count),
        decreases 3 - i,
    {
        if !targets(o, s.relocations[i], t.syms, known.count, known.symbols, &guards) { return false; }
        i += 1;
    }
    if !packed(o, s.packed, &guards) { return false; }
    proof {
        assert forall|i: int| 0 <= i < 3 implies guards.has((#[trigger] s.relocations[i]).0 as int, s.relocations[i].0 + s.relocations[i].1) by {
            assert(i == 0 || i == 1 || i == 2);
        }
        assert(sound(o.memory(), o.base(), *s, image, guards));
    }
    true
}

/// What a file says outside of its tables: the thread-local template, the range
/// that becomes read-only, the headers in memory and the path of the interpreter.
/// Those that it does not have are zero.
#[derive(Clone, Copy)]
pub struct Rest {
    pub template: usize,
    pub files: usize,
    pub size: usize,
    pub relro: usize,
    pub sealed: usize,
    pub headers: usize,
    pub interpreter: usize,
    /// The address range of the object.
    pub at: usize,
    pub len: usize,
}

/// The tags of the dynamic section that are read here.
mod tag {
    pub const NEEDED: usize = 1;
    pub const PLTRELSZ: usize = 2;
    pub const HASH: usize = 4;
    pub const STRTAB: usize = 5;
    pub const SYMTAB: usize = 6;
    pub const RELA: usize = 7;
    pub const RELASZ: usize = 8;
    pub const STRSZ: usize = 10;
    pub const RPATH: usize = 15;
    pub const REL: usize = 17;
    pub const RELSZ: usize = 18;
    pub const PLTREL: usize = 20;
    pub const JMPREL: usize = 23;
    pub const INIT_ARRAY: usize = 25;
    pub const FINI_ARRAY: usize = 26;
    pub const INIT_ARRAYSZ: usize = 27;
    pub const FINI_ARRAYSZ: usize = 28;
    pub const RUNPATH: usize = 29;
    pub const RELRSZ: usize = 35;
    pub const RELR: usize = 36;
    pub const GNU_HASH: usize = 0x6fff_fef5;
    pub const VERSYM: usize = 0x6fff_fff0;
}

type Values = Tags<37>;

/// The value of a tag, or zero.
pub open spec fn number(v: Option<usize>) -> usize {
    match v { Some(v) => v, None => 0 }
}

/// Where the value of a tag points to, or null.
pub open spec fn target(base: usize, v: Option<usize>) -> usize {
    match v { Some(v) => base.wrapping_add(v), None => 0 }
}

pub open spec fn part_of(base: usize, at: Option<usize>, size: Option<usize>, none: usize) -> (usize, usize) {
    (if number(size) == 0 { none } else { base.wrapping_add(number(at)) }, number(size))
}

/// The dynamic section at `at` has these `n` pairs and gives these numbers: of each
/// tag the last pair counts, and of the two with large numbers the first one.
pub open spec fn says(row: Row<usize>, n: int, base: usize, at: usize, s: Section) -> bool {
    let tag = |key: usize| last(row, 0, n, key);
    &&& s.at == at && s.bytes == 16 * n + 8 && row.at(2 * n) == 0
    &&& s.tables.syms@.addr == base.wrapping_add(number(tag(tag::SYMTAB)))
    &&& s.tables.strings@.addr == base.wrapping_add(number(tag(tag::STRTAB)))
    &&& s.strings == number(tag(tag::STRSZ))
    &&& s.tables.hash@.addr == target(base, tag(tag::HASH))
    &&& s.tables.ghash@.addr == target(base, first(row, 0, n, tag::GNU_HASH))
    &&& s.tables.versym@.addr == target(base, first(row, 0, n, tag::VERSYM))
    &&& s.relocations[0].2 == (number(tag(tag::PLTREL)) == tag::RELA) && !s.relocations[1].2 && s.relocations[2].2
    &&& (s.relocations[0].0, s.relocations[0].1) == part_of(base, tag(tag::JMPREL), tag(tag::PLTRELSZ), at)
    &&& (s.relocations[1].0, s.relocations[1].1) == part_of(base, tag(tag::REL), tag(tag::RELSZ), at)
    &&& (s.relocations[2].0, s.relocations[2].1) == part_of(base, tag(tag::RELA), tag(tag::RELASZ), at)
    &&& s.packed == part_of(base, tag(tag::RELR), tag(tag::RELRSZ), at)
}

/// What is known about an object that can be used: its dynamic section is the one
/// at `at` in this memory, and the tables that it gives are sound.
pub open spec fn known(memory: Memory, at: usize, own: usize, row: Row<usize>, n: int, s: Section, image: Image, guards: Guards) -> bool {
    &&& words_at(memory, row, at, (16 * n + 8) as usize) && says(row, n, memory.base(), at, s)
    &&& sound(memory, memory.base(), s, image, guards)
    // No relocation changes the headers in memory.
    &&& own != 0 && memory.headers().len() != 0 ==> s.headers.0 == own && s.headers.1 >= HEADER
}

pub open spec fn settled(memory: Memory, at: usize, own: usize) -> bool {
    exists|row: Row<usize>, n: int, s: Section, image: Image, guards: Guards| #[trigger] known(memory, at, own, row, n, s, image, guards)
}

/// Where a table is that a tag gives; one without bytes is at `none`.
fn part(base: usize, values: &Values, at: usize, size: usize, none: usize) -> (r: (usize, usize))
    ensures r == part_of(base, values.value(at), values.value(size), none),
{
    let bytes = values.get(size);
    (if bytes == 0 { none } else { base.wrapping_add(values.get(at)) }, bytes)
}

/// Whether each table of relocations comes with its size. musl takes a missing one
/// for zero, and a program without its relocations dies.
fn sized(v: &Values) -> bool {
    (!v.has(tag::JMPREL) || v.has(tag::PLTRELSZ)) && (!v.has(tag::REL) || v.has(tag::RELSZ))
        && (!v.has(tag::RELA) || v.has(tag::RELASZ))
}

/// Whether an object in memory can be used, and if so, whether the path of its
/// interpreter is a string, if it has one. Its headers have `own` bytes.
fn usable(o: &mut Object, dynv: usize, own: usize, x: &Rest) -> (r: Option<bool>)
    requires old(o).valid(), own != 0 <==> old(o).memory().headers().len() != 0, own != 0 ==> own >= HEADER,
    ensures final(o).follows(*old(o)), r is Some ==> settled(final(o).memory(), dynv, x.headers),
{
    let ghost memory = o.memory();
    let base = o.base;
    let start = exposed::<usize>(dynv);
    let (pairs, row) = section(o, start)?;
    let ghost n = pairs as int;
    let v = Values::read(Pairs::of(start, Ghost(n), row));
    if !sized(&v) { return None; }
    let ghash = search(Pairs::of(start, Ghost(n), row), tag::GNU_HASH);
    let versym = search(Pairs::of(start, Ghost(n), row), tag::VERSYM);
    let plt = part(base, &v, tag::JMPREL, tag::PLTRELSZ, dynv);
    let rel = part(base, &v, tag::REL, tag::RELSZ, dynv);
    let rela = part(base, &v, tag::RELA, tag::RELASZ, dynv);
    let named = if x.interpreter == 0 { None } else { path(o, x.interpreter) };
    let s = Section {
        at: dynv,
        bytes: 16 * pairs + 8,
        tables: Tables {
            syms: exposed(base.wrapping_add(v.get(tag::SYMTAB))),
            strings: exposed(base.wrapping_add(v.get(tag::STRTAB))),
            hash: exposed(if v.has(tag::HASH) { base.wrapping_add(v.get(tag::HASH)) } else { 0 }),
            ghash: exposed(match ghash { Some(at) => base.wrapping_add(at), None => 0 }),
            versym: exposed(match versym { Some(at) => base.wrapping_add(at), None => 0 }),
        },
        strings: v.get(tag::STRSZ),
        relocations: [(plt.0, plt.1, v.get(tag::PLTREL) == tag::RELA), (rel.0, rel.1, false), (rela.0, rela.1, true)],
        packed: part(base, &v, tag::RELR, tag::RELRSZ, dynv),
        headers: if x.headers == 0 || own == 0 { (dynv, 0) } else { (x.headers, own) },
        path: match named { Some(n) => (x.interpreter, n), None => (dynv, 0) },
    };
    if !object(o, &s) { return None; }
    proof {
        let (image, guards) = choose|image: Image, guards: Guards| #[trigger] sound(memory, base, s, image, guards);
        assert(sound(memory, base, s, image, guards));
        assert((16 * n + 8) as usize as int / 8 == 2 * n + 1);
        assert(tied(memory, *row@, start, 2 * n + 1));
        assert(words_at(memory, *row@, dynv, (16 * n + 8) as usize));
        assert(known(memory, dynv, x.headers, *row@, n, s, image, guards));
    }
    let mut names = Pairs::of(start, Ghost(n), row);
    while let Some((key, value)) = names.next()
        invariant o.follows(*old(o)),
        decreases names.left(),
    {
        if (key == tag::NEEDED || key == tag::RPATH || key == tag::RUNPATH) && value >= s.strings { return None; }
    }
    let first = part(base, &v, tag::INIT_ARRAY, tag::INIT_ARRAYSZ, dynv);
    let last = part(base, &v, tag::FINI_ARRAY, tag::FINI_ARRAYSZ, dynv);
    if first.0 % 8 != 0 || !o.has(first.0, first.1) || last.0 % 8 != 0 || !o.has(last.0, last.1) { return None; }
    // The template is copied into memory of `size` bytes.
    if x.files > x.size || x.files != 0 && !o.has(x.template, x.files) { return None; }
    if x.sealed != 0 {
        let from = x.relro.wrapping_sub(x.at);
        if from > x.len || x.sealed > x.len - from { return None; }
    }
    Some(x.interpreter == 0 || named.is_some())
}

/// Whether an object that was mapped from a file can be used, and whether the path
/// of its interpreter is a string.
///
/// # Safety
/// As for `memory`: it was mapped as `Mapped` says.
pub unsafe fn admits(table: &Table, size: usize, page: usize, m: &Mapped, s: &Survey, spans: &mut Spans) -> (r: Option<bool>)
    requires arranged(table.list(), size as int, page as int),
    ensures r is Some ==> lists(final(spans).list(), m.base, table.list()) && exists|memory: Memory| {
        &&& memory.base() == m.base && memory.headers() == table.list()
        &&& #[trigger] settled(memory, m.dynv, m.phdr)
    },
{
    let _ = (size, page);
    let (lo, hi) = s.relro;
    let x = Rest {
        template: m.base.wrapping_add(s.tls),
        files: if s.tls_size == 0 { 0 } else { s.tls_files },
        size: s.tls_size,
        relro: m.base.wrapping_add(lo),
        sealed: hi.wrapping_sub(lo),
        headers: m.phdr,
        interpreter: m.interpreter,
        at: m.at,
        len: m.len,
    };
    if !collect(m.base, table, spans) { return None; }
    let memory = unsafe { memory(m.base, table, m.opened, Ghost(size as int), Ghost(page as int)) };
    let mut o = Object::new(m.base, spans, m.opened, memory);
    usable(&mut o, m.dynv, table.span(), &x)
}

/// Whether an object that the kernel mapped can be used.
///
/// # Safety
/// As for `memory`: the kernel mapped it.
unsafe fn usable_program(table: &Table, base: usize, dynv: usize, page: usize, x: &Rest, spans: &mut Spans) -> (r: bool)
    ensures r ==> lists(final(spans).list(), base, table.list()) && exists|memory: Memory| {
        &&& memory.base() == base && memory.headers() == table.list()
        &&& #[trigger] settled(memory, dynv, x.headers)
    },
{
    // The kernel does not mind segments that cover each other. It has looked at
    // the size of the file.
    let size = isize::MAX as usize;
    if !fits(table, size, page) || !placed(table, base, x.headers) || !agrees(table) || !collect(base, table, spans) { return false; }
    let memory = unsafe { memory(base, table, false, Ghost(size as int), Ghost(page as int)) };
    let mut o = Object::new(base, spans, false, memory);
    matches!(usable(&mut o, dynv, table.span(), x), Some(true))
}

/// Whether the headers at `at` belong to a segment of an object at `base`. The
/// base is wrong if a program that can lie anywhere has no entry for them.
fn placed(table: &Table, base: usize, at: usize) -> bool {
    let mut i: usize = 0;
    while i < table.len()
        decreases table.list().len() - i,
    {
        let p = table.header(i);
        i += 1;
        let from = at.wrapping_sub(base.wrapping_add(p.vaddr));
        if p.kind == PT_LOAD && from < p.filesz && table.span() <= p.filesz - from { return true; }
    }
    false
}

/// Whether the entry for the headers themselves has the place that their
/// segment gives them. The base of a program comes from this entry.
fn agrees(table: &Table) -> bool {
    let mut i: usize = 0;
    while i < table.len()
        decreases table.list().len() - i,
    {
        let own = table.header(i);
        i += 1;
        if own.kind != PT_PHDR { continue; }
        i = 0;
        while i < table.len()
            decreases table.list().len() - i,
        {
            let p = table.header(i);
            i += 1;
            if p.kind == PT_LOAD && own.vaddr >= p.vaddr && own.vaddr - p.vaddr < p.filesz {
                return own.vaddr - p.vaddr == own.offset.wrapping_sub(p.offset);
            }
        }
        return false;
    }
    true
}

/// The size of a file in whole pages, if its segments can be mapped so that every
/// byte is there.
pub fn mappable(fd: i32, table: &Table, page: usize) -> (r: Option<usize>)
    ensures r matches Some(size) ==> arranged(table.list(), size as int, page as int),
{
    let size = ceil(file_size(fd)?, page)?;
    if fits(table, size, page) { Some(size) } else { None }
}

/// How many bytes from the lowest address on can be read where `at` is.
pub fn reach(table: &Table, at: usize, low: usize, len: usize) -> (r: Option<usize>)
    ensures r matches Some(n) ==> n <= len,
{
    let end = segment_end(table, at)?;
    if end < low { return None; }
    if end - low < len { Some(end - low) } else { Some(len) }
}

/// How many bytes the string there has, with the zero byte.
fn path(o: &mut Object, at: usize) -> (r: Option<usize>)
    requires old(o).valid(),
    ensures final(o).follows(*old(o)),
{
    let p = exposed::<u8>(at);
    let n = o.rest(at)?;
    let row = o.cells(p, n)?;
    let mut i: usize = 0;
    while i < n
        invariant o.follows(*old(o)), row@.holds(p, n as int),
        decreases n - i,
    {
        if get(p, i, Ghost(n as int), row) == 0 { return Some(i + 1); }
        i += 1;
    }
    None
}

/// The memory of an object.
///
/// # Safety
/// The kernel has mapped an object with these headers at `base`, from a file that has
/// `size` bytes, counted in whole pages, and all of it is writable if `opened`. The
/// precondition says how the headers have to be for that. Nobody else changes the
/// memory during the checks.
#[verifier::external_body]
unsafe fn memory<'a>(base: usize, table: &Table, opened: bool, size: Ghost<int>, page: Ghost<int>) -> (r: Tracked<&'a Memory>)
    requires arranged(table.list(), size@, page@),
    ensures r@.base() == base, r@.headers() == table.list(), r@.opened() == opened,
{
    let _ = (base, table, opened, size, page);
    Tracked::assume_new()
}

/// A pointer to memory of the object, which the linker got as a number.
#[inline(always)]
fn exposed<T>(at: usize) -> (p: *const T)
    ensures p@.addr == at,
{
    proof { broadcast use vstd::raw_ptr::group_raw_ptr_axioms; }
    with_exposed_provenance::<T>(at, Tracked(IsExposed::null()))
}

}

/// The headers in the memory of an object that the kernel mapped.
unsafe fn table(d: &Dso) -> Option<Table<'static>> {
    let (count, step) = (d.phnum, d.phentsize);
    if count == 0 || d.phdr.is_null() {
        return None;
    }
    let len = (count - 1) * step + HEADER;
    // SAFETY: the kernel says in AT_PHDR where they are. No relocation has been
    // made yet, and `usable` refuses one that changes them.
    let bytes = unsafe { core::slice::from_raw_parts(d.phdr.cast(), len) };
    Table::new(bytes, 0, count, step)
}

/// Find the segments of the interpreter or of the kernel's object, about which
/// nothing is checked.
pub(crate) unsafe fn record(d: &mut Dso) -> bool {
    // SAFETY: the kernel mapped it.
    match unsafe { table(d) } {
        Some(table) => collect(d.base, &table, &mut d.spans),
        None => false,
    }
}

/// Give the list of segments back.
pub(crate) unsafe fn forget(d: *mut Dso) {
    // SAFETY: the caller owns the object, and the list came from the allocator.
    unsafe { release((*d).spans.take()) }
}

/// Whether the program that the kernel mapped can be used. The path of its
/// interpreter is at `interpreter`.
pub(crate) unsafe fn program(d: &mut Dso, interpreter: usize) -> bool {
    let x = Rest {
        template: d.tls.image,
        files: if d.tls.size == 0 { 0 } else { d.tls.files },
        size: d.tls.size,
        relro: d.base.wrapping_add(d.relro.0),
        sealed: d.relro.1.wrapping_sub(d.relro.0),
        headers: d.phdr.addr(),
        interpreter,
        at: d.map.at(),
        len: d.map.len(),
    };
    // SAFETY: the kernel mapped it as its headers say.
    unsafe {
        let Some(table) = table(d) else {
            return false;
        };
        usable_program(&table, d.base, d.dynv.addr(), STATE.page, &x, &mut d.spans)
    }
}

/// Whether the program can start at this address.
pub(crate) unsafe fn enters(d: *const Dso, at: usize) -> bool {
    // SAFETY: the object is recorded.
    covers(unsafe { &(*d).spans }, at, 1, 1)
}

/// Whether a segment of the object has this address.
pub(crate) unsafe fn contains(d: *const Dso, at: usize) -> bool {
    // SAFETY: the object is recorded.
    locate(unsafe { &(*d).spans }, at).is_some_and(|s| at < s.end)
}

/// Whether these bytes of the object can be read.
pub(crate) unsafe fn copyable(d: *const Dso, at: usize, n: usize) -> bool {
    // SAFETY: the object is recorded.
    covers(unsafe { &(*d).spans }, at, n, 4)
}

/// Whether these bytes of the object can be read and written.
pub(crate) unsafe fn writable(d: *const Dso, at: usize, n: usize) -> bool {
    // SAFETY: the object is recorded.
    covers(unsafe { &(*d).spans }, at, n, 6)
}

/// Whether the constructors and destructors of a relocated object are functions
/// of some object.
pub(crate) unsafe fn callable(d: *mut Dso) -> bool {
    let function = |at: usize| {
        // SAFETY: the objects are recorded.
        Chain(unsafe { STATE.head }).any(|q| unsafe { enters(q, at) })
    };
    // SAFETY: the object is recorded, and `usable` has looked at its arrays.
    unsafe {
        let v = Dso::tags(d);
        let base = (*d).base;
        let array = |at, size| {
            let mut words = Words::new(pointer(base, v.get(at)), v.get(size));
            core::iter::from_fn(move || words.next()).all(function)
        };
        let one = |key| v.get(key) == 0 || function(base.wrapping_add(v.get(key)));
        one(dt::INIT)
            && one(dt::FINI)
            && array(dt::INIT_ARRAY, dt::INIT_ARRAYSZ)
            && array(dt::FINI_ARRAY, dt::FINI_ARRAYSZ)
    }
}
