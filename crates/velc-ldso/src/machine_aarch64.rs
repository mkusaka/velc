//! What the ABI of AArch64 decides: names, types of relocations, and where
//! thread-local data is.
use super::mapping::{Mapped, Survey};
use super::object::{Dso, PT_LOAD};
use super::plan::within;
#[cfg(verus_keep_ghost)]
use super::records::Phdr;
use super::records::Table;
use vstd::prelude::*;

/// Scripts recognize this C library family by the text below.
pub(crate) const USAGE: &core::ffi::CStr = c"musl libc (aarch64)\nVersion %s\nDynamic Program Loader\nUsage: %s [options] [--] pathname%s\n";
/// The configuration of the system, behind the prefix of the interpreter.
pub(crate) const PATH_FILE: &core::ffi::CStr = c"%.*s/etc/ld-musl-aarch64.path";
/// The ABI of musl has no DT_INIT and DT_FINI functions: only the arrays are
/// called.
pub(crate) const LEGACY_HOOKS: bool = false;

verus! {

pub const ABS64: u32 = 257;
pub const COPY: u32 = 1024;
pub const GLOB_DAT: u32 = 1025;
pub const JUMP_SLOT: u32 = 1026;
pub const RELATIVE: u32 = 1027;
pub const DTPMOD: u32 = 1028;
pub const DTPREL: u32 = 1029;
pub const TPREL: u32 = 1030;
pub const TLSDESC: u32 = 1031;
/// A distance in 32 bits, which this ABI does not have for the linker.
pub const PC32: Option<u32> = None;

/// The same numbers, written out again so that a wrong constant is found.
pub open spec fn meaning(kind: u32) -> super::stores::Meaning {
    use super::stores::Meaning::*;
    if kind == 257 || kind == 1025 || kind == 1026 { Address }
    else if kind == 1024 { Copy }
    else if kind == 1027 { Relative }
    else if kind == 1028 { Module }
    else if kind == 1029 { InBlock }
    else if kind == 1030 { FromThread }
    else if kind == 1031 { Descriptor }
    else { Unknown }
}

/// The imports of code and data, whose places have no addend.
pub open spec fn bare(kind: u32) -> bool {
    kind == 1025 || kind == 1026
}

/// The first slot of a dynamic module in the thread record, relative to TP. The
/// record ends at TP.
pub const FIRST_SLOT: usize = usize::MAX - (2640 - 2368 - 8 - 1);

pub open spec fn first_slot() -> usize {
    0usize.wrapping_sub(264)
}

/// Bytes above TP that belong to the ABI. Thread-local data follows.
pub const TLS_START: usize = 16;

// A file is believed, as musl does.

pub const LARGEST: usize = usize::MAX;

/// The segments are not remembered.
pub type Spans = ();

pub const fn no_spans() -> Spans {}

/// Nothing is known about the segments.
pub open spec fn arranged(_h: Seq<Phdr>, _size: int, _page: int) -> bool {
    true
}

#[inline(always)]
pub fn mappable(_fd: i32, _table: &Table, _page: usize) -> Option<usize> {
    Some(0)
}

#[inline(always)]
pub fn reach(_table: &Table, _at: usize, _low: usize, len: usize) -> (r: Option<usize>)
    ensures r == Some(len),
{
    Some(len)
}

/// # Safety
/// None; the other machines have a condition.
#[inline(always)]
pub unsafe fn admits(_table: &Table, _size: usize, _page: usize, _m: &Mapped, _s: &Survey, _spans: &mut Spans) -> Option<bool> {
    Some(true)
}

}

pub(crate) use super::plan::tls_place;

/// The other machines look at a program and its entry, at the source of a copy and at
/// the functions that an object gives to be called.
#[inline(always)]
pub(crate) unsafe fn program(_d: &mut Dso, _interpreter: usize) -> bool {
    true
}
#[inline(always)]
pub(crate) unsafe fn record(_d: &mut Dso) -> bool {
    true
}
#[inline(always)]
pub(crate) unsafe fn forget(_d: *mut Dso) {}
#[inline(always)]
pub(crate) unsafe fn copyable(_d: *const Dso, _at: usize, _n: usize) -> bool {
    true
}
#[inline(always)]
pub(crate) unsafe fn callable(_d: *mut Dso) -> bool {
    true
}
#[inline(always)]
pub(crate) unsafe fn enters(_d: *const Dso, _at: usize) -> bool {
    true
}

/// Whether a segment of the object has this address.
pub(crate) unsafe fn contains(d: *const Dso, at: usize) -> bool {
    // SAFETY: the object is recorded.
    unsafe {
        let mut headers = Dso::headers(d);
        while let Some(h) = headers.next() {
            if h.kind == PT_LOAD && within(at, (*d).base.wrapping_add(h.vaddr), h.memsz) {
                return true;
            }
        }
    }
    false
}

/// Whether one segment says that these bytes of the object can be written.
pub(crate) unsafe fn writable(d: *const Dso, at: usize, n: usize) -> bool {
    // SAFETY: the object is recorded.
    unsafe {
        let mut headers = Dso::headers(d);
        while let Some(h) = headers.next() {
            let from = at.wrapping_sub((*d).base.wrapping_add(h.vaddr));
            if h.kind == PT_LOAD && h.flags & 2 != 0 && from < h.memsz && n <= h.memsz - from {
                return true;
            }
        }
    }
    false
}
