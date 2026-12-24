#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Native wchar_t integer conversions (both pinned built-in locales).
use core::ffi::{c_int, c_long, c_longlong, c_ulong, c_ulonglong};
use vstd::prelude::*;
#[path = "../../velc-intparse/src/scanner.rs"]
mod scanner;

type CodeUnit = i32;
unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
}

verus! {
uninterp spec fn c_wstring(s:*const CodeUnit)->Seq<CodeUnit>;
spec fn terminated(w:Seq<CodeUnit>)->bool {
    0<w.len() && 4*w.len()<=isize::MAX as int && w[w.len()-1]==0 &&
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

#[verifier::external_body]
#[inline(always)]
unsafe fn associate(_s:*const CodeUnit)->(v:Ghost<Seq<CodeUnit>>)
    ensures v@==c_wstring(_s), terminated(v@)
{Ghost(c_wstring(_s))}

#[verifier::external_body]
#[inline(always)]
unsafe fn read(s:*const CodeUnit,i:usize,Ghost(view):Ghost<Seq<CodeUnit>>)->(c:CodeUnit)
    requires view==c_wstring(s),i<view.len()
    ensures c==view[i as int]
{unsafe{s.add(i).read()}}

spec fn skipped(view:Seq<CodeUnit>,i:int)->bool {
    forall|j:int|0<=j<i ==> wspace(#[trigger] view[j])
}
#[inline(always)]
unsafe fn skip(s:*const CodeUnit,Ghost(view):Ghost<Seq<CodeUnit>>)->(i:usize)
    requires view==c_wstring(s),terminated(view)
    ensures i<view.len(),skipped(view,i as int),!wspace(view[i as int])
{
    let mut i=0usize;
    let mut c=unsafe{read(s,i,Ghost(view))};
    while space(c)
        invariant view==c_wstring(s),terminated(view),i<view.len(),skipped(view,i as int),c==view[i as int]
        decreases view.len()-i
    {
        assert(i+1<view.len());
        proof{assert(skipped(view,i+1));}
        i+=1;
        c=unsafe{read(s,i,Ghost(view))};
    }
    i
}

spec fn projected(view:Seq<CodeUnit>,i:int,s:Seq<u8>)->bool {
    0<=i<view.len() && 0<s.len()<=view.len()-i &&
    (forall|j:int|0<=j<s.len() ==> #[trigger] s[j]==byte_value(view[i+j]))
}
#[verifier::external_body]
#[inline(always)]
unsafe fn associate_projected(
    s:*const CodeUnit,i:usize,Ghost(view):Ghost<Seq<CodeUnit>>
)->(r:(*const CodeUnit,Ghost<Seq<u8>>))
    requires view==c_wstring(s),terminated(view),i<view.len()
    ensures r.1@==scanner::c_string(r.0),scanner::z(r.1@),projected(view,i as int,r.1@)
{
    let start=unsafe{s.add(i)};
    (start,Ghost(scanner::c_string(start)))
}
#[inline(always)]
fn finish(start:usize,Ghost(n):Ghost<int>,end:usize)->(offset:usize)
    requires start<n<=usize::MAX,end<n-start
    ensures offset<n,offset==if end==0{0int}else{start as int+end}
{if end==0{0}else{start+end}}

#[verifier::external_body]
#[inline(always)]
unsafe fn store_end(s:*const CodeUnit,d:*mut *mut CodeUnit,i:usize,Ghost(view):Ghost<Seq<CodeUnit>>)
    requires view==c_wstring(s),i<view.len()
{unsafe{d.write(s.add(i).cast_mut())}}

#[verifier::external_body]
#[inline(always)]
unsafe fn store_errno(e:c_int)
{unsafe{__errno_location().write(e)}}

#[inline(never)]
#[allow(clippy::cmp_null)]
unsafe fn convert<const SIGNED:bool>(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->u64 {
    let Ghost(raw)=unsafe{associate(s)};
    let start=unsafe{skip(s,Ghost(raw))};
    let (digits,Ghost(view))=unsafe{associate_projected(s,start,Ghost(raw))};
    let parsed=unsafe{scanner::scan(digits,base,SIGNED,false,Ghost(view))};
    if end!=core::ptr::null_mut() {
        let offset=finish(start,Ghost(raw.len() as int),parsed.end);
        unsafe{store_end(s,end,offset,Ghost(raw))};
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
pub unsafe extern "C" fn wcstol(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->c_long {
    unsafe{convert::<true>(s,end,base) as c_long}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoll")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoll(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->c_longlong {
    unsafe{convert::<true>(s,end,base) as c_longlong}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoimax")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoimax(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->i64 {
    unsafe{convert::<true>(s,end,base) as i64}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoul")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoul(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->c_ulong {
    unsafe{convert::<false>(s,end,base)}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoull")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoull(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->c_ulonglong {
    unsafe{convert::<false>(s,end,base)}
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.wcstoumax")]
/// # Safety
/// C caller provides a readable NUL-terminated wchar_t string and,
/// if non-null, an aligned, writable, non-overlapping end pointer.
pub unsafe extern "C" fn wcstoumax(s:*const CodeUnit,end:*mut *mut CodeUnit,base:c_int)->u64 {
    unsafe{convert::<false>(s,end,base)}
}
}
