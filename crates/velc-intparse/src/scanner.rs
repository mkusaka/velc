//! Proof-carrying LP64 integer conversion state machine.
//! Each unit is read with a right to it, which comes from the promise of the C caller.
#[cfg(verus_keep_ghost)]
use super::byte_value;
use super::{CodeUnit, to_byte};
#[cfg(verus_keep_ghost)]
use crate::caller::{Cells, holds, inside, place, valued, width};
use vstd::{prelude::*, raw_ptr::ptr_ref};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub(super) struct Units<'a>(core::marker::PhantomData<&'a ()>);

verus! {
/// The right to read the `n` units of a string at `data`, of which a number starts
/// with unit `from`.
#[cfg(verus_keep_ghost)]
pub(super) tracked struct Units<'a> {
    pub(super) tracked cells: &'a Cells<CodeUnit>,
    pub(super) ghost data: *mut CodeUnit,
    pub(super) ghost n: int,
    pub(super) ghost from: int,
}

impl Units<'_> {
    /// The units from `s` on stand for the characters `view`.
    pub(super) open spec fn give(self, s: *const CodeUnit, view: Seq<u8>) -> bool {
        &&& holds(*self.cells, self.data, self.n) && valued(*self.cells, self.n)
        &&& 0 <= self.from && self.from + view.len() <= self.n
        &&& s as *mut CodeUnit == place(self.data, self.from)
        &&& forall |j:int| 0 <= j < view.len() ==>
            #[trigger] view[j] == byte_value(self.cells.map[self.from + j].value())
    }
}

pub(super) open spec fn ws(b: u8) -> bool { b == 32 || 9 <= b && b <= 13 }

pub(super) open spec fn digit(b: u8) -> int {
    if 48 <= b <= 57 { b as int - 48 }
    else if 65 <= b <= 90 { b as int - 55 }
    else if 97 <= b <= 122 { b as int - 87 }
    else { 36 }
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn space(b: u8) -> (r: bool)
    ensures r == ws(b),
    opens_invariants none
{
    b == 32 || b >= 9 && b <= 13
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn decode(b: u8) -> (r: u64)
    ensures r == digit(b), r <= 36,
    opens_invariants none
{
    if b >= 48 && b <= 57 { (b - 48) as u64 }
    else if b >= 65 && b <= 90 { (b - 55) as u64 }
    else if b >= 97 && b <= 122 { (b - 87) as u64 }
    else { 36 }
}

/// The digit of a base, or anything that is not below the base. Letters do not
/// matter up to base 10.
#[inline(always)]
fn digit_in(b: u8, base: u64) -> (r: u64)
    requires 2 <= base <= 36
    ensures r < base ==> r == digit(b), r >= base ==> digit(b) >= base,
    opens_invariants none
{
    let d = (b as u32).wrapping_sub(48);
    if base <= 10 || d < 10 { return d as u64; }
    // Letters differ from their other case in one bit.
    let c = b | 32;
    assert(97 <= c <= 122 <==> 65 <= b <= 90 || 97 <= b <= 122) by (bit_vector) requires c == b | 32;
    assert(65 <= b <= 90 ==> c == b + 32) by (bit_vector) requires c == b | 32;
    assert(97 <= b <= 122 ==> c == b) by (bit_vector) requires c == b | 32;
    (c as u32).wrapping_sub(97) as u64 + 10
}

/// The unit at place `i`.
#[inline(always)]
fn observe(s:*const CodeUnit,i:usize,Ghost(view):Ghost<Seq<u8>>,Tracked(units):Tracked<&Units<'_>>) -> (b:u8)
    requires i < view.len(), units.give(s,view)
    ensures b == view[i as int],
    opens_invariants none
{
    proof {
        inside::<CodeUnit>(units.data@.addr as int,units.from + i,units.n);
        inside::<CodeUnit>(units.data@.addr as int,units.from,units.n);
        assert((units.from + i) * width::<CodeUnit>() == units.from * width::<CodeUnit>() + i * width::<CodeUnit>()) by (nonlinear_arith);
        assert(0 <= i * width::<CodeUnit>()) by (nonlinear_arith) requires 0 <= width::<CodeUnit>(), 0 <= i;
        assert(units.cells.map.dom().contains(units.from + i));
    }
    to_byte(*ptr_ref(s.with_addr(s.addr() + i * size_of::<CodeUnit>()),Tracked(units.cells.map.tracked_borrow(units.from + i))))
}

pub(super) open spec fn base_ok(base:i32) -> bool { base == 0 || 2 <= base <= 36 }
pub(super) open spec fn x(c:u8) -> bool { c == 120 || c == 88 }
pub(super) open spec fn sign(c:u8) -> bool { c == 43 || c == 45 }
pub(super) open spec fn z(s:Seq<u8>) -> bool {
    0 < s.len() && s.len() <= isize::MAX as int && s[s.len()-1] == 0 &&
    (forall |i:int| 0 <= i < s.len()-1 ==> #[trigger] s[i] != 0)
}

pub(super) struct Prefix { pub(super) first:usize, pub(super) base:u64, pub(super) neg:bool }

pub(super) open spec fn whitespace(s:Seq<u8>, i:int) -> bool {
    forall |j:int| 0 <= j < i ==> ws(#[trigger] s[j])
}

pub(super) open spec fn unsigned_start(s:Seq<u8>,i:int) -> int {
    i + if sign(s[i]) { 1int } else { 0int }
}

pub(super) open spec fn hex_start(s:Seq<u8>, i:int, base:i32)->bool {
    (base == 0 || base == 16) && s[i] == 48 && x(s[i+1]) && digit(s[i+2]) < 16
}

pub(super) open spec fn effective_base(s:Seq<u8>, i:int, base:i32)->int {
    if hex_start(s,i,base) {16}
    else if base != 0 {base as int}
    else if s[i] == 48 {8}
    else {10}
}

pub(super) open spec fn prefix_ok(s:Seq<u8>, base:i32, p:Prefix)->bool {
    exists |i:int| 0 <= i < s.len() && whitespace(s,i) && !ws(#[trigger] s[i]) &&
        p.neg == (s[i] == 45) &&
        p.base == effective_base(s,unsigned_start(s,i),base) &&
        p.first == unsigned_start(s,i) + if hex_start(s,unsigned_start(s,i),base) {2int} else {0int}
}

#[inline(always)]
fn prefix(s:*const CodeUnit,base:i32,Ghost(view):Ghost<Seq<u8>>,Tracked(units):Tracked<&Units<'_>>) -> (r:Prefix)
    requires z(view), units.give(s,view), base_ok(base)
    ensures r.first < view.len(), 2 <= r.base <= 36, prefix_ok(view,base,r),
    opens_invariants none
{
    let mut p = 0usize;
    let mut b = observe(s,p,Ghost(view),Tracked(units));
    while space(b)
        invariant z(view), units.give(s,view), p < view.len(), whitespace(view,p as int), b == view[p as int]
        decreases view.len() - p
    {
        assert(p + 1 < view.len());
        proof { assert(whitespace(view,p+1)); }
        p += 1;
        b = observe(s,p,Ghost(view),Tracked(units));
    }
    let ghost sign_pos = p as int;
    let neg = b == 45;
    if b == 43 || b == 45 {
        assert(p+1 < view.len());
        p += 1;
        b = observe(s,p,Ghost(view),Tracked(units));
    }
    let ghost u = p as int;
    assert(u == unsigned_start(view,sign_pos));
    let mut radix = if base == 0 {10u64} else {base as u64};
    if (base == 0 || base == 16) && b == 48 {
        assert(p+1 < view.len());
        let c = observe(s,p+1,Ghost(view),Tracked(units));
        if c == 120 || c == 88 {
            assert(p+2 < view.len());
            let d = observe(s,p+2,Ghost(view),Tracked(units));
            if decode(d) < 16 {
                radix = 16;
                p += 2;
            } else if base == 0 { radix = 8; }
        } else if base == 0 { radix = 8; }
    }
    let r = Prefix { first:p, base:radix, neg };
    proof {
        assert(whitespace(view,sign_pos));
        assert(!ws(view[sign_pos]));
        assert(r.base == effective_base(view,u,base));
        assert(r.first == u + if hex_start(view,u,base) {2int} else {0int});
        assert(prefix_ok(view,base,r));
    }
    r
}

pub(super) open spec fn limit(signed:bool,neg:bool) -> int {
    if !signed {u64::MAX as int}
    else if neg {0x8000000000000000int}
    else {i64::MAX as int}
}

pub(super) open spec fn good(s:Seq<u8>,start:int,stop:int,base:u64) -> bool {
    forall |i:int| start <= i < stop ==> digit(#[trigger] s[i]) < base
}

pub(super) open spec fn ext(v:int,base:u64,d:u64) -> int { v * base as int + d as int }

pub(super) open spec fn magnitude(s:Seq<u8>, start:int, stop:int, base:u64)->int
    decreases stop-start
{
    if stop <= start {0} else {
        magnitude(s,start,stop-1,base) * base as int + digit(s[stop-1])
    }
}

/// Take digits as long as the number is at most `edge`, so that one more
/// cannot overflow. Returns the position after them, the number, and whether
/// a digit may follow.
#[inline(always)]
fn leading(s:*const CodeUnit,first:usize,base:u64,edge:u64,Ghost(view):Ghost<Seq<u8>>,Tracked(units):Tracked<&Units<'_>>) -> (r:(usize,u64,bool))
    requires z(view), units.give(s,view), first < view.len(), 2 <= base <= 36,
        edge * base + base - 1 <= i64::MAX
    ensures first <= r.0 < view.len(), good(view,first as int,r.0 as int,base),
        r.1 == magnitude(view,first as int,r.0 as int,base), r.1 <= i64::MAX,
        !r.2 ==> digit(view[r.0 as int]) >= base,
        forall |k:int| first <= k <= r.0 ==> #[trigger] magnitude(view,first as int,k,base) <= i64::MAX,
    opens_invariants none
{
    let mut i = first;
    let mut v = 0u64;
    let mut d = digit_in(observe(s,i,Ghost(view),Tracked(units)),base);
    while d < base
        invariant
            z(view), units.give(s,view), first <= i < view.len(), 2 <= base <= 36,
            edge * base + base - 1 <= i64::MAX, d < base ==> d == digit(view[i as int]),
            d >= base ==> digit(view[i as int]) >= base, good(view,first as int,i as int,base),
            v == magnitude(view,first as int,i as int,base), v <= i64::MAX,
            forall |k:int| first <= k <= i ==> #[trigger] magnitude(view,first as int,k,base) <= i64::MAX,
        decreases view.len()-i
    {
        if v > edge { return (i,v,true); }
        assert(v * base <= edge * base) by (nonlinear_arith) requires v <= edge;
        assert(magnitude(view,first as int,i + 1,base) == ext(v as int,base,d));
        assert(i+1 < view.len());
        proof {
            assert(good(view,first as int,i+1,base));
            assert forall |k:int| first <= k <= i as int+1
                implies #[trigger] magnitude(view,first as int,k,base) <= i64::MAX by {
                if k == i as int+1 { assert(v * base + d <= i64::MAX); }
            }
        }
        v = v * base + d;
        i += 1;
        d = digit_in(observe(s,i,Ghost(view),Tracked(units)),base);
    }
    (i,v,false)
}

pub(super) open spec fn modulus() -> int { 0x10000000000000000 }

pub(super) open spec fn first_over(s:Seq<u8>,start:int,cut:int,base:u64,cap:int)->bool {
    &&& start < cut
    &&& magnitude(s,start,cut,base) > cap
    &&& forall|k:int| start<=k<cut ==> #[trigger] magnitude(s,start,k,base)<=cap
}

pub(super) const EINVAL:i32 = 22;
pub(super) const ERANGE:i32 = 34;
const MIN_MAG:u64 = 0x8000000000000000;

pub(super) struct Scan {
    pub value:u64,
    pub end:usize,
    pub err:i32,
}

pub(super) open spec fn negative_bits(v:int) -> int { if v == 0 {0} else {0x10000000000000000int - v} }

#[inline(always)]
fn sign_bits(v:u64,neg:bool)->(r:u64)
    ensures r == if neg {negative_bits(v as int)} else {v as int},
    opens_invariants none
{
    if neg && v != 0 { u64::MAX - v + 1 } else { v }
}

pub(super) open spec fn scan_result(view:Seq<u8>,base:i32,signed:bool,wrap:bool,r:Scan)->bool {
    &&& !base_ok(base) ==> r.err == EINVAL && r.end == 0 && r.value == 0
    &&& base_ok(base) ==> r.end < view.len()
    &&& r.err == 0 || r.err == EINVAL || r.err == ERANGE
    &&& base_ok(base) ==> exists |p:Prefix, stop:int|
            prefix_ok(view,base,p) && p.first <= stop < view.len() &&
            #[trigger] good(view,p.first as int,stop,p.base) && digit(view[stop]) >= p.base &&
            (
                if stop == p.first {
                    r.end == 0 && r.err == EINVAL && r.value == 0
                } else if wrap {
                    let m = magnitude(view,p.first as int,stop,p.base);
                    r.end == stop && r.err == 0 &&
                    r.value == if p.neg {negative_bits(m % modulus())} else {m % modulus()}
                } else {
                    let m = magnitude(view,p.first as int,stop,p.base);
                    let bound = limit(signed,p.neg);
                    r.end == stop &&
                    r.err == (if m > bound { ERANGE } else { 0 }) &&
                    (r.err == ERANGE ==> exists|cut:int| cut<=stop && first_over(view,p.first as int,cut,p.base,bound)) &&
                    r.value == if p.neg && (m <= bound || signed) {negative_bits(if m > bound {bound} else {m})}
                               else {if m > bound {bound} else {m}}
                }
            )
}

#[inline(always)]
pub(super) fn scan(s:*const CodeUnit, base:i32,signed:bool, wrap:bool,Ghost(view):Ghost<Seq<u8>>,Tracked(units):Tracked<&Units<'_>>) -> (r:Scan)
    requires !base_ok(base) || z(view) && units.give(s,view),
    ensures scan_result(view,base,signed,wrap,r),
    opens_invariants none
{
    if base < 0 || base == 1 || base > 36 {
        return Scan { value:0,end:0,err:EINVAL };
    }
    let p = prefix(s,base,Ghost(view),Tracked(units));
    let cap = if signed { if p.neg { MIN_MAG } else { i64::MAX as u64 } } else { u64::MAX };
    // Each copy multiplies by a constant.
    let (mut i, mut v, more) = if p.base == 10 { leading(s,p.first,10,922_337_203_685_477_579,Ghost(view),Tracked(units)) }
        else if p.base == 16 { leading(s,p.first,16,0x07ff_ffff_ffff_ffff,Ghost(view),Tracked(units)) }
        else {
            assert(0x01ff_ffff_ffff_ffff * p.base <= 0x01ff_ffff_ffff_ffff * 36) by (nonlinear_arith) requires p.base <= 36;
            leading(s,p.first,p.base,0x01ff_ffff_ffff_ffff,Ghost(view),Tracked(units))
        };
    let mut over = false;
    let ghost mut cutoff = None::<int>;
    let mut d = if more { digit_in(observe(s,i,Ghost(view),Tracked(units)),p.base) } else { p.base };
    while d < p.base && !over
        invariant
            z(view), units.give(s,view), p.first <= i < view.len(), 2 <= p.base <= 36,
            d < p.base ==> d == digit(view[i as int]), d >= p.base ==> digit(view[i as int]) >= p.base, good(view,p.first as int,i as int,p.base),
            cap == limit(signed,p.neg),
            0 <= magnitude(view,p.first as int,i as int,p.base),
            wrap ==> !over,
            wrap ==> v == magnitude(view,p.first as int,i as int,p.base) % modulus(),
            !wrap && !over ==> forall|k:int| p.first<=k<=i ==> #[trigger] magnitude(view,p.first as int,k,p.base)<=cap,
            over ==> cutoff.is_some() && cutoff.unwrap() <= i
                && first_over(view,p.first as int,cutoff.unwrap(),p.base,cap as int),
            !wrap && !over ==> v == magnitude(view,p.first as int,i as int,p.base) && v <= cap,
            !wrap && over ==> magnitude(view,p.first as int,i as int,p.base) > cap,
        decreases view.len()-i
    {
        let ghost m = magnitude(view,p.first as int,i as int,p.base);
        let ghost m_next = magnitude(view,p.first as int,i + 1,p.base);
        assert(m_next == ext(m,p.base,d));
        assert(m * p.base as int >= m) by (nonlinear_arith)
            requires m >= 0, p.base >= 2;
        if wrap {
            let prod = v.wrapping_mul(p.base);
            let next = prod.wrapping_add(d);
            proof {
                vstd::arithmetic::div_mod::lemma_mul_mod_noop_left(m,p.base as int,modulus());
                vstd::arithmetic::div_mod::lemma_add_mod_noop(m*p.base as int,d as int,modulus());
                vstd::arithmetic::div_mod::lemma_add_mod_noop(v as int*p.base as int,d as int,modulus());
                assert(next == m_next % modulus());
            }
            v = next;
        } else if v < 0x0200000000000000u64 {
            // Common short/mid-number path. 2^57 * 36 fits below even
            // the tightest signed limit, so a checked 128-bit product
            // would redundantly retest the already established bound.
            assert((v as int) * (p.base as int) <= 0x0200000000000000int * 36) by (nonlinear_arith)
                requires 0 <= v < 0x0200000000000000u64, 2 <= p.base <= 36;
            assert((v as int) * (p.base as int) + d <= cap as int);
            v = v * p.base + d;
        } else {
            // A 128-bit product is sufficient: both runtime factors are at
            // most u64::MAX and 36 respectively, and the digit is at most 35.
            assert((v as int) * (p.base as int) <= (u64::MAX as int) * 36) by (nonlinear_arith)
                requires 0 <= v <= u64::MAX, 2 <= p.base <= 36;
            assert((v as int) * (p.base as int) + d <= u128::MAX as int);
            let wide = (v as u128) * (p.base as u128) + (d as u128);
            if wide > cap as u128 {
                over = true;
                proof {
                    cutoff = Some(i as int + 1);
                    assert(first_over(view,p.first as int,i as int+1,p.base,cap as int));
                }
            }
            else { v = wide as u64; }
        }
        assert(i+1 < view.len());
        proof {
            assert(good(view,p.first as int,i+1,p.base));
            if !wrap && !over {
                assert forall|k:int| p.first<=k<=i as int+1
                    implies #[trigger] magnitude(view,p.first as int,k,p.base)<=cap by {
                    if k==i as int+1 {assert(m_next<=cap);}
                }
            }
        }
        i += 1;
        d = digit_in(observe(s,i,Ghost(view),Tracked(units)),p.base);
    }
    // After saturation there is no need to update the magnitude. Still
    // consume all valid digits to match strto*'s required end pointer.
    while d < p.base
        invariant
            z(view), units.give(s,view), p.first <= i < view.len(), 2 <= p.base <= 36,
            d < p.base ==> d == digit(view[i as int]), d >= p.base ==> digit(view[i as int]) >= p.base, good(view,p.first as int,i as int,p.base),
            cap == limit(signed,p.neg),
            d < p.base ==> over,
            0 <= magnitude(view,p.first as int,i as int,p.base),
            wrap ==> !over,
            wrap ==> v == magnitude(view,p.first as int,i as int,p.base) % modulus(),
            !wrap && !over ==> forall|k:int| p.first<=k<=i ==> #[trigger] magnitude(view,p.first as int,k,p.base)<=cap,
            over ==> cutoff.is_some() && cutoff.unwrap() <= i
                && first_over(view,p.first as int,cutoff.unwrap(),p.base,cap as int),
            !wrap && !over ==> v == magnitude(view,p.first as int,i as int,p.base) && v <= cap,
            !wrap && over ==> magnitude(view,p.first as int,i as int,p.base) > cap,
        decreases view.len()-i
    {
        assert(over && !wrap);
        let ghost m = magnitude(view,p.first as int,i as int,p.base);
        let ghost m_next = magnitude(view,p.first as int,i+1,p.base);
        assert(m_next == ext(m,p.base,d));
        assert(m_next > cap) by (nonlinear_arith)
            requires m > cap, cap >= 0, p.base >= 2, d >= 0, m_next == m * p.base as int + d as int;
        assert(i+1 < view.len());
        proof { assert(good(view,p.first as int,i+1,p.base)); }
        i += 1;
        d = digit_in(observe(s,i,Ghost(view),Tracked(units)),p.base);
    }
    let r = if i == p.first {
        Scan {value:0,end:0,err:EINVAL}
    } else if over {
        Scan {value:sign_bits(cap,signed && p.neg),end:i,err:ERANGE}
    } else {
        Scan {value:sign_bits(v,p.neg),end:i,err:0}
    };
    proof {
        {
            let stop = i as int;
            let m = magnitude(view,p.first as int,stop,p.base);
            assert(prefix_ok(view,base,p));
            assert(good(view,p.first as int,stop,p.base));
            assert(digit(view[stop]) >= p.base);
            if stop != p.first && wrap {
                assert(r.end == stop && r.err == 0);
                assert(r.value == if p.neg {negative_bits(m % modulus())} else {m % modulus()});
            }
            if stop != p.first && !wrap {
                let bound = limit(signed,p.neg);
                assert(r.err == if m > bound {ERANGE} else {0});
                if r.err==ERANGE {
                    assert(exists|cut:int| cut<=stop && first_over(view,p.first as int,cut,p.base,bound)) by {
                        let cut=cutoff.unwrap();
                    };
                }
                assert(r.value == if p.neg && (m <= bound || signed) {negative_bits(if m > bound {bound} else {m})}
                                  else {if m > bound {bound} else {m}});
            }
        }
    }
    r
}
}
