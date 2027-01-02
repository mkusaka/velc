#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{arch::global_asm, ptr};
mod descriptor;
mod fnlocale;
mod table;
use velc_base::caller::{self, Cells, Text};
use vstd::prelude::*;
unsafe extern "C" {
    fn __ctype_get_mb_cur_max() -> usize;
}

// Ordinary builds independently validate the table checked by Verus.
#[cfg(not(verus_keep_ghost))]
const _: () = {
    let ends = table::ENDS;
    let mut next = 0u32;
    let mut plane = 0;
    let mut i = 0;
    while i < ends.len() {
        let word = ends[i];
        let hi = word >> 8;
        let slot = (word & 255) as usize;
        let (mask, l, u) = table::CODES[slot];
        let lower = table::DELTAS[l as usize];
        let upper = table::DELTAS[u as usize];
        assert!(next <= hi && hi <= 0x10ffff);
        assert!(table::PLANES[plane] as usize <= i && i < table::PLANES[plane + 1] as usize);
        assert!(
            word == (plane as u32) << 24 | (table::LOW[i] as u32) << 8 | table::SELECTORS[i] as u32
        );
        if hi & 0xffff == 0xffff {
            plane += 1;
            assert!(table::PLANES[plane] as usize == i + 1);
        }
        assert!(mask <= 0x0fff);
        assert!(0 <= next as i64 + lower as i64 && hi as i64 + lower as i64 <= 0x10ffff);
        assert!(0 <= next as i64 + upper as i64 && hi as i64 + upper as i64 <= 0x10ffff);
        next = hi + 1;
        i += 1;
    }
    assert!(next == 0x110000 && plane == 17 && table::PLANES[0] == 0);
    let mut cp = 0;
    while cp < 256 {
        let row = table::LATIN[cp] as usize;
        let lo = if row == 0 {
            0
        } else {
            (ends[row - 1] >> 8) + 1
        };
        assert!(row < table::PLANES[1] as usize && lo <= cp as u32 && cp as u32 <= ends[row] >> 8);
        cp += 1;
    }
};

verus! {
type Row = (u32, u32, u32, i32, i32);

// Search one plane using its endpoints; read the palette selector only on a hit.
struct Table {
    ends: [u16; table::LOW.len()],
    selectors: [u8; table::SELECTORS.len()],
    planes: [u16; 18],
    latin: [u8; 256],
    codes: [(u16, u8, u8); table::CODES.len()],
    deltas: [i32; table::DELTAS.len()],
}

#[verifier::opaque]
spec fn encodes(table: &Table, t: Seq<Row>) -> bool {
    &&& t == rows(table::ENDS@, decoded(table.codes@, table.deltas@))
    &&& table.ends@ == table::LOW@
    &&& table.selectors@ == table::SELECTORS@
    &&& table.planes@ == table::PLANES@
    &&& table.latin@ == table::LATIN@
}

exec static PACKED: Table
    ensures encodes(&PACKED, packed_rows()),
{
    proof { reveal(encodes); reveal(packed_rows); }
    Table { ends: table::LOW, selectors: table::SELECTORS, planes: table::PLANES,
            latin: table::LATIN, codes: table::CODES, deltas: table::DELTAS }
}

spec fn class_bit(tag: usize) -> u32 {
    if 1 <= tag <= 12 { 1u32 << (tag-1) as u32 } else { 0u32 }
}

fn route(c:u32,a:u32,b:u32)->(r:u8)
 requires a<=b
 ensures r==if c<a {0u8}else if c>b {2u8}else{1u8}
{if c<a {0}else if c>b {2}else{1}}
#[inline(always)]
fn advance(i:usize, _high:usize)->(r:usize)
 requires i<_high
 ensures i<r<=_high, r as int==i as int+1
{i+1}
fn mid(low:usize,high:usize)->(r:usize)
 requires low<high
 ensures low<=r<high, r as int==low as int+(high as int-low as int)/2
{low+(high-low)/2}
fn btow(byte:u8,eof:bool,single:bool)->(r:u32)
 ensures r as int==if byte<128 {byte as int}else if single && !eof {0xdf00+byte as int}else{0xffffffffint}
{if byte<128{byte as u32}else if single && !eof {0xdf00+byte as u32}else{u32::MAX}}
#[allow(clippy::manual_range_contains)]
fn wtob(c:u32,single:bool)->(r:i32)
 ensures r as int==if c<128 {c as int}else if single && 0xdf80<=c<=0xdfff {c as int-0xdf00}else{-1}
{if c<128 {c as i32}else if single && c>=0xdf80 && c<=0xdfff {(c-0xdf00) as i32}else{-1}}
#[allow(clippy::manual_range_contains)]
fn bit(tag:usize)->(v:u32)
 ensures v == class_bit(tag),
{if tag>=1 && tag<=12 {1u32<<(tag-1)}else{0}}
spec fn shifted_value(c: u32, delta: i32) -> int {
    let wide = c as int + delta as int;
    if 0 <= wide <= u32::MAX as int { wide } else { c as int }
}
fn shifted(c:u32,delta:i32)->(r:u32)
 ensures r as int == shifted_value(c, delta),
{
 let wide=c as i64+delta as i64;
 if wide>=0 && wide<=u32::MAX as i64 {wide as u32}else{c}
}
fn direction(tag:usize)->(r:u8)
 ensures r==if tag==1 {1u8}else if tag==2 {2u8}else{0u8}
{if tag==1 {1}else if tag==2 {2}else{0}}
}
verus! {
// The generated intervals cover the domain without gaps or overlap.
spec fn row_valid(row:Row)->bool {
    &&& row.0<=row.1<=0x10ffff
    &&& row.2<=0x0fff
    &&& 0<=row.0 as int+row.3 as int
    &&& row.1 as int+row.3 as int<=0x10ffff
    &&& 0<=row.0 as int+row.4 as int
    &&& row.1 as int+row.4 as int<=0x10ffff
}
spec fn certificate(t:Seq<Row>)->bool {
    &&& t.len()>0
    &&& t[0].0==0
    &&& t[t.len() as int-1].1==0x10ffff
    &&& forall|i:int| 0<=i<t.len() ==> row_valid(#[trigger] t[i])
    &&& forall|i:int| 0<i<t.len() ==> (#[trigger] t[i]).0 as int==t[i-1].1 as int+1
}
proof fn row_before(t:Seq<Row>,i:int,j:int)
    requires certificate(t),0<=i<j<t.len()
    ensures t[i].1<t[j].0
    decreases j-i
{
    assert(t[j].0 as int==t[j-1].1 as int+1);
    if i<j-1 {
        row_before(t,i,j-1);
        assert(row_valid(t[j-1]));
    }
}
proof fn certificate_order(t:Seq<Row>)
    requires certificate(t)
    ensures ordered(t)
{
    assert forall|i:int| 0<=i<t.len() implies (#[trigger] t[i]).0<=t[i].1 by {
        assert(row_valid(t[i]));
    }
    assert forall|i:int,j:int| 0<=i<j<t.len() implies (#[trigger] t[i]).1<(#[trigger] t[j]).0 by {
        row_before(t,i,j);
    }
}
spec fn ordered(t:Seq<Row>)->bool {
    &&& forall|i:int| 0<=i<t.len() ==> (#[trigger] t[i]).0 <= t[i].1
    &&& forall|i:int,j:int| 0<=i<j<t.len() ==> (#[trigger] t[i]).1 < (#[trigger] t[j]).0
}
spec fn rows(ends: Seq<u32>, properties: Seq<(u32, i32, i32)>) -> Seq<Row> {
    Seq::new(ends.len(), |i: int| {
        let lo = if i == 0 { 0u32 } else { ((ends[i-1] >> 8) + 1) as u32 };
        let (mask, lower, upper) = properties[(ends[i] & 255u32) as int];
        (lo, ends[i] >> 8, mask, lower, upper)
    })
}

spec fn code_at(codes: Seq<(u16, u8, u8)>, i: int) -> (u16, u8, u8) {
    if 0 <= i < codes.len() { codes[i] } else { (0u16, 0u8, 0u8) }
}

spec fn delta_at(deltas: Seq<i32>, i: int) -> i32 {
    if 0 <= i < deltas.len() { deltas[i] } else { 0i32 }
}

#[verifier::opaque]
spec fn decoded(codes: Seq<(u16, u8, u8)>, deltas: Seq<i32>) -> Seq<(u32, i32, i32)> {
    Seq::new(256, |i: int| {
        let (mask, l, u) = code_at(codes, i);
        (mask as u32, delta_at(deltas, l as int), delta_at(deltas, u as int))
    })
}

#[verifier::opaque]
spec fn packed_rows() -> Seq<Row> {
    rows(table::ENDS@, decoded(table::CODES@, table::DELTAS@))
}

// Whether the whole interval lies in one of the whitespace ranges, or
// intersects any of them. For a single code point the predicates agree.
spec fn space_inside(lo: u32, hi: u32) -> bool {
    9 <= lo && hi <= 13 || 32 <= lo && hi <= 32 || 0x85 <= lo && hi <= 0x85
        || 0x2000 <= lo && hi <= 0x2006 || 0x2008 <= lo && hi <= 0x200a
        || 0x2028 <= lo && hi <= 0x2029 || 0x205f <= lo && hi <= 0x205f
        || 0x3000 <= lo && hi <= 0x3000
}

spec fn space_overlap(lo: u32, hi: u32) -> bool {
    9 <= hi && lo <= 13 || 32 <= hi && lo <= 32 || 0x85 <= hi && lo <= 0x85
        || 0x2000 <= hi && lo <= 0x2006 || 0x2008 <= hi && lo <= 0x200a
        || 0x2028 <= hi && lo <= 0x2029 || 0x205f <= hi && lo <= 0x205f
        || 0x3000 <= hi && lo <= 0x3000
}

spec fn valid_slot(ends: Seq<u32>, i: int) -> bool {
    let hi = (ends[i] >> 8) as int;
    let lo = if i == 0 { 0int } else { (ends[i-1] >> 8) as int + 1 };
    let slot = (ends[i] & 255u32) as int;
    let (mask, l, u) = code_at(table::CODES@, slot);
    let mask = mask as u32;
    let (lower, upper) = (delta_at(table::DELTAS@, l as int), delta_at(table::DELTAS@, u as int));
    0 <= slot < table::CODES@.len() && l < table::DELTAS@.len() && u < table::DELTAS@.len()
        && table::LOW@[i] as u32 == (ends[i] >> 8) & 65535u32
        && table::SELECTORS@[i] as int == slot
        && lo <= hi <= 0x10ffff && mask <= 0xfff
        && 0 <= lo + lower as int && hi + lower as int <= 0x10ffff
        && 0 <= lo + upper as int && hi + upper as int <= 0x10ffff
        && (if mask & 512u32 != 0 { space_inside(lo as u32, hi as u32) }
            else { !space_overlap(lo as u32, hi as u32) })
}

spec fn valid_chunk(ends: Seq<u32>, lo: int, hi: int) -> bool
    decreases hi - lo,
{
    if hi <= lo {
        true
    } else if hi == lo + 1 {
        valid_slot(ends, lo)
    } else {
        let mid = lo + (hi - lo) / 2;
        valid_chunk(ends, lo, mid) && valid_chunk(ends, mid, hi)
    }
}

proof fn chunk_slot(ends: Seq<u32>, lo: int, hi: int, i: int)
    requires lo <= i < hi, valid_chunk(ends, lo, hi),
    ensures valid_slot(ends, i),
    decreases hi - lo,
{
    if hi > lo + 1 {
        let mid = lo + (hi - lo) / 2;
        if i < mid { chunk_slot(ends, lo, mid, i); }
        else { chunk_slot(ends, mid, hi, i); }
    }
}
}

// One proof obligation per chunk keeps evaluation and SMT within their default limits.
macro_rules! certify_slots {
    ($($check:ident: $lo:literal..$hi:literal),+ $(,)?) => {
        verus! {
        $(proof fn $check()
            ensures valid_chunk(table::ENDS@, $lo, $hi),
        { assert(valid_chunk(table::ENDS@, $lo, $hi)) by(compute_only); })+

        proof fn packed_slot(i: int)
            requires 0 <= i < table::ENDS.len(),
            ensures valid_slot(table::ENDS@, i),
        {
            $(if $lo <= i < $hi {
                $check();
                chunk_slot(table::ENDS@, $lo, $hi, i);
                return;
            })+
            assert(false);
        }
        }
    };
}
certify_slots!(
    slots0: 0..256, slots1: 256..512, slots2: 512..768, slots3: 768..1024,
    slots4: 1024..1280, slots5: 1280..1536, slots6: 1536..1792, slots7: 1792..2048,
    slots8: 2048..2304, slots9: 2304..2560, slots10: 2560..2816, slots11: 2816..3072,
    slots12: 3072..3179,
);

macro_rules! certify_planes {
    ($($p:literal),+ $(,)?) => { verus! {
        proof fn packed_plane(p: int)
            requires 0 <= p < 17,
            ensures plane_words(p),
        {
            $(if p == $p {
                assert(plane_words($p)) by(compute_only);
                return;
            })+
            assert(false);
        }
    } };
}
certify_planes!(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16);

verus! {
proof fn decoded_row_valid(i: int)
    requires 0 <= i < packed_rows().len(),
    ensures row_valid(packed_rows()[i]),
{
    reveal(packed_rows);
    reveal(decoded);
    packed_slot(i);
    let e = table::ENDS@;
    let w = e[i];
    assert(w & 255u32 <= 255u32) by(bit_vector);
    if i > 0 {
        let w = e[i-1];
        assert(w >> 8 <= 0x00ffffffu32) by(bit_vector);
    }
}

proof fn packed_rows_valid()
    ensures forall |i: int| 0 <= i < packed_rows().len() ==> row_valid(#[trigger] packed_rows()[i]),
{
    let t = packed_rows();
    assert forall |i: int| 0 <= i < t.len() implies row_valid(#[trigger] t[i]) by {
        decoded_row_valid(i);
    }
}

proof fn packed_partition()
    ensures packed_rows().len() > 0, packed_rows()[0].0 == 0,
        packed_rows()[packed_rows().len() as int - 1].1 == 0x10ffff,
        forall |i: int| 0 < i < packed_rows().len()
            ==> (#[trigger] packed_rows()[i]).0 as int == packed_rows()[i-1].1 as int + 1,
{
    reveal(packed_rows);
    let t = packed_rows();
    let e = table::ENDS@;
    assert(t.len() == e.len() == 3179);
    assert(t[0].0 == 0);
    assert(table::ENDS[3178] >> 8 == 0x10ffffu32) by(compute_only);
    assert(t[3178].1 == 0x10ffff);
    assert forall |i: int| 0 < i < t.len() implies (#[trigger] t[i]).0 as int == t[i-1].1 as int + 1 by {
        let w = e[i - 1];
        assert(w >> 8 <= 0x00ffffffu32) by(bit_vector);
    }
}

proof fn packed_certificate()
    ensures certificate(packed_rows()),
{
    packed_rows_valid();
    packed_partition();
}

#[inline(always)]
fn unpack(table: &Table, i: usize, lo: u32, hi: u32, Ghost(t): Ghost<Seq<Row>>) -> (row: Option<Row>)
    requires encodes(table, t), i < t.len(), lo == t[i as int].0, hi == t[i as int].1,
    ensures row == Some(t[i as int]),
{
    proof { reveal(encodes); reveal(decoded); packed_slot(i as int); }
    let slot = *table.selectors.get(i)?;
    let ghost w = table::ENDS@[i as int];
    assert(w & 255u32 <= 255u32) by(bit_vector);
    let (mask, l, u) = table.codes.get(slot as usize).copied().unwrap_or((0, 0, 0));
    let lower = table.deltas.get(l as usize).copied().unwrap_or(0);
    let upper = table.deltas.get(u as usize).copied().unwrap_or(0);
    Some((lo, hi, mask as u32, lower, upper))
}

spec fn found(t: Seq<Row>, c: u32, r: Option<(usize, Row)>) -> bool {
    &&& c<=0x10ffff ==> r.is_some()
    &&& match r {
        Some((i,row)) => i<t.len() && row == t[i as int] && row.0<=c<=row.1
            && 0<=c as int+row.3 as int<=0x10ffff
            && 0<=c as int+row.4 as int<=0x10ffff,
        None => forall|j:int| 0<=j<t.len() ==> !( (#[trigger] t[j]).0<=c<=t[j].1),
    }
}

proof fn no_scalar_gap(t:Seq<Row>,k:int,c:u32)
    requires certificate(t),0<=k<=t.len(),c<=0x10ffff,
        forall|j:int| 0<=j<k ==> (#[trigger] t[j]).1<c,
        forall|j:int| k<=j<t.len() ==> c<(#[trigger] t[j]).0,
    ensures false
{
    if k==0 {
        assert(c<t[0].0);
    } else if k==t.len() {
        assert(t[k-1].1<c);
    } else {
        assert(t[k-1].1<c && c<t[k].0);
        assert(t[k].0 as int==t[k-1].1 as int+1);
    }
}

spec fn plane_words(p: int) -> bool {
    let first = table::PLANES@[p] as int;
    let stop = table::PLANES@[p+1] as int;
    &&& 0 <= first < stop <= table::ENDS@.len()
    &&& if p == 0 { first == 0 } else {
        first > 0 && (table::ENDS@[first-1] >> 8) as int + 1 == p * 65536
    }
    &&& (table::ENDS@[stop-1] >> 8) as int == p * 65536 + 65535
}

#[derive(Clone, Copy)]
struct Plane { first: usize, stop: usize, base: u32 }

spec fn plane_span(t: Seq<Row>, p: Plane) -> bool {
    &&& p.first < p.stop <= t.len()
    &&& p.base & 65535u32 == 0
    &&& t[p.first as int].0 == p.base
    &&& t[p.stop as int - 1].1 == p.base | 65535u32
}

#[inline(always)]
fn plane_for(table: &Table, c: u32, Ghost(t): Ghost<Seq<Row>>) -> (r: Option<Plane>)
    requires encodes(table, t), c <= 0x10ffff,
    ensures r.is_some(), match r {
        Some(p) => plane_span(t, p) && p.base <= c <= (p.base | 65535u32),
        None => false,
    },
{
    proof { reveal(encodes); }
    assert(c <= 0x10ffff ==> c >> 16 <= 16) by(bit_vector);
    let plane = (c >> 16) as usize;
    let first = *table.planes.get(plane)? as usize;
    let stop = *table.planes.get(plane + 1)? as usize;
    let base = c & 0xffff0000;
    proof {
        packed_plane(plane as int);
        assert((c >> 16) << 16 == base && base & 65535 == 0) by(bit_vector)
            requires base == c & 0xffff0000;
        assert((plane as u32) << 16 == (plane as u32) * 65536) by(bit_vector);
        assert((plane as u32) << 16 == base);
        assert(base | 65535 == base + 65535) by(bit_vector) requires base & 65535 == 0;
        assert((c & 0xffff0000) <= c <= ((c & 0xffff0000) | 65535)) by(bit_vector);
        assert(base <= c <= (base | 65535));
    }
    Some(Plane { first, stop, base })
}

proof fn plane_end(table: &Table, t: Seq<Row>, p: Plane, i: int)
    requires encodes(table, t), ordered(t), plane_span(t, p), p.first <= i < p.stop,
    ensures i < table.ends.len(), p.base as int + table.ends@[i] as int == t[i].1 as int,
{
    reveal(encodes);
    packed_slot(i);
    if p.first < i {
        assert(t[p.first as int].1 < t[i].0);
    }
    if i < p.stop - 1 {
        assert(t[i].1 < t[p.stop as int - 1].0);
    }
    let end = t[i].1;
    let base = p.base;
    assert(base <= end <= (base | 65535u32));
    let low = table.ends@[i] as u32;
    assert(base as u64 + low as u64 == end as u64) by(bit_vector)
        requires base & 65535 == 0, base <= end <= (base | 65535u32), low == end & 65535u32;
}

#[inline(always)]
fn bounds_at(table: &Table, p: Plane, i: usize, Ghost(t): Ghost<Seq<Row>>) -> (r: Option<(u32,u32)>)
    requires encodes(table, t), certificate(t), ordered(t), plane_span(t, p), p.first <= i < p.stop,
    ensures match r {
        Some((lo, hi)) => p.base as int + lo as int == t[i as int].0 as int
            && p.base as int + hi as int == t[i as int].1 as int,
        None => false,
    },
{
    let lo = if i == p.first { 0 } else {
        proof { plane_end(table, t, p, i as int - 1); }
        let prev = *table.ends.get(i-1)?;
        prev as u32 + 1
    };
    proof { plane_end(table, t, p, i as int); }
    Some((lo, *table.ends.get(i)? as u32))
}

#[inline(always)]
fn locate(table: &Table, p: Plane, c: u32, Ghost(t): Ghost<Seq<Row>>) -> (r: Option<(usize,u32,u32)>)
    requires encodes(table, t), certificate(t), plane_span(t, p), p.base <= c <= (p.base | 65535u32),
    ensures match r {
        Some((i, lo, hi)) => contains(t, i as int, c) && lo == t[i as int].0 && hi == t[i as int].1,
        None => c > 0x10ffff,
    },
{
 proof {
     certificate_order(t);
     assert forall|j:int| 0<=j<p.first implies (#[trigger] t[j]).1<c by {
         assert(t[j].1 < t[p.first as int].0);
     }
     assert forall|j:int| p.stop<=j<t.len() implies c<(#[trigger] t[j]).0 by {
         assert(t[p.stop as int - 1].1 < t[j].0);
     }
 }
 let needle=c-p.base;
 let mut low=p.first;
 let mut high=p.stop;
 while low<high
 invariant p.first<=low<=high<=p.stop, certificate(t), ordered(t), encodes(table, t), plane_span(t, p),
    forall|j:int| 0<=j<low ==> (#[trigger] t[j]).1 < c,
    forall|j:int| high<=j<t.len() ==> c < (#[trigger] t[j]).0,
 decreases high-low
 {
    let i=mid(low,high);
    let (lo,hi)=bounds_at(table,p,i,Ghost(t))?;
    let kind=route(needle,lo,hi);
    if kind==0 {
       assert forall|j:int| i<=j<t.len() implies c < (#[trigger] t[j]).0 by {
           if i<j {assert(t[i as int].1<t[j].0);}
       }
       high=i;
    } else if kind==2 {
       assert forall|j:int| 0<=j<=i implies (#[trigger] t[j]).1<c by {
           if j<i {assert(t[j].1<t[i as int].0);}
       }
       low=advance(i,high);
    } else {
       assert(contains(t,i as int,c));
       return Some((i,p.base+lo,p.base+hi));
    }
 }
 proof { if c<=0x10ffff {no_scalar_gap(t,low as int,c);} }
 None
}

proof fn beyond_unicode(t: Seq<Row>, c: u32)
    requires certificate(t), c > 0x10ffff,
    ensures found(t, c, None),
{
    assert forall|j:int| 0<=j<t.len() implies !(t[j].0<=c<= (#[trigger] t[j]).1) by {
        assert(row_valid(t[j]));
    }
}

spec fn latin_slot(c: int) -> bool {
    let i = table::LATIN@[c] as int;
    let lo = if i == 0 { 0int } else { (table::ENDS@[i-1] >> 8) as int + 1 };
    i < table::PLANES@[1] && lo <= c <= (table::ENDS@[i] >> 8) as int
}

spec fn latin_chunk(lo: int, hi: int) -> bool
    decreases hi - lo,
{
    if lo >= hi { true }
    else if hi == lo + 1 { latin_slot(lo) }
    else {
        let mid = lo + (hi-lo)/2;
        latin_chunk(lo, mid) && latin_chunk(mid, hi)
    }
}

proof fn latin_chunk_slot(lo: int, hi: int, c: int)
    requires lo <= c < hi, latin_chunk(lo, hi),
    ensures latin_slot(c),
    decreases hi-lo,
{
    if hi > lo+1 {
        let mid = lo+(hi-lo)/2;
        if c < mid { latin_chunk_slot(lo, mid, c); }
        else { latin_chunk_slot(mid, hi, c); }
    }
}

proof fn packed_latin(c: int)
    requires 0 <= c < 256,
    ensures latin_slot(c),
{
    if c < 128 {
        assert(latin_chunk(0,128)) by(compute_only);
        latin_chunk_slot(0,128,c);
    } else {
        assert(latin_chunk(128,256)) by(compute_only);
        latin_chunk_slot(128,256,c);
    }
}

proof fn within_row(t: Seq<Row>, i: usize, row: Row, c: u32)
    requires certificate(t), contains(t, i as int, c), row == t[i as int],
    ensures found(t, c, Some((i,row))),
{ assert(row_valid(t[i as int])); }

fn find(table: &Table, c: u32, Ghost(t): Ghost<Seq<Row>>) -> (r: Option<(usize, Row)>)
    requires encodes(table, t), certificate(t),
    ensures found(t, c, r),
{
    if c > 0x10ffff {
        proof { beyond_unicode(t, c); }
        return None;
    }
    let (i, lo, hi) = if c < 256 {
        let p = Plane { first: 0, stop: table::PLANES[1] as usize, base: 0 };
        let i = *table.latin.get(c as usize)? as usize;
        proof {
            reveal(encodes);
            packed_plane(0);
            packed_latin(c as int);
            certificate_order(t);
            assert(plane_span(t, p));
            assert(contains(t, i as int, c));
        }
        let (lo, hi) = bounds_at(table, p, i, Ghost(t))?;
        (i, lo, hi)
    } else {
        let p = plane_for(table, c, Ghost(t))?;
        locate(table, p, c, Ghost(t))?
    };
    let row = unpack(table, i, lo, hi, Ghost(t))?;
    proof { within_row(t, i, row, c); }
    Some((i, row))
}

spec fn contains(t: Seq<Row>, i: int, c: u32) -> bool {
    0 <= i < t.len() && t[i].0 <= c <= t[i].1
}

proof fn covering_row(t: Seq<Row>, c: u32, last: int)
    requires certificate(t), 0 <= last < t.len(), c <= t[last].1,
    ensures exists|i:int| 0 <= i <= last && contains(t, i, c),
    decreases last,
{
    if t[last].0 <= c {
        assert(contains(t, last, c));
    } else {
        assert(last > 0);
        assert(t[last].0 as int == t[last-1].1 as int + 1);
        covering_row(t, c, last-1);
    }
}

spec fn codepoint_index(c: u32) -> int {
    let t = packed_rows();
    choose|i:int| contains(t, i, c)
}

spec fn codepoint_row(c: u32) -> Option<Row> {
    if c > 0x10ffff { None } else { Some(packed_rows()[codepoint_index(c)]) }
}

// All the class predicates and case mappings use the same interval search.
#[inline(never)]
fn lookup(c: u32) -> (r: Option<Row>)
    ensures r == codepoint_row(c),
{
    proof { packed_certificate(); }
    let found = find(&PACKED, c, Ghost(packed_rows()));
    proof {
        if let Some((i, _)) = found {
            let t = packed_rows();
            assert(row_valid(t[i as int]));
            assert(contains(t, i as int, c));
            let j = codepoint_index(c);
            assert(contains(t, j, c));
            if j < i { row_before(t, j, i as int); }
            if i < j { row_before(t, i as int, j); }
        }
    }
    found.map(|(_, row): (usize, Row)| -> (r: Row)
        ensures r == row,
    { row })
}
}
#[unsafe(no_mangle)]
pub extern "C" fn btowc(c: i32) -> u32 {
    btow(c as u8, c == -1, unsafe { __ctype_get_mb_cur_max() } == 1)
}
#[unsafe(no_mangle)]
pub extern "C" fn wctob(c: u32) -> i32 {
    wtob(c, unsafe { __ctype_get_mb_cur_max() } == 1)
}
verus! {
#[inline(always)]
pub closed spec fn class_answer(c: u32, tag: usize) -> i32 {
    let b = class_bit(tag);
    if b != 0u32 && match codepoint_row(c) {
        Some(row) => row.2 & b != 0u32,
        None => false,
    } { 1i32 } else { 0i32 }
}

proof fn space_at_point(lo: u32, hi: u32, c: u32, space: bool)
    requires lo <= c <= hi,
        if space { space_inside(lo, hi) } else { !space_overlap(lo, hi) },
    ensures space == space_inside(c, c),
{
}

proof fn packed_space_row(i: int, c: u32)
    requires contains(packed_rows(), i, c),
    ensures (packed_rows()[i].2 & 512u32 != 0) == space_inside(c, c),
{
    reveal(packed_rows);
    let row = packed_rows()[i];
    reveal(decoded);
    packed_slot(i);
    let w = table::ENDS@[i];
    assert(w & 255u32 <= 255u32) by(bit_vector);
    space_at_point(row.0, row.1, c, row.2 & 512u32 != 0);
}

proof fn space_projection(c: u32)
    ensures class_answer(c, 10) == if space_inside(c, c) { 1i32 } else { 0i32 },
{
    reveal(class_answer);
    assert(class_bit(10) == 512u32) by(compute_only);
    if c <= 0x10ffff {
        packed_certificate();
        let t = packed_rows();
        covering_row(t, c, t.len() as int - 1);
        let i = codepoint_index(c);
        assert(contains(t, i, c));
        assert(codepoint_row(c) == Some(t[i]));
        packed_space_row(i, c);
    } else {
        assert(codepoint_row(c).is_none());
        assert(!space_inside(c, c));
    }
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn iswctype(c: u32, tag: usize) -> (r: i32)
    ensures r == class_answer(c, tag),
{
    let b = bit(tag);
    // Keep the closure and match shape of the original Option::is_some_and.
    (b != 0 && {
        let f = |row: Row| -> (hit: bool)
            ensures hit == (row.2 & b != 0u32),
        { row.2 & b != 0 };
        match lookup(c) { None => false, Some(row) => f(row) }
    }) as i32
}
}
verus! {
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswalnum(c: u32) -> (r: i32)
    ensures r == class_answer(c, 1), { iswctype(c, 1) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswalnum_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 1), { iswalnum(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswalpha(c: u32) -> (r: i32)
    ensures r == class_answer(c, 2), { iswctype(c, 2) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswalpha_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 2), { iswalpha(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswblank(c: u32) -> (r: i32)
    ensures r == class_answer(c, 3), { iswctype(c, 3) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswblank_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 3), { iswblank(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswcntrl(c: u32) -> (r: i32)
    ensures r == class_answer(c, 4), { iswctype(c, 4) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswcntrl_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 4), { iswcntrl(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswdigit(c: u32) -> (r: i32)
    ensures r == class_answer(c, 5), { iswctype(c, 5) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswdigit_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 5), { iswdigit(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswgraph(c: u32) -> (r: i32)
    ensures r == class_answer(c, 6), { iswctype(c, 6) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswgraph_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 6), { iswgraph(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswlower(c: u32) -> (r: i32)
    ensures r == class_answer(c, 7), { iswctype(c, 7) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswlower_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 7), { iswlower(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswprint(c: u32) -> (r: i32)
    ensures r == class_answer(c, 8), { iswctype(c, 8) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswprint_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 8), { iswprint(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswpunct(c: u32) -> (r: i32)
    ensures r == class_answer(c, 9), { iswctype(c, 9) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswpunct_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 9), { iswpunct(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswspace(c: u32) -> (r: i32)
    ensures r == class_answer(c, 10),
{
    // A whitespace-only caller does not need the general wide tables.
    proof { space_projection(c); }
    matches!(c, 9..=13 | 32 | 0x85 | 0x2000..=0x2006 | 0x2008..=0x200a
        | 0x2028..=0x2029 | 0x205f | 0x3000) as i32
}
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswspace_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 10), { iswspace(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswupper(c: u32) -> (r: i32)
    ensures r == class_answer(c, 11), { iswctype(c, 11) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswupper_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 11), { iswupper(c) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn iswxdigit(c: u32) -> (r: i32)
    ensures r == class_answer(c, 12), { iswctype(c, 12) }
#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswxdigit_l(c: u32, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, 12), { iswxdigit(c) }
}

macro_rules! class_aliases {
 ($($local:ident,$weak:ident);* $(;)?) => {$(
  global_asm!(concat!(".weak ",stringify!($weak)),concat!(".set ",stringify!($weak),",",stringify!($local)));
 )*};
}
class_aliases!(
 __iswalnum_l,iswalnum_l; __iswalpha_l,iswalpha_l; __iswblank_l,iswblank_l;
 __iswcntrl_l,iswcntrl_l; __iswdigit_l,iswdigit_l; __iswgraph_l,iswgraph_l;
 __iswlower_l,iswlower_l; __iswprint_l,iswprint_l; __iswpunct_l,iswpunct_l;
 __iswspace_l,iswspace_l; __iswupper_l,iswupper_l; __iswxdigit_l,iswxdigit_l;
);
const _: () = assert!(size_of::<Tracked<&Cells<u8>>>() == 0);
verus! {
#[inline(always)]
pub open spec fn extent(bytes: Cells<u8>) -> int {
    choose|n: int| caller::ends(bytes, n)
}
#[inline(always)]
pub open spec fn supplied(name: *const u8, bytes: Cells<u8>) -> bool {
    &&& caller::holds(bytes, name as *mut u8, extent(bytes) + 1)
    &&& caller::ends(bytes, extent(bytes))
}
#[inline(always)]
pub open spec fn descriptor_result(bytes: Cells<u8>, class: bool, r: usize) -> bool {
    descriptor::named_result(caller::content(bytes, extent(bytes)), class, r)
}

/// # Safety
/// The caller shares the name through its terminating zero.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wctype(name: *const u8, Tracked(bytes): Tracked<&Cells<u8>>) -> (r: usize)
    requires supplied(name, *bytes),
    ensures descriptor_result(*bytes, true, r),
{
    let text = Text::known(name, Ghost(extent(*bytes)), Tracked(bytes));
    let table = &descriptor::CLASS;
    let r = descriptor::value(table, &text);
    proof { descriptor::named_answer(table@, text.rest(), true, r); }
    r
}
/// # Safety
/// The caller shares the name through its terminating zero.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wctrans(name: *const u8, Tracked(bytes): Tracked<&Cells<u8>>) -> (r: *const i32)
    requires supplied(name, *bytes),
    ensures descriptor_result(*bytes, false, r@.addr),
{
    let text = Text::known(name, Ghost(extent(*bytes)), Tracked(bytes));
    let table = &descriptor::TRANS;
    let r = descriptor::value(table, &text);
    proof { descriptor::named_answer(table@, text.rest(), false, r); }
    ptr::null::<i32>().with_addr(r)
}

#[inline(always)]
pub closed spec fn case_answer(c: u32, upper: bool) -> int {
    match codepoint_row(c) {
        Some(row) => shifted_value(c, if upper { row.4 } else { row.3 }),
        None => c as int,
    }
}

#[inline(always)]
pub closed spec fn transform_answer(c: u32, tag: usize) -> int {
    if tag == 1 { case_answer(c, true) }
    else if tag == 2 { case_answer(c, false) }
    else { c as int }
}

// Preserve the native Option::map_or instantiation (O1).
#[verifier::external_body]
#[inline]
fn map_or_case<F: FnOnce(Row) -> u32>(row: Option<Row>, default: u32, f: F) -> (r: u32)
    requires match row { Some(v) => f.requires((v,)), None => true },
    ensures match row { Some(v) => f.ensures((v,), r), None => r == default },
{ row.map_or(default, f) }

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn towlower(c: u32) -> (out: u32)
    ensures out as int == case_answer(c, false),
{
    map_or_case(lookup(c), c, |r: Row| -> (v: u32)
        ensures v as int == shifted_value(c, r.3),
    { shifted(c, r.3) })
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn towupper(c: u32) -> (out: u32)
    ensures out as int == case_answer(c, true),
{
    map_or_case(lookup(c), c, |r: Row| -> (v: u32)
        ensures v as int == shifted_value(c, r.4),
    { shifted(c, r.4) })
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn towctrans(c: u32, t: *const i32) -> (r: u32)
    ensures r as int == transform_answer(c, t@.addr),
{
    match direction(t.addr()) {
        1 => towupper(c),
        2 => towlower(c),
        _ => c,
    }
}

#[verifier::assume_unsupported_attributes] #[unsafe(no_mangle)]
pub extern "C" fn __iswctype_l(c: u32, t: usize, _locale: *mut u8) -> (r: i32)
    ensures r == class_answer(c, t), { iswctype(c, t) }

/// # Safety
/// As for `wctype`; the locale is unused.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wctype_l(s: *const u8, _locale: *mut u8, Tracked(bytes): Tracked<&Cells<u8>>) -> (r: usize)
    requires supplied(s, *bytes),
    ensures descriptor_result(*bytes, true, r),
{ unsafe { wctype(s, Tracked(bytes)) } }
/// # Safety
/// As for `wctrans`; the locale is unused.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wctrans_l(s: *const u8, _locale: *mut u8, Tracked(bytes): Tracked<&Cells<u8>>) -> (r: *const i32)
    requires supplied(s, *bytes),
    ensures descriptor_result(*bytes, false, r@.addr),
{ unsafe { wctrans(s, Tracked(bytes)) } }

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __towctrans_l(c: u32, t: *const i32, _locale: *mut u8) -> (r: u32)
    ensures r as int == transform_answer(c, t@.addr),
{ towctrans(c, t) }
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __towlower_l(c: u32, _locale: *mut u8) -> (r: u32)
    ensures r as int == case_answer(c, false),
{ towlower(c) }
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __towupper_l(c: u32, _locale: *mut u8) -> (r: u32)
    ensures r as int == case_answer(c, true),
{ towupper(c) }
}
global_asm!(
    ".weak iswctype_l",
    ".set iswctype_l,__iswctype_l",
    ".weak wctype_l",
    ".set wctype_l,__wctype_l",
    ".weak wctrans_l",
    ".set wctrans_l,__wctrans_l",
    ".weak towctrans_l",
    ".set towctrans_l,__towctrans_l",
    ".weak towlower_l",
    ".set towlower_l,__towlower_l",
    ".weak towupper_l",
    ".set towupper_l,__towupper_l",
);

mod case_strings;

#[cfg(kani)]
#[path = "../../../verification/bounded/wctype.rs"]
mod bounded;
