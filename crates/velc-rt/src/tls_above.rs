//! Checked TLS variant I geometry for AArch64, and `stride` for both targets.
//!
//! `[ private record | TP | 16-byte ABI gap | padding | TLS image ]`
//! The record keeps the field offsets used by the shared runtime; only its
//! position relative to the thread pointer and the image differs from x86_64.
#[cfg(all(verus_keep_ghost, target_arch = "aarch64"))]
use super::startup_checks::MIN_TP_ALIGN;
#[cfg(target_arch = "aarch64")]
use super::startup_checks::TCB_BYTES;
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::div_mod::*;
use vstd::prelude::*;

verus! {

#[cfg(target_arch = "aarch64")]
pub(super) const GAP: usize = 16;

#[cfg(target_arch = "aarch64")]
/// Distance from TP to the image: the least value >= GAP that is congruent
/// to the segment address modulo its alignment, as the static linker assumes.
pub(super) fn image_offset(vaddr: usize, align: usize) -> (r: Option<usize>)
    requires align > 0,
    ensures
        r.is_some() <==> vaddr >= GAP && GAP as int + (vaddr as int - GAP as int) % (align as int) <= usize::MAX,
        r.is_some() ==> GAP <= r.unwrap() && (r.unwrap() as int) < GAP as int + align as int
            && r.unwrap() as int == GAP as int + (vaddr as int - GAP as int) % (align as int),
{
    // The explicit zero test removes the freestanding divide-panic dependency.
    if align == 0 || vaddr < GAP { return None; }
    let pad = (vaddr - GAP) % align;
    if pad > usize::MAX - GAP { return None; }
    Some(GAP + pad)
}

#[cfg(target_arch = "aarch64")]
/// Bytes above TP occupied by the gap, the padding and the image.
pub(super) fn span(offset: usize, bytes: usize) -> (r: Option<usize>)
    ensures
        r.is_some() <==> offset as int + bytes as int <= usize::MAX,
        r.is_some() ==> r.unwrap() as int == offset as int + bytes as int,
{
    if offset > usize::MAX - bytes { None } else { Some(offset + bytes) }
}

/// The least multiple of `page` that holds `bytes`.
pub(super) fn stride(bytes: usize, page: usize) -> (r: Option<usize>)
    ensures r.is_some() ==> {
        let n = r.unwrap() as int;
        &&& bytes > 0 && page > 0
        &&& bytes as int <= n < bytes as int + page as int
        &&& n % (page as int) == 0
    },
{
    if bytes == 0 || page == 0 { return None; }
    let last = (bytes - 1) % page;
    let more = page - 1 - last;
    if bytes > usize::MAX - more { return None; }
    proof {
        let (b, p) = (bytes as int, page as int);
        let q = (b - 1) / p;
        lemma_fundamental_div_mod(b - 1, p);
        assert(b + more == p * q + p);
        assert(p * q + p == (q + 1) * p) by (nonlinear_arith);
        lemma_mod_multiples_basic(q + 1, p);
    }
    Some(bytes + more)
}

#[cfg(target_arch = "aarch64")]
pub(super) struct Above {
    pub record: usize,
    pub image: usize,
}

#[cfg(target_arch = "aarch64")]
/// Place the record, TP and image inside a mapping of
/// `span + align + TCB_BYTES` bytes.
#[allow(clippy::manual_is_multiple_of)]
pub(super) fn place(map: usize, len: usize, offset: usize, bytes: usize, align: usize) -> (r: Option<Above>)
    requires align >= MIN_TP_ALIGN,
    ensures r.is_some() ==> {
        let p = r.unwrap();
        &&& map > 0 && map <= p.record
        &&& (p.record as int + TCB_BYTES as int) % (align as int) == 0
        &&& p.record % 16 == 0
        &&& p.image as int == p.record as int + TCB_BYTES as int + offset as int
        &&& p.image as int + bytes as int <= map as int + len as int <= usize::MAX
    },
{
    if align == 0 || map == 0 || map > usize::MAX - len || offset > usize::MAX - bytes { return None; }
    let above = offset + bytes;
    if align > usize::MAX - TCB_BYTES || above > usize::MAX - (align + TCB_BYTES)
        || len != above + (align + TCB_BYTES) { return None; }
    let first = map + TCB_BYTES;
    let r = first % align;
    let pad = if r == 0 { 0 } else { align - r };
    let tp = first + pad;
    proof {
        if r == 0 { } else {
            lemma_add_mod_noop(first as int, pad as int, align as int);
            lemma_small_mod(pad as nat, align as nat);
            lemma_mod_self_0(align as int);
        }
    }
    let record = tp - TCB_BYTES;
    if record % 16 != 0 { return None; }
    Some(Above { record, image: tp + offset })
}

#[cfg(target_arch = "aarch64")]
/// The initialized bytes may be refreshed only inside the image above TP.
pub(super) fn refresh_window(source: usize, image: usize, record: usize, offset: usize,
    initialized: usize, bytes: usize) -> (r: bool)
    ensures r ==> source > 0 && image > 0 && initialized <= bytes
        && image as int == record as int + TCB_BYTES as int + offset as int
        && source as int + initialized as int <= usize::MAX
        && image as int + bytes as int <= usize::MAX
        && (source as int + initialized as int <= image || image as int + initialized as int <= source),
{
    if source == 0 || image == 0 || initialized > bytes || bytes > usize::MAX - image
        || initialized > usize::MAX - source || record > image || image - record < TCB_BYTES
        || image - record - TCB_BYTES != offset { return false; }
    source + initialized <= image || image + initialized <= source
}

}
