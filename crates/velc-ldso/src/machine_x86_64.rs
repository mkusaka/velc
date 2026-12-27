//! What the ABI of x86-64 decides: names, types of relocations, and where
//! thread-local data is.
use vstd::prelude::*;

/// Scripts recognize this C library family by the text below.
pub(crate) const USAGE: &core::ffi::CStr = c"musl libc (x86_64)\nVersion %s\nDynamic Program Loader\nUsage: %s [options] [--] pathname%s\n";
/// The configuration of the system, behind the prefix of the interpreter.
pub(crate) const PATH_FILE: &core::ffi::CStr = c"%.*s/etc/ld-musl-x86_64.path";
/// DT_INIT is called before the array of an object, and DT_FINI after it.
pub(crate) const LEGACY_HOOKS: bool = true;

verus! {

pub const ABS64: u32 = 1;
pub const COPY: u32 = 5;
pub const GLOB_DAT: u32 = 6;
pub const JUMP_SLOT: u32 = 7;
pub const RELATIVE: u32 = 8;
pub const DTPMOD: u32 = 16;
pub const DTPREL: u32 = 17;
pub const TPREL: u32 = 18;
pub const TLSDESC: u32 = 36;
/// The distance to the definition, in 32 bits.
pub const PC32: Option<u32> = Some(2);

/// The same numbers, written out again so that a wrong constant is found.
pub open spec fn meaning(kind: u32) -> super::stores::Meaning {
    use super::stores::Meaning::*;
    if kind == 1 || kind == 6 || kind == 7 { Address }
    else if kind == 2 { Distance }
    else if kind == 5 { Copy }
    else if kind == 8 { Relative }
    else if kind == 16 { Module }
    else if kind == 17 { InBlock }
    else if kind == 18 { FromThread }
    else if kind == 36 { Descriptor }
    else { Unknown }
}

/// The imports of code and data, whose places have no addend.
pub open spec fn bare(kind: u32) -> bool {
    kind == 6 || kind == 7
}

/// The first slot of a dynamic module in the thread record, relative to TP. The
/// record starts at TP.
pub const FIRST_SLOT: usize = 2368 + 8;

pub open spec fn first_slot() -> usize {
    2376
}

/// Thread-local data ends at TP.
pub const TLS_START: usize = 0;

/// Bytes of the address space of a process.
pub const LARGEST: usize = 0x8000_0000_0000;

}

#[cfg(verus_keep_ghost)]
pub(crate) use super::audit::arranged;
pub(crate) use super::audit::{
    Spans, admits, callable, contains, copyable, enters, forget, mappable, no_spans, program,
    reach, record, writable,
};
pub(crate) use super::plan::tls_below as tls_place;
