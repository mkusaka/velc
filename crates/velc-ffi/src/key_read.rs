//! Read-only witnesses for a machine byte mask over C storage.
use vstd::prelude::*;

verus! {
/// The observed bits, initialization and abstract provenance of an object byte.
#[allow(dead_code)]
pub(crate) struct Cell {
    pub(crate) bits: u8,
    pub(crate) initialized: bool,
    pub(crate) provenance: int,
}

#[allow(dead_code)]
pub(crate) type Image = spec_fn(int) -> Cell;

/// One noncopyable right covers all memory of a call, including overlapping ranges.
/// The image is only true of readable bytes.
#[verifier::external_body]
#[allow(dead_code)]
pub(crate) tracked struct Memory { no_copy: vstd::prelude::NoCopy }

impl Memory {
    pub(crate) uninterp spec fn image(self) -> Image;
    pub(crate) uninterp spec fn readable(self) -> spec_fn(int) -> bool;
    pub(crate) uninterp spec fn writable(self) -> spec_fn(int) -> bool;
}

#[allow(dead_code)]
pub(crate) tracked enum KeyRead<'a> {
    Span { tracked memory: &'a Memory },
    String { tracked bytes: &'a Map<int, vstd::raw_ptr::PointsTo<u8>>, ghost from: int,
        ghost base: *const u8, ghost view: Seq<u8> },
}

impl<'a> KeyRead<'a> {
    pub(crate) open spec fn key_reads(self, at: int) -> bool {
        match self {
            KeyRead::Span { memory } => (memory.readable())(at),
            KeyRead::String { bytes, from, base, view } => {
                let k = at - base@.addr;
                let i = from + k;
                &&& 0 <= k < view.len() && bytes.dom().contains(i)
                &&& bytes[i].ptr()@.addr == at && bytes[i].ptr()@.provenance == base@.provenance
                &&& bytes[i].is_init() && bytes[i].value() == view[k]
            },
        }
    }

    pub(crate) open spec fn key_value(self, at: int) -> u8 {
        match self {
            KeyRead::Span { memory } => (memory.image())(at).bits,
            KeyRead::String { base, view, .. } => view[at - base@.addr],
        }
    }
}
}
