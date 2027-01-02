#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Native wchar_t integer conversions (both pinned built-in locales).
use core::ffi::{c_int, c_long, c_longlong, c_ulong, c_ulonglong};
use errno::{Frame, set_framed};
use velc_base::caller;
use velc_base::errno;
use vstd::prelude::*;
#[path = "../../velc-intparse/src/scanner.rs"]
mod scanner;
use caller::{Cells, lend, look, put};
#[cfg(verus_keep_ghost)]
use caller::{holds, inside, lendable, place, valued};

type CodeUnit = i32;
const _: () = {
    assert!(size_of::<Ghost<Seq<CodeUnit>>>() == 0);
    assert!(size_of::<Tracked<&Cells<CodeUnit>>>() == 0);
    assert!(size_of::<Tracked<&mut Tracked<Option<Cells<*mut CodeUnit>>>>>() == 0);
    assert!(size_of::<Tracked<&mut Frame>>() == 0);
};

verus! {
/// A readable wide string and an optional writable end cell, which need not be initialized.
#[inline(always)]
pub closed spec fn given(s:*const i32, end:*mut *mut i32, raw:Seq<i32>, cells:Cells<i32>)->bool {
    read_by(cells,s,raw) && terminated(raw) && (end@.addr!=0 ==> lendable(end,1))
}
spec fn terminated(w:Seq<CodeUnit>)->bool {
    0<w.len() && w.len()<=isize::MAX as int && w[w.len()-1]==0 &&
      forall|i:int|0<=i<w.len()-1 ==> #[trigger] w[i]!=0
}
spec fn wspace(c:CodeUnit)->bool {
    c==32 || 9<=c<=13 || c==0x85 || 0x2000<=c<=0x2006 ||
    0x2008<=c<=0x200a || c==0x2028 || c==0x2029 || c==0x205f || c==0x3000
}
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn space(c:CodeUnit)->(r:bool)
    ensures r==wspace(c),
    opens_invariants none
{c==32||c>=9&&c<=13||c==0x85||c>=0x2000&&c<=0x2006||
 c>=0x2008&&c<=0x200a||c==0x2028||c==0x2029||c==0x205f||c==0x3000}

// wchar_t is signed on x86_64, where a negative unit keeps its low byte, and
// unsigned on AArch64, where the same unit is an ordinary non-ASCII one.
#[cfg(not(target_arch="aarch64"))]
spec fn byte_value(c:CodeUnit)->int {if c<128 {(c as int)%256}else{64}}
#[cfg(target_arch="aarch64")]
spec fn byte_value(c:CodeUnit)->int {if 0<=c<128 {c as int}else{64}}
#[cfg(target_arch="aarch64")]
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn to_byte(c:CodeUnit)->(r:u8)
    ensures r==byte_value(c),
    opens_invariants none
{if c>=0&&c<128 {c as u8}else{b'@'}}
#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
fn to_byte(c:CodeUnit)->(r:u8)
    ensures r==byte_value(c),
    opens_invariants none
{
    if c<128 {
        let rem=c%256;
        let b=if rem<0{rem+256}else{rem};
        assert(b as int == c as int % 256);
        b as u8
    }else{b'@'}
}

/// The rights to the units `view` at `s`.
spec fn read_by(c:Cells<CodeUnit>,s:*const CodeUnit,view:Seq<CodeUnit>)->bool {
    holds(c,s as *mut CodeUnit,view.len() as int) && valued(c,view.len() as int) &&
      forall|i:int| 0<=i<view.len() ==> #[trigger] view[i]==c.map[i].value()
}

spec fn skipped(view:Seq<CodeUnit>,i:int)->bool {
    forall|j:int|0<=j<i ==> wspace(#[trigger] view[j])
}
#[inline(always)]
fn skip(s:*const CodeUnit,Ghost(view):Ghost<Seq<CodeUnit>>,Tracked(c):Tracked<&Cells<CodeUnit>>)->(i:usize)
    requires read_by(*c,s,view),terminated(view)
    ensures i<view.len(),skipped(view,i as int),!wspace(view[i as int]),
    opens_invariants none
{
    let mut i=0usize;
    let mut unit = *look(s,i,Ghost(view.len() as int),Tracked(c));
    while space(unit)
        invariant read_by(*c,s,view),terminated(view),i<view.len(),skipped(view,i as int),unit==view[i as int]
        decreases view.len()-i
    {
        assert(i+1<view.len());
        proof{assert(skipped(view,i+1));}
        i+=1;
        unit = *look(s,i,Ghost(view.len() as int),Tracked(c));
    }
    i
}

spec fn projected(view:Seq<CodeUnit>,i:int,s:Seq<u8>)->bool {
    0<=i<view.len() && 0<s.len()<=view.len()-i &&
    (forall|j:int|0<=j<s.len() ==> #[trigger] s[j]==byte_value(view[i+j]))
}
/// The characters from unit `i` on, up to the first that is zero. On x86-64 that may be
/// a unit before the end, because a negative multiple of 256 counts as zero there.
proof fn characters(view:Seq<CodeUnit>,i:int,k:int)->(r:Seq<u8>)
    requires terminated(view),0<=i<=k<view.len(),
        forall|j:int|i<=j<k ==> byte_value(#[trigger] view[j])!=0,
    ensures scanner::z(r),projected(view,i,r),
    decreases view.len()-k,
{
    if byte_value(view[k])==0 {
        let r=Seq::new((k-i+1) as nat,|j:int| byte_value(view[i+j]) as u8);
        assert forall|j:int|0<=j<r.len()-1 implies #[trigger] r[j]!=0 by {assert(byte_value(view[i+j])!=0);}
        r
    } else {
        characters(view,i,k+1)
    }
}
#[inline(always)]
fn associate_projected<'a>(
    s:*const CodeUnit,i:usize,Ghost(view):Ghost<Seq<CodeUnit>>,Tracked(c):Tracked<&'a Cells<CodeUnit>>
)->(r:(*const CodeUnit,Ghost<Seq<u8>>,Tracked<scanner::Units<'a>>))
    requires read_by(*c,s,view),terminated(view),i<view.len(),
    ensures r.2@.give(r.0,r.1@),scanner::z(r.1@),projected(view,i as int,r.1@),
    opens_invariants none
{
    let ghost data=s as *mut CodeUnit;
    let ghost n=view.len() as int;
    proof {inside::<CodeUnit>(data@.addr as int,i as int,n);}
    let start=s.with_addr(s.addr()+i*size_of::<CodeUnit>());
    let ghost text=characters(view,i as int,i as int);
    (start,Ghost(text),Tracked(scanner::Units {cells:c,data,n,from:i as int}))
}
#[inline(always)]
fn finish(start:usize,Ghost(n):Ghost<int>,end:usize)->(offset:usize)
    requires start<n<=usize::MAX,end<n-start
    ensures offset<n,offset==if end==0{0int}else{start as int+end},
    opens_invariants none
{if end==0{0}else{start+end}}

spec fn end_at(s:*const CodeUnit,i:usize)->*mut CodeUnit {
    place(s as *mut CodeUnit,i as int)
}

proof fn end_pointer_is_cell(s:*const CodeUnit,cells:Cells<CodeUnit>,n:int,i:usize)
    requires holds(cells,s as *mut CodeUnit,n), i<n,
    ensures end_at(s,i)==cells.map[i as int].ptr(), s@.addr+4*i<=usize::MAX,
{
    broadcast use vstd::layout::layout_of_primitives;
    let data=s as *mut CodeUnit;
    inside::<CodeUnit>(data@.addr as int,i as int,n);
    assert(caller::width::<CodeUnit>()==4);
    assert(cells.map.dom().contains(i as int));
}

spec fn stored_end(s:*const CodeUnit,d:*mut *mut CodeUnit,i:usize,after:Cells<*mut CodeUnit>)->bool {
    &&& holds(after,d,1)
    &&& after.map[0].is_init()
    &&& after.map[0].value()==end_at(s,i)
}

spec fn end_effect(s:*const CodeUnit,d:*mut *mut CodeUnit,i:usize,after:Option<Cells<*mut CodeUnit>>)->bool {
    if d@.addr==0 { after is None }
    else { after is Some && stored_end(s,d,i,after->0) }
}

#[inline(always)]
pub closed spec fn converted(s:*const i32,d:*mut *mut i32,raw:Seq<i32>,cells:Cells<i32>,
    base:i32,signed:bool,value:u64,after:Option<Cells<*mut i32>>,
    prior:Frame,next:Frame)->bool {
    exists |start:usize, view:Seq<u8>, parsed:scanner::Scan|
        #![trigger projected(raw,start as int,view), scanner::scan_result(view,base,signed,false,parsed)]
        {
            let i=if parsed.end==0 {0usize} else {(start+parsed.end) as usize};
            &&& projected(raw,start as int,view) && scanner::z(view)
            &&& skipped(raw,start as int) && !wspace(raw[start as int])
            &&& scanner::scan_result(view,base,signed,false,parsed) && parsed.value==value
            &&& i<raw.len() && end_at(s,i)==cells.map[i as int].ptr()
            &&& end_effect(s,d,i,after)
            &&& if parsed.err==0 { prior==next } else { Frame::wrote(prior,next,parsed.err) }
        }
}

/// # Safety
/// The end cell is writable now; the input is not read again.
#[inline(always)]
unsafe fn store_end(s:*const CodeUnit,d:*mut *mut CodeUnit,i:usize)->(out:Tracked<Cells<*mut CodeUnit>>)
    requires lendable(d,1), s@.addr+4*i<=usize::MAX,
    ensures stored_end(s,d,i,out@),
    opens_invariants none
{
    proof {
        broadcast use vstd::layout::layout_of_primitives;
        assert(caller::width::<CodeUnit>()==4);
    }
    let end=s.addr().wrapping_add(i.wrapping_mul(size_of::<CodeUnit>()));
    proof {
        vstd::arithmetic::div_mod::lemma_small_mod((4*i) as nat, usize::MAX as nat+1);
        assert(i.wrapping_mul(4) as int==4*i);
        assert(end as int==s@.addr+4*i);
    }
    let Tracked(mut slot)=unsafe{lend(d,1)};
    put(d,0,(s as *mut CodeUnit).with_addr(end),Ghost(1),Tracked(&mut slot));
    Tracked(slot)
}

#[inline(never)]
unsafe fn convert<const SIGNED:bool>(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int,
    Ghost(raw):Ghost<Seq<CodeUnit>>,Tracked(cells):Tracked<&Cells<CodeUnit>>,
    Tracked(slot):Tracked<&mut Tracked<Option<Cells<*mut CodeUnit>>>>,Tracked(frame):Tracked<&mut Frame>)->(value:u64)
    requires given(s,end,raw,*cells), old(slot)@ is None,
    ensures converted(s,end,raw,*cells,base,SIGNED,value,final(slot)@,*old(frame),*final(frame)),
    opens_invariants none
{
    let start=skip(s,Ghost(raw),Tracked(cells));
    let (digits,Ghost(view),Tracked(units))=associate_projected(s,start,Ghost(raw),Tracked(cells));
    let parsed=scanner::scan(digits,base,SIGNED,false,Ghost(view),Tracked(&units));
    let ghost i=if parsed.end==0 {0usize} else {(start+parsed.end) as usize};
    proof {
        assert(parsed.end < view.len());
        assert(i<raw.len());
        end_pointer_is_cell(s,*cells,raw.len() as int,i);
    }
    if end.addr()!=0 {
        let offset=finish(start,Ghost(raw.len() as int),parsed.end);
        // SAFETY: the caller permits the end store after the last read.
        let Tracked(written)=unsafe{store_end(s,end,offset)};
        proof {*slot.borrow_mut()=Some(written);}
    }
    assert(end_effect(s,end,i,slot@));
    if parsed.err!=0 {set_framed(parsed.err,Tracked(frame));}
    assert(converted(s,end,raw,*cells,base,SIGNED,parsed.value,slot@,*old(frame),*frame));
    parsed.value
}

// Distinct link sections prevent LLVM from merging C entry addresses.
// The actual scanner stays shared through the signed/unsigned helper.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstol")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned end cell writable after the input has been read.
pub unsafe extern "C" fn wcstol(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int,
    Ghost(raw):Ghost<Seq<CodeUnit>>,Tracked(cells):Tracked<&Cells<CodeUnit>>,
    Tracked(slot):Tracked<&mut Tracked<Option<Cells<*mut CodeUnit>>>>,Tracked(frame):Tracked<&mut Frame>)->(r:c_long)
    requires given(s,end,raw,*cells), old(slot)@ is None,
    ensures converted(s,end,raw,*cells,base,true,r as u64,final(slot)@,*old(frame),*final(frame)),
    opens_invariants none
{
    let value=unsafe{convert::<true>(s,end,base,Ghost(raw),Tracked(cells),Tracked(slot),Tracked(frame))};
    assert(value as i64 as u64==value) by(bit_vector);
    value as c_long
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoll")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned end cell writable after the input has been read.
pub unsafe extern "C" fn wcstoll(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int,
    Ghost(raw):Ghost<Seq<CodeUnit>>,Tracked(cells):Tracked<&Cells<CodeUnit>>,
    Tracked(slot):Tracked<&mut Tracked<Option<Cells<*mut CodeUnit>>>>,Tracked(frame):Tracked<&mut Frame>)->(r:c_longlong)
    requires given(s,end,raw,*cells), old(slot)@ is None,
    ensures converted(s,end,raw,*cells,base,true,r as u64,final(slot)@,*old(frame),*final(frame)),
    opens_invariants none
{
    let value=unsafe{convert::<true>(s,end,base,Ghost(raw),Tracked(cells),Tracked(slot),Tracked(frame))};
    assert(value as i64 as u64==value) by(bit_vector);
    value as c_longlong
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoimax")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned end cell writable after the input has been read.
pub unsafe extern "C" fn wcstoimax(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int,
    Ghost(raw):Ghost<Seq<CodeUnit>>,Tracked(cells):Tracked<&Cells<CodeUnit>>,
    Tracked(slot):Tracked<&mut Tracked<Option<Cells<*mut CodeUnit>>>>,Tracked(frame):Tracked<&mut Frame>)->(r:i64)
    requires given(s,end,raw,*cells), old(slot)@ is None,
    ensures converted(s,end,raw,*cells,base,true,r as u64,final(slot)@,*old(frame),*final(frame)),
    opens_invariants none
{
    let value=unsafe{convert::<true>(s,end,base,Ghost(raw),Tracked(cells),Tracked(slot),Tracked(frame))};
    assert(value as i64 as u64==value) by(bit_vector);
    value as i64
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoul")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned end cell writable after the input has been read.
pub unsafe extern "C" fn wcstoul(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int,
    Ghost(raw):Ghost<Seq<CodeUnit>>,Tracked(cells):Tracked<&Cells<CodeUnit>>,
    Tracked(slot):Tracked<&mut Tracked<Option<Cells<*mut CodeUnit>>>>,Tracked(frame):Tracked<&mut Frame>)->(r:c_ulong)
    requires given(s,end,raw,*cells), old(slot)@ is None,
    ensures converted(s,end,raw,*cells,base,false,r,final(slot)@,*old(frame),*final(frame)),
    opens_invariants none
{
    unsafe{convert::<false>(s,end,base,Ghost(raw),Tracked(cells),Tracked(slot),Tracked(frame))}
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoull")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned end cell writable after the input has been read.
pub unsafe extern "C" fn wcstoull(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int,
    Ghost(raw):Ghost<Seq<CodeUnit>>,Tracked(cells):Tracked<&Cells<CodeUnit>>,
    Tracked(slot):Tracked<&mut Tracked<Option<Cells<*mut CodeUnit>>>>,Tracked(frame):Tracked<&mut Frame>)->(r:c_ulonglong)
    requires given(s,end,raw,*cells), old(slot)@ is None,
    ensures converted(s,end,raw,*cells,base,false,r,final(slot)@,*old(frame),*final(frame)),
    opens_invariants none
{
    unsafe{convert::<false>(s,end,base,Ghost(raw),Tracked(cells),Tracked(slot),Tracked(frame))}
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoumax")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned end cell writable after the input has been read.
pub unsafe extern "C" fn wcstoumax(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int,
    Ghost(raw):Ghost<Seq<CodeUnit>>,Tracked(cells):Tracked<&Cells<CodeUnit>>,
    Tracked(slot):Tracked<&mut Tracked<Option<Cells<*mut CodeUnit>>>>,Tracked(frame):Tracked<&mut Frame>)->(r:u64)
    requires given(s,end,raw,*cells), old(slot)@ is None,
    ensures converted(s,end,raw,*cells,base,false,r,final(slot)@,*old(frame),*final(frame)),
    opens_invariants none
{
    unsafe{convert::<false>(s,end,base,Ghost(raw),Tracked(cells),Tracked(slot),Tracked(frame))}
}
}
