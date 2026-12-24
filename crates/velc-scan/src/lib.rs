//! Bounded narrow string scanner. The C format/destination contract is required.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::manual_range_contains, clippy::cmp_null)]
use core::ffi::{CStr, c_char, c_void};
use vstd::prelude::*;
#[path = "wide_bytes.rs"]
mod wide_bytes;
const EINVAL: i32 = 22;
const ERANGE: i32 = 34;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn __errno_location() -> *mut i32;
    fn __velc_scan_float80(s: *const u8, len: usize, out: *mut FloatValue) -> usize;
    fn __velc_scan_float(
        s: *const u8,
        len: usize,
        double: bool,
        narrow: bool,
        out: *mut u64,
    ) -> usize;
}
#[cfg(target_arch = "x86_64")]
#[repr(C)]
pub struct VaList {
    gp: u32,
    fp: u32,
    overflow: *const usize,
    saved: *const usize,
}
#[cfg(target_arch = "x86_64")]
const _: () = assert!(core::mem::size_of::<VaList>() == 24);
#[cfg(target_arch = "x86_64")]
impl VaList {
    unsafe fn take(&mut self) -> *mut u8 {
        if self.gp < 48 {
            let (slot, next) = gp_step(self.gp);
            let p = unsafe { self.saved.add(slot as usize).read() };
            self.gp = next;
            p as *mut u8
        } else {
            let p = unsafe { self.overflow.read() };
            self.overflow = unsafe { self.overflow.add(1) };
            p as *mut u8
        }
    }
}
#[cfg(target_arch = "aarch64")]
use super::arch::VaList;
#[cfg(target_arch = "aarch64")]
impl VaList {
    unsafe fn take(&mut self) -> *mut u8 {
        // SAFETY: the scan format promises another pointer argument.
        unsafe { self.general().cast::<*mut u8>().read() }
    }
}
const STREAM_TOKEN_MAX: usize = 65536;
verus! {
fn float_reserve(used:usize,cap:usize)->(r:Option<usize>)
    requires used<=cap<=65536
    ensures r.is_some()==(used<65536),
            r.is_some() ==> used<r.unwrap()<=65536 && r.unwrap()>=cap,
            r.is_some() && used<cap ==> r.unwrap()==cap
{
    if used<cap{Some(cap)}else if cap==65536{None}else if cap<=32768{Some(cap*2+if cap==0{1}else{0})}else{Some(65536)}
}
fn float_advance(used:usize,cap:usize)->(r:usize)
    requires used<cap<=65536
    ensures r==used+1,r<=cap
{let _=cap;used+1}
fn float_mantissa(hex:bool,dot:bool,c:u8)->(r:u8)
    ensures r==if c==46&&!dot{1u8}else if val(c)<if hex{16int}else{10int}{2u8}else{0u8}
{
    if c==46&&!dot{1}else if decode(c)<if hex{16}else{10}{2}else{0}
}
fn float_fold(c:u8)->(r:u8)
    ensures r==if 65<=c<=90{(c+32) as u8}else{c}
{if c>=65 && c<=90{c+32}else{c}}
fn float_exponent(hex:bool,c:u8)->(r:bool)
    ensures r==(if hex {c==80||c==112}else{c==69||c==101})
{let b=float_fold(c);if hex{b==112}else{b==101}}
fn float_payload(c:u8)->(r:bool)
    ensures r==(48<=c<=57 || 65<=c<=90 || 97<=c<=122 || c==95)
{48<=c&&c<=57||65<=c&&c<=90||97<=c&&c<=122||c==95}
#[inline(always)]
fn float_full_result(token:usize,used:usize)->(r:bool)
    ensures r==(token>0 && used==token)
{token>0 && used==token}

fn width_digit(old:usize,d:usize)->(r:Option<usize>)
    requires old<=2147483647,d<10
    ensures r.is_some()==(old as int*10+d<=2147483647),
            r.is_some() ==> r.unwrap() as int==old as int*10+d
{
    let x=(old as u64)*10+d as u64;
    if x<=2147483647 {Some(x as usize)}else{None}
}
fn scan_budget(width:usize,used:usize)->(r:bool)
 ensures r==(width==0 || used<width)
{width==0 || used<width}
fn next_consumed(pos:usize)->(r:Option<usize>)
 ensures r.is_some()==(pos < usize::MAX),r.is_some()==>r.unwrap() as int==pos as int+1
{if pos==usize::MAX{None}else{Some(pos+1)}}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn gp_step(offset:u32)->(r:(u32,u32))
    requires offset<48
    ensures r.0==offset/8,r.0<6,r.1==offset+8
{(offset/8,offset+8)}
#[inline(always)]
fn space(c:u8)->(r:bool) ensures r==(9<=c<=13 || c==32)
{c>=9&&c<=13 || c==32}
#[inline(always)]
fn decode(c:u8)->(r:u64)
    ensures r==if 48<=c<=57 {(c-48) as u64}
      else if 65<=c<=90 {(c-55) as u64}
      else if 97<=c<=122 {(c-87) as u64} else {36u64}
{
    if c>=48&&c<=57 {(c-48) as u64}
    else if c>=65&&c<=90 {(c-55) as u64}
    else if c>=97&&c<=122 {(c-87) as u64}
    else {36}
}
#[inline(always)]
fn advance(i:usize,n:usize)->(r:usize) requires i<n ensures r==i+1,r<=n{let _=n;i+1}
#[inline(always)]
fn cap(at:usize,n:usize,width:usize)->(r:usize)
    requires at<=n
    ensures at<=r<=n,r-at==if width==0||width>n-at {n-at}else{width as int}
{if width==0||width>n-at {n}else{at+width}}
#[inline(always)]
fn accum(a:u64,base:u64,d:u64)->(r:(u64,bool))
    requires 2<=base<=36,d<base
    ensures r.1==((a as int)*(base as int)+d>u64::MAX as int),
    r.0==if r.1 {u64::MAX as int}else{(a as int)*(base as int)+d}
{
    assert((a as int)*(base as int)<=36*(u64::MAX as int)) by(nonlinear_arith)
        requires 0<=a<=u64::MAX,2<=base<=36;
    let x=(a as u128)*(base as u128)+(d as u128);
    if x>u64::MAX as u128{(u64::MAX,true)}else{(x as u64,false)}
}
#[inline(always)]
fn floating_letter(c:u8)->(r:bool)
    ensures r==(c==97||c==65||c==101||c==69||c==102||c==70||c==103||c==71)
{c==97||c==65||c==101||c==69||c==102||c==70||c==103||c==71}
#[inline(always)]
fn float_size_allowed(fp:bool,narrow:bool,extended:bool)->(r:bool)
    ensures r==(if fp{narrow||extended}else{!extended})
{if fp{narrow||extended}else{!extended}}
#[inline(always)]
fn after_float(i:usize,end:usize,used:usize)->(r:Option<usize>)
    requires i<=end
    ensures r.is_some()==(0<used<=end-i),
        r.is_some() ==> i<r.unwrap()<=end && r.unwrap()==i+used
{if used==0||used>end-i {None}else{Some(i+used)}}
#[inline(always)]
fn fail(count:i32,input:bool)->(r:i32)
    requires count>=0
    ensures r==if input&&count==0 {-1i32}else{count}
{if input&&count==0 {-1}else{count}}
#[inline(always)]
fn observed(s:&[u8],i:usize)->(r:u8)
    requires i<s@.len()
    ensures r==s@[i as int]
{match s.get(i){Some(x)=>*x,None=>0}}
pub open spec fn val(c:u8)->int {
    if 48<=c<=57 {c as int-48} else if 65<=c<=90 {c as int-55}
    else if 97<=c<=122 {c as int-87}else{36}
}
spec fn amount(s:Seq<u8>,begin:int,end:int,base:u64)->int
    decreases end-begin
{if end<=begin {0} else {amount(s,begin,end-1,base)*base as int + val(s[end-1])}}
#[inline(always)]
fn digits(s:&[u8],begin:usize,end:usize,base:u64)->(r:(u64,usize,bool))
    requires begin<=end<=s@.len(), 2<=base<=36
    ensures begin<=r.1<=end,r.1<end ==> val(s@[r.1 as int])>=base,
        forall |j:int| begin<=j<r.1 ==> val(#[trigger] s@[j])<base,
        r.2 == (amount(s@,begin as int,r.1 as int,base)>u64::MAX as int),
        r.0 == if r.2 {u64::MAX as int}else{amount(s@,begin as int,r.1 as int,base)}
{
    let mut p=begin;
    let mut value=0u64;
    let mut overflow=false;
    while p<end
        invariant begin<=p<=end<=s@.len(),2<=base<=36,
            forall |j:int| begin<=j<p ==> val(#[trigger] s@[j])<base,
            0<=amount(s@,begin as int,p as int,base),
            overflow == (amount(s@,begin as int,p as int,base)>u64::MAX as int),
            value == if overflow {u64::MAX as int}else{amount(s@,begin as int,p as int,base)}
        decreases end-p
    {
        let c=observed(s,p);
        let d=decode(c);
        assert(d==val(c));
        if d>=base{return (value,p,overflow);}
        let ghost prev=amount(s@,begin as int,p as int,base);
        let ghost following=amount(s@,begin as int,p+1,base);
        assert(following==prev*base as int+d as int);
        if !overflow {let (v,o)=accum(value,base,d);value=v;overflow=o;}
        else{
            assert(following>u64::MAX as int) by(nonlinear_arith)
                requires prev>u64::MAX as int,base>=2,d>=0,following==prev*base as int+d as int;
        }
        p=advance(p,end);
    }
    (value,p,overflow)
}

}
#[inline(always)]
fn at(s: &[u8], k: usize) -> u8 {
    s.get(k).copied().unwrap_or(0)
}
fn skip(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && space(at(s, i)) {
        i = advance(i, s.len());
    }
    i
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Size {
    Byte,
    Short,
    Int,
    Long,
    LongLong,
    Extended,
}
unsafe fn store(d: *mut u8, size: Size, v: u64) {
    match size {
        Size::Byte => unsafe { d.write(v as u8) },
        Size::Short => unsafe { d.cast::<u16>().write(v as u16) },
        Size::Int => unsafe { d.cast::<u32>().write(v as u32) },
        Size::Long | Size::LongLong => unsafe { d.cast::<u64>().write(v) },
        Size::Extended => {}
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
struct FloatValue {
    mant: u64,
    se: u64,
}
const _: () = assert!(core::mem::size_of::<FloatValue>() == 16);

#[inline(always)]
fn read_fp(s: &[u8], size: Size, assignment: bool) -> (FloatValue, usize) {
    let mut bits = FloatValue { mant: 0, se: 0 };
    let used = unsafe {
        if size == Size::Extended {
            __velc_scan_float80(s.as_ptr(), s.len(), &mut bits)
        } else {
            __velc_scan_float(
                s.as_ptr(),
                s.len(),
                size == Size::Long,
                assignment,
                &mut bits.mant,
            )
        }
    };
    (bits, used)
}

#[inline(always)]
unsafe fn write_fp(dest: *mut u8, size: Size, val: FloatValue) {
    if size == Size::Extended {
        // The SysV object has an 80-bit payload. x87's tbyte store does
        // not clobber the six ABI padding bytes or adjacent C objects.
        #[cfg(target_arch = "aarch64")]
        // SAFETY: the binary128 object is 16 writable, possibly unaligned bytes.
        unsafe {
            dest.cast::<[u64; 2]>().write_unaligned([val.mant, val.se]);
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            core::arch::asm!("fld tbyte ptr [{src}]","fstp tbyte ptr [{dst}]",
            src=in(reg)&val,dst=in(reg)dest,options(nostack,preserves_flags));
        }
    } else {
        unsafe {
            store(dest, size, val.mant);
        }
    }
}

enum Number {
    NoMatch(i32),
    Value(u64, usize, i32),
}
fn numeric(s: &[u8], i: usize, end: usize, mut radix: u64) -> Number {
    let mut p = i;
    let neg = at(s, p) == b'-';
    if matches!(at(s, p), b'-' | b'+') {
        p += 1;
    }
    if p < end && at(s, p) == b'0' && (radix == 0 || radix == 16) {
        if p + 1 < end && matches!(at(s, p + 1), b'x' | b'X') {
            p += 2;
            radix = 16;
            if p >= end || decode(at(s, p)) >= 16 {
                return Number::NoMatch(0);
            }
        } else if radix == 0 {
            radix = 8;
        }
    } else if radix == 0 {
        radix = 10;
    }
    if p >= end || decode(at(s, p)) >= radix {
        return Number::NoMatch(EINVAL);
    }
    let (mut value, p, overflow) = digits(s, p, end, radix);
    if neg && !overflow {
        value = value.wrapping_neg();
    }
    Number::Value(value, p, if overflow { ERANGE } else { 0 })
}
fn set_end(f: &[u8], pos: usize) -> Option<usize> {
    let mut i = pos;
    if at(f, i) == b'^' {
        i += 1;
    }
    if matches!(at(f, i), b']' | b'-') {
        i += 1;
    }
    while i < f.len() {
        if at(f, i) == b']' {
            return Some(i);
        }
        i += 1;
    }
    None
}
fn in_set(f: &[u8], pos: usize, end: usize, c: u8) -> bool {
    let mut i = pos;
    let invert = at(f, i) == b'^';
    if invert {
        i += 1;
    }
    if matches!(at(f, i), b']' | b'-') {
        if c == at(f, i) {
            return !invert;
        }
        i += 1;
    }
    while i < end {
        let a = at(f, i);
        if c == a && !(a == b'-' && i + 1 < end) {
            return !invert;
        }
        if a == b'-' && i + 1 < end {
            let lo = at(f, i - 1);
            let hi = at(f, i + 1);
            if (lo <= c && c <= hi) || c == hi {
                return !invert;
            }
            i += 1;
        }
        i += 1;
    }
    invert
}
#[inline(always)]
unsafe fn error(e: i32) {
    if e != 0 {
        unsafe {
            __errno_location().write(e);
        }
    }
}
struct Spec {
    allocate: bool,
    discard: bool,
    width: usize,
    size: Size,
    t: u8,
    fp: bool,
    pos: usize,
    set: usize,
    next: usize,
}
fn conversion(f: &[u8], mut p: usize) -> Option<Spec> {
    let discard = at(f, p) == b'*';
    if discard {
        p += 1;
    }
    let mut width = 0usize;
    while let c @ b'0'..=b'9' = at(f, p) {
        width = width_digit(width, usize::from(c - b'0'))?;
        p += 1;
    }
    let allocate = at(f, p) == b'm';
    if allocate {
        p += 1;
    }
    let mut size = Size::Int;
    let mut modifier = false;
    match at(f, p) {
        b'h' => {
            modifier = true;
            p += 1;
            if at(f, p) == b'h' {
                size = Size::Byte;
                p += 1;
            } else {
                size = Size::Short;
            }
        }
        b'l' => {
            modifier = true;
            p += 1;
            if at(f, p) == b'l' {
                p += 1;
                size = Size::LongLong;
            } else {
                size = Size::Long;
            }
        }
        b'L' => {
            modifier = true;
            size = Size::Extended;
            p += 1;
        }
        b'j' | b'z' | b't' => {
            modifier = true;
            p += 1;
            size = Size::LongLong;
        }
        _ => {}
    }
    let raw = at(f, p);
    let alias = wide_bytes::wide_alias(raw, !modifier);
    let t = if alias {
        size = Size::Long;
        raw | 32
    } else {
        raw
    };
    let fp = floating_letter(t);
    if allocate && (modifier && size != Size::Long || alias || !wide_bytes::text_field(t)) {
        return None;
    }
    if !float_size_allowed(
        fp,
        matches!(size, Size::Int | Size::Long),
        size == Size::Extended,
    ) || !fp
        && !matches!(
            t,
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'p' | b'n' | b's' | b'c' | b'['
        )
        || modifier && (t == b'p' || wide_bytes::text_field(t) && size != Size::Long)
    {
        return None;
    }
    p += 1;
    let mut set = 0;
    let pos = p;
    if t == b'[' {
        let e = set_end(f, p)?;
        set = e;
        p = e + 1;
    }
    Some(Spec {
        allocate,
        discard,
        width,
        size,
        t,
        fp,
        pos,
        set,
        next: p,
    })
}
fn radix(t: u8) -> u64 {
    match t {
        b'i' => 0,
        b'o' => 8,
        b'x' | b'X' | b'p' => 16,
        _ => 10,
    }
}

unsafe fn run(s: &[u8], f: &[u8], args: &mut VaList) -> i32 {
    let mut p = 0;
    let mut i = 0;
    let mut count = 0i32;
    while p < f.len() {
        let b = at(f, p);
        if space(b) {
            p = skip(f, p);
            i = skip(s, i);
            continue;
        }
        if b != b'%' || at(f, p + 1) == b'%' {
            let lit = if b == b'%' {
                i = skip(s, i);
                p += 1;
                b'%'
            } else {
                b
            };
            if i == s.len() {
                return fail(count, true);
            }
            if at(s, i) != lit {
                return count;
            }
            i = advance(i, s.len());
            p += 1;
            continue;
        }
        let Some(Spec {
            allocate,
            discard,
            mut width,
            size,
            t,
            fp,
            pos,
            set,
            next,
        }) = conversion(f, p + 1)
        else {
            return fail(count, true);
        };
        p = next;
        let dest = if discard {
            core::ptr::null_mut()
        } else {
            unsafe { args.take() }
        };
        if t == b'n' {
            if !dest.is_null() {
                unsafe {
                    store(dest, size, i as u64);
                }
            }
            continue;
        }
        if !matches!(t, b'c' | b'[') {
            i = skip(s, i);
        }
        if i == s.len() {
            return fail(count, true);
        }
        if t == b'c' && width == 0 {
            width = 1;
        }
        let end = cap(i, s.len(), width);
        if allocate && !dest.is_null() && size != Size::Long {
            let mut cursor = wide_bytes::Slice::new(s, i);
            match unsafe { allocated_text(&mut cursor, f, (pos, set), t, width, dest.cast()) } {
                wide_bytes::Outcome::Complete => i = cursor.position(),
                wide_bytes::Outcome::Mismatch => return count,
                wide_bytes::Outcome::Input => return fail(count, true),
            }
        } else if wide_bytes::text_field(t) && size == Size::Long {
            let mut cursor = wide_bytes::Slice::new(s, i);
            match wide_bytes::field(&mut cursor, f, pos, set, t, width, dest.cast(), allocate) {
                wide_bytes::Outcome::Complete => i = cursor.position(),
                wide_bytes::Outcome::Mismatch => return count,
                wide_bytes::Outcome::Input => return fail(count, true),
            }
        } else if matches!(t, b's' | b'c' | b'[') {
            let begin = i;
            while i < end {
                let c = at(s, i);
                if t == b's' && space(c) || t == b'[' && !in_set(f, pos, set, c) {
                    break;
                }
                if !dest.is_null() {
                    unsafe {
                        dest.add(i - begin).write(c);
                    }
                }
                i = advance(i, end);
            }
            if i == begin || t == b'c' && i - begin != width {
                return count;
            }
            if t != b'c' && !dest.is_null() {
                unsafe {
                    dest.add(i - begin).write(0);
                }
            }
        } else if fp {
            let field = s.get(i..end).unwrap_or_default();
            let (bits, used) = read_fp(field, size, !dest.is_null());
            let Some(next) = after_float(i, end, used) else {
                return count;
            };
            if !dest.is_null() {
                unsafe {
                    write_fp(dest, size, bits);
                }
            }
            i = next;
        } else {
            let base = radix(t);
            match numeric(s, i, end, base) {
                Number::NoMatch(e) => {
                    unsafe {
                        error(e);
                    }
                    return count;
                }
                Number::Value(v, k, e) => {
                    unsafe {
                        error(e);
                    }
                    if !dest.is_null() {
                        if t == b'p' {
                            unsafe {
                                dest.cast::<*mut c_void>().write(v as usize as *mut c_void);
                            }
                        } else {
                            unsafe {
                                store(dest, size, v);
                            }
                        }
                    }
                    i = k;
                }
            }
        }
        if !discard {
            count = count.saturating_add(1);
        }
    }
    count
}
/// # Safety
/// Valid C input/format, SysV va_list, and pointed-to output objects matching
/// the conversion and sized for the full field.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn vsscanf(s: *const c_char, f: *const c_char, args: *mut VaList) -> i32 {
    let s = unsafe { CStr::from_ptr(s) }.to_bytes();
    let f = unsafe { CStr::from_ptr(f) }.to_bytes();
    unsafe { run(s, f, &mut *args) }
}
#[cfg(not(test))]
#[path = "file_scan.rs"]
mod file_scan;
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    include_str!("../../velc-arch/src/va_macro_aarch64.S"),
    include_str!("entry_aarch64.S"),
    ".weak __isoc99_vsscanf",
    ".set __isoc99_vsscanf, vsscanf"
);
#[cfg(all(not(test), target_arch = "x86_64"))]
core::arch::global_asm!(
    include_str!("entry.S"),
    ".weak __isoc99_vsscanf",
    ".set __isoc99_vsscanf, vsscanf"
);

verus! {
fn alloc_initial(t:u8,w:usize)->(r:Option<usize>)
 ensures r.is_some() == (t!=b'c' || w<isize::MAX),
    r.is_some() ==> 0<r.unwrap()<=isize::MAX &&
       r.unwrap() as int==if t==b'c'{w as int+1}else{31int}
{
 if t!=b'c' {Some(31)}
 else if w<isize::MAX as usize {Some(w+1)}else{None}
}
fn alloc_index(n:usize,cap:usize)->(r:Option<usize>)
 ensures r.is_some()==(n<cap),r.is_some() ==> r.unwrap()==n+1 && r.unwrap()<=cap
{if n<cap{Some(n+1)}else{None}}
fn alloc_extend(cap:usize)->(r:Option<usize>)
 ensures r.is_some()==(2*cap as int+1<=isize::MAX),
    r.is_some() ==> cap<r.unwrap()<=isize::MAX && r.unwrap() as int==2*cap as int+1
{if cap<=(isize::MAX as usize-1)/2{Some(2*cap+1)}else{None}}
fn alloc_done(n:usize,t:u8,w:usize,cap:usize)->(r:bool)
 ensures r==(0<n<cap && (t!=b'c'||n==w))
{n!=0&&n<cap&&(t!=b'c'||n==w)}
}
#[inline(always)]
unsafe fn allocated_text(
    c: &mut impl wide_bytes::Bytes,
    f: &[u8],
    set: (usize, usize),
    t: u8,
    w: usize,
    dst: *mut *mut u8,
) -> wide_bytes::Outcome {
    use wide_bytes::Outcome;
    let w = if t == b'c' && w == 0 { 1 } else { w };
    let Some(mut cap) = alloc_initial(t, w) else {
        unsafe { error(75) };
        return Outcome::Input;
    };
    let mut p = unsafe { malloc(cap) }.cast::<u8>();
    if p.is_null() {
        return Outcome::Input;
    }
    let mut n = 0;
    let result = loop {
        if !scan_budget(w, n) {
            break Outcome::Complete;
        }
        let Some(b) = c.next_byte() else {
            break Outcome::Complete;
        };
        if t == b's' && space(b) || t == b'[' && !in_set(f, set.0, set.1, b) {
            break Outcome::Complete;
        }
        let Some(next) = alloc_index(n, cap) else {
            unsafe { error(75) };
            break Outcome::Input;
        };
        unsafe { p.add(n).write(b) };
        if !c.consume() {
            unsafe { error(75) };
            break Outcome::Input;
        }
        n = next;
        if n == cap {
            let Some(k) = alloc_extend(cap) else {
                unsafe { error(75) };
                break Outcome::Input;
            };
            let q = unsafe { realloc(p.cast(), k) }.cast::<u8>();
            if q.is_null() {
                break Outcome::Input;
            }
            p = q;
            cap = k;
        }
    };
    if result == Outcome::Complete && alloc_done(n, t, w, cap) {
        unsafe {
            if t != b'c' {
                p.add(n).write(0);
            }
            dst.write(p);
        }
        Outcome::Complete
    } else {
        unsafe { free(p.cast()) };
        if result == Outcome::Input {
            result
        } else {
            Outcome::Mismatch
        }
    }
}
