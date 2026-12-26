//! What the ABI of AArch64 decides: names, types of relocations, and where
//! thread-local data is.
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

}

pub(crate) use super::plan::tls_place;
