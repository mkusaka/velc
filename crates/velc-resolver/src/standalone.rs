#![no_std]
// Verus reasons over explicit branches and indices.
#![allow(
    clippy::assign_op_pattern,
    clippy::collapsible_if,
    clippy::manual_map,
    clippy::manual_range_contains,
    clippy::manual_swap,
    clippy::too_many_arguments
)]
#![deny(unsafe_op_in_unsafe_fn)]
//! DNS client: the `res_*` query functions and the static-buffer host lookup
//! family. Forward lookups try literals, /etc/hosts and then DNS with the
//! /etc/resolv.conf search list. Reverse lookups try /etc/hosts, PTR records
//! and then the numeric form.
//!
//! The hidden `__velc_lookup_name`, `__velc_reverse_name`,
//! `__velc_gethostbyname2_r` and `__velc_gethostbyaddr_r` are the complete
//! versions of lookups that velc-netdb limits to literals and local files.
mod conf;
mod hostent;
mod kernel;
mod name;
mod query;
mod transport;

#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-contract/src/files.rs"]
mod files;
#[path = "../../velc-gate/src/lib.rs"]
mod gate;
#[path = "../../velc-regex/src/heap.rs"]
mod heap;

use vstd::prelude::*;

verus! {
pub const AF_UNSPEC: i32 = 0;
pub const EAI_NONAME: i32 = -2;
pub const EAI_AGAIN: i32 = -3;
pub const EAI_FAIL: i32 = -4;
pub const EAI_NODATA: i32 = -5;
pub const EAI_SYSTEM: i32 = -11;
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;
pub const MAX_ADDRESSES: usize = 48;

/// One lookup result. The layout is that of the reference's `struct address`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Address {
    pub(crate) family: i32,
    pub(crate) scope: u32,
    pub(crate) bytes: [u8; 16],
    pub(crate) key: i32,
}
impl Address {
    pub(crate) const fn empty() -> (r: Self)
        ensures r.family == 0, r.scope == 0, r.key == 0, r.bytes@ == Seq::new(16, |i: int| 0u8),
    {
        let r = Address { family: 0, scope: 0, bytes: [0; 16], key: 0 };
        assert(r.bytes@ =~= Seq::new(16, |i: int| 0u8));
        r
    }
    /// The first bytes of `bytes`, up to 16, followed by zeros.
    pub(crate) fn new(family: i32, bytes: &[u8]) -> (r: Self)
        ensures r.family == family, r.scope == 0, r.key == 0,
            forall|i: int| 0 <= i < 16 ==> #[trigger] r.bytes[i] == if i < bytes.len() { bytes@[i] } else { 0 },
    {
        let mut out = [0u8; 16];
        let mut i = 0usize;
        while i < 16
            invariant i <= 16,
                forall|j: int| 0 <= j < 16 ==> #[trigger] out[j] == if j < i && j < bytes.len() { bytes@[j] } else { 0 },
            ensures i == 16 || i >= bytes.len(),
                forall|j: int| 0 <= j < 16 ==> #[trigger] out[j] == if j < i && j < bytes.len() { bytes@[j] } else { 0 },
            decreases 16 - i,
        {
            let Some(&b) = bytes.get(i) else { break; };
            out[i] = b;
            i += 1;
        }
        Address { family, scope: 0, bytes: out, key: 0 }
    }
    /// The IPv6 form of the address; IPv4 becomes v4-mapped.
    pub(crate) fn wide(&self) -> (r: [u8; 16])
        ensures r@ == transport::wide_form(*self),
    {
        if self.family != AF_INET { return self.bytes; }
        let b = &self.bytes;
        let out = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, b[0], b[1], b[2], b[3]];
        assert(out@ =~= transport::wide_form(*self));
        out
    }
}
}
const _: () = assert!(size_of::<Address>() == 28);
