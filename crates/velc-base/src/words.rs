//! The words that the contracts use. Their meaning is the text here.
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{PtrData, ptr_mut_from_data};

verus! {

/// Byte offset of `errno` in the installed thread record.
pub const ERRNO_OFFSET: usize = 52;

/// The address of the calling thread's `errno` field, regardless of its contents.
/// This gives no read or write permission and does not rule out access by other threads.
#[inline(always)]
pub uninterp spec fn errno_field(at: *mut i32) -> bool;

/// An address within the installed TLS record, retaining its provenance.
#[inline(always)]
pub open spec fn tls_offset(p: *mut u8, delta: int) -> *mut u8 {
    ptr_mut_from_data(PtrData { addr: (p@.addr as int + delta) as usize, ..p@ })
}

#[inline(always)]
pub open spec fn record_errno(p: *mut u8) -> bool {
    errno_field(tls_offset(p, ERRNO_OFFSET as int) as *mut i32)
}

/// A string that ends with a zero: every byte up to the zero can be read, and nobody
/// writes to one of them during the call.
#[inline(always)]
pub uninterp spec fn terminated(text: *const core::ffi::c_char) -> bool;

}
