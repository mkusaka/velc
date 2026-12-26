#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Native wchar_t integer conversions (both pinned built-in locales).
use core::ffi::{c_int, c_long, c_longlong, c_ulong, c_ulonglong};
use vstd::prelude::*;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-intparse/src/scanner.rs"]
mod scanner;
use caller::{Cells, Room, look, string};
#[cfg(verus_keep_ghost)]
use caller::{holds, inside, lendable, pointing, valued};

type CodeUnit = i32;
unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
}

verus! {
/// What the C caller promises about the string and the place for its end, as far as it
/// can be said about the pointers.
#[inline(always)]
pub closed spec fn given(s:*const i32,end:*mut *mut i32)->bool {
    pointing(s as *mut i32) && (end@.addr!=0 ==> lendable(end,1))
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
fn space(c:CodeUnit)->(r:bool) ensures r==wspace(c)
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
fn to_byte(c:CodeUnit)->(r:u8) ensures r==byte_value(c)
{if c>=0&&c<128 {c as u8}else{b'@'}}
#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
fn to_byte(c:CodeUnit)->(r:u8) ensures r==byte_value(c)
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

/// The string of the C caller, and the right to read it.
///
/// # Safety
/// As for `string`.
#[inline(always)]
unsafe fn associate<'a>(s:*const CodeUnit)->(r:(Ghost<Seq<CodeUnit>>,Tracked<&'a Cells<CodeUnit>>))
    requires pointing(s as *mut CodeUnit),
    ensures read_by(*r.1@,s,r.0@), terminated(r.0@),
{
    // SAFETY: the contract.
    let (Ghost(n),Tracked(cells))=unsafe{string(s)};
    let ghost view=Seq::new((n+1) as nat,|i:int|cells.map[i].value());
    (Ghost(view),Tracked(cells))
}

spec fn skipped(view:Seq<CodeUnit>,i:int)->bool {
    forall|j:int|0<=j<i ==> wspace(#[trigger] view[j])
}
#[inline(always)]
fn skip(s:*const CodeUnit,Ghost(view):Ghost<Seq<CodeUnit>>,Tracked(c):Tracked<&Cells<CodeUnit>>)->(i:usize)
    requires read_by(*c,s,view),terminated(view)
    ensures i<view.len(),skipped(view,i as int),!wspace(view[i as int])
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
    ensures offset<n,offset==if end==0{0int}else{start as int+end}
{if end==0{0}else{start+end}}

/// Stores where a number ends.
///
/// # Safety
/// `d` is a pointer that may be written, and `s` has more than `i` units.
#[inline(always)]
unsafe fn store_end(s:*const CodeUnit,d:*mut *mut CodeUnit,i:usize)
    requires lendable(d,1),
{
    let end=s.addr().wrapping_add(i.wrapping_mul(size_of::<CodeUnit>()));
    // SAFETY: the contract.
    unsafe{Room::new(d,1)}.set(0,(s as *mut CodeUnit).with_addr(end));
}

#[verifier::external_body]
#[inline(always)]
unsafe fn store_errno(e:c_int)
{unsafe{__errno_location().write(e)}}

#[inline(never)]
#[allow(clippy::cmp_null)]
unsafe fn convert<const SIGNED:bool>(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->u64
    requires given(s,end),
{
    // SAFETY: the contract.
    let (Ghost(raw),Tracked(cells))=unsafe{associate(s)};
    let start=skip(s,Ghost(raw),Tracked(cells));
    let (digits,Ghost(view),Tracked(units))=associate_projected(s,start,Ghost(raw),Tracked(cells));
    let parsed=scanner::scan(digits,base,SIGNED,false,Ghost(view),Tracked(&units));
    if end!=core::ptr::null_mut() {
        let offset=finish(start,Ghost(raw.len() as int),parsed.end);
        unsafe{store_end(s,end,offset)};
    }
    if parsed.err!=0 {unsafe{store_errno(parsed.err)};}
    parsed.value
}

// Distinct link sections prevent LLVM from merging C entry addresses.
// The actual scanner stays shared through the signed/unsigned helper.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstol")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstol(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->c_long
    requires given(s,end),
{
    unsafe{convert::<true>(s,end,base) as c_long}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoll")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoll(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->c_longlong
    requires given(s,end),
{
    unsafe{convert::<true>(s,end,base) as c_longlong}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoimax")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoimax(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->i64
    requires given(s,end),
{
    unsafe{convert::<true>(s,end,base) as i64}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoul")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoul(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->c_ulong
    requires given(s,end),
{
    unsafe{convert::<false>(s,end,base)}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoull")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoull(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->c_ulonglong
    requires given(s,end),
{
    unsafe{convert::<false>(s,end,base)}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoumax")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoumax(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->u64
    requires given(s,end),
{
    unsafe{convert::<false>(s,end,base)}
}
}
