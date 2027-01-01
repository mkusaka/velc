#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::manual_range_contains)]
//! Native LP64 C-locale strptime.
use core::ffi::{CStr, c_char, c_long};
use core::mem::MaybeUninit;
use core::ptr::addr_of;
use vstd::prelude::*;
const ERANGE: i32 = 34;
const ABDAY_1: i32 = 0x20000;
const ABMON_1: i32 = 0x2000e;
const AM_STR: i32 = 0x20026;
const PM_STR: i32 = 0x20027;
const D_T_FMT: i32 = 0x20028;
const D_FMT: i32 = 0x20029;
const T_FMT: i32 = 0x2002a;
const T_FMT_AMPM: i32 = 0x2002b;
/// The `struct tm` of the caller, whose members need not have a value.
#[repr(C)]
pub struct Tm {
    /// Second, minute, hour, day, month, year, day of the week and of the year, and
    /// whether it is summer time.
    ints: [MaybeUninit<i32>; 9],
    gmtoff: MaybeUninit<c_long>,
    zone: MaybeUninit<*const c_char>,
}
const _: () = assert!(
    core::mem::size_of::<Tm>() == 56
        && core::mem::align_of::<Tm>() == 8
        && core::mem::offset_of!(Tm, ints) == 0
        && core::mem::offset_of!(Tm, gmtoff) == 40
        && core::mem::offset_of!(Tm, zone) == 48
);
unsafe extern "C" {
    fn nl_langinfo(item: i32) -> *const c_char;
    fn __errno_location() -> *mut i32;
    static tzname: [*const c_char; 2];
}
verus! {
#[inline(always)]
fn white(b:u8)->(r:bool) ensures r==(9<=b<=13||b==32)
{b>=9&&b<=13||b==32}
#[inline(always)]
fn decimal(b:u8)->(r:bool) ensures r==(48<=b<=57)
{b>=48&&b<=57}
#[inline(always)]
fn alpha(b:u8)->(r:bool) ensures r==(65<=b<=90||97<=b<=122)
{b>=65&&b<=90||b>=97&&b<=122}
#[inline(always)]
fn fold(b:u8)->(r:u8) ensures r==if 65<=b<=90{(b+32)as u8}else{b}
{if b>=65&&b<=90{b+32}else{b}}

fn whitespace(s:&[u8],start:usize)->(r:usize)
    requires start<=s@.len()
    ensures start<=r<=s@.len(),r<s@.len() ==> !(9<=s@[r as int]<=13||s@[r as int]==32),
        forall|j:int|start<=j<r ==> 9<=#[trigger] s@[j]<=13||s@[j]==32
{
    let mut p=start;
    while p<s.len()
        invariant start<=p<=s@.len(),forall|j:int|start<=j<p ==> 9<=#[trigger] s@[j]<=13||s@[j]==32
        decreases s@.len()-p
    {
        let b=match s.get(p){Some(x)=>*x,None=>0};
        if !white(b){return p;}
        p+=1;
    }
    p
}
spec fn dec(b:u8)->bool {48<=b<=57}
spec fn numeric_value(s:Seq<u8>,start:int,end:int)->int
    decreases end-start
{if end<=start{0}else{numeric_value(s,start,end-1)*10+s[end-1] as int-48}}
fn lane(s:&[u8],start:usize,limit:usize)->(r:(u64,usize,bool))
    requires start<=s@.len()
    ensures start<=r.1<=s@.len(),r.1-start<=limit,
      forall|j:int|start<=j<r.1 ==> dec(#[trigger] s@[j]),
      r.1<s@.len()&&r.1-start<limit ==> !dec(s@[r.1 as int]),
      r.2==(numeric_value(s@,start as int,r.1 as int)>u64::MAX as int),
      r.0==if r.2{u64::MAX as int}else{numeric_value(s@,start as int,r.1 as int)}
{
    let mut p=start;let mut n=0u64;let mut over=false;
    while p<s.len()&&p-start<limit
        invariant start<=p<=s@.len(),p-start<=limit,
            forall|j:int|start<=j<p ==> dec(#[trigger] s@[j]),
            numeric_value(s@,start as int,p as int)>=0,
            over==(numeric_value(s@,start as int,p as int)>u64::MAX as int),
            n==if over{u64::MAX as int}else{numeric_value(s@,start as int,p as int)}
        decreases s@.len()-p
    {
        let b=match s.get(p){Some(x)=>*x,None=>0};
        if !decimal(b){return(n,p,over);}
        let d=(b-48) as u64;
        let ghost prev=numeric_value(s@,start as int,p as int);
        assert(numeric_value(s@,start as int,p+1)==prev*10+d);
        if !over{
            let x=(n as u128)*10+d as u128;
            if x>u64::MAX as u128{n=u64::MAX;over=true;}
            else{n=x as u64;}
        }
        p+=1;
    }
    (n,p,over)
}
#[inline(always)]
fn range_width(lo:i32,len:i32)->(r:usize)
    requires 0<=lo<=1,1<=len<=366
    ensures r==if lo as int+len>=100{3int}else if lo as int+len>=10{2int}else{1int}
{let n=lo+len;if n>=100{3}else if n>=10{2}else{1}}

#[inline(always)]
fn range_value(raw:i32,lo:i32,len:i32,adj:i32)->(r:(i32,bool))
   requires 0<=raw<=999,0<=lo<=1,1<=len<=366,0<=adj<=1
   ensures r.1==(lo<=raw<lo as int+len),r.0==if r.1{raw as int-adj}else{raw as int}
{
    let yes=raw>=lo&&raw<lo+len;
    (if yes{raw-adj}else{raw},yes)
}
// The range lane chooses the maximum digit count from the legal
// interval. It exposes the raw field on failure, just like the ABI.
#[inline(always)]
fn read_range(s:&[u8],at:usize,lo:i32,len:i32,adj:i32)->(out:Option<(i32,bool,usize)>)
    requires at<=s@.len(),0<=lo<=1,1<=len<=366,0<=adj<=1
    ensures out.is_some()==(at<s@.len()&&dec(s@[at as int])),
      out.is_some() ==> {
         let (written,yes,end)=out.unwrap();
         let digits=numeric_value(s@,at as int,end as int);
         at<end<=s@.len() && end-at<=3 &&
         (forall|j:int|at<=j<end ==> dec(#[trigger] s@[j])) &&
         yes==(lo<=digits<lo as int+len) &&
         written==if yes{digits-adj}else{digits}
      }
{
    let c=match s.get(at){Some(x)=>*x,None=>0};
    if !decimal(c){return None;}
    let (raw,end,_over)=lane(s,at,range_width(lo,len));
    assert(end>at);
    proof{
        reveal_with_fuel(numeric_value,4);
        assert(dec(s@[end-1]));
        if end-at>=2 {assert(dec(s@[end-2]));}
        if end-at>=3 {assert(dec(s@[end-3]));}
        assert(0<=numeric_value(s@,at as int,end as int)<=999);
        assert(!_over);
    }
    let (v,yes)=range_value(raw as i32,lo,len,adj);
    Some((v,yes,end))
}
#[inline(always)]
fn field_slot(field:u8)->(r:Option<usize>)
    ensures r.is_some() ==> r.unwrap()<9,
        r==match field{
            83=>Some(0usize),77=>Some(1usize),72|73|112=>Some(2usize),
            100|101=>Some(3usize),109|98=>Some(4usize),89=>Some(5usize),
            117|119|97=>Some(6usize),106=>Some(7usize),90=>Some(8usize),_=>None,
        }
{
    match field{
        83=>Some(0),77=>Some(1),72|73|112=>Some(2),100|101=>Some(3),
        109|98=>Some(4),89=>Some(5),117|119|97=>Some(6),106=>Some(7),90=>Some(8),_=>None,
    }
}
spec fn canonical(c:u8,insensitive:bool)->u8 {if insensitive&&65<=c<=90{(c+32) as u8}else{c}}
#[inline(always)]
fn match_bytes(s:&[u8],start:usize,pattern:&[u8],insensitive:bool)->(r:Option<usize>)
    ensures r.is_some()==(start+pattern@.len()<=s@.len() &&
        forall|j:int|0<=j<pattern@.len() ==> canonical(#[trigger] s@[start+j],insensitive)==canonical(pattern@[j],insensitive)),
        r.is_some() ==> r.unwrap()==start+pattern@.len()
{
    if start>s.len()||pattern.len()>s.len()-start{return None;}
    let mut i=0;
    while i<pattern.len()
        invariant start+pattern@.len()<=s@.len()<=usize::MAX as int,i<=pattern@.len(),
          forall|j:int|0<=j<i ==> canonical(#[trigger] s@[start+j],insensitive)==canonical(pattern@[j],insensitive)
        decreases pattern@.len()-i
    {
        let a=match s.get(start+i){Some(x)=>*x,None=>0};
        let b=match pattern.get(i){Some(x)=>*x,None=>0};
        let (a,b)=if insensitive{(fold(a),fold(b))}else{(a,b)};
        if a!=b{return None;}
        i+=1;
    }
    Some(start+i)
}

#[inline(always)]
fn signed_bits(n:u32,neg:bool,adj:i32)->(r:i32)
    requires 0<=adj<=1900
    ensures n<=i32::MAX && (if neg{-(n as int)-adj}else{n as int-adj})>=i32::MIN
       ==> r==(if neg{-(n as int)-adj}else{n as int-adj})
{
    let v=if neg{-(n as i64)}else{n as i64};
    (v-adj as i64) as i32
}
#[inline(always)]
fn date_year(mask:u8,century:i32,year:i32)->(r:Option<i32>)
    requires mask<=3
    ensures mask==0 ==> r.is_none(), mask!=0 ==> r.is_some(),
      mask==1 ==> r==Some(if year<=68{(year as int+100) as i32}else{year}),
      mask>=2 && i32::MIN<=year as int+century as int*100-1900<=i32::MAX
      ==> r.unwrap()==year as int+century as int*100-1900
{
    if mask==0{None}
    else if mask>=2{
        let n=(year as i64)+(century as i64)*100-1900;
        Some(n as i32)
    }else{Some(if year<=68{year+100}else{year})}
}
#[inline(always)]
fn marked_year(mask:u8,field:u8)->(r:u8)
    requires mask<=3
    ensures r<=3,r==if field==89{0u8}else if field==67{mask|2}else{mask|1}
{
    if field==89{0}else{
        let bit=if field==67{2u8}else{1u8};
        let n=mask|bit;
        assert(n<=3) by(bit_vector) requires n==mask|bit,mask<=3,bit<=2;
        n
    }
}
#[inline(always)]
fn zone_digits(a:u8,b:u8,c:u8,d:u8,neg:bool)->(r:i64)
    requires dec(a),dec(b),dec(c),dec(d)
    ensures -362340<=r<=362340,
      r=={
       let magnitude=(a as int-48)*36000+(b as int-48)*3600+(c as int-48)*600+(d as int-48)*60;
       if neg{-magnitude}else{magnitude}
      }
{
    let n=(a as i64-48)*36000+(b as i64-48)*3600+(c as i64-48)*600+(d as i64-48)*60;
    if neg{-n}else{n}
}
#[inline(always)]
fn meridiem(hour:i32,pm:bool)->(r:i32)
    ensures -11<=r<=23,
      0<=hour ==> r==hour as int%12+(if pm{12int}else{0int})
{hour%12+if pm{12}else{0}}
#[inline(always)]
fn date_window(end:usize,buffered:usize,parsed:usize)->(r:Option<usize>)
    ensures (parsed<=buffered && buffered-parsed<=end) <==> r.is_some(),
        r.is_some() ==> r.unwrap()==end as int-(buffered as int-parsed as int)
{if parsed<=buffered{end.checked_sub(buffered-parsed)}else{None}}
#[inline(always)]
fn project_end(take:usize,start:usize,used:usize)->(r:usize)
   requires used<=take<=usize::MAX-start
   ensures r==start+used,r<=start+take
{let _=take;start+used}
}
#[inline(always)]
fn get(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}
#[inline(always)]
fn c_len(s: &[u8], off: usize, len: usize) -> Option<&[u8]> {
    s.get(off..off.checked_add(len)?)
}
fn ascii_value(s: &[u8], start: usize, limit: usize) -> Option<(u32, bool, usize)> {
    let sign = get(s, start);
    let start = start + usize::from(matches!(sign, b'+' | b'-'));
    if !decimal(get(s, start)) {
        return None;
    }
    let (value, end, over) = lane(s, start, limit);
    let mut n = value as u32;
    if over {
        // Signed C years beyond the implementation-defined range are
        // not part of the contract; keep native low-word behavior.
        n = 0;
        for k in start..end {
            n = n.wrapping_mul(10).wrapping_add(u32::from(get(s, k) - b'0'));
        }
    }
    Some((n, sign == b'-', end))
}
struct Range {
    lo: i32,
    len: i32,
    adj: i32,
}
fn range(t: u8) -> Option<Range> {
    let (lo, len, adj) = match t {
        b'd' | b'e' => (1, 31, 0),
        b'H' => (0, 24, 0),
        b'I' => (1, 12, 0),
        b'j' => (1, 366, 1),
        b'm' => (1, 12, 1),
        b'M' => (0, 60, 0),
        b'S' => (0, 61, 0),
        b'U' | b'W' => (0, 54, 0),
        b'V' => (1, 53, 0),
        b'u' => (1, 7, 0),
        b'w' => (0, 7, 0),
        _ => return None,
    };
    Some(Range { lo, len, adj })
}
fn put(t: &mut Tm, what: u8, v: i32) {
    if let Some(slot) = field_slot(what).and_then(|slot| t.ints.get_mut(slot)) {
        slot.write(v);
    }
}
fn set_errno(e: i32) {
    // SAFETY: the runtime owns one slot for each thread.
    unsafe { __errno_location().write(e) };
}
#[inline]
fn locale(code: i32) -> &'static [u8] {
    let ptr = unsafe { nl_langinfo(code) };
    if ptr.is_null() {
        b""
    } else {
        unsafe { CStr::from_ptr(ptr) }.to_bytes()
    }
}
fn symbolic(s: &[u8], at: usize, base: i32, n: i32) -> Option<(usize, i32)> {
    for i in (0..(2 * n)).rev() {
        if let Some(e) = match_bytes(s, at, locale(base + i), true) {
            return Some((e, i % n));
        }
    }
    None
}
fn compound(t: u8) -> Option<&'static [u8]> {
    Some(match t {
        b'c' => locale(D_T_FMT),
        b'D' => b"%m/%d/%y",
        b'r' => locale(T_FMT_AMPM),
        b'R' => b"%H:%M",
        b'x' => locale(D_FMT),
        b'X' => locale(T_FMT),
        _ => return None,
    })
}
/// # Safety
/// As for `run`.
unsafe fn whole_date(s: &[u8], mut p: usize, width: usize, tm: &mut Tm, d: u8) -> Option<usize> {
    let mut temp = [0u8; 19];
    let mut n = 0;
    let b = get(s, p);
    if matches!(b, b'+' | b'-') {
        *temp.first_mut()? = b;
        n = 1;
        p += 1;
    }
    while get(s, p) == b'0' && decimal(get(s, p + 1)) {
        p += 1;
    }
    while p < s.len() && n < width && n < 19 {
        *temp.get_mut(n)? = get(s, p);
        n += 1;
        p += 1;
    }
    let used = unsafe { run(temp.get(..n)?, b"%12Y-%m-%d", tm, d + 1) }?;
    date_window(p, n, used)
}

/// # Safety
/// If the format has %p without an hour in front, the hour has a value.
unsafe fn run(s: &[u8], f: &[u8], tm: &mut Tm, depth: u8) -> Option<usize> {
    // A locale's formats may name each other, even in a circle.
    if depth > 15 {
        return None;
    }
    let mut p = 0;
    let mut j = 0;
    let (mut pending, mut century, mut relyear) = (0u8, 0i32, 0i32);
    while j < f.len() {
        let b = get(f, j);
        j += 1;
        if b != b'%' {
            if white(b) {
                p = whitespace(s, p);
            } else if p < s.len() && get(s, p) == b {
                p += 1;
            } else {
                return None;
            }
            continue;
        }
        if get(f, j) == b'+' {
            j += 1;
        }
        let mut width = -1i32;
        if decimal(get(f, j)) {
            let (value, end, over) = lane(f, j, usize::MAX);
            if over {
                set_errno(ERANGE);
            }
            width = value as i32;
            j = end;
        }
        let field = get(f, j);
        j += 1;
        if let Some(r) = range(field) {
            let (value, ok, end) = read_range(s, p, r.lo, r.len, r.adj)?;
            put(tm, field, value);
            if !ok {
                return None;
            }
            p = end;
            continue;
        }
        if field == b'T' {
            if depth == 15 {
                return None;
            }
            for (part, len) in [(b'H', 24), (b'M', 60), (b'S', 61)] {
                let (value, ok, end) = read_range(s, p, 0, len, 0)?;
                put(tm, part, value);
                if !ok {
                    return None;
                }
                p = end;
                if part != b'S' {
                    if get(s, p) != b':' {
                        return None;
                    }
                    p += 1;
                }
            }
            continue;
        }
        if let Some(sub) = compound(field) {
            let used = unsafe { run(s.get(p..)?, sub, tm, depth + 1) }?;
            if used > s.len() - p {
                return None;
            }
            p = project_end(s.len() - p, p, used);
            continue;
        }
        match field {
            b'a' | b'A' | b'b' | b'B' | b'h' => {
                let day = matches!(field, b'a' | b'A');
                let (e, v) = if day {
                    symbolic(s, p, ABDAY_1, 7)?
                } else {
                    symbolic(s, p, ABMON_1, 12)?
                };
                put(tm, if day { b'a' } else { b'b' }, v);
                p = e;
            }
            b'C' | b'g' | b'G' | b'Y' | b'y' => {
                let limit = if field == b'g' || field == b'y' {
                    2usize
                } else if width < 0 {
                    if field == b'C' { 2 } else { 4 }
                } else {
                    width as usize
                };
                let (v, neg, end) = ascii_value(s, p, limit)?;
                let out = signed_bits(v, neg, if field == b'Y' { 1900 } else { 0 });
                if matches!(field, b'C' | b'y' | b'Y') {
                    pending = marked_year(pending, field);
                }
                match field {
                    b'C' => century = out,
                    b'y' => relyear = out,
                    b'Y' => put(tm, b'Y', out),
                    _ => {}
                }
                p = end;
            }
            b'F' => {
                p = unsafe { whole_date(s, p, width as usize, tm, depth) }?;
            }
            b'n' | b't' => {
                p = whitespace(s, p);
            }
            b'p' => {
                let (end, pm) = if let Some(e) = match_bytes(s, p, locale(AM_STR), true) {
                    (e, false)
                } else {
                    (match_bytes(s, p, locale(PM_STR), true)?, true)
                };
                // SAFETY: the contract, or an hour of this call.
                let hour = unsafe { tm.ints[2].assume_init_read() };
                put(tm, b'p', meridiem(hour, pm));
                p = end;
            }
            b's' => {
                if get(s, p) == b'-' {
                    p += 1;
                }
                if !decimal(get(s, p)) {
                    return None;
                }
                p = lane(s, p, usize::MAX).1;
            }
            b'z' => {
                let sign = get(s, p);
                if !matches!(sign, b'-' | b'+') {
                    return None;
                }
                let bytes = c_len(s, p + 1, 4)?;
                let [a, b, c, d] = *bytes else {
                    return None;
                };
                if !decimal(a) || !decimal(b) || !decimal(c) || !decimal(d) {
                    return None;
                }
                tm.gmtoff.write(zone_digits(a, b, c, d, sign == b'-'));
                p += 5;
            }
            b'Z' => {
                let names = unsafe { addr_of!(tzname).read() };
                let mut got = false;
                for (i, ptr) in names.into_iter().enumerate() {
                    if ptr.is_null() {
                        continue;
                    }
                    let zone = unsafe { CStr::from_ptr(ptr) }.to_bytes();
                    if let Some(e) = match_bytes(s, p, zone, false) {
                        put(tm, b'Z', i as i32);
                        p = e;
                        got = true;
                        break;
                    }
                }
                if !got {
                    while alpha(get(s, p)) {
                        p += 1;
                    }
                }
            }
            b'%' => {
                if get(s, p) != b'%' {
                    return None;
                }
                p += 1;
            }
            _ => return None, // Includes E/O modifiers at pinned v1.2.6.
        }
    }
    if let Some(year) = date_year(pending, century, relyear) {
        put(tm, b'Y', year);
    }
    Some(p)
}

/// # Safety
/// Readable terminated input/format and writable nonoverlapping C tm.
/// A standalone percent-p expects that its incoming hour is initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strptime(s: *const c_char, f: *const c_char, tm: *mut Tm) -> *mut c_char {
    // SAFETY: the contract.
    let bytes = unsafe { CStr::from_ptr(s) }.to_bytes();
    // SAFETY: the contract.
    let format = unsafe { CStr::from_ptr(f) }.to_bytes();
    // SAFETY: the contract.
    match unsafe { run(bytes, format, &mut *tm, 0) } {
        Some(n) if n <= bytes.len() => s.wrapping_add(n).cast_mut(),
        _ => core::ptr::null_mut(),
    }
}

// getdate intentionally shares one persistent result object with all callers,
// including partial mutations left by an unsuccessful template.
static mut DATE: Tm = Tm {
    ints: [MaybeUninit::new(0); 9],
    gmtoff: MaybeUninit::new(0),
    zone: MaybeUninit::new(core::ptr::null()),
};

#[unsafe(no_mangle)]
pub static mut getdate_err: i32 = 0;

unsafe extern "C" {
    fn getenv(name: *const c_char) -> *mut c_char;
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut core::ffi::c_void;
    fn fgets(out: *mut c_char, n: i32, f: *mut core::ffi::c_void) -> *mut c_char;
    fn ferror(f: *mut core::ffi::c_void) -> i32;
    fn fclose(f: *mut core::ffi::c_void) -> i32;
}

verus! {
fn date_error(path:bool,opened:bool,enomem:bool,found:bool,stream_error:bool)->(r:Option<i32>)
    ensures r==if !path {Some(1i32)} else if !opened {Some(if enomem {6i32}else{2i32})}
        else if found {None} else if stream_error {Some(5i32)} else {Some(7i32)}
{
    if !path {Some(1)} else if !opened {Some(if enomem {6}else{2})}
    else if found {None} else if stream_error {Some(5)} else {Some(7)}
}
fn complete_match(cursor:Option<usize>,size:usize)->(r:bool)
    ensures r==(cursor.is_some() && cursor.unwrap()==size)
{
    match cursor {Some(n)=>n==size,None=>false}
}
}

fn set_date_error(code: i32) -> *mut Tm {
    unsafe { (&raw mut getdate_err).write(code) };
    core::ptr::null_mut()
}

/// # Safety
/// Input is a live readable C string. Calls and access to the static result
/// and error objects are externally serialized; the input must not overlap
/// static output or the process environment. DATEMSK comes from the calling
/// process. As with the other adapters, pthread cancellation is not modeled.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getdate(input: *const c_char) -> *mut Tm {
    let path = unsafe { getenv(c"DATEMSK".as_ptr()) };
    if path.is_null() {
        return set_date_error(date_error(false, false, false, false, false).unwrap_or(1));
    }
    let stream = unsafe { fopen(path, c"rbe".as_ptr()) };
    if stream.is_null() {
        let oom = unsafe { __errno_location().read() } == 12;
        return set_date_error(date_error(true, false, oom, false, false).unwrap_or(2));
    }
    let bytes = unsafe { CStr::from_ptr(input) }.to_bytes();
    let result = &raw mut DATE;
    // SAFETY: the contract; the reference ends before the caller gets the pointer.
    let result = unsafe { &mut *result };
    let mut line = [0; 100];
    let (found, failed) = loop {
        if unsafe { fgets(line.as_mut_ptr(), 100, stream) }.is_null() {
            break (false, unsafe { ferror(stream) } != 0);
        }
        let fmt = unsafe { CStr::from_ptr(line.as_ptr()) }.to_bytes();
        if complete_match(unsafe { run(bytes, fmt, result, 0) }, bytes.len()) {
            break (true, false);
        }
    };
    let out = match date_error(true, true, false, found, failed) {
        Some(code) => set_date_error(code),
        None => result,
    };
    unsafe { fclose(stream) };
    out
}
