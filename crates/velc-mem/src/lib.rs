//! Verified control flow over a byte-addressed memory model. The C entries, which state
//! what their callers promise, and the machine operations of raw.rs are trusted.
use core::ffi::{c_int, c_void};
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

#[allow(dead_code)] // Only specifications use it.
type Image = spec_fn(int) -> Cell;

/// The right to use the memory of one call of a C function. There is one for all its
/// arrays, since they may overlap, and it cannot be copied: what a store changes is
/// changed for every later load. Verified code cannot make one.
///
/// The image is only true of the bytes that can be read.
#[verifier::external_body]
#[allow(dead_code)]
tracked struct Memory { no_copy: vstd::prelude::NoCopy }

impl Memory {
    uninterp spec fn image(self) -> Image;
    uninterp spec fn readable(self) -> spec_fn(int) -> bool;
    uninterp spec fn writable(self) -> spec_fn(int) -> bool;
}

/// What the processor says of itself: CPUID leaf 0 EAX, leaf 1 ECX, leaf 7 EBX, and the
/// register XCR0.
#[cfg(target_arch = "x86_64")]
#[allow(dead_code)]
struct Processor { leaves: u32, ecx: u32, ebx: u32, xcr0: u64 }

/// It is the same for all threads and does not change.
#[cfg(target_arch = "x86_64")]
uninterp spec fn processor() -> Processor;

#[cfg(target_arch = "x86_64")]
spec fn avx2(p: Processor) -> bool {
    p.leaves >= 7 && p.ecx & 0x1c00_0000 == 0x1c00_0000 && p.xcr0 & 6 == 6 && p.ebx & 0x20 == 0x20
}

#[cfg(target_arch = "x86_64")]
spec fn avx512(p: Processor) -> bool {
    avx2(p) && p.xcr0 & 0xe6 == 0xe6 && p.ebx & 0x4001_0000 == 0x4001_0000
}

/// Whether the instructions of a level can be used. 0: SSE2; 1: AVX2 with the state of
/// XMM and YMM; 2: also AVX-512F and BW with masks and ZMM.
#[cfg(target_arch = "x86_64")]
spec fn supported(isa: u8) -> bool {
    isa == 0 || (isa == 1 && avx2(processor())) || (isa == 2 && avx512(processor()))
}

/// Advanced SIMD is part of the base ABI.
#[cfg(target_arch = "aarch64")]
spec fn supported(isa: u8) -> bool { isa == 0 }

#[cfg(any(target_arch = "aarch64", velc_sse2))]
#[inline(always)]
fn platform() -> (r: u8)
    ensures r <= 2, supported(r)
{
    0
}

/// CPUID of a leaf: EAX, EBX and ECX.
///
/// Trusted: one instruction, and that a processor has one answer.
#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
#[verifier::external_body]
#[inline(always)]
fn identify(leaf: u32) -> (r: (u32, u32, u32))
    requires leaf == 0 || leaf == 1 || leaf == 7 && processor().leaves >= 7
    ensures leaf == 0 ==> r.0 == processor().leaves,
        leaf == 1 ==> r.2 == processor().ecx,
        leaf == 7 ==> r.1 == processor().ebx,
{
    raw::cpuid(leaf)
}

/// Trusted: one instruction, which exists if the kernel says so in leaf 1.
#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
#[verifier::external_body]
#[inline(always)]
fn saved_state() -> (r: u64)
    requires processor().ecx & 0x1c00_0000 == 0x1c00_0000
    ensures r == processor().xcr0
{
    // SAFETY: XGETBV requires XSAVE and OSXSAVE.
    unsafe { raw::xcr0() }
}

/// The level that `remember` was told, or 255.
///
/// Trusted: nothing else writes to the variable.
#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
#[verifier::external_body]
#[inline(always)]
fn remembered() -> (r: u8)
    ensures r == 255 || (r <= 2 && supported(r))
{
    raw::LEVEL.load(core::sync::atomic::Ordering::Relaxed)
}

/// A racing first caller stores the same level again.
#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
#[verifier::external_body]
#[inline(always)]
fn remember(level: u8)
    requires level <= 2, supported(level)
{
    raw::LEVEL.store(level, core::sync::atomic::Ordering::Relaxed)
}

#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
#[inline(always)]
fn platform() -> (r: u8)
    ensures r <= 2, supported(r)
{
    let known = remembered();
    if known == 255 { detect() } else { known }
}

/// A *capability level* rather than the one of the build host.
#[cold]
#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
fn detect() -> (r: u8)
    ensures r <= 2, supported(r)
{
    let mut selected = 0u8;
    if identify(0).0 >= 7 && identify(1).2 & 0x1c00_0000 == 0x1c00_0000 {
        let xcr0 = saved_state();
        let flags = identify(7).1;
        if xcr0 & 6 == 6 && flags & 0x20 == 0x20 {
            selected = 1;
            if !cfg!(velc_avx2_max) && xcr0 & 0xe6 == 0xe6 && flags & 0x4001_0000 == 0x4001_0000 {
                selected = 2;
            }
        }
    }
    remember(selected);
    selected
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
    mem: Tracked<Memory>,
}

impl Span {
    spec fn same(self, other: Self) -> bool {
        self.dst == other.dst && self.src == other.src && self.n == other.n
            && self.mem@.readable() == other.mem@.readable() && self.mem@.writable() == other.mem@.writable()
    }

    spec fn image(self) -> Image { self.mem@.image() }

    /// The n bytes from an address on can be read, and end below the last address.
    spec fn reads(self, from: int) -> bool {
        from + self.n <= usize::MAX
            && forall |a: int| from <= a < from + self.n ==> #[trigger] (self.mem@.readable())(a)
    }

    spec fn writes(self, from: int) -> bool {
        from + self.n <= usize::MAX
            && forall |a: int| from <= a < from + self.n ==> #[trigger] (self.mem@.writable())(a)
    }

    /// What a copy needs. The two ranges may overlap.
    spec fn copies(self) -> bool { self.reads(self.s()) && self.writes(self.d()) }

    /// What a comparison needs. Both ranges are only read.
    spec fn compares(self) -> bool { self.reads(self.d()) && self.reads(self.s()) }

    spec fn d(self) -> int { self.dst as usize as int }
    spec fn s(self) -> int { self.src as usize as int }
}

/// The copy as if through a temporary array.
#[inline(always)]
unsafe fn moving(c: &mut Span) -> (r: *mut c_void)
    requires old(c).copies()
    ensures r == old(c).dst as *mut c_void, final(c).same(*old(c)),
        final(c).image() == transfer::moved(old(c).image(), old(c).d(), old(c).s(), 0, old(c).n as int)
{
    unsafe { transfer::move_bytes(c) };
    c.dst as *mut c_void
}

#[inline(always)]
unsafe fn setting(c: &mut Span, value: c_int) -> (r: *mut c_void)
    requires old(c).writes(old(c).d())
    ensures r == old(c).dst as *mut c_void, final(c).same(*old(c)),
        final(c).image() == fill::painted(old(c).image(), old(c).d(), 0, old(c).n as int, value as u8)
{
    unsafe { fill::set_bytes(c, value as u8) };
    c.dst as *mut c_void
}

/// The difference of the first bytes that differ, as unsigned numbers.
#[inline(always)]
unsafe fn comparing(c: &Span) -> (r: i32)
    requires c.compares()
    ensures compare::result(c, r), -255 <= r <= 255,
        (c.n == 0 || c.dst as *const u8 == c.src) ==> r == 0,
{
    let diff = unsafe { compare::compare_bytes(c) };
    proof {
        if diff != 0 {
            let i = choose |i: int| 0 <= i < c.n && compare::prefix(c, i) && !compare::eq(c, i) &&
                diff == (c.image())(c.d() + i).bits as int - (c.image())(c.s() + i).bits as int;
            assert(-255 <= diff <= 255);
            if c.dst as *const u8 == c.src {
                assert(c.d() == c.s());
                assert(compare::eq(c, i));
            }
        }
    }
    diff
}
}

/// The entries make the right to the memory of a call out of what the C caller
/// promises. Verified code cannot call this.
///
/// # Safety
/// The caller has what the verified function that gets the result requires.
#[inline(always)]
unsafe fn lent(dst: *mut u8, src: *const u8, n: usize) -> Span {
    Span {
        dst,
        src,
        n,
        mem: Tracked::assume_new(),
    }
}

/// # Safety
/// The caller provides a writable destination and readable source for n bytes
/// in non-wrapping, disjoint storage. Object representations may have padding.
/// Nobody else uses the destination, or changes the source, during the call.
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.memcpy")]
pub unsafe extern "C" fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    unsafe { moving(&mut lent(dst.cast(), src.cast(), n)) }
}

/// # Safety
/// As for memcpy except the two valid byte ranges may overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memmove(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    unsafe { moving(&mut lent(dst.cast(), src.cast(), n)) }
}

/// # Safety
/// dst is writable for n bytes, and nobody else uses them during the call. Only the low
/// eight bits of value are stored.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memset(dst: *mut c_void, value: c_int, n: usize) -> *mut c_void {
    unsafe { setting(&mut lent(dst.cast(), core::ptr::null(), n), value) }
}

/// # Safety
/// Both ranges are readable for n bytes, and nobody changes them during the call. They
/// may overlap. Their observed bytes are compared unsigned; indeterminate padding has
/// no deterministic comparison guarantee.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int {
    unsafe { comparing(&lent(a as *mut u8, b.cast(), n)) }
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
