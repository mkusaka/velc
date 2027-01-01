//! The `hexfloat` path of musl 1.2.6, with a bounded input in place of FILE.
//! Copyright (c) 2005-2020 Rich Felker, et al. MIT; see crates/velc-quad/LICENSE-MUSL.
use super::{CompactSource, Units, at, binary80::Result80, lc, space};
use vstd::prelude::*;

unsafe extern "C" {
    fn __velc_hexfloat(
        first: u32,
        next: u64,
        count: u32,
        mode: u32,
        scale: i32,
        negative: bool,
    ) -> Result80;
}

#[inline(always)]
pub(super) fn start(s: &(impl Units + ?Sized)) -> Option<(usize, bool)> {
    let mut i = 0;
    let mut c = at(s, i);
    if c >= b'0' {
        return (c == b'0' && lc(at(s, 1)) == b'x').then_some((2, false));
    }
    while space(c) {
        i += 1;
        c = at(s, i);
    }
    let negative = c == b'-';
    if negative || c == b'+' {
        i += 1;
    }
    if prefixed(s, i) {
        Some((i + 2, negative))
    } else {
        None
    }
}

#[inline(always)]
pub(super) fn prefixed(s: &(impl Units + ?Sized), i: usize) -> bool {
    at(s, i) == b'0' && lc(at(s, i + 1)) == b'x'
}

verus! {
#[inline(always)]
fn digit(c:u8)->(r:u32)
    ensures r==if 48<=c<=57 {c as int-48} else if 65<=c<=70 {c as int-55}
        else if 97<=c<=102 {c as int-87} else {16int}
{
    let n=c.wrapping_sub(b'0');
    if n<10 {
        assert(48<=c<=57 && n==c-48) by(bit_vector) requires n==c.wrapping_sub(48u8),n<10;
        return n as u32;
    }
    let a=(c|32).wrapping_sub(b'a');
    proof {
        assert(!(48<=c<=57)) by(bit_vector) requires n==c.wrapping_sub(48u8),n>=10;
        assert((a<6)==((65<=c<=70)||(97<=c<=102))) by(bit_vector)
            requires a==(c|32u8).wrapping_sub(97u8);
        assert(65<=c<=70 ==> a==c-65) by(bit_vector) requires a==(c|32u8).wrapping_sub(97u8);
        assert(97<=c<=102 ==> a==c-97) by(bit_vector) requires a==(c|32u8).wrapping_sub(97u8);
    }
    if a<6 {10+a as u32} else {16}
}

#[inline(always)]
fn head_digit(x:u32,d:u32)->(r:u32)
    requires x<=0x0fff_ffff,d<16
    ensures r as int==16*x+d
{ x*16+d }

#[inline(always)]
fn tail_digit(x:u64,d:u32)->(r:u64)
    requires x<0x1_0000_0000,d<16
    ensures r as int==16*x+d
{ x*16+d as u64 }

#[inline(always)]
fn stage_scale(exponent:i64, point:i64)->(r:i32)
    requires -0x1000_0000_0000_0000i64<=exponent<=0x1000_0000_0000_0000i64
    ensures r as int=={
        let e=exponent as int+4*point-32;
        if e < -16574 {-16574} else if e > 16446 {16446} else {e}
    }
{
    let bound=0x1000_0000_0000_0000i64;
    let p=if point < -bound {-bound} else if point > bound {bound} else {point};
    let e=exponent+4*p-32;
    if e < -16574 {-16574} else if e > 16446 {16446} else {e as i32}
}

// Beyond this threshold the reference consumes but does not add exponent digits.
#[inline(always)]
fn push_exp(e:i64,d:u8)->(r:i64)
    requires 0<=e<=i64::MAX/10,d<10
    ensures 0<=r<=i64::MAX/10,
        r==if e<i64::MAX/100 {10*e+d as int} else {e as int}
{
    if e<i64::MAX/100 { 10*e+d as i64 } else { e }
}

#[inline(always)]
fn head_slots(first:u32, digits:i64)->(r:u32)
    requires digits>0
    ensures r==if digits<8 {first << (4*(8-digits) as u32)} else {first}
{
    if digits < 8 { first << (4*(8-digits) as u32) } else { first }
}

#[inline(always)]
fn tail_slots(next:u64, digits:i64)->(r:(u64,u32))
    requires digits>0
    ensures r.1<=9,
        r.1 as int==if digits<=8 {0} else if digits>=17 {9} else {digits-8},
        r.0==next << (4*(9-r.1))
{
    let n=if digits<=8 {0u32} else if digits>=17 {9} else {(digits-8) as u32};
    (next << (4*(9-n)),n)
}

spec fn nibble_bound(n:int)->int {
    if n==0 {1} else if n==1 {16} else if n==2 {256}
    else if n==3 {4096} else if n==4 {65536} else if n==5 {1048576}
    else if n==6 {16777216} else if n==7 {268435456}
    else if n==8 {4294967296} else {68719476736}
}

proof fn nibble_step(n:int)
    requires 0<=n<9
    ensures nibble_bound(n+1)==16*nibble_bound(n)
{}

struct Digits {
    end:usize,
    got:bool,
    point:i64,
    count:i64,
    first:u32,
    next:u64,
    sticky:bool,
}

#[inline(always)]
fn mantissa(s:&CompactSource<'_>, start:usize)->(r:Digits)
    requires start<=s.decimal_view().len()<=i64::MAX
    ensures start<=r.end<=s.decimal_view().len(),
        0<=r.count<=r.end as int-start,
        r.first!=0 ==> r.count>0,
        -((r.end as int)-start)<=r.point<=r.count,
        r.next<nibble_bound(if r.count<=8 {0} else if r.count<17 {r.count as int-8} else {9}),
        r.sticky ==> r.count>17,
{
    let len=s.decimal_len();
    let mut p=start;
    let mut got=false;
    while p<len && s.decimal_at(p)==b'0'
        invariant start<=p<=len, len==s.decimal_view().len()<=i64::MAX
        decreases len-p
    { got=true; p+=1; }
    let mut rad=p<len && s.decimal_at(p)==b'.';
    let mut point=0i64;
    if rad {
        p+=1;
        let ghost zeroes=p;
        while p<len && s.decimal_at(p)==b'0'
            invariant start<zeroes<=p<=len,len==s.decimal_view().len()<=i64::MAX,
                point==zeroes as int-p
            decreases len-p
        { got=true; point-=1; p+=1; }
    }
    let ghost body=p;
    let ghost leading_rad=rad;
    let ghost leading_point=point;
    let mut dc=0i64;
    let mut first=0u32;
    let mut next=0u64;
    let mut sticky=false;
    while p<len
        invariant start<=body<=p<=len, len==s.decimal_view().len()<=i64::MAX,
            dc==p as int-body-(if rad&&!leading_rad {1int} else {0int}),dc>=0,
            -(body as int-start)<=leading_point<=0,
            leading_rad ==> rad && point==leading_point,
            !leading_rad ==> 0<=point<=dc,
            first<nibble_bound(if dc<8 {dc as int} else {8}),
            next<nibble_bound(if dc<=8 {0} else if dc<17 {dc as int-8} else {9}),
            sticky ==> dc>17
        decreases len-p
    {
        let c=s.decimal_at(p);
        let d=digit(c);
        if d<16 {
            got=true;
            if dc<8 {
                assert(nibble_bound(dc as int)<=0x1000_0000);
                proof { nibble_step(dc as int); }
                first=head_digit(first,d);
            } else if dc<17 {
                assert(nibble_bound(dc as int-8)<=0x1_0000_0000);
                proof { nibble_step(dc as int-8); }
                next=tail_digit(next,d);
            } else if d!=0 {
                sticky=true;
            }
            dc+=1;
        } else if c==b'.' && !rad {
            point=dc;
            rad=true;
        } else { break; }
        p+=1;
    }
    Digits{end:p,got,point:if rad {point} else {dc},count:dc,first,next,sticky}
}
}

// Beyond the reference's long-long threshold, digits only advance the cursor.
fn exponent(s: &(impl Units + ?Sized), marker: usize) -> Option<(i64, usize)> {
    let mut p = marker + 1;
    let sign = at(s, p);
    if sign == b'-' || sign == b'+' {
        p += 1;
    }
    let start = p;
    let mut e = 0;
    loop {
        let d = at(s, p).wrapping_sub(b'0');
        if d >= 10 {
            break;
        }
        e = push_exp(e, d);
        p += 1;
    }
    (p != start).then_some((if sign == b'-' { -e } else { e }, p))
}

#[repr(C)]
pub(super) struct Plan {
    pub next: u64,
    pub first: u32,
    pub count: u32,
    pub scale: i32,
    pub sticky: bool,
}

/// `p` is immediately past `0x`; the bounded caller does not read a terminator.
#[inline(always)]
pub(super) fn plan(s: &(impl Units + ?Sized), p: usize, strict: bool) -> (Option<Plan>, usize) {
    let fallback = p - 1;
    let Digits {
        end: mut p,
        got,
        point,
        count: dc,
        first,
        next,
        sticky,
    } = mantissa(&s.compact_source(), p);
    if !got {
        return (None, if strict { 0 } else { fallback });
    }
    let e = if lc(at(s, p)) == b'p' {
        match exponent(s, p) {
            Some((e, end)) => {
                p = end;
                e
            }
            None if strict => return (None, 0),
            None => 0,
        }
    } else {
        0
    };
    if first == 0 {
        return (None, p);
    }
    let first = head_slots(first, dc);
    let (next, count) = tail_slots(next, dc);
    (
        Some(Plan {
            next,
            first,
            count,
            scale: stage_scale(e, point),
            sticky,
        }),
        p,
    )
}

#[inline(never)]
pub(super) fn read(
    s: &(impl Units + ?Sized),
    p: usize,
    negative: bool,
    strict: bool,
    bits: u32,
    narrow: bool,
) -> (Result80, usize) {
    let (a, p) = plan(s, p, strict);
    if let Some(a) = a {
        let mode = (bits << 8) | u32::from(a.sticky) | (u32::from(!narrow) << 16);
        // The first word is nonzero; only `count` nibbles and the suffix bit reach x87.
        let r = unsafe { __velc_hexfloat(a.first, a.next, a.count, mode, a.scale, negative) };
        (r, p)
    } else {
        let n = u64::from(negative);
        let r = match bits {
            24 => Result80::from_parts(n << 31, 0, false),
            53 => Result80::from_parts(n << 63, 0, false),
            _ => Result80::from_parts(0, 0, negative),
        };
        (r, p)
    }
}
