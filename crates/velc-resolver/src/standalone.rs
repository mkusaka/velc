#![no_std]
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
mod name;
mod query;
mod transport;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;

use vstd::prelude::*;

pub(crate) const AF_UNSPEC: i32 = 0;
pub(crate) const EAI_NONAME: i32 = -2;
pub(crate) const EAI_AGAIN: i32 = -3;
pub(crate) const EAI_FAIL: i32 = -4;
pub(crate) const EAI_NODATA: i32 = -5;
pub(crate) const EAI_SYSTEM: i32 = -11;
pub(crate) const MAPPED_PREFIX: [u8; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff];

verus! {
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
}
}
impl Address {
    pub(crate) const EMPTY: Self = Self {
        family: 0,
        scope: 0,
        bytes: [0; 16],
        key: 0,
    };
    /// The IPv6 form of the address; IPv4 becomes v4-mapped.
    pub(crate) fn wide(&self) -> [u8; 16] {
        if self.family != AF_INET {
            return self.bytes;
        }
        let mut out = [0; 16];
        for (to, from) in out.iter_mut().zip(MAPPED_PREFIX.iter().chain(&self.bytes)) {
            *to = *from;
        }
        out
    }
}
const _: () = assert!(size_of::<Address>() == 28);
