//! The right to use the memory of an image, and where it comes from.
//!
//! A range of numbers says nothing about memory. Every `Span` therefore
//! carries the `Space` that it lies in, and each access has to show that its
//! bytes are some that this space has. A space comes from nothing only in the
//! functions here, each of which names who promises the memory.
#![allow(unused_braces)] // `global` puts them there.
#[cfg(verus_keep_ghost)]
use super::layout::{Header, PAGE, Program};
use vstd::prelude::*;
verus! {

global size_of usize == 8;

/// Memory that the kernel or a C caller gave to the loader. No byte is both
/// `fixed` and `open`.
#[verifier::external_body]
pub tracked struct Space {}

impl Space {
    /// This byte can be read, and it never changes while the space is used.
    pub uninterp spec fn fixed(self, p: int) -> bool;

    /// This byte can be read and written, and only the loader does so until
    /// the program runs. A store into a sealed page ends the process.
    pub uninterp spec fn open(self, p: int) -> bool;

    /// The value of a fixed byte.
    pub uninterp spec fn byte(self, p: usize) -> u8;

    /// The records that fixed bytes make.
    pub uninterp spec fn header(self, p: int) -> Header;

    pub uninterp spec fn program(self, p: int) -> Program;

    pub open spec fn text(self, lo: int, hi: int) -> bool {
        forall|p: int| lo <= p < hi ==> #[trigger] self.fixed(p)
    }

    pub open spec fn cells(self, lo: int, hi: int) -> bool {
        forall|p: int| lo <= p < hi ==> #[trigger] self.open(p)
    }

    /// The file header at `base` and the program headers right behind it.
    pub open spec fn headed(self, base: int) -> bool {
        self.text(base, base + 64 + 56 * self.header(base).phnum)
    }

    /// The whole pages of a segment that is loaded at `base`.
    pub open spec fn segment(self, base: int, x: Program) -> bool {
        let lo = page_floor(base + x.vaddr);
        let hi = page_ceil(base + x.vaddr + x.memsz);
        &&& x.flags == 4 || x.flags == 5 ==> self.text(lo, hi)
        &&& x.flags == 6 ==> self.cells(lo, hi)
    }

    /// The segments that the program headers name are there.
    pub open spec fn loaded(self, base: int) -> bool {
        forall|i: int| 0 <= i < self.header(base).phnum && (#[trigger] self.program(base + 64 + 56 * i)).typ == 1 ==>
            self.segment(base, self.program(base + 64 + 56 * i))
    }
}

pub open spec fn page_floor(p: int) -> int { p - p % (PAGE as int) }

pub open spec fn page_ceil(p: int) -> int { page_floor(p + PAGE - 1) }

/// Whole pages have all pages of a range that lies in them.
pub proof fn whole_pages(lo: int, hi: int, from: int, to: int)
    requires lo % (PAGE as int) == 0, hi % (PAGE as int) == 0, lo <= from, to <= hi,
    ensures lo <= page_floor(from), page_ceil(to) <= hi,
{
}

/// An image that the kernel mapped: the program, its interpreter or the vDSO.
///
/// # Safety
/// The kernel mapped an ELF file at `base` as its program headers say. They are
/// behind the file header, in a segment that nobody can write.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn kernel_image(base: usize) -> (r: Tracked<&'static Space>)
    ensures r@.headed(base as int), r@.loaded(base as int),
{
    let _ = base;
    Tracked::assume_new()
}

/// A string of a C caller, or one that the loader made, with its zero byte.
///
/// # Safety
/// The `n` bytes at `p` are there, and nobody changes them while the space is
/// used.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn string(p: usize, n: usize) -> (r: Tracked<&'static Space>)
    ensures r@.text(p as int, p + n),
{
    let _ = (p, n);
    Tracked::assume_new()
}

}
