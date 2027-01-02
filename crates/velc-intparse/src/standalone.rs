#![no_std]
// `c_char` is signed on one of the two architectures only.
#![allow(clippy::unnecessary_cast)]
#![deny(unsafe_op_in_unsafe_fn)]
//! C integer conversion on Linux x86_64 LP64.
use core::ffi::{c_char, c_int, c_long, c_longlong, c_ulong, c_ulonglong};
use errno::{Frame, set_framed};
use velc_base::caller;
use velc_base::errno;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write},
};
mod scanner;
use caller::Cells;
#[cfg(verus_keep_ghost)]
use caller::{place, pointing};
type CodeUnit = u8;

verus! {
spec fn byte_value(c: CodeUnit) -> int { c as int }
#[inline(always)]
fn to_byte(c: CodeUnit) -> (r: u8)
    ensures r == byte_value(c),
    opens_invariants none
{ c }

/// The existing C input and optional separate end slot, with their erased rights.
#[inline(always)]
pub closed spec fn given(s: *const c_char, end: *mut *mut c_char, base: i32,
    view: Seq<u8>, bytes: Cells<u8>, slot: Option<PointsTo<*mut c_char>>) -> bool {
    &&& pointing(s as *mut u8)
    &&& (scanner::base_ok(base) ==> decimal_input(s, view, bytes))
    &&& (end@.addr != 0 ==> slot is Some && slot->0.ptr() == end)
}

spec fn end_at(s: *const c_char, offset: usize) -> *mut c_char {
    (s as *mut c_char).with_addr((s@.addr as usize).wrapping_add(offset))
}

spec fn end_effect(s: *const c_char, end: *mut *mut c_char, offset: usize,
    before: Option<PointsTo<*mut c_char>>, after: Option<PointsTo<*mut c_char>>) -> bool {
    if end@.addr == 0 { after == before }
    else { after is Some && after->0.ptr() == end && after->0.is_init() && after->0.value() == end_at(s, offset) }
}

#[inline(always)]
pub closed spec fn converted(s: *const c_char, end: *mut *mut c_char, view: Seq<u8>, base: i32,
    signed: bool, value: u64, before: Option<PointsTo<*mut c_char>>, after: Option<PointsTo<*mut c_char>>,
    prior: Frame, next: Frame) -> bool {
    exists |r: scanner::Scan| #[trigger] scanner::scan_result(view, base, signed, false, r) &&
        r.value == value && end_effect(s, end, r.end, before, after) &&
        (if r.err == 0 { prior == next } else { Frame::wrote(prior, next, r.err) })
}

// Distinct link sections prevent LLVM from merging C entry addresses.
// The actual scanner stays shared through the signed/unsigned helper.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.strtol")]
/// # Safety
/// For a valid base, `s` is a stable NUL-terminated input. A non-null `end`
/// is a separate writable pointer slot, which need not be initialized.
pub unsafe extern "C" fn strtol(s: *const c_char, end: *mut *mut c_char, base: c_int,
    Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>,
    Tracked(slot): Tracked<&mut Option<PointsTo<*mut c_char>>>, Tracked(frame): Tracked<&mut Frame>) -> (r: c_long)
    requires given(s, end, base, view, *bytes, *old(slot)),
    ensures converted(s, end, view, base, true, r as u64, *old(slot), *final(slot), *old(frame), *final(frame)),
    opens_invariants none
{
    let word = convert::<true>(s, end, base, Ghost(view), Tracked(bytes), Tracked(slot), Tracked(frame));
    assert(word as i64 as u64 == word) by(bit_vector);
    word as c_long
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.strtoll")]
/// # Safety
/// See the C `strtol` contract.
pub unsafe extern "C" fn strtoll(s: *const c_char, end: *mut *mut c_char, base: c_int,
    Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>,
    Tracked(slot): Tracked<&mut Option<PointsTo<*mut c_char>>>, Tracked(frame): Tracked<&mut Frame>) -> (r: c_longlong)
    requires given(s, end, base, view, *bytes, *old(slot)),
    ensures converted(s, end, view, base, true, r as u64, *old(slot), *final(slot), *old(frame), *final(frame)),
    opens_invariants none
{
    let word = convert::<true>(s, end, base, Ghost(view), Tracked(bytes), Tracked(slot), Tracked(frame));
    assert(word as i64 as u64 == word) by(bit_vector);
    word as c_longlong
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.strtoimax")]
/// # Safety
/// See the C `strtol` contract.
pub unsafe extern "C" fn strtoimax(s: *const c_char, end: *mut *mut c_char, base: c_int,
    Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>,
    Tracked(slot): Tracked<&mut Option<PointsTo<*mut c_char>>>, Tracked(frame): Tracked<&mut Frame>) -> (r: i64)
    requires given(s, end, base, view, *bytes, *old(slot)),
    ensures converted(s, end, view, base, true, r as u64, *old(slot), *final(slot), *old(frame), *final(frame)),
    opens_invariants none
{
    let word = convert::<true>(s, end, base, Ghost(view), Tracked(bytes), Tracked(slot), Tracked(frame));
    assert(word as i64 as u64 == word) by(bit_vector);
    word as i64
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.strtoul")]
/// # Safety
/// See the C `strtol` contract.
pub unsafe extern "C" fn strtoul(s: *const c_char, end: *mut *mut c_char, base: c_int,
    Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>,
    Tracked(slot): Tracked<&mut Option<PointsTo<*mut c_char>>>, Tracked(frame): Tracked<&mut Frame>) -> (r: c_ulong)
    requires given(s, end, base, view, *bytes, *old(slot)),
    ensures converted(s, end, view, base, false, r, *old(slot), *final(slot), *old(frame), *final(frame)),
    opens_invariants none
{
    convert::<false>(s, end, base, Ghost(view), Tracked(bytes), Tracked(slot), Tracked(frame))
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.strtoull")]
/// # Safety
/// See the C `strtol` contract.
pub unsafe extern "C" fn strtoull(s: *const c_char, end: *mut *mut c_char, base: c_int,
    Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>,
    Tracked(slot): Tracked<&mut Option<PointsTo<*mut c_char>>>, Tracked(frame): Tracked<&mut Frame>) -> (r: c_ulonglong)
    requires given(s, end, base, view, *bytes, *old(slot)),
    ensures converted(s, end, view, base, false, r, *old(slot), *final(slot), *old(frame), *final(frame)),
    opens_invariants none
{
    convert::<false>(s, end, base, Ghost(view), Tracked(bytes), Tracked(slot), Tracked(frame))
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.strtoumax")]
/// # Safety
/// See the C `strtol` contract.
pub unsafe extern "C" fn strtoumax(s: *const c_char, end: *mut *mut c_char, base: c_int,
    Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>,
    Tracked(slot): Tracked<&mut Option<PointsTo<*mut c_char>>>, Tracked(frame): Tracked<&mut Frame>) -> (r: u64)
    requires given(s, end, base, view, *bytes, *old(slot)),
    ensures converted(s, end, view, base, false, r, *old(slot), *final(slot), *old(frame), *final(frame)),
    opens_invariants none
{
    convert::<false>(s, end, base, Ghost(view), Tracked(bytes), Tracked(slot), Tracked(frame))
}

/// Initialized bytes through the terminating zero, lent by the caller.
#[inline(always)]
pub closed spec fn decimal_input(s: *const c_char, view: Seq<u8>, cells: Cells<u8>) -> bool {
    scanner::z(view) && caller::holds(cells, s as *mut u8, view.len() as int) &&
        caller::valued(cells, view.len() as int) &&
        forall|i: int| 0 <= i < view.len() ==> #[trigger] view[i] == cells.map[i].value()
}

spec fn decimal_word(view: Seq<u8>, p: scanner::Prefix, stop: int, word: u64) -> bool {
    &&& scanner::prefix_ok(view, 10, p) && p.first <= stop < view.len()
    &&& scanner::good(view, p.first as int, stop, p.base) && scanner::digit(view[stop]) >= p.base
    &&& word == if stop == p.first { 0int } else {
        let mag = scanner::magnitude(view, p.first as int, stop, p.base) % scanner::modulus();
        if p.neg { scanner::negative_bits(mag) } else { mag }
    }
}

spec fn decimal_bits(view: Seq<u8>, word: u64) -> bool {
    exists |p: scanner::Prefix, stop: int| #[trigger] decimal_word(view, p, stop, word)
}

spec fn signed_decimal(view: Seq<u8>, p: scanner::Prefix, stop: int) -> int {
    let mag = scanner::magnitude(view, p.first as int, stop, 10);
    if p.neg { -mag } else { mag }
}

spec fn representable(v: int, narrow: bool) -> bool {
    if narrow { i32::MIN as int <= v <= i32::MAX as int }
    else { i64::MIN as int <= v <= i64::MAX as int }
}

/// Exact signed value in the C-defined range, with the pinned narrowing elsewhere.
#[inline(always)]
pub closed spec fn decimal_result(view: Seq<u8>, r: i64, narrow: bool) -> bool {
    exists |p: scanner::Prefix, stop: int, word: u64| #[trigger] decimal_word(view, p, stop, word) && {
        let v = signed_decimal(view, p, stop);
        &&& r == if narrow { word as i32 as i64 } else { word as i64 }
        &&& representable(v, narrow) ==> r as int == v
    }
}

proof fn decimal_exact(view: Seq<u8>, word: u64, narrow: bool)
    requires decimal_bits(view, word),
    ensures decimal_result(view, if narrow { word as i32 as i64 } else { word as i64 }, narrow),
{
    let (p, stop) = choose |p: scanner::Prefix, stop: int| #[trigger] decimal_word(view, p, stop, word);
    assert(p.base == 10);
    let v = signed_decimal(view, p, stop);
    if representable(v, narrow) {
        let mag = scanner::magnitude(view, p.first as int, stop, 10);
        if stop == p.first {
            assert(mag == 0);
        } else {
            assert(-0x8000_0000_0000_0000int <= mag <= 0x8000_0000_0000_0000int);
            if mag >= 0 {
                vstd::arithmetic::div_mod::lemma_small_mod(mag as nat, 0x1_0000_0000_0000_0000nat);
            } else {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                    mag, 0x1_0000_0000_0000_0000int, -1, mag + 0x1_0000_0000_0000_0000int,
                );
            }
        }
        let signed = v as i64;
        assert(signed as int == v);
        if v < 0 {
            let inv = (-1 - v) as u64;
            assert(inv <= i64::MAX as u64 && inv as i64 as int == -1 - v);
            assert(word == u64::MAX - inv);
            assert(signed == word as i64) by(bit_vector)
                requires signed == -1i64 - inv as i64, inv <= i64::MAX as u64, word == u64::MAX - inv;
        } else {
            assert(word == v);
            assert(word as i64 == signed);
        }
        assert(word as i64 as i32 == word as i32) by(bit_vector);
    }
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.atoi")]
/// # Safety
/// `s` must be a readable, NUL-terminated C string.
pub unsafe extern "C" fn atoi(s: *const c_char, Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>) -> (r: c_int)
    requires decimal_input(s, view, *bytes),
    ensures decimal_result(view, r as i64, true),
{
    let word = simple(s, Ghost(view), Tracked(bytes));
    proof { decimal_exact(view, word, true); }
    word as c_int
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.atol")]
/// # Safety
/// `s` must be a readable, NUL-terminated C string.
pub unsafe extern "C" fn atol(s: *const c_char, Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>) -> (r: c_long)
    requires decimal_input(s, view, *bytes),
    ensures decimal_result(view, r as i64, false),
{
    let word = simple(s, Ghost(view), Tracked(bytes));
    proof { decimal_exact(view, word, false); }
    word as c_long
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.atoll")]
/// # Safety
/// `s` must be a readable, NUL-terminated C string.
pub unsafe extern "C" fn atoll(s: *const c_char, Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>) -> (r: c_longlong)
    requires decimal_input(s, view, *bytes),
    ensures decimal_result(view, r as i64, false),
{
    let word = simple(s, Ghost(view), Tracked(bytes));
    proof { decimal_exact(view, word, false); }
    word as c_longlong
}

#[inline(always)]
fn store_end(s: *const c_char, end: *mut *mut c_char, offset: usize, Tracked(slot): Tracked<&mut PointsTo<*mut c_char>>)
    requires old(slot).ptr() == end,
    ensures final(slot).ptr() == end, final(slot).is_init(), final(slot).value() == end_at(s, offset),
    opens_invariants none
{
    ptr_mut_write(end, Tracked(slot), (s as *mut c_char).with_addr(s.addr().wrapping_add(offset)));
}

#[inline(never)]
fn convert<const SIGNED: bool>(s: *const c_char, end: *mut *mut c_char, base: c_int,
    Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>,
    Tracked(slot): Tracked<&mut Option<PointsTo<*mut c_char>>>, Tracked(frame): Tracked<&mut Frame>) -> (value: u64)
    requires given(s, end, base, view, *bytes, *old(slot)),
    ensures converted(s, end, view, base, SIGNED, value, *old(slot), *final(slot), *old(frame), *final(frame)),
    opens_invariants none
{
    let ghost data = s as *mut u8;
    assert(place(data, 0) == data);
    let tracked units = scanner::Units { cells: bytes, data, n: view.len() as int, from: 0 };
    let r = scanner::scan(s as *const u8, base, SIGNED, false, Ghost(view), Tracked(&units));
    if end.addr() != 0 {
        proof {
            // On supported bases the stored address names the actual borrowed cell.
            if scanner::base_ok(base) {
                broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
                caller::layouts();
                caller::inside::<u8>(data@.addr as int, r.end as int, view.len() as int);
                assert(bytes.map.dom().contains(r.end as int));
                assert(bytes.map[r.end as int].is_init());
                assert(bytes.map[r.end as int].ptr() == end_at(s, r.end) as *mut u8);
            }
        }
        store_end(s, end, r.end, Tracked(slot.tracked_borrow_mut()));
    }
    assert(end_effect(s, end, r.end, *old(slot), *slot));
    if r.err != 0 {
        let value = report(r.err, r.value, Tracked(frame));
        assert(Frame::wrote(*old(frame), *frame, r.err));
        assert(converted(s, end, view, base, SIGNED, value, *old(slot), *slot, *old(frame), *frame));
        return value;
    }
    assert(*frame == *old(frame));
    assert(converted(s, end, view, base, SIGNED, r.value, *old(slot), *slot, *old(frame), *frame));
    r.value
}
/// Out of line, so that a conversion without an error needs no stack frame.
#[cold]
#[inline(never)]
fn report(err: i32, value: u64, Tracked(frame): Tracked<&mut Frame>) -> (r: u64)
    ensures r == value, Frame::wrote(*old(frame), *final(frame), err),
    opens_invariants none
{
    set_framed(err, Tracked(frame));
    value
}

#[inline(always)]
fn simple(s: *const c_char, Ghost(view): Ghost<Seq<u8>>, Tracked(bytes): Tracked<&Cells<u8>>) -> (r: u64)
    requires decimal_input(s, view, *bytes),
    ensures decimal_bits(view, r),
{
    let ghost data = s as *mut u8;
    assert(place(data, 0) == data);
    let tracked units = scanner::Units { cells: bytes, data, n: view.len() as int, from: 0 };
    let r = scanner::scan(s as *const u8, 10, false, true, Ghost(view), Tracked(&units));
    proof {
        let (p, stop) = choose |p: scanner::Prefix, stop: int|
            scanner::prefix_ok(view, 10, p) && p.first <= stop < view.len() &&
            #[trigger] scanner::good(view, p.first as int, stop, p.base) && scanner::digit(view[stop]) >= p.base &&
            (if stop == p.first {
                r.end == 0 && r.err == scanner::EINVAL && r.value == 0
            } else {
                let mag = scanner::magnitude(view, p.first as int, stop, p.base) % scanner::modulus();
                r.end == stop && r.err == 0 &&
                r.value == if p.neg { scanner::negative_bits(mag) } else { mag }
            });
        assert(decimal_word(view, p, stop, r.value));
    }
    r.value
}
}

core::arch::global_asm!(
    ".weak __strtol_internal",
    ".set __strtol_internal,strtol",
    ".weak __strtoll_internal",
    ".set __strtoll_internal,strtoll",
    ".weak __strtoimax_internal",
    ".set __strtoimax_internal,strtoimax",
    ".weak __strtoul_internal",
    ".set __strtoul_internal,strtoul",
    ".weak __strtoull_internal",
    ".set __strtoull_internal,strtoull",
    ".weak __strtoumax_internal",
    ".set __strtoumax_internal,strtoumax",
);

// POSIX legacy printable integer conversion; NOT an encoding for secrets.
// Each character carries six low bits first. The sixth contributes only two
// bits because the pinned API uses a 32-bit word, then sign-extends to long.
verus! {
spec fn glyph_of(d:u8)->u8 {
    if d<12 {(46+d as int) as u8} else if d<38 {(53+d as int) as u8} else {(59+d as int) as u8}
}
spec fn in_alphabet(c:u8)->bool {
    (46<=c<=57)||(65<=c<=90)||(97<=c<=122)
}
#[inline(always)]
fn a64_glyph(d:u8)->(c:u8)
    requires d<64,
    ensures c==glyph_of(d),in_alphabet(c),
            (c<=57 ==> d as int==c as int-46),
            (65<=c<=90 ==> d as int==c as int-53),
            (97<=c<=122 ==> d as int==c as int-59),
{
    if d<12 {46+d} else if d<38 {53+d} else {59+d}
}
#[inline(always)]
fn a64_digit(c:u8)->(v:Option<u8>)
    ensures v.is_some()==in_alphabet(c),v.is_some() ==> v.unwrap()<64 && glyph_of(v.unwrap())==c,
            forall|d:u8| d<64 && #[trigger] glyph_of(d)==c ==> v==Some(d),
{
    if c<46 {None} else if c<=57 {Some(c-46)} else if c<65 {None}
    else if c<=90 {Some(c-53)} else if c<97 {None} else if c<=122 {Some(c-59)} else {None}
}
spec fn limb_value(w:u32,i:int)->u8 {
    if i==0 {(w&63) as u8} else if i==1 {((w>>6)&63) as u8}
    else if i==2 {((w>>12)&63) as u8} else if i==3 {((w>>18)&63) as u8}
    else if i==4 {((w>>24)&63) as u8} else {(w>>30) as u8}
}
spec fn image_word(a:u8,b:u8,c:u8,d:u8,e:u8,f:u8)->u32 {
    (a as u32)|((b as u32)<<6)|((c as u32)<<12)|((d as u32)<<18)|((e as u32)<<24)|((f as u32)<<30)
}
#[inline(always)]
fn a64_split(w:u32)->(q:[u8;6])
    ensures forall|i:int| 0<=i<6 ==> #[trigger] q[i]==limb_value(w,i) && q[i]<64,
            image_word(q[0],q[1],q[2],q[3],q[4],q[5])==w,
{
    let q=[(w&63) as u8,((w>>6)&63) as u8,((w>>12)&63) as u8,((w>>18)&63) as u8,((w>>24)&63) as u8,(w>>30) as u8];
    assert(((w&63) as u8)<64 && (((w>>6)&63) as u8)<64 && (((w>>12)&63) as u8)<64 && (((w>>18)&63) as u8)<64 && (((w>>24)&63) as u8)<64 && ((w>>30) as u8)<64) by(bit_vector);
    assert(((((w&63) as u8 as u32)|((((w>>6)&63) as u8 as u32)<<6)|((((w>>12)&63) as u8 as u32)<<12)|((((w>>18)&63) as u8 as u32)<<18)|((((w>>24)&63) as u8 as u32)<<24)|(((w>>30) as u8 as u32)<<30)))==w) by(bit_vector);
    q
}
#[inline(always)]
fn a64_join(a:u8,b:u8,c:u8,d:u8,e:u8,f:u8)->(w:u32)
    requires a<64,b<64,c<64,d<64,e<64,f<64,
    ensures w==image_word(a,b,c,d,e,f),
            limb_value(w,0)==a,limb_value(w,1)==b,limb_value(w,2)==c,
            limb_value(w,3)==d,limb_value(w,4)==e,limb_value(w,5)==(f&3),
{
    let w=(a as u32)|((b as u32)<<6)|((c as u32)<<12)|((d as u32)<<18)|((e as u32)<<24)|((f as u32)<<30);
    assert((w&63) as u8==a && ((w>>6)&63) as u8==b && ((w>>12)&63) as u8==c &&
        ((w>>18)&63) as u8==d && ((w>>24)&63) as u8==e && (w>>30) as u8==(f&3)) by(bit_vector)
        requires a<64,b<64,c<64,d<64,e<64,f<64,
          w==(a as u32)|((b as u32)<<6)|((c as u32)<<12)|((d as u32)<<18)|((e as u32)<<24)|((f as u32)<<30);
    w
}
#[inline(always)]
fn a64_used(a:&[u8;6])->(n:usize)
    ensures n<=6, n>0 ==> a[n as int-1]!=0,
            forall|i:int| n<=i<6 ==> #[trigger] a[i]==0,
{
    let mut n=6usize;
    while n>0 && a[n-1]==0
        invariant n<=6,forall|i:int| n<=i<6 ==> #[trigger] a[i]==0,
        decreases n
    {n-=1;}
    n
}
#[inline(always)]
fn a64_encode(w:u32)->(out:([u8;7],usize))
    ensures out.1<=6, out.0[out.1 as int]==0,
            forall|j:int| 0<=j<out.1 ==> #[trigger] out.0[j]==glyph_of(limb_value(w,j)),
            forall|j:int| out.1<=j<6 ==> #[trigger] limb_value(w,j)==0,
            out.1>0 ==> limb_value(w,out.1 as int-1)!=0,
{
    let q=a64_split(w);
    let n=a64_used(&q);
    let mut out=[0u8;7];
    let mut i=0usize;
    while i<n
        invariant i<=n,n<=6,
          forall|j:int| 0<=j<6 ==> #[trigger] q[j]==limb_value(w,j) && q[j]<64,
          forall|j:int| 0<=j<i ==> #[trigger] out[j]==glyph_of(limb_value(w,j)),
          forall|j:int| i<=j<7 ==> #[trigger] out[j]==0,
          forall|j:int| n<=j<6 ==> #[trigger] limb_value(w,j)==0,
          n>0 ==> limb_value(w,n as int-1)!=0,
        decreases n-i
    {
        out[i]=a64_glyph(q[i]);i+=1;
    }
    (out,n)
}

}

const _: () = {
    assert!(size_of::<Ghost<int>>() == 0);
    assert!(size_of::<Ghost<Seq<u8>>>() == 0);
    assert!(size_of::<Tracked<&caller::Cells<u8>>>() == 0);
};

verus! {
/// Only the first non-digit or six valid bytes need to be accessible.
#[inline(always)]
pub closed spec fn digits(s: *const c_char, n: int, bytes: caller::Cells<u8>) -> bool {
    &&& 0 <= n <= 6
    &&& caller::holds(bytes, s as *mut u8, caller::seen(6, n))
    &&& caller::valued(bytes, caller::seen(6, n))
    &&& forall|i: int| 0 <= i < caller::seen(6, n) ==>
        (in_alphabet(#[trigger] bytes.map[i].value()) <==> i < n)
}

spec fn digit_at(bytes: caller::Cells<u8>, n: int, i: int) -> u8 {
    if i < n {
        let c = bytes.map[i].value();
        (if c <= b'9' { c as int - 46 } else if c <= b'Z' { c as int - 53 } else { c as int - 59 }) as u8
    } else { 0u8 }
}

#[inline(always)]
pub closed spec fn decoded(bytes: caller::Cells<u8>, n: int, r: i64) -> bool {
    let w = r as u32;
    &&& r == w as i32 as i64
    &&& forall |i: int| 0 <= i < 6 ==> #[trigger] limb_value(w, i) ==
        (if i < 5 { digit_at(bytes, n, i) } else { digit_at(bytes, n, i) & 3u8 })
}

/// # Safety
/// The caller lends the digit prefix and its first terminator, if shorter than six.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn a64l(s: *const c_char, Ghost(n): Ghost<int>, Tracked(bytes): Tracked<&caller::Cells<u8>>) -> (r: c_long)
    requires digits(s, n, *bytes),
    ensures decoded(*bytes, n, r),
{
    let mut q = [0u8; 6];
    let mut i = 0usize;
    while i < 6
        invariant i <= n <= 6, digits(s, n, *bytes),
            forall|j: int| 0 <= j < 6 ==> #[trigger] q[j] < 64 &&
                (if j < i { glyph_of(q[j]) == bytes.map[j].value() } else { q[j] == 0 }),
        ensures i == n,
        decreases 6 - i,
    {
        assert(bytes.map[i as int].is_init());
        let c = *caller::look(s as *const u8, i, Ghost(caller::seen(6, n)), Tracked(bytes));
        assert(in_alphabet(c) <==> i < n);
        match a64_digit(c) {
            None => { assert(i == n); break; },
            Some(d) => { q[i] = d; i += 1; },
        }
    }
    let w = a64_join(q[0], q[1], q[2], q[3], q[4], q[5]);
    proof {
        assert((w as i32 as i64) as u32 == w) by(bit_vector);
        assert forall |j: int| 0 <= j < 6 implies #[trigger] limb_value(w, j) ==
            (if j < 5 { digit_at(*bytes, n, j) } else { digit_at(*bytes, n, j) & 3u8 }) by {
            assert(q[j] == digit_at(*bytes, n, j));
            assert(j == 0 || j == 1 || j == 2 || j == 3 || j == 4 || j == 5);
        }
    }
    w as i32 as i64
}
}

use core::sync::atomic::{AtomicU8, Ordering};
#[cfg(verus_keep_ghost)]
use vstd::std_specs::iter::IteratorSpec;
verus! {
exec static L64_RESULT: [AtomicU8; 7] = [
    AtomicU8::new(0), AtomicU8::new(0), AtomicU8::new(0), AtomicU8::new(0),
    AtomicU8::new(0), AtomicU8::new(0), AtomicU8::new(0),
];

#[verifier::external_body]
#[inline(always)]
fn l64a_buffer_address() -> (r: *mut c_char)
    ensures r@.addr != 0,
{
    L64_RESULT[0].as_ptr().cast()
}

// M11 records the byte written at this relaxed store, not the published buffer.
#[verifier::external_body]
#[inline(always)]
fn store_digit(slot: &AtomicU8, byte: u8) -> (receipt: Ghost<u8>)
    ensures receipt@ == byte,
{
    slot.store(byte, Ordering::Relaxed);
    Ghost(byte)
}

/// The seven-byte buffer is reused. Callers must copy before another call or
/// externally synchronize any concurrent use of the returned C buffer.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn l64a(x: c_long) -> (r: *mut c_char)
    ensures r@.addr != 0,
{
    let (encoded, n) = a64_encode(x as u32);
    broadcast use {vstd::std_specs::iter::take_postcondition, vstd::std_specs::iter::zip_postcondition};
    let cells: &[AtomicU8] = &L64_RESULT;
    let prefix = cells.iter().zip(encoded.iter()).take(n + 1);
    let ghost pairs = prefix.remaining();
    let ghost mut written = Seq::<u8>::empty();
    for (slot, &byte) in walk: prefix
        invariant walk.seq() == pairs, written.len() == walk.index(),
            forall |j:int| 0 <= j < pairs.len() ==> *#[trigger] pairs[j].1 == encoded[j],
            forall |j:int| 0 <= j < written.len() ==> #[trigger] written[j] == *pairs[j].1,
    {
        let _receipt = store_digit(slot, byte);
        assert(_receipt@ == byte);
        proof { written = written.push(_receipt@); }
    }
    assert(written.len() == n + 1 && written[n as int] == 0);
    l64a_buffer_address()
}
}

#[cfg(kani)]
#[path = "../../../verification/bounded/intparse.rs"]
mod bounded;
