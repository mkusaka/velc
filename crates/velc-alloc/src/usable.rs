//! The pinned musl ABI reports requested/nominal size, not spare capacity.
use vstd::prelude::*;

verus! {

#[allow(dead_code)]
ghost struct OwnedHeader {
    payload: *mut u8,
    head: usize,
    nominal: usize,
    capacity: usize,
}

// A live caller supplies the current pointer of a velc allocation, without
// racing a free or resize. This adapter introduces that external ownership
// and its layout fact; it performs no runtime reads and does not validate C.
#[verifier::external_body]
#[inline(always)]
unsafe fn assume_owned(_p: *mut u8) -> (r: Ghost<OwnedHeader>)
    requires _p@.addr != 0,
    ensures r@.payload == _p, r@.head as int + 24 == _p@.addr,
        r@.head % 8 == 0, r@.nominal <= r@.capacity,
{
    Ghost::assume_new()
}

#[verifier::external_body]
#[inline(always)]
unsafe fn read_nominal(p: *mut u8, addr: usize, Ghost(h): Ghost<OwnedHeader>) -> (r: usize)
    requires h.payload == p, addr as int == h.head as int + 16,
        addr < p@.addr, addr % 8 == 0,
    ensures r == h.nominal,
{
    // Reuse the C allocation's pointer provenance, not a pointer from an integer.
    unsafe { p.with_addr(addr).cast::<usize>().read() }
}

#[inline]
unsafe fn read_live(p: *mut u8, Ghost(h): Ghost<OwnedHeader>) -> (r: usize)
    requires h.payload == p, h.head as int + 24 == p@.addr,
        h.head % 8 == 0, h.nominal <= h.capacity,
    ensures r == h.nominal, r <= h.capacity,
{
    let addr = p as usize - 8;
    assert(addr as int == h.head as int + 16);
    unsafe { read_nominal(p, addr, Ghost(h)) }
}

#[inline]
pub(super) unsafe fn lookup(p: *mut u8) -> (r: usize)
    ensures p@.addr == 0 ==> r == 0,
{
    if p as usize == 0 { return 0; }
    let Ghost(h) = unsafe { assume_owned(p) };
    unsafe { read_live(p, Ghost(h)) }
}

}
