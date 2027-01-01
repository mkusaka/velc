//! The words that the contracts use. Their meaning is the text here.
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{PtrData, ptr_mut_from_data};

verus! {

/// Byte offset of `errno` in the installed thread record.
pub const ERRNO_OFFSET: usize = 52;

/// This is the `errno` of the thread that made the call: aligned, with a value, and no
/// other thread uses it as long as the thread runs. It is a fact about the place and no right
/// to use it, since every thread could know it; that is `Mine` in `errno.rs`.
#[inline(always)]
pub uninterp spec fn own_errno(at: *mut i32) -> bool;

/// An address within the installed TLS record, retaining its provenance.
#[inline(always)]
pub open spec fn tls_offset(p: *mut u8, delta: int) -> *mut u8 {
    ptr_mut_from_data(PtrData { addr: (p@.addr as int + delta) as usize, ..p@ })
}

#[inline(always)]
pub open spec fn record_errno(p: *mut u8) -> bool {
    own_errno(tls_offset(p, ERRNO_OFFSET as int) as *mut i32)
}

/// A string that ends with a zero: every byte up to the zero can be read, and nobody
/// writes to one of them during the call.
#[inline(always)]
pub uninterp spec fn terminated(text: *const core::ffi::c_char) -> bool;

}
