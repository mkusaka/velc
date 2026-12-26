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
use super::memory::{Row, get, put};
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

/// How many bytes a relocation of this type names.
pub open spec fn width(kind: u32, size: Option<usize>) -> int {
    match meaning(kind) {
        Meaning::Descriptor => 16,
        Meaning::Copy => match size { Some(n) => n as int, None => 0 },
        Meaning::Distance => 4,
        _ => 8,
    }
}

/// The little-endian half word that starts at byte 0.
pub open spec fn half(row: Row<u8>) -> u32 {
    (row.at(0) as u32) | (row.at(1) as u32) << 8 | (row.at(2) as u32) << 16 | (row.at(3) as u32) << 24
}

/// The little-endian word that starts at byte `i`.
pub open spec fn word(row: Row<u8>, i: int) -> usize {
    (row.at(i) as usize) | (row.at(i + 1) as usize) << 8 | (row.at(i + 2) as usize) << 16
        | (row.at(i + 3) as usize) << 24 | (row.at(i + 4) as usize) << 32 | (row.at(i + 5) as usize) << 40
        | (row.at(i + 6) as usize) << 48 | (row.at(i + 7) as usize) << 56
}

/// The addend of an entry that has none of its own.
pub open spec fn implicit(kind: u32, row: Row<u8>) -> usize {
    match meaning(kind) {
        Meaning::Copy => 0,
        Meaning::Descriptor => word(row, 8),
        Meaning::Distance => half(row) as usize,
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
    /// The type is not known.
    Unknown,
}

impl Relocation {
    pub open spec fn left(self) -> Left {
        match meaning(self.kind) {
            Meaning::FromThread => if self.late { Left::Static } else { Left::Nothing },
            Meaning::Descriptor => if self.late { Left::Descriptor } else { Left::Nothing },
            Meaning::Copy => if self.size is Some { Left::Nothing } else { Left::Unknown },
            Meaning::Unknown => Left::Unknown,
            _ => Left::Nothing,
        }
    }

    /// The bytes that the relocation names, when nothing is left to do.
    pub open spec fn done(self, resolver: usize, from: Row<u8>, row: Row<u8>) -> bool {
        match meaning(self.kind) {
            Meaning::Address => word(row, 0) == self.address.wrapping_add(self.addend),
            Meaning::Distance => half(row) == self.address.wrapping_add(self.addend)
                .wrapping_sub(self.base.wrapping_add(self.offset)) as u32,
            Meaning::Relative => word(row, 0) == self.base.wrapping_add(self.addend),
            Meaning::Copy =>
                forall|i: int| 0 <= i < width(self.kind, self.size) ==> #[trigger] row.at(i) == from.at(i),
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
    /// As for `target`, and for `source` if this is a copy.
    #[inline(always)]
    pub unsafe fn apply(&self, resolver: usize) -> (r: Left)
        ensures r == self.left(),
    {
        let (at, Tracked(row)) = unsafe { target(self.kind, self.base, self.offset, self.size) };
        let (from, Tracked(origin)) = unsafe { source(self.kind, self.address, self.size) };
        self.fill(resolver, from, Tracked(origin), at, Tracked(row))
    }

    #[inline(always)]
    fn fill(&self, resolver: usize, from: *const u8, Tracked(origin): Tracked<&Row<u8>>,
        at: *mut u8, Tracked(row): Tracked<&mut Row<u8>>) -> (r: Left)
        requires
            old(row).holds(at as *const u8, width(self.kind, self.size)),
            meaning(self.kind) is Copy ==> (self.size matches Some(n) ==> origin.holds(from, n as int)),
        ensures
            r == self.left(),
            r is Nothing ==> self.done(resolver, *origin, *final(row)),
            !(r is Nothing) ==> *final(row) == *old(row),
    {
        let ghost n = width(self.kind, self.size);
        match self.kind {
            ABS64 | GLOB_DAT | JUMP_SLOT => {
                unsafe { store(at, 0, self.address.wrapping_add(self.addend), Ghost(n), Tracked(row)) };
            },
            RELATIVE => {
                unsafe { store(at, 0, self.base.wrapping_add(self.addend), Ghost(n), Tracked(row)) };
            },
            COPY => {
                let Some(size) = self.size else { return Left::Unknown; };
                unsafe { copy(from, at, size, Tracked(origin), Tracked(row)) };
            },
            DTPMOD => {
                unsafe { store(at, 0, self.module, Ghost(n), Tracked(row)) };
            },
            DTPREL => {
                unsafe { store(at, 0, self.value.wrapping_add(self.addend), Ghost(n), Tracked(row)) };
            },
            TPREL => {
                if self.late { return Left::Static; }
                let value = self.value.wrapping_add(self.block).wrapping_add(self.addend);
                unsafe { store(at, 0, value, Ghost(n), Tracked(row)) };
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
    pub unsafe fn resolve_later(&self, resolver: usize, argument: usize) {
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
        unsafe { store(at, 0, resolver, Ghost(n), Tracked(&mut *row)) };
        unsafe { store(at, 8, argument, Ghost(n), Tracked(&mut *row)) };
    }
}

/// The addend of an entry. Without one of its own it is in the bytes that the
/// relocation names.
///
/// # Safety
/// As for `target`.
#[inline(always)]
pub unsafe fn addend(kind: u32, base: usize, entry: &Entry) -> (r: usize)
    ensures entry.addend matches Some(a) ==> r == a,
{
    if let Some(a) = entry.addend { return a; }
    let (at, Tracked(row)) = unsafe { target(kind, base, entry.offset, None) };
    stored(kind, at as *const u8, Tracked(&*row))
}

#[inline(always)]
fn stored(kind: u32, at: *const u8, Tracked(row): Tracked<&Row<u8>>) -> (r: usize)
    requires row.holds(at, width(kind, None)),
    ensures r == implicit(kind, *row),
{
    let ghost n = width(kind, None);
    match kind {
        GLOB_DAT | JUMP_SLOT | COPY => 0,
        TLSDESC => unsafe { load(at, 8, Ghost(n), Tracked(row)) },
        _ => match PC32 {
            Some(k) if kind == k => load_half(at, Tracked(row)) as usize,
            _ => unsafe { load(at, 0, Ghost(n), Tracked(row)) },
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

/// The bytes that a relocation names.
///
/// # Safety
/// E6: the file gives `offset` for a relocation of this type, so as many bytes
/// as the type needs are there, may be written and have a value. An entry of an
/// unknown type without an addend has a word there. Nothing else uses the bytes
/// meanwhile.
#[verifier::external_body]
#[inline(always)]
unsafe fn target<'a>(kind: u32, base: usize, offset: usize, size: Option<usize>)
    -> (r: (*mut u8, Tracked<&'a mut Row<u8>>))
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
/// If this is a copy, there is a definition, it has as many bytes as the symbol
/// here, and they are not those of the target. Nothing is said of other types.
#[verifier::external_body]
#[inline(always)]
unsafe fn source<'a>(kind: u32, address: usize, size: Option<usize>) -> (r: (*const u8, Tracked<&'a Row<u8>>))
    ensures
        r.0@.addr == address,
        meaning(kind) is Copy ==> (size matches Some(n) ==> r.1@.holds(r.0, n as int)),
{
    let _ = (kind, size);
    (ptr::with_exposed_provenance(address), Tracked::assume_new())
}

/// Read four bytes.
#[inline(always)]
fn load_half(at: *const u8, Tracked(row): Tracked<&Row<u8>>) -> (r: u32)
    requires row.holds(at, 4),
    ensures r == half(*row),
{
    let ghost n = 4int;
    (get(at, 0, Ghost(n), Tracked(row)) as u32) | (get(at, 1, Ghost(n), Tracked(row)) as u32) << 8
        | (get(at, 2, Ghost(n), Tracked(row)) as u32) << 16 | (get(at, 3, Ghost(n), Tracked(row)) as u32) << 24
}

/// Store four bytes.
#[inline(always)]
fn store_half(at: *mut u8, v: u32, Tracked(row): Tracked<&mut Row<u8>>)
    requires old(row).holds(at as *const u8, 4),
    ensures half(*final(row)) == v,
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

/// Read a word at any alignment.
///
/// # Safety
/// The precondition: its bytes may be read.
#[verifier::external_body]
#[inline(always)]
unsafe fn load(at: *const u8, i: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&Row<u8>>) -> (r: usize)
    requires row.holds(at, n), i + 8 <= n,
    ensures r == word(*row, i as int),
{
    // SAFETY: the precondition.
    unsafe { at.add(i).cast::<usize>().read_unaligned() }
}

/// Store a word at any alignment.
///
/// # Safety
/// The precondition: its bytes may be written.
#[verifier::external_body]
#[inline(always)]
unsafe fn store(at: *mut u8, i: usize, value: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&mut Row<u8>>)
    requires old(row).holds(at as *const u8, n), i + 8 <= n,
    ensures
        final(row).holds(at as *const u8, n), word(*final(row), i as int) == value,
        forall|j: int| 0 <= j < n && !(i <= j < i + 8) ==> #[trigger] final(row).at(j) == old(row).at(j),
{
    // SAFETY: the precondition.
    unsafe { at.add(i).cast::<usize>().write_unaligned(value) }
}

/// Copy bytes. The two permissions cannot be for the same byte.
///
/// # Safety
/// The precondition: they may be read here and written there.
#[verifier::external_body]
#[inline(always)]
unsafe fn copy(from: *const u8, at: *mut u8, n: usize, Tracked(origin): Tracked<&Row<u8>>,
    Tracked(row): Tracked<&mut Row<u8>>)
    requires origin.holds(from, n as int), old(row).holds(at as *const u8, n as int),
    ensures
        final(row).holds(at as *const u8, n as int),
        forall|i: int| 0 <= i < n ==> #[trigger] final(row).at(i) == origin.at(i),
{
    // SAFETY: the precondition.
    unsafe { ptr::copy_nonoverlapping(from, at, n) }
}

}
