//! GNU legacy decimal conversion adapters on the owned binary64 formatter.
use super::caller::Room;
#[cfg(verus_keep_ghost)]
use super::caller::lendable;
use core::{ffi::c_char, ptr::null_mut};
use vstd::prelude::*;

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
const FIXED: usize = 1720;
static ZEROS: [u8; 16] = *b"000000000000000\0";
static mut DIGITS: [u8; 17] = [0; 17];

verus! {
#[allow(clippy::manual_range_contains)]
fn significant(n:i32)->(r:i32)
    ensures r==if 1<=n<=16 {n}else{15},1<=r<=16
{if n>=1 && n<=16 {n}else{15}}

#[allow(clippy::manual_range_contains)]
fn fixed_precision(n:i32)->(r:i32)
    ensures r==if 0<=n<=1400 {n}else{1400},0<=r<=1400
{if n>=0 && n<=1400 {n}else{1400}}

fn general_precision(n:i32)->(r:i32)
    ensures r==if n<0 {6i32}else if n>1400 {1400i32}else{n},
        0<=r<=1400
{if n<0 {6}else if n>1400 {1400}else{n}}

fn zero_start(n:i32)->(r:usize)
    requires 0<=n<=1400
    ensures 0<=r<=14,15-r==if n>14 {15int}else{n as int+1}
{ (14-if n>14 {14}else{n}) as usize }

fn is_digit(c:u8)->(r:bool)
    ensures r==(48<=c<=57)
{(48..=57).contains(&c)}

fn finite(bits:u64)->(r:bool)
    ensures r==((bits>>52)&0x7ff!=0x7ff)
{ (bits>>52)&0x7ff!=0x7ff }

fn digit_pos(start:usize,k:usize)->(r:usize)
    requires start<=1,k<16
    ensures r as int==start as int+k as int+if k==0 {0int}else{1int}
{start+k+if k==0 {0}else{1}}

struct Scientific {
    digits:[u8;17],
    pt:i32,
    negative:bool,
    size:usize,
}

spec fn digits_value(s:Seq<u8>,at:int,end:int)->int
    decreases end-at
{
    if end<=at {0} else {10*digits_value(s,at,end-1)+s[end-1] as int-48}
}

#[allow(clippy::question_mark)]
fn parse(s:&[u8])->(r:Option<Scientific>)
    requires s.len()<32
    ensures r.is_some() ==> {
        let p=r.unwrap();
        let start=if p.negative {1int}else{0int};
        let mark=start+p.size as int+(if p.size>1 {1int}else{0int});
        &&& p.negative==(s[0]==45)
        &&& 0<p.size<=16 && p.digits[p.size as int]==0
        &&& mark+2<s.len() && s[mark]==101 && (s[mark+1]==43 || s[mark+1]==45)
        &&& p.pt as int==if s[mark+1]==45 {1-digits_value(s@,mark+2,s.len() as int)}
                                  else {1+digits_value(s@,mark+2,s.len() as int)}
        &&& forall|k:int| 0<=k<p.size ==> 48<=#[trigger] p.digits[k]<=57
            && p.digits[k]==s[start+k+if k==0 {0int}else{1int}]
    }
{
    if s.len()<4{return None;}
    let neg=s[0]==45;
    let start=if neg {1usize}else{0};
    let mut mark=start;
    while mark<s.len() && s[mark]!=101
        invariant start<=mark<=s.len()<32
        decreases s.len()-mark
    {mark+=1;}
    if mark<=start || mark+2>=s.len() || s.len()-mark-2>3 {return None;}
    let width=mark-start;
    if width==2 || width>17 || (width>1 && s[start+1]!=46) {return None;}
    let size=if width==1 {1}else{width-1};
    let sign=s[mark+1];
    if sign!=43 && sign!=45 {return None;}
    let mut digits=[0u8;17];
    let mut j=0;
    while j<size && j<16
        invariant start<=1,0<=j<=size<=16,s.len()<32,
            mark==start+size+if size>1{1int}else{0int},
            mark+2<s.len(),digits[size as int]==0,
            forall|k:int| 0<=k<j ==> 48<=#[trigger] digits[k]<=57
                && digits[k]==s[start+k+if k==0 {0int}else{1int}]
        decreases size-j
    {
        let pos=digit_pos(start,j);
        if pos>=s.len() {return None;}
        let b=s[pos];
        if !is_digit(b) {return None;}
        digits[j]=b;
        j+=1;
    }
    let base=mark+2;
    let mut i=base;
    let mut e=0i32;
    while i<s.len()
        invariant base<=i<=s.len(),s.len()<=base+3,base==mark+2,
            e as int==digits_value(s@,base as int,i as int),
            0<=e<=999,
            i==base ==> e==0,
            i==base+1 ==> e<=9,
            i==base+2 ==> e<=99,
        decreases s.len()-i
    {
        let b=s[i];
        if !is_digit(b) {return None;}
        assert(digits_value(s@,base as int,i as int+1)==10*e as int+b as int-48);
        e=e*10+(b-48) as i32;
        i+=1;
    }
    let pt=1+if sign==45 {-e}else{e};
    assert(mark==start+size as int+(if size>1 {1int}else{0int}));
    assert(s[mark as int]==101 && (s[mark as int+1]==43 || s[mark as int+1]==45));
    assert(base as int==mark as int+2 && i==s.len());
    assert(e as int==digits_value(s@,mark as int+2,s.len() as int));
    assert(sign==s[mark as int+1]);
    proof {
    if sign==45 {assert(pt as int==1-digits_value(s@,mark as int+2,s.len() as int));}
    else {assert(pt as int==1+digits_value(s@,mark as int+2,s.len() as int));}
    }
    assert(0<size<=16 && digits[size as int]==0);
    assert forall|k:int| 0<=k<size implies 48<=#[trigger] digits[k]<=57
        && digits[k]==s[start as int+k+if k==0 {0int}else{1int}] by {};
    Some(Scientific {digits,pt,negative:neg,size})
}

spec fn prefix_count(s:Seq<u8>,start:int,stop:int,key:u8,equal:bool)->bool {
    forall|k:int|start<=k<stop ==> ((#[trigger] s[k]==key)==equal)
}

fn leading(s:&[u8])->(r:i32)
    requires s.len()<1720
    ensures -1720<r<1720,
      ({
        let start=if s[0]==45 {1int}else{0int};
        if s.len()==0 || start>=s.len() {r==0}
        else if s[start]==48 {
            let first=start+2;
            let stop=first+r as int;
            &&& r>=0
            &&& if first>=s.len() {r==0} else {
                first<=stop<=s.len() && prefix_count(s@,first,stop,48,true)
                    && (stop==s.len() || s[stop]!=48)
            }
        } else {
            let stop=start-r as int;
            &&& r<=0 && start<=stop<=s.len()
            &&& prefix_count(s@,start,stop,46,false) && (stop==s.len() || s[stop]==46)
        }
      })
{
    if s.is_empty() {return 0;}
    let start=if s[0]==45 {1usize}else{0};
    if start>=s.len(){return 0;}
    if s[start]==48 {
        let first=start+2;
        let mut i=first;
        while i<s.len() && s[i]==48
            invariant first<=i, i<=s.len() || i==first, s.len()<1720,first<=3,
                prefix_count(s@,first as int,i as int,48,true)
            decreases (s.len() as int-i as int)
        {
            assert(prefix_count(s@,first as int,i as int+1,48,true));
            i+=1;
        }
        (i-first) as i32
    } else {
        let mut i=start;
        while i<s.len() && s[i]!=46
            invariant start<=i<=s.len()<1720,
                prefix_count(s@,start as int,i as int,46,false)
            decreases s.len()-i
        {
            assert(prefix_count(s@,start as int,i as int+1,46,false));
            i+=1;
        }
        -((i-start) as i32)
    }
}

/// Stores the exponent and the sign of a number.
///
/// # Safety
/// `dp` and `sign` are two integers, which nobody else uses.
unsafe fn report(dp:*mut i32,sign:*mut i32,point:i32,negative:bool)
    requires lendable(dp,1),lendable(sign,1),
{
    let mut to=unsafe{Room::new(dp,1)};
    to.set(0,point);
    let mut to=unsafe{Room::new(sign,1)};
    to.set(0,if negative {1} else {0});
}
/// Stores `text` and a zero.
///
/// # Safety
/// `out` has a place for them, which nobody else uses.
unsafe fn give(out:*mut u8,text:&[u8])
    requires text.len()<usize::MAX,lendable(out,text.len()+1),
{
    let mut to=unsafe{Room::new(out,text.len()+1)};
    to.copy(text);
    to.set(text.len(),0);
}

}

fn invalid() -> *mut c_char {
    unsafe { __errno_location().write(22) };
    null_mut()
}
fn render_bytes(x: f64, n: i32, kind: u8, out: &mut [u8]) -> Option<usize> {
    super::stdio::plain(out, kind, n as usize, x.to_bits())
}

unsafe fn scientific(x: f64, n: i32, dp: *mut i32, sign: *mut i32) -> *mut c_char {
    let mut b = [0u8; 32];
    let p = significant(n);
    let Some(s) = render_bytes(x, p - 1, b'e', &mut b).and_then(|len| b.get(..len)) else {
        return invalid();
    };
    let Some(out) = parse(s) else {
        return invalid();
    };
    let _size = out.size;
    // SAFETY: the integers of the C caller, and the digits that C lets one thread use.
    unsafe {
        report(dp, sign, out.pt, out.negative);
        (&raw mut DIGITS).write(out.digits);
    }
    (&raw mut DIGITS).cast()
}

/// # Safety
/// Caller-provided writable distinct output integers; calls/access to saved
/// digits must be externally serialized. Nonfinite values are rejected.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecvt(x: f64, n: i32, dp: *mut i32, sign: *mut i32) -> *mut c_char {
    if !finite(x.to_bits()) {
        return invalid();
    }
    unsafe { scientific(x, n, dp, sign) }
}

/// # Safety
/// Same output and static storage requirements as ecvt.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fcvt(x: f64, n: i32, dp: *mut i32, sign: *mut i32) -> *mut c_char {
    if !finite(x.to_bits()) {
        return invalid();
    }
    let mut b = [0u8; FIXED];
    let p = fixed_precision(n);
    let Some(s) = render_bytes(x, p, b'f', &mut b).and_then(|len| b.get(..len)) else {
        return invalid();
    };
    let z = leading(s);
    if p <= z {
        let Some(zeros) = ZEROS.get(zero_start(p)..) else {
            return invalid();
        };
        // SAFETY: the integers of the C caller.
        unsafe { report(dp, sign, 1, s.first() == Some(&b'-')) };
        zeros.as_ptr().cast_mut().cast()
    } else {
        unsafe { scientific(x, p - z, dp, sign) }
    }
}

/// # Safety
/// Buffer holds the resulting C string plus its terminator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gcvt(x: f64, n: i32, out: *mut c_char) -> *mut c_char {
    // Even a denominator of 2^1074 has at most 1074 decimal fraction
    // digits; binary64 has at most 309 integer digits. Beyond 1400
    // significant digits %g has no rounding or extra trailing-zero effect.
    let mut b = [0u8; FIXED];
    let Some(s) = render_bytes(x, general_precision(n), b'g', &mut b).and_then(|len| b.get(..len))
    else {
        return invalid();
    };
    // SAFETY: the array of the C caller.
    unsafe { give(out.cast(), s) };
    out
}
