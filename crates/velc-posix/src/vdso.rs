//! The clock function of the vDSO, found as musl does. The image comes from the
//! kernel, but every offset taken from it is still checked before it is read.
use core::sync::atomic::{AtomicUsize, Ordering};
use vstd::prelude::*;

unsafe extern "C" {
    fn __getauxval(key: usize) -> usize;
    fn __errno_location() -> *mut i32;
}

#[cfg(target_arch = "aarch64")]
const NAME: &[u8] = b"__kernel_clock_gettime";
#[cfg(target_arch = "aarch64")]
const VERSION: &[u8] = b"LINUX_2.6.39";
#[cfg(target_arch = "x86_64")]
const NAME: &[u8] = b"__vdso_clock_gettime";
#[cfg(target_arch = "x86_64")]
const VERSION: &[u8] = b"LINUX_2.6";

const SYSINFO_EHDR: usize = 33;
const NONE: usize = 1;
/// Zero before the first call, NONE without a usable vDSO, else the function.
static CLOCK: AtomicUsize = AtomicUsize::new(0);

verus! {
const HEADER: usize = 4096;

/// `size` readable bytes at `base`.
#[derive(Copy, Clone)]
struct Image { base: usize, size: usize }

impl Image {
    spec fn valid(self) -> bool { self.base + self.size <= usize::MAX }
    spec fn has(self, at: usize, n: int) -> bool { at + n <= self.size }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn load(image: Image, at: usize) -> (r: u8)
    requires image.valid(), image.has(at, 1)
{
    unsafe { core::ptr::with_exposed_provenance::<u8>(image.base + at).read() }
}

/// The little-endian value of `n` bytes, or zero if they are not in the image.
unsafe fn get(image: Image, at: usize, n: usize) -> (r: usize)
    requires image.valid(), n <= 8
{
    if at > image.size || image.size - at < n { return 0; }
    let mut value = 0usize;
    let mut i = n;
    while i > 0
        invariant i <= n <= 8, image.valid(), image.has(at, n as int)
        decreases i
    {
        i -= 1;
        value = (value << 8) | unsafe { load(image, at + i) } as usize;
    }
    value
}

/// Whether the terminated string at `at` is `text`.
unsafe fn same(image: Image, at: usize, text: &[u8]) -> (r: bool)
    requires image.valid()
    ensures r ==> at + text.len() < image.size
{
    if at >= image.size || image.size - at <= text.len() { return false; }
    let mut i = 0usize;
    while i < text.len()
        invariant i <= text.len(), image.valid(), at + text.len() < image.size
        decreases text.len() - i
    {
        if unsafe { load(image, at + i) } != text[i] { return false; }
        i += 1;
    }
    unsafe { load(image, at + i) == 0 }
}

/// The number of symbols that a GNU hash table describes.
unsafe fn gnu_count(image: Image, table: usize) -> (r: usize)
    requires image.valid()
{
    let buckets = unsafe { get(image, table, 4) };
    let first = unsafe { get(image, table.wrapping_add(4), 4) };
    let bloom = unsafe { get(image, table.wrapping_add(8), 4) };
    let start = table.wrapping_add(16).wrapping_add(bloom.wrapping_mul(8));
    if buckets > image.size { return 0; }
    let mut last = 0usize;
    let mut i = 0usize;
    while i < buckets
        invariant i <= buckets <= image.size, image.valid()
        decreases buckets - i
    {
        let head = unsafe { get(image, start.wrapping_add(i.wrapping_mul(4)), 4) };
        if head > last { last = head; }
        i += 1;
    }
    if last == 0 || last < first { return 0; }
    let chain = start.wrapping_add(buckets.wrapping_mul(4));
    while last < image.size
        invariant image.valid()
        decreases image.size - last
    {
        let hash = unsafe { get(image, chain.wrapping_add((last.wrapping_sub(first)).wrapping_mul(4)), 4) };
        last += 1;
        if hash & 1 != 0 { return last; }
    }
    0
}

/// Whether definition `index` names `text`.
unsafe fn version(image: Image, table: usize, strings: usize, index: usize, text: &[u8]) -> (r: bool)
    requires image.valid()
{
    let mut at = table;
    let mut left = 64usize;
    while left > 0
        invariant image.valid()
        decreases left
    {
        let flags = unsafe { get(image, at.wrapping_add(2), 2) };
        let number = unsafe { get(image, at.wrapping_add(4), 2) };
        if flags & 1 == 0 && number & 0x7fff == index & 0x7fff {
            let names = at.wrapping_add(unsafe { get(image, at.wrapping_add(12), 4) });
            let name = unsafe { get(image, names, 4) };
            return unsafe { same(image, strings.wrapping_add(name), text) };
        }
        let next = unsafe { get(image, at.wrapping_add(16), 4) };
        if next == 0 { return false; }
        at = at.wrapping_add(next);
        left -= 1;
    }
    false
}

/// The offset in the image of the function `name` of version `text`.
unsafe fn find(base: usize, name: &[u8], text: &[u8]) -> (r: Option<(usize, Image)>)
    requires base + HEADER <= usize::MAX
    ensures r.is_some() ==> r.unwrap().1.base == base && r.unwrap().0 < r.unwrap().1.size
{
    let head = Image { base, size: HEADER };
    let table = unsafe { get(head, 32, 8) };
    let step = unsafe { get(head, 54, 2) };
    let count = unsafe { get(head, 56, 2) };
    let mut image = head;
    let mut bias = 0usize;
    let mut dynamic = 0usize;
    let mut i = 0usize;
    while i < count
        invariant i <= count, head.valid(), head.base == base, image.valid(), image.base == base
        decreases count - i
    {
        let p = table.wrapping_add(i.wrapping_mul(step));
        let kind = unsafe { get(head, p, 4) };
        let offset = unsafe { get(head, p.wrapping_add(8), 8) };
        if kind == 1 {
            let size = unsafe { get(head, p.wrapping_add(40), 8) };
            if offset != 0 || size > usize::MAX - base { return None; }
            bias = unsafe { get(head, p.wrapping_add(16), 8) };
            image = Image { base, size };
        } else if kind == 2 {
            dynamic = offset;
        }
        i += 1;
    }
    if dynamic == 0 { return None; }
    let (mut strings, mut symbols, mut sysv, mut gnu, mut versions, mut definitions) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut at = dynamic;
    while at < image.size && image.size - at >= 16
        invariant image.valid(), image.base == base
        decreases image.size - at
    {
        let tag = unsafe { get(image, at, 8) };
        let value = unsafe { get(image, at + 8, 8) }.wrapping_sub(bias);
        if tag == 0 { break; }
        if tag == 5 { strings = value; }
        else if tag == 6 { symbols = value; }
        else if tag == 4 { sysv = value; }
        else if tag == 0x6fff_fef5 { gnu = value; }
        else if tag == 0x6fff_fff0 { versions = value; }
        else if tag == 0x6fff_fffc { definitions = value; }
        at += 16;
    }
    if strings == 0 || symbols == 0 { return None; }
    let count = if sysv != 0 { unsafe { get(image, sysv.wrapping_add(4), 4) } }
        else if gnu != 0 { unsafe { gnu_count(image, gnu) } }
        else { 0 };
    let mut i = 0usize;
    while i < count
        invariant i <= count, image.valid(), image.base == base
        decreases count - i
    {
        let s = symbols.wrapping_add(i.wrapping_mul(24));
        let info = unsafe { get(image, s.wrapping_add(4), 1) };
        let (kind, bind) = (info & 15, info >> 4);
        if (kind == 0 || kind == 2) && (bind == 1 || bind == 2 || bind == 10)
            && unsafe { get(image, s.wrapping_add(6), 2) } != 0
            && unsafe { same(image, strings.wrapping_add(get(image, s, 4)), name) }
        {
            let index = unsafe { get(image, versions.wrapping_add(i.wrapping_mul(2)), 2) };
            if versions == 0 || definitions == 0
                || unsafe { version(image, definitions, strings, index, text) }
            {
                let value = unsafe { get(image, s.wrapping_add(8), 8) }.wrapping_sub(bias);
                return if value < image.size { Some((value, image)) } else { None };
            }
        }
        i += 1;
    }
    None
}
}

#[cold]
#[inline(never)]
fn init() -> usize {
    // __getauxval reports a missing entry in errno, which a clock must keep.
    let base = unsafe {
        let errno = __errno_location();
        let saved = errno.read();
        let base = __getauxval(SYSINFO_EHDR);
        errno.write(saved);
        base
    };
    let mut found = NONE;
    if base != 0
        && base <= usize::MAX - HEADER
        && let Some((offset, image)) = unsafe { find(base, NAME, VERSION) }
    {
        found = image.base + offset;
    }
    // Threads that race here find the same address.
    CLOCK.store(found, Ordering::Relaxed);
    found
}

/// The kernel's result, or None if only a system call can answer.
#[inline(always)]
pub(crate) fn clock_gettime(clock: i32, out: *mut crate::posix::Timespec) -> Option<i32> {
    let mut entry = CLOCK.load(Ordering::Relaxed);
    if entry <= NONE {
        if entry == 0 {
            entry = init();
        }
        if entry == NONE {
            return None;
        }
    }
    type Clock = unsafe extern "C" fn(i32, *mut crate::posix::Timespec) -> i32;
    // SAFETY: init found this function of the kernel, which has this signature.
    let call: Clock =
        unsafe { core::mem::transmute(core::ptr::with_exposed_provenance::<()>(entry)) };
    Some(unsafe { call(clock, out) })
}
