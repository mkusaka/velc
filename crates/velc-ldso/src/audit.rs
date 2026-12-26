//! What a mapped file has to keep before anything of it is used.
//!
//! musl believes a file. Here every number that leads to an address is checked
//! once: that the tables of the dynamic section lie in readable segments, that
//! their chains end and their names are strings, and that each relocation writes
//! into a writable segment and into none of these tables. Verus proves that the
//! checks read only bytes of readable segments, and that a file which passes them
//! keeps what `Image::describes` says. That an address belongs to the memory of
//! the file comes from `Memory` alone.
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
use super::records::{HEADER, Headers, Pairs, Phdr, Tags, Words, search};
#[cfg(verus_keep_ghost)]
use super::relr::{relr_names, relr_place};
use super::state::STATE;
use super::stores::{ABS64, GLOB_DAT, JUMP_SLOT, RELATIVE};
#[cfg(verus_keep_ghost)]
use super::stores::{Meaning, width};
#[cfg(verus_keep_ghost)]
use super::tables::{Image, buckets};
use super::tables::{Sym, Tables};
use core::ptr;
use vstd::prelude::*;

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Memory;
#[cfg(not(verus_keep_ghost))]
use super::tables::Image;

verus! {

const PT_PHDR: u32 = 6;

/// An object in memory, and the segment that was used last.
#[allow(dead_code)] // The ghost fields.
pub struct Object<'a> {
    base: usize,
    table: Table<'a>,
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

    /// # Safety
    /// An object is mapped at `base` as the table says, each byte of its
    /// segments that a file has to give is in the file, and nobody else changes
    /// them during the checks. All of it is writable if `opened`.
    unsafe fn new(base: usize, table: Table<'a>, opened: bool) -> (r: Self)
        ensures r.valid(), r.base() == base,
    {
        let memory = unsafe { memory() };
        Self { base, table, opened, lo: 0, hi: 0, write: false, memory }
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
        let Some(mut headers) = self.table.headers() else { return false; };
        while let Some(p) = headers.next()
            invariant self.follows(*old(self)),
            decreases headers.rest(),
        {
            if p.kind != PT_LOAD || p.flags & 4 == 0 { continue; }
            let lo = self.base.wrapping_add(p.vaddr);
            let Some(hi) = lo.checked_add(extent_of(&p)) else { continue; };
            if at >= lo && at <= hi && n <= hi - at {
                unsafe { segment(self.base, &p, self.opened, lo, hi, Tracked(*self.memory.borrow())) };
                self.lo = lo;
                self.hi = hi;
                self.write = self.opened || p.flags & 2 != 0;
                return true;
            }
        }
        false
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
            r matches Some(row) ==> row@.holds(p, n as int),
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

/// The segments of one object in memory.
#[cfg(verus_keep_ghost)]
#[verifier::external_body]
pub tracked struct Memory {}

#[cfg(verus_keep_ghost)]
impl Memory {
    /// The byte can be read. Only the linker writes to it before the object is
    /// used, and only where a relocation says so.
    pub uninterp spec fn reads(self, p: int) -> bool;

    /// The byte can be written as well.
    pub uninterp spec fn writes(self, p: int) -> bool;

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
        ensures r.holds(p, n),
    {
        unimplemented!()
    }
}

/// How many bytes of a segment are there. Behind the bytes of the file only a
/// writable segment has more.
pub open spec fn extent(p: Phdr) -> usize {
    if p.flags & 2 != 0 || p.memsz < p.filesz { p.memsz } else { p.filesz }
}

/// Where a segment is.
pub open spec fn covers(base: usize, p: Phdr, lo: usize, hi: usize) -> bool {
    p.kind == PT_LOAD && p.flags & 4 != 0 && lo == base.wrapping_add(p.vaddr) && hi == lo + extent(p)
}

fn extent_of(p: &Phdr) -> (r: usize)
    ensures r == extent(*p),
{
    if p.flags & 2 != 0 || p.memsz < p.filesz { p.memsz } else { p.filesz }
}

/// The program headers in bytes that nobody changes.
#[derive(Clone, Copy)]
pub struct Table<'a> {
    pub bytes: &'a [u8],
    pub from: usize,
    pub count: usize,
    pub step: usize,
}

impl<'a> Table<'a> {
    fn headers(&self) -> Option<Headers<'a>> {
        Headers::of_file(self.bytes, self.from, self.count, self.step)
    }
}

/// Whether the loaded segments of a file of `size` bytes can be mapped so that
/// each of their bytes is there, and none lies in a page of another segment.
fn fits(table: &Table, size: usize, page: usize) -> bool {
    let Some(mut headers) = table.headers() else { return false; };
    if page == 0 { return false; }
    let Some(size) = ceil(size, page) else { return false; };
    let mut end: usize = 0;
    while let Some(p) = headers.next()
        invariant page > 0,
        decreases headers.rest(),
    {
        if p.kind != PT_LOAD { continue; }
        let start = floor(p.vaddr, page);
        let Some(stop) = p.vaddr.checked_add(p.memsz) else { return false; };
        let Some(stop) = ceil(stop, page) else { return false; };
        if start < end { return false; }
        end = stop;
        let used = if p.memsz < p.filesz { p.memsz } else { p.filesz };
        let Some(last) = floor(p.offset, page).checked_add(p.vaddr - start) else { return false; };
        if used != 0 && (last > size || used > size - last) { return false; }
    }
    true
}

/// The end of the readable segment that has the address `at` of the file.
fn segment_end(table: &Table, at: usize) -> Option<usize> {
    let mut headers = table.headers()?;
    while let Some(p) = headers.next()
        decreases headers.rest(),
    {
        if p.kind == PT_LOAD && p.flags & 4 != 0 && at >= p.vaddr && at - p.vaddr < extent_of(&p) {
            return p.vaddr.checked_add(extent_of(&p));
        }
    }
    None
}

/// Whether an object has these bytes in a segment that can be read.
///
/// # Safety
/// As for `Object::new`.
unsafe fn has(base: usize, table: Table, at: usize, n: usize) -> bool {
    let mut o = unsafe { Object::new(base, table, false) };
    o.has(at, n)
}

/// Whether one of the executable segments has this address.
fn executes(mut headers: Headers, base: usize, at: usize) -> bool {
    while let Some(p) = headers.next()
        decreases headers.rest(),
    {
        if p.kind == PT_LOAD && p.flags & 1 != 0 && at.wrapping_sub(base.wrapping_add(p.vaddr)) < extent_of(&p) { return true; }
    }
    false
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
            o.follows(*old(o)), row@.holds(p, cells as int), n == row@.at(0), m == row@.at(1), all == buckets(row@.at(0)),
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
            o.follows(*old(o)), row@.holds(p, all), all == cells, table + n <= cells, b <= n, n == row@.at(0), first == row@.at(1),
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
            o.follows(*old(o)), row@.holds(p, all), all == cells, first == row@.at(1), first <= most <= last, hashes <= 0x4_0000_0000,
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
/// guarded. An unknown type that brings its addend is not looked at any more.
pub open spec fn admitted(memory: Memory, guards: Guards, base: usize, offset: usize, kind: u32, addends: bool, size: Option<usize>)
    -> bool
{
    let (at, n) = (base.wrapping_add(offset) as int, width(kind, size));
    ||| kind == 0
    ||| meaning(kind) is Unknown && addends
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
        admitted(memory, guards, base, row.at(j * step), info as u32, table.2, size_named(syms, info >> 32))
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
        ||| meaning(info as u32) is Unknown && table.2
        ||| apt(base, row.at(j * step), info as u32, if table.2 { row.at(j * step + 2) } else { 0 }, info >> 32, syms.at((info >> 32) as int))
    }
}

/// Each relocation of a table names one of the symbols and writes where it may.
pub open spec fn relocates(memory: Memory, guards: Guards, base: usize, table: (usize, usize, bool), syms: Row<Sym>, count: int) -> bool {
    &&& table.1 % (if table.2 { 24usize } else { 16 }) == 0
    &&& exists|row: Row<usize>| names_up_to(row, table, count - 1) && all_apt(base, row, table, syms)
        && #[trigger] all_admitted(memory, guards, base, row, table, syms)
}

/// How many bytes a relocation of this type writes; none of an unknown one.
fn width_of(kind: u32, size: Option<usize>) -> (r: Option<usize>)
    ensures r matches Some(n) ==> n == width(kind, size), r is None ==> meaning(kind) is Unknown,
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
    let mut k: usize = 0;
    while k < n
        invariant
            o.valid(), o.memory() == memory, o.base() == base, memory == old(o).memory(), base == old(o).base(),
            symbols.holds(syms, count as int), guards.valid(),
            row@.holds(p, cells), n * step <= cells <= usize::MAX, k <= n, step == if addends { 3int } else { 2 },
            forall|j: int| 0 <= j < k ==> (#[trigger] row@.at(j * step + 1)) as u64 >> 32 < count,
            forall|j: int| 0 <= j < k ==> {
                let info = #[trigger] row@.at(j * step + 1);
                admitted(memory, *guards, base, row@.at(j * step), info as u32, addends, size_named(*symbols, info >> 32))
            },
            forall|j: int| 0 <= j < k ==> {
                let info = #[trigger] row@.at(j * step + 1);
                ||| info as u32 == 0
                ||| meaning(info as u32) is Unknown && addends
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
        let room = match width_of(kind, size) {
            Some(room) => room,
            None if addends => { continue; },
            None => 8,
        };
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
        r ==> exists|row: Row<usize>| #[trigger] all_packed(final(o).memory(), *guards, final(o).base(), row, table.1 as int / 8),
{
    let (at, bytes) = table;
    let n = bytes / 8;
    let p = exposed::<usize>(at);
    let Some(row) = o.cells(p, n) else { return false; };
    let base = o.base;
    let ghost memory = o.memory();
    let mut place: usize = 0;
    let mut k: usize = 0;
    while k < n
        invariant
            o.valid(), o.memory() == memory, o.base() == base, memory == old(o).memory(), base == old(o).base(), guards.valid(),
            row@.holds(p, n as int), k <= n, place == relr_place(*row@, base, k as int),
            forall|j: int, b: usize, to: usize| 0 <= j < k && #[trigger] relr_names(*row@, base, j, b, to) ==>
                word_free(memory, *guards, to),
        decreases n - k,
    {
        let word = get(p, k, Ghost(n as int), row);
        if word & 1 == 0 {
            place = base.wrapping_add(word);
            if place % 8 != 0 || !o.takes(place, 8) || !guards.spares(place, 8) { return false; }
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
                    if to % 8 != 0 || !o.takes(to, 8) || !guards.spares(to, 8) { return false; }
                }
                b += 1;
            }
            place = place.wrapping_add(504);
        }
        k += 1;
    }
    proof { assert(all_packed(o.memory(), *guards, o.base(), *row@, n as int)); }
    true
}

pub open spec fn word_free(memory: Memory, guards: Guards, at: usize) -> bool {
    at % 8 == 0 && memory.writable(at as int, 8) && guards.free(at as int, 8)
}

pub open spec fn all_packed(memory: Memory, guards: Guards, base: usize, row: Row<usize>, n: int) -> bool {
    forall|j: int, b: usize, to: usize| 0 <= j < n && #[trigger] relr_names(row, base, j, b, to) ==>
        word_free(memory, guards, to)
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
            o.follows(*old(o)), symbols@.holds(t.syms, count as int), i <= count,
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

/// Tags and values, and a tag of zero.
pub open spec fn vector(row: Row<usize>, p: *const usize, n: int) -> bool {
    row.holds(p, n) && n % 2 == 1 && row.at(n - 1) == 0
}

/// The dynamic section, if it ends where it can be read. The bytes of it.
fn section(o: &mut Object, at: usize) -> (r: Option<usize>)
    requires old(o).valid(),
    ensures
        final(o).follows(*old(o)),
        r matches Some(n) ==> n % 8 == 0 && exists|row: Row<usize>, p: *const usize| p@.addr == at && #[trigger] vector(row, p, n as int / 8),
{
    let p = exposed::<usize>(at);
    let cells = o.rest(at)? / 8;
    let row = o.cells(p, cells)?;
    let mut i: usize = 0;
    while i < cells
        invariant p@.addr == at, o.follows(*old(o)), row@.holds(p, cells as int), i % 2 == 0, cells <= usize::MAX / 8,
        decreases cells - i,
    {
        if get(p, i, Ghost(cells as int), row) == 0 {
            proof {
                fewer(*row@, p, cells as int, i + 1);
                assert((i + 1) * 8 / 8 == i + 1 && ((i + 1) * 8) % 8 == 0);
                assert(row@.at(i as int) == 0);
                assert(vector(*row@, p, (i + 1) as int));
            }
            return Some((i + 1) * 8);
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
    &&& image.describes(s.tables)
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
    &&& exists|row: Row<usize>| #[trigger] all_packed(memory, guards, base, row, s.packed.1 as int / 8)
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
    pub const TEXTREL: usize = 22;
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

/// Where a table is that a tag gives; one without bytes is at `none`.
fn part(base: usize, values: &Values, at: usize, size: usize, none: usize) -> (usize, usize) {
    let bytes = values.get(size);
    (if bytes == 0 { none } else { base.wrapping_add(values.get(at)) }, bytes)
}

/// Whether each table comes with its size. musl takes a missing one for zero, and
/// a program without its relocations dies.
fn sized(v: &Values) -> bool {
    (!v.has(tag::JMPREL) || v.has(tag::PLTRELSZ)) && (!v.has(tag::REL) || v.has(tag::RELSZ))
        && (!v.has(tag::RELA) || v.has(tag::RELASZ)) && (!v.has(tag::RELR) || v.has(tag::RELRSZ))
        && (!v.has(tag::INIT_ARRAY) || v.has(tag::INIT_ARRAYSZ)) && (!v.has(tag::FINI_ARRAY) || v.has(tag::FINI_ARRAYSZ))
}

/// Whether an object in memory can be used.
///
/// # Safety
/// As for `Object::new`. Only a file that the kernel mapped keeps its code
/// read-only although it wants relocations there.
unsafe fn usable(base: usize, dynv: usize, table: Table, kernel: bool, x: &Rest) -> (r: bool)
    ensures r ==> exists|memory: Memory, s: Section, image: Image, guards: Guards|
        s.at == dynv && #[trigger] sound(memory, base, s, image, guards),
{
    let mut o = unsafe { Object::new(base, table, false) };
    let Some(bytes) = section(&mut o, dynv) else { return false; };
    let start = exposed::<usize>(dynv);
    // It ends with a tag of zero, as `section` has shown.
    let v = Values::read(unsafe { Pairs::new(start) });
    if !sized(&v) { return false; }
    if !kernel && v.has(tag::TEXTREL) { o = unsafe { Object::new(base, table, true) }; }
    let ghash = search(unsafe { Pairs::new(start) }, tag::GNU_HASH);
    let versym = search(unsafe { Pairs::new(start) }, tag::VERSYM);
    let plt = part(base, &v, tag::JMPREL, tag::PLTRELSZ, dynv);
    let rel = part(base, &v, tag::REL, tag::RELSZ, dynv);
    let rela = part(base, &v, tag::RELA, tag::RELASZ, dynv);
    let s = Section {
        at: dynv,
        bytes,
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
    };
    if !object(&mut o, &s) { return false; }
    let ghost memory = o.memory();
    proof {
        let (image, guards) = choose|image: Image, guards: Guards| #[trigger] sound(memory, base, s, image, guards);
        assert(sound(memory, base, s, image, guards));
    }
    let mut names = unsafe { Pairs::new(start) };
    while let Some((key, value)) = names.next()
        invariant o.valid(),
        decreases names.left(),
    {
        if (key == tag::NEEDED || key == tag::RPATH || key == tag::RUNPATH) && value >= s.strings { return false; }
    }
    let first = part(base, &v, tag::INIT_ARRAY, tag::INIT_ARRAYSZ, dynv);
    let last = part(base, &v, tag::FINI_ARRAY, tag::FINI_ARRAYSZ, dynv);
    if first.0 % 8 != 0 || !o.has(first.0, first.1) || last.0 % 8 != 0 || !o.has(last.0, last.1) { return false; }
    if x.files != 0 && !o.has(x.template, x.files) { return false; }
    if x.sealed != 0 {
        let from = x.relro.wrapping_sub(x.at);
        if from > x.len || x.sealed > x.len - from { return false; }
    }
    if x.headers != 0 && table.count != 0 {
        let Some(size) = (table.count - 1).checked_mul(table.step) else { return false; };
        let Some(size) = size.checked_add(HEADER) else { return false; };
        if !o.has(x.headers, size) { return false; }
    }
    x.interpreter == 0 || path(&mut o, x.interpreter)
}

/// Whether an object that was mapped from a file can be used.
///
/// # Safety
/// As for `Object::new`.
#[allow(clippy::too_many_arguments)]
pub unsafe fn admits(bytes: &[u8], from: usize, count: usize, step: usize, m: &Mapped, s: &Survey) -> bool {
    let (lo, hi) = s.relro;
    let x = Rest {
        template: m.base.wrapping_add(s.tls),
        files: if s.tls_size == 0 { 0 } else { s.tls_files },
        relro: m.base.wrapping_add(lo),
        sealed: hi.wrapping_sub(lo),
        headers: m.phdr,
        interpreter: 0,
        at: m.at,
        len: m.len,
    };
    unsafe { usable(m.base, m.dynv, Table { bytes, from, count, step }, false, &x) }
}

/// Whether an object that the kernel mapped can be used.
///
/// # Safety
/// As for `Object::new`.
unsafe fn usable_program(table: Table, base: usize, dynv: usize, page: usize, x: &Rest) -> bool {
    // The kernel does not mind segments that cover each other.
    fits(&table, isize::MAX as usize, page) && table.placed(base, x.headers) && table.agrees() && unsafe { usable(base, dynv, table, true, x) }
}

impl<'a> Table<'a> {
    /// Whether the headers at `at` belong to a segment of an object at `base`. The
    /// base is wrong if a program that can lie anywhere has no entry for them.
    fn placed(&self, base: usize, at: usize) -> bool {
        let Some(mut headers) = self.headers() else { return false; };
        while let Some(p) = headers.next()
            decreases headers.rest(),
        {
            let from = at.wrapping_sub(base.wrapping_add(p.vaddr));
            if p.kind == PT_LOAD && from < p.filesz && self.bytes.len() <= p.filesz - from { return true; }
        }
        false
    }

    /// Whether the entry for the headers themselves has the place that their
    /// segment gives them. The base of a program comes from this entry.
    fn agrees(&self) -> bool {
        let Some(mut headers) = self.headers() else { return false; };
        while let Some(own) = headers.next()
            decreases headers.rest(),
        {
            if own.kind != PT_PHDR { continue; }
            let Some(mut parts) = self.headers() else { return false; };
            while let Some(p) = parts.next()
                decreases parts.rest(),
            {
                if p.kind == PT_LOAD && own.vaddr >= p.vaddr && own.vaddr - p.vaddr < p.filesz {
                    return own.vaddr - p.vaddr == own.offset.wrapping_sub(p.offset);
                }
            }
            return false;
        }
        true
    }
}

/// Whether the segments of a file can be mapped so that every byte is there.
pub fn mappable(fd: i32, bytes: &[u8], from: usize, count: usize, step: usize, page: usize) -> bool {
    match file_size(fd) {
        Some(size) => fits(&Table { bytes, from, count, step }, size, page),
        None => false,
    }
}

/// How many bytes from the lowest address on can be read where `at` is.
pub fn reach(bytes: &[u8], from: usize, count: usize, step: usize, at: usize, low: usize, len: usize) -> (r: Option<usize>)
    ensures r matches Some(n) ==> n <= len,
{
    let end = segment_end(&Table { bytes, from, count, step }, at)?;
    if end < low { return None; }
    if end - low < len { Some(end - low) } else { Some(len) }
}

/// Whether a string is there.
fn path(o: &mut Object, at: usize) -> bool
    requires old(o).valid(),
{
    let p = exposed::<u8>(at);
    let Some(n) = o.rest(at) else { return false; };
    let Some(row) = o.cells(p, n) else { return false; };
    let mut i: usize = 0;
    while i < n
        invariant row@.holds(p, n as int),
        decreases n - i,
    {
        if get(p, i, Ghost(n as int), row) == 0 { return true; }
        i += 1;
    }
    false
}

/// # Safety
/// As for `Object::new`.
#[verifier::external_body]
unsafe fn memory<'a>() -> Tracked<&'a Memory> {
    Tracked::assume_new()
}

/// The segment that a program header describes.
///
/// # Safety
/// It is one of the headers of the object that `memory` is for.
#[verifier::external_body]
#[inline(always)]
unsafe fn segment(base: usize, p: &Phdr, opened: bool, lo: usize, hi: usize, Tracked(memory): Tracked<&Memory>)
    requires covers(base, *p, lo, hi),
    ensures
        memory.readable(lo as int, hi - lo),
        opened || p.flags & 2 != 0 ==> memory.writable(lo as int, hi - lo),
{
    let _ = (base, p, opened, lo, hi);
}

/// A pointer to memory of the object, which the linker got as a number.
#[verifier::external_body]
#[inline(always)]
fn exposed<T>(at: usize) -> (p: *const T)
    ensures p@.addr == at,
{
    ptr::with_exposed_provenance(at)
}

}

/// The headers in the memory of a recorded object.
unsafe fn table(d: *const Dso) -> Table<'static> {
    unsafe {
        let (count, step) = ((*d).phnum, (*d).phentsize);
        let len = if count == 0 || (*d).phdr.is_null() {
            0
        } else {
            (count - 1) * step + HEADER
        };
        let at = if len == 0 {
            ptr::dangling()
        } else {
            (*d).phdr.cast()
        };
        // SAFETY: the kernel gave them, or `usable` has found them in a segment
        // that can be read.
        let bytes = core::slice::from_raw_parts(at, len);
        Table {
            bytes,
            from: 0,
            count,
            step,
        }
    }
}

/// Whether the program that the kernel mapped can be used. The path of its
/// interpreter is at `interpreter`.
pub(crate) unsafe fn program(d: &Dso, interpreter: usize) -> bool {
    let x = Rest {
        template: d.tls.image,
        files: if d.tls.size == 0 { 0 } else { d.tls.files },
        relro: d.base.wrapping_add(d.relro.0),
        sealed: d.relro.1.wrapping_sub(d.relro.0),
        headers: d.phdr.addr(),
        interpreter,
        at: d.map,
        len: d.map_len,
    };
    // SAFETY: the kernel mapped it as its headers say.
    unsafe { usable_program(table(d), d.base, d.dynv.addr(), STATE.page, &x) }
}

/// Whether the program can start at this address.
pub(crate) unsafe fn enters(d: *const Dso, at: usize) -> bool {
    // SAFETY: the object is recorded.
    unsafe { executes(Dso::headers(d), (*d).base, at) }
}

/// Whether the definition of a copied symbol has all of its bytes.
pub(crate) unsafe fn copyable(d: *mut Dso, at: usize, n: usize) -> bool {
    // SAFETY: the object is recorded.
    unsafe { has((*d).base, table(d), at, n) }
}

/// Whether the constructors and destructors of a relocated object are functions
/// of some object.
pub(crate) unsafe fn callable(d: *mut Dso) -> bool {
    let function = |at: usize| {
        // SAFETY: the objects are recorded.
        Chain(unsafe { STATE.head }).any(|q| unsafe { executes(Dso::headers(q), (*q).base, at) })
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
