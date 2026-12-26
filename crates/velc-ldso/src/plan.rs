//! Arithmetic decisions of the dynamic linker, separated from its effects.
//! The other proofs of this crate use them.
use vstd::prelude::*;

verus! {

/// Start of the page containing `at`.
pub(crate) fn floor(at: usize, page: usize) -> (r: usize)
    ensures
        page > 0 ==> r <= at && at < r + page && r as int % page as int == 0,
        page == 0 ==> r == at,
{
    if page == 0 { return at; }
    let rest = at % page;
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(at as int, page as int);
        vstd::arithmetic::div_mod::lemma_mod_multiples_basic(at as int / page as int, page as int);
        assert((at - rest) as int == (at as int / page as int) * page as int) by (nonlinear_arith)
            requires at as int == page as int * (at as int / page as int) + at as int % page as int,
                rest as int == at as int % page as int;
    }
    at - rest
}

/// End of the last page touched below `at`, if it is representable.
pub(crate) fn ceil(at: usize, page: usize) -> (r: Option<usize>)
    ensures
        r.is_some() && page > 0 ==> at <= r.unwrap() && r.unwrap() < at + page
            && r.unwrap() as int % page as int == 0,
        page > 0 && at + page <= usize::MAX ==> r.is_some(),
{
    if page == 0 { return None; }
    let low = floor(at, page);
    if low == at { return Some(at); }
    if low > usize::MAX - page { return None; }
    proof {
        vstd::arithmetic::div_mod::lemma_mod_add_multiples_vanish(low as int, page as int);
    }
    Some(low + page)
}

/// Place of the next startup TLS image below TP, as a distance from TP that wraps
/// around, and the bytes below TP that are used then. TP is a multiple of every
/// alignment, and the image must have the same residue as its template.
#[allow(dead_code)] // Used where thread-local data is below TP.
pub(crate) fn tls_below(used: usize, image: usize, align: usize, size: usize) -> (r: Option<(usize, usize)>)
    ensures
        r.is_some() ==> ({
            let (offset, end) = r.unwrap();
            let a = if align == 0 { 1int } else { align as int };
            &&& offset == 0usize.wrapping_sub(end)
            &&& used + size <= end && (end as int) < used + size + a
            &&& (end as int + image as int) % a == 0
        }),
{
    let a = if align == 0 { 1 } else { align };
    if size > usize::MAX - used { return None; }
    let least = used + size;
    let (have, at) = (least % a, image % a);
    let over = if have >= a - at { have - (a - at) } else { have + at };
    let pad = if over == 0 { 0 } else { a - over };
    if least > usize::MAX - pad { return None; }
    let end = least + pad;
    proof {
        let (u, i, m) = (least as int, image as int, a as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(u, m);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i, m);
        let k = u / m + i / m + if have >= a - at { 1int } else { 0int } + if over == 0 { 0int } else { 1int };
        assert(end as int + i == k * m) by (nonlinear_arith)
            requires
                u == m * (u / m) + u % m, i == m * (i / m) + i % m,
                have as int == u % m, at as int == i % m, at < a, end as int == u + pad,
                over as int == have + at - if have >= a - at { m } else { 0 },
                pad as int == if over == 0 { 0 } else { m - over },
                k == u / m + i / m + if have >= a - at { 1int } else { 0int } + if over == 0 { 0int } else { 1int };
        vstd::arithmetic::div_mod::lemma_mod_multiples_basic(k, m);
    }
    Some((0usize.wrapping_sub(end), end))
}

/// Offset above TP of the next startup TLS image. The image must have the
/// same residue as its template, which the static linker assumed as well.
#[allow(dead_code)] // Used where thread-local data is above TP.
pub(crate) fn tls_place(used: usize, image: usize, align: usize, size: usize) -> (r: Option<(usize, usize)>)
    ensures
        r.is_some() ==> ({
            let (offset, end) = r.unwrap();
            let a = if align == 0 { 1int } else { align as int };
            &&& used <= offset && (offset as int) < used + a
            &&& (offset as int - image as int) % a == 0
            &&& end as int == offset + size
        }),
{
    let a = if align == 0 { 1 } else { align };
    let have = used % a;
    let want = image % a;
    let pad = if want >= have { want - have } else { a - (have - want) };
    if used > usize::MAX - pad { return None; }
    let offset = used + pad;
    if offset > usize::MAX - size { return None; }
    proof {
        let (u, i, m) = (used as int, image as int, a as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(u, m);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i, m);
        let k = u / m - i / m + if want >= have { 0int } else { 1int };
        assert(offset as int - i == k * m) by (nonlinear_arith)
            requires
                u == m * (u / m) + u % m, i == m * (i / m) + i % m,
                have as int == u % m, want as int == i % m,
                offset as int == u + pad,
                want >= have ==> pad as int == want - have && k == u / m - i / m,
                want < have ==> pad as int == m - (have - want) && k == u / m - i / m + 1;
        vstd::arithmetic::div_mod::lemma_mod_multiples_basic(k, m);
    }
    Some((offset, offset + size))
}

/// One step of the System V symbol hash.
pub(crate) fn sysv_step(h: u32, c: u8) -> (r: u32)
    ensures r < 0x1000_0000,
{
    let mixed = (h << 4).wrapping_add(c as u32);
    let folded = mixed ^ ((mixed >> 24) & 0xf0);
    assert(folded & 0x0fff_ffff < 0x1000_0000u32) by (bit_vector);
    folded & 0x0fff_ffff
}

/// One step of the GNU symbol hash, `33 * h + c` modulo 2^32.
pub(crate) fn gnu_step(h: u32, c: u8) -> (r: u32)
    ensures r as int == (33 * h as int + c as int) % 0x1_0000_0000,
{
    let wide = 33u64 * (h as u64) + c as u64;
    (wide % 0x1_0000_0000) as u32
}

/// Whether an address lies in `[start, start + len)`.
pub(crate) fn within(at: usize, start: usize, len: usize) -> (r: bool)
    ensures r <==> start <= at && (at as int) < start + len,
{
    at >= start && at - start < len
}

}
