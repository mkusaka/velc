//! What each type of relocation reads and stores.
//!
//! The formulas are those of "ELF for the Arm 64-bit Architecture" and of the
//! "System V ABI, AMD64 Architecture Processor Supplement". Verus proves that every store stays in the bytes that the type names, and that these bytes
//! have the value of the type afterwards. That they may be written is E6 of
//! docs/assumptions.md. The numbers in a `Relocation` come from `reloc.rs`, about
//! which nothing is proved.
pub use super::machine::{ABS64, COPY, GLOB_DAT, JUMP_SLOT, RELATIVE};
use super::machine::{DTPMOD, DTPREL, FIRST_SLOT, PC32, TLSDESC, TPREL};
#[cfg(verus_keep_ghost)]
use super::machine::{bare, first_slot, meaning};
use super::memory::{Row, get, load, load_half, put};
#[cfg(verus_keep_ghost)]
use super::memory::{half, word};
use super::records::Entry;
use core::ptr;
use vstd::prelude::*;

verus! {

/// Slots of dynamic modules inside the thread record, from `FIRST_SLOT` on. This
/// mirrors `velc-rt/src/loaded.rs`; later modules always take the slow path.
const INLINE: usize = 32;

/// What a type of relocation stores.
#[cfg(verus_keep_ghost)]
pub enum Meaning {
    /// The address of the definition, or its distance from here.
    Address,
    Distance,
    Copy,
    /// The base of the object.
    Relative,
    /// The module of a thread-local variable, its place in the block of the
    /// module and its place relative to TP.
    Module,
    InBlock,
    FromThread,
    Descriptor,
    Unknown,
}

/// How many bytes a relocation of this type names; none if nobody knows the type.
pub open spec fn width(kind: u32, size: Option<usize>) -> int {
    match meaning(kind) {
        Meaning::Descriptor => 16,
        Meaning::Copy => match size { Some(n) => n as int, None => 0 },
        Meaning::Distance => 4,
        Meaning::Unknown => 0,
        _ => 8,
    }
}

/// E6: a relocation of this type is at this place of an object, and all bytes that
/// it names are there, may be written and have a value. Nothing here can show it:
/// whoever relocates an object promises it.
pub uninterp spec fn named(kind: u32, base: usize, offset: usize, size: Option<usize>) -> bool;

/// E6: as many bytes of a definition are at this address and have a value.
pub uninterp spec fn defined(address: usize, n: usize) -> bool;

/// Two ranges of `n` bytes without a common one.
pub open spec fn distinct(a: usize, b: usize, n: usize) -> bool {
    a + n <= b || b + n <= a
}

fn apart(a: usize, b: usize, n: usize) -> (r: bool)
    ensures r == distinct(a, b, n),
{
    if a <= b { b - a >= n } else { a - b >= n }
}

/// The addend of an entry that has none of its own.
pub open spec fn implicit(kind: u32, row: Row<u8>) -> usize {
    match meaning(kind) {
        Meaning::Copy | Meaning::Unknown => 0,
        Meaning::Descriptor => word(row, 8),
        Meaning::Distance => half(row, 0) as usize,
        _ => if bare(kind) { 0 } else { word(row, 0) },
    }
}

/// One relocation and what is known about its symbol.
pub struct Relocation {
    pub kind: u32,
    /// Of the object that is relocated.
    pub base: usize,
    pub offset: usize,
    pub addend: usize,
    /// Address of the definition, or zero.
    pub address: usize,
    /// Value of the definition, which is its place in the thread-local block.
    pub value: usize,
    /// Module of the definition and where its block starts, relative to TP.
    pub module: usize,
    pub block: usize,
    /// The module has no place in the static block.
    pub late: bool,
    /// Size of the symbol in the object that is relocated, if there is one.
    pub size: Option<usize>,
}

/// What is left to do for a relocation.
#[derive(Clone, Copy)]
pub enum Left {
    Nothing,
    /// The code needs the module in the static block, where it is not.
    Static,
    /// A descriptor has to be made for `resolve_later`.
    Descriptor,
    /// There is nothing to copy from, or it overlaps the copy.
    Source,
    /// The type is not known.
    Unknown,
}

impl Relocation {
    pub open spec fn place(self) -> usize {
        self.base.wrapping_add(self.offset)
    }

    /// A copy of no bytes, or of a symbol to itself, has nothing to do.
    pub open spec fn copies(self, n: usize) -> bool {
        n != 0 && self.address != self.place()
    }

    pub open spec fn left(self) -> Left {
        match meaning(self.kind) {
            Meaning::FromThread => if self.late { Left::Static } else { Left::Nothing },
            Meaning::Descriptor => if self.late { Left::Descriptor } else { Left::Nothing },
            Meaning::Copy => match self.size {
                Some(n) => if self.copies(n) && (self.address == 0 || !distinct(self.address, self.place(), n)) {
                    Left::Source
                } else {
                    Left::Nothing
                },
                None => Left::Unknown,
            },
            Meaning::Unknown => Left::Unknown,
            _ => Left::Nothing,
        }
    }

    /// The bytes that the relocation names, when nothing is left to do.
    pub open spec fn done(self, resolver: usize, from: Row<u8>, row: Row<u8>) -> bool {
        match meaning(self.kind) {
            Meaning::Address => word(row, 0) == self.address.wrapping_add(self.addend),
            Meaning::Distance => half(row, 0) == self.address.wrapping_add(self.addend)
                .wrapping_sub(self.base.wrapping_add(self.offset)) as u32,
            Meaning::Relative => word(row, 0) == self.base.wrapping_add(self.addend),
            Meaning::Copy => self.size matches Some(n) ==> (self.copies(n) ==>
                forall|i: int| 0 <= i < n ==> #[trigger] row.at(i) == from.at(i)),
            Meaning::Module => word(row, 0) == self.module,
            Meaning::InBlock => word(row, 0) == self.value.wrapping_add(self.addend),
            Meaning::FromThread => word(row, 0) == self.value.wrapping_add(self.block).wrapping_add(self.addend),
            Meaning::Descriptor => word(row, 0) == resolver
                && word(row, 8) == self.block.wrapping_add(self.addend.wrapping_add(self.value)),
            Meaning::Unknown => false,
        }
    }

    /// Do it. `resolver` is the function of a descriptor in the static block.
    ///
    /// # Safety
    /// The precondition, as for `target`, and for `source` if this is a copy.
    #[inline(always)]
    pub unsafe fn apply(&self, resolver: usize) -> (r: Left)
        requires
            named(self.kind, self.base, self.offset, self.size),
            meaning(self.kind) is Copy && self.address != 0 ==> (self.size matches Some(n) ==> defined(self.address, n)),
        ensures r == self.left(),
    {
        let (at, Tracked(row)) = unsafe { target(self.kind, self.base, self.offset, self.size) };
        if self.kind == COPY {
            let Some(n) = self.size else { return Left::Unknown; };
            let to = self.base.wrapping_add(self.offset);
            if n == 0 || self.address == to { return Left::Nothing; }
            if self.address == 0 || !apart(self.address, to, n) { return Left::Source; }
            let (from, origin) = unsafe { source(self.address, n, Ghost(at), Tracked(&*row)) };
            self.duplicate(from, origin, at, n, Tracked(row));
            return Left::Nothing;
        }
        self.fill(resolver, at, Tracked(row))
    }

    /// Copy the definition.
    #[inline(always)]
    fn duplicate(&self, from: *const u8, Tracked(origin): Tracked<&Row<u8>>, at: *mut u8, n: usize, Tracked(row): Tracked<&mut Row<u8>>)
        requires
            meaning(self.kind) is Copy, self.size == Some(n), origin.holds(from, n as int),
            old(row).holds(at as *const u8, width(self.kind, self.size)),
        ensures forall|resolver: usize| #[trigger] self.done(resolver, *origin, *final(row)),
    {
        copy(from, at, n, Tracked(origin), Tracked(row));
    }

    /// Store what the type says, for all types but the copy.
    #[inline(always)]
    fn fill(&self, resolver: usize, at: *mut u8, Tracked(row): Tracked<&mut Row<u8>>) -> (r: Left)
        requires
            old(row).holds(at as *const u8, width(self.kind, self.size)),
            !(meaning(self.kind) is Copy),
        ensures
            r == self.left(),
            r is Nothing ==> forall|origin: Row<u8>| #[trigger] self.done(resolver, origin, *final(row)),
            !(r is Nothing) ==> *final(row) == *old(row),
    {
        let ghost n = width(self.kind, self.size);
        match self.kind {
            ABS64 | GLOB_DAT | JUMP_SLOT => {
                store(at, 0, self.address.wrapping_add(self.addend), Ghost(n), Tracked(row));
            },
            RELATIVE => {
                store(at, 0, self.base.wrapping_add(self.addend), Ghost(n), Tracked(row));
            },
            DTPMOD => {
                store(at, 0, self.module, Ghost(n), Tracked(row));
            },
            DTPREL => {
                store(at, 0, self.value.wrapping_add(self.addend), Ghost(n), Tracked(row));
            },
            TPREL => {
                if self.late { return Left::Static; }
                let value = self.value.wrapping_add(self.block).wrapping_add(self.addend);
                store(at, 0, value, Ghost(n), Tracked(row));
            },
            TLSDESC => {
                if self.late { return Left::Descriptor; }
                self.pair(resolver, self.block.wrapping_add(self.in_block()), at, Tracked(row));
            },
            _ => {
                match PC32 {
                    Some(kind) if self.kind == kind => {
                        let here = self.base.wrapping_add(self.offset);
                        store_half(at, self.address.wrapping_add(self.addend).wrapping_sub(here) as u32, Tracked(row));
                    },
                    _ => { return Left::Unknown; },
                }
            },
        }
        Left::Nothing
    }

    /// Where the thread-local variable is in the block of its module.
    #[inline(always)]
    pub fn in_block(&self) -> (r: usize)
        ensures r == self.addend.wrapping_add(self.value),
    {
        self.addend.wrapping_add(self.value)
    }

    /// Let a function find the variable with this argument.
    ///
    /// # Safety
    /// As for `target`.
    #[inline(always)]
    pub unsafe fn resolve_later(&self, resolver: usize, argument: usize)
        requires named(self.kind, self.base, self.offset, self.size),
    {
        if self.kind != TLSDESC { return; }
        let (at, Tracked(row)) = unsafe { target(self.kind, self.base, self.offset, self.size) };
        self.pair(resolver, argument, at, Tracked(row));
    }

    #[inline(always)]
    fn pair(&self, resolver: usize, argument: usize, at: *mut u8, Tracked(row): Tracked<&mut Row<u8>>)
        requires meaning(self.kind) is Descriptor, old(row).holds(at as *const u8, width(self.kind, self.size)),
        ensures word(*final(row), 0) == resolver, word(*final(row), 8) == argument,
    {
        let ghost n = width(self.kind, self.size);
        store(at, 0, resolver, Ghost(n), Tracked(&mut *row));
        store(at, 8, argument, Ghost(n), Tracked(&mut *row));
    }
}

/// The addend of an entry. Without one of its own it is in the bytes that the
/// relocation names.
///
/// # Safety
/// As for `target`.
#[inline(always)]
pub unsafe fn addend(kind: u32, base: usize, entry: &Entry) -> (r: usize)
    requires entry.addend is None ==> named(kind, base, entry.offset, None),
    ensures entry.addend matches Some(a) ==> r == a,
{
    match entry.addend {
        None => {
            rare();
            let (at, Tracked(row)) = unsafe { target(kind, base, entry.offset, None) };
            stored(kind, at as *const u8, Tracked(&*row))
        },
        Some(a) => a,
    }
}

/// Tables on these machines nearly always have addends of their own. This
/// keeps the other case out of the way.
#[cold]
#[inline]
fn rare() {}

#[inline(always)]
fn stored(kind: u32, at: *const u8, Tracked(row): Tracked<&Row<u8>>) -> (r: usize)
    requires row.holds(at, width(kind, None)),
    ensures r == implicit(kind, *row),
{
    let ghost n = width(kind, None);
    match kind {
        TLSDESC => load(at, 8, Ghost(n), Tracked(row)),
        ABS64 | RELATIVE | DTPMOD | DTPREL | TPREL => load(at, 0, Ghost(n), Tracked(row)),
        _ => match PC32 {
            Some(k) if kind == k => load_half(at, 0, Ghost(n), Tracked(row)) as usize,
            _ => 0,
        },
    }
}

/// Place of a module in the thread record, relative to TP, or zero if it has
/// none. Modules after `startup` come with later loads.
#[inline(always)]
pub fn slot(module: usize, startup: usize) -> (r: usize)
    ensures module > startup ==> r == if module - startup <= 32 {
        first_slot().wrapping_add((8 * (module - startup - 1)) as usize)
    } else {
        0
    },
{
    let nth = module.wrapping_sub(startup).wrapping_sub(1);
    if nth < INLINE { FIRST_SLOT.wrapping_add(8 * nth) } else { 0 }
}

/// The bytes that a relocation names: none for a type that nobody knows.
///
/// # Safety
/// The precondition: the file gives `offset` for a relocation of this type, so as
/// many bytes as the type needs are there, may be written now and have a value.
/// Nothing else uses them meanwhile.
#[verifier::external_body]
#[inline(always)]
unsafe fn target<'a>(kind: u32, base: usize, offset: usize, size: Option<usize>)
    -> (r: (*mut u8, Tracked<&'a mut Row<u8>>))
    requires named(kind, base, offset, size),
    ensures
        r.0@.addr == base.wrapping_add(offset),
        r.1@.holds(r.0 as *const u8, width(kind, size)),
{
    let _ = (kind, size);
    (ptr::with_exposed_provenance_mut(base.wrapping_add(offset)), Tracked::assume_new())
}

/// The bytes that a copy relocation reads.
///
/// # Safety
/// The precondition: there is a definition, it has as many bytes as the symbol
/// here, and none of them is one of those at `to`, which the copy gets. The rights show
/// that these are the bytes of the copy.
#[verifier::external_body]
#[inline(always)]
unsafe fn source<'a>(address: usize, n: usize, Ghost(to): Ghost<*mut u8>, Tracked(there): Tracked<&Row<u8>>)
    -> (r: (*const u8, Tracked<&'a Row<u8>>))
    requires address != 0, defined(address, n), there.holds(to as *const u8, n as int), distinct(address, to@.addr, n),
    ensures r.0@.addr == address, r.1@.holds(r.0, n as int),
{
    let _ = n;
    (ptr::with_exposed_provenance(address), Tracked::assume_new())
}

/// Store four bytes.
#[inline(always)]
fn store_half(at: *mut u8, v: u32, Tracked(row): Tracked<&mut Row<u8>>)
    requires old(row).holds(at as *const u8, 4),
    ensures half(*final(row), 0) == v,
{
    let ghost n = 4int;
    let p = at as *const u8;
    put(p, 0, v as u8, Ghost(n), Tracked(&mut *row));
    put(p, 1, (v >> 8) as u8, Ghost(n), Tracked(&mut *row));
    put(p, 2, (v >> 16) as u8, Ghost(n), Tracked(&mut *row));
    put(p, 3, (v >> 24) as u8, Ghost(n), Tracked(&mut *row));
    assert((v as u8 as u32) | ((v >> 8) as u8 as u32) << 8 | ((v >> 16) as u8 as u32) << 16
        | ((v >> 24) as u8 as u32) << 24 == v) by (bit_vector);
}

/// Store a word at any alignment.
#[inline(always)]
fn store(at: *mut u8, i: usize, v: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&mut Row<u8>>)
    requires old(row).holds(at as *const u8, n), i + 8 <= n, n <= usize::MAX,
    ensures
        final(row).holds(at as *const u8, n), word(*final(row), i as int) == v,
        forall|j: int| 0 <= j < n && !(i <= j < i + 8) ==> #[trigger] final(row).at(j) == old(row).at(j),
{
    let p = at as *const u8;
    put(p, i, v as u8, Ghost(n), Tracked(&mut *row));
    put(p, i + 1, (v >> 8) as u8, Ghost(n), Tracked(&mut *row));
    put(p, i + 2, (v >> 16) as u8, Ghost(n), Tracked(&mut *row));
    put(p, i + 3, (v >> 24) as u8, Ghost(n), Tracked(&mut *row));
    put(p, i + 4, (v >> 32) as u8, Ghost(n), Tracked(&mut *row));
    put(p, i + 5, (v >> 40) as u8, Ghost(n), Tracked(&mut *row));
    put(p, i + 6, (v >> 48) as u8, Ghost(n), Tracked(&mut *row));
    put(p, i + 7, (v >> 56) as u8, Ghost(n), Tracked(&mut *row));
    assert((v as u8 as usize) | ((v >> 8) as u8 as usize) << 8 | ((v >> 16) as u8 as usize) << 16
        | ((v >> 24) as u8 as usize) << 24 | ((v >> 32) as u8 as usize) << 32 | ((v >> 40) as u8 as usize) << 40
        | ((v >> 48) as u8 as usize) << 48 | ((v >> 56) as u8 as usize) << 56 == v) by (bit_vector);
}

/// Copy bytes. The two permissions cannot be for the same byte.
#[inline(always)]
fn copy(from: *const u8, at: *mut u8, n: usize, Tracked(origin): Tracked<&Row<u8>>,
    Tracked(row): Tracked<&mut Row<u8>>)
    requires origin.holds(from, n as int), old(row).holds(at as *const u8, n as int),
    ensures
        final(row).holds(at as *const u8, n as int),
        forall|i: int| 0 <= i < n ==> #[trigger] final(row).at(i) == origin.at(i),
{
    let mut i: usize = 0;
    while i < n
        invariant
            i <= n, origin.holds(from, n as int), row.holds(at as *const u8, n as int),
            forall|j: int| 0 <= j < i ==> #[trigger] row.at(j) == origin.at(j),
        decreases n - i,
    {
        put(at as *const u8, i, get(from, i, Ghost(n as int), Tracked(origin)), Ghost(n as int), Tracked(&mut *row));
        i += 1;
    }
}

}
