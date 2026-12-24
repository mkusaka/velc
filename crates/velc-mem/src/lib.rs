//! Verified control flow over a byte-addressed memory model. The ABI adapters
//! and the fixed-width machine operations in raw.rs form the trust boundary.
use core::ffi::c_void;
use vstd::prelude::*;

mod compare;
mod extra;
mod fill;
#[cfg(target_arch = "x86_64")]
mod raw;
#[cfg(target_arch = "aarch64")]
#[path = "raw_aarch64.rs"]
mod raw;
mod transfer;

verus! {
#[verifier::external_type_specification]
#[allow(dead_code)]
pub struct CVoidSpec(core::ffi::c_void);
/// Model byte. Copies preserve not just an observed value but initialization
/// and abstract provenance. Padding bytes need not be initialized.
#[allow(dead_code)]
struct Cell {
    bits: u8,
    initialized: bool,
    provenance: int,
}

type Image = spec_fn(int) -> Cell;

/// Process capability is trusted, but its use is checked on every path.
uninterp spec fn supported(isa: u8) -> bool;

#[verifier::external_body]
#[inline(always)]
fn platform() -> (r: u8)
    ensures r <= 2, supported(r)
{
    raw::level()
}

/// Tell the compiler which side of a branch to move out of the way. This has no
/// meaning for the program and therefore no contract.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
pub(crate) fn unlikely() {
    core::hint::cold_path()
}

/// All logical addresses, including those outside both ranges, are modeled.
/// Partially overlapping views refer to a *single* original snapshot.
struct Span {
    dst: *mut u8,
    src: *const u8,
    n: usize,
    #[allow(dead_code)]
    mem: Ghost<Image>,
}

impl Span {
    spec fn same(self, other: Self) -> bool {
        self.dst == other.dst && self.src == other.src && self.n == other.n
    }

    spec fn d(self) -> int { self.dst as usize as int }
    spec fn s(self) -> int { self.src as usize as int }
}
// Associate a valid C call with its abstract pre-operation memory image.
// The C caller supplies readable/writable, appropriately aliased ranges as
// required by the specific API. The association itself is erased and trusted;
// all coordinate and result relationships below are checked.
#[verifier::external_body]
#[inline(always)]
unsafe fn associate(dst: *mut u8, src: *const u8, n: usize) -> (span: Span)
    ensures span.dst == dst, span.src == src, span.n == n,
{
    Span { dst, src, n, mem: Ghost::assume_new() }
}

/// # Safety
/// The caller provides a writable destination and readable source for n bytes
/// in non-wrapping, disjoint storage. Object representations may have padding.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.memcpy")]
pub unsafe extern "C" fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> (r: *mut c_void)
    ensures r == dst
{
    let mut c = unsafe { associate(dst as *mut u8, src as *const u8, n) };
    let ghost before = c.mem@;
    // SAFETY: disjoint ranges satisfy the stronger overlap-permitting contract.
    unsafe { transfer::move_bytes(&mut c) };
    proof {
        assert(c.mem@ == transfer::moved(before, dst as usize as int, src as usize as int, 0, n as int));
    }
    dst
}

/// # Safety
/// As for memcpy except the two valid byte ranges may overlap.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memmove(dst: *mut c_void, src: *const c_void, n: usize) -> (r: *mut c_void)
    ensures r == dst
{
    let mut c = unsafe { associate(dst as *mut u8, src as *const u8, n) };
    let ghost before = c.mem@;
    unsafe { transfer::move_bytes(&mut c) };
    proof {
        assert(c.mem@ == transfer::moved(before, dst as usize as int, src as usize as int, 0, n as int));
    }
    dst
}

/// # Safety
/// dst is writable for n bytes. Only the low eight bits of value are stored.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memset(dst: *mut c_void, value: i32, n: usize) -> (r: *mut c_void)
    ensures r == dst
{
    let mut c = unsafe { associate(dst as *mut u8, core::ptr::null(), n) };
    let ghost before = c.mem@;
    unsafe { fill::set_bytes(&mut c, value as u8) };
    proof {
        assert(c.mem@ == fill::painted(before, dst as usize as int, 0, n as int, value as u8));
    }
    dst
}

/// # Safety
/// Both ranges are readable for n bytes. Their observed bytes are compared
/// unsigned; indeterminate padding has no deterministic comparison guarantee.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> (r: i32)
    ensures -255 <= r <= 255, (n == 0 || a == b) ==> r == 0,
{
    let c = unsafe { associate(a as *mut u8, b as *const u8, n) };
    let diff = unsafe { compare::compare_bytes(&c) };
    proof {
        assert(c.d() == a as usize as int && c.s() == b as usize as int && c.n == n);
        assert(compare::result(&c, diff));
        if diff!=0 {
            let i=choose |i:int| 0<=i<c.n && compare::prefix(&c,i) && !compare::eq(&c,i) &&
                diff==(c.mem@)(c.d()+i).bits as int - (c.mem@)(c.s()+i).bits as int;
            assert(-255<=diff<=255);
            if a==b {
                assert(c.d()==c.s());
                assert(compare::eq(&c,i));
            }
        }

    }
    diff
}
}

#[cfg(test)]
mod tests;

// Raw observations do not construct a Rust u8 reference over potentially
// uninitialized bytes of a foreign object representation.
#[inline(always)]
pub(crate) unsafe fn sample(p: *const u8) -> u8 {
    unsafe { raw::byte(p) }
}
/// Whether none of 16 readable bytes is equal to key.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(crate) unsafe fn group_lacks(p: *const u8, key: u8) -> bool {
    unsafe { raw::equal_mask16(p, key) == 0 }
}
