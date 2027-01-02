#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::ffi::{c_char, c_int, c_long};
use core::mem::MaybeUninit;
use core::ptr::{addr_of_mut, null_mut};
use velc_base::{
    caller::Cells,
    errno::{Frame, set_framed},
};
#[cfg(verus_keep_ghost)]
use velc_base::{
    caller::{holds, layouts, valued},
    heap,
};
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, PointsToRaw, ptr_mut_write, ptr_ref},
};

const _: () = assert!(size_of::<Tracked<&mut Option<PointsTo<i32>>>>() == 0);

verus! {
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Tm {
    pub sec: c_int,
    pub min: c_int,
    pub hour: c_int,
    pub mday: c_int,
    pub mon: c_int,
    pub year: c_int,
    pub wday: c_int,
    pub yday: c_int,
    pub isdst: c_int,
    pub gmtoff: c_long,
    pub zone: *const c_char,
}
global layout Tm is size == 56, align == 8;

struct Date {
    year: i64, month: i64, day: i64, yday: i64,
}
}
const _: () = {
    assert!(core::mem::offset_of!(Tm, sec) == 0 && core::mem::offset_of!(Tm, min) == 4);
    assert!(core::mem::offset_of!(Tm, hour) == 8 && core::mem::offset_of!(Tm, mday) == 12);
    assert!(core::mem::offset_of!(Tm, mon) == 16 && core::mem::offset_of!(Tm, year) == 20);
};
static UTC: &[u8] = b"UTC\0";

verus! {
fn floor_pair(n: i64, d: i64) -> (out: (i64,i64))
    requires i64::MIN < n < i64::MAX, 1 <= d,
    ensures 0 <= out.1 < d,
            n as int == d as int*out.0 as int + out.1,
            if n < 0 {-((-1-n) as int/d as int)-1 == out.0} else {n as int/d as int == out.0},
            n as int % d as int == out.1, n as int / d as int == out.0,
    opens_invariants none
{
    let x = if n < 0 { -1-n } else { n };
    let d_u=d as u64;
    if d_u==0 {return (0,0);}
    let z=x as u64;
    let q=(z / d_u) as i64;
    let r=(z % d_u) as i64;
    proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x as int, d as int); }
    if n < 0 {
        let a=-q-1;
        let b=d-1-r;
        proof {
            assert(n as int == d as int*a as int + b) by (nonlinear_arith)
                requires x as int == d as int*q as int + r,
                    x as int == -1-n as int, a as int == -q as int-1,
                    b as int == d as int-1-r as int;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n as int,d as int,a as int,b as int);
        }
        (a,b)
    } else {(q,r)}
}

fn split_day(t: i64) -> (out: (i64,i64))
    requires -70_000_000_000_000_000 <= t <= 70_000_000_000_000_000,
    ensures -1_000_000_000_000 <= out.0 <= 1_000_000_000_000,
            0 <= out.1 < 86400,
            out.0 as int * 86400 + out.1 == t,
            out.0 as int==t as int/86400,
    opens_invariants none
{
    floor_pair(t,86400)
}

fn clock_fields(s: i64) -> (out: (i32,i32,i32))
    requires 0 <= s < 86400,
    ensures 0 <= out.0 < 24, 0 <= out.1 < 60, 0 <= out.2 < 60,
        out.0 as int*3600 + out.1 as int*60 + out.2 == s,
    opens_invariants none
{
    let (hour,left)=floor_pair(s,3600);
    let (minute,second)=floor_pair(left,60);
    (hour as i32,minute as i32,second as i32)
}

fn weekday(d: i64) -> (w: i32)
    requires -1_000_000_000_000 <= d <= 1_000_000_000_000,
    ensures 0 <= w < 7, w == (d as int+4)%7,
    opens_invariants none
{
    let (_,r)=floor_pair(d+4,7);
    r as i32
}

fn month_parts(mon: i32) -> (out: (i64,i64))
    ensures -178_956_971 <= out.0 <= 178_956_971,
        1 <= out.1 <= 12,
        out.0 as int*12 + out.1 == mon as int+1,
    opens_invariants none
{
    let (q,r)=floor_pair(mon as i64,12);
    (q,r+1)
}

fn weekday_index(n: i32) -> (r: Option<usize>)
    ensures match r { Some(i) => i==n && i<7, None => n<0 || n>=7 },
{
    if (0..7).contains(&n) {Some(n as usize)} else {None}
}

fn month_index(n: i32) -> (r: Option<usize>)
    ensures match r { Some(i) => i==n && i<12, None => n<0 || n>=12 },
{
    if (0..12).contains(&n) {Some(n as usize)} else {None}
}

fn two_digits(n: i32) -> (out: (u8,u8))
    requires 0 <= n < 100,
    ensures 48 <= out.0 <= 57, 48 <= out.1 <= 57,
        (out.0 as int-48)*10 + (out.1 as int-48) == n,
{
    let (q,r)=floor_pair(n as i64,10);
    ((q+48) as u8,(r+48) as u8)
}

fn in_tm_year(y: i64) -> (r: Option<i32>)
    requires -3_000_000_000 <= y <= 3_000_000_000,
    ensures match r {Some(v) => v == y as int-1900,
          None => y as int-1900 < i32::MIN || y as int-1900 > i32::MAX},
    opens_invariants none
{
    let n = y-1900;
    if n < i32::MIN as i64 || n > i32::MAX as i64 {None} else {Some(n as i32)}
}

fn normalized_secs(d: i64, hour: i32, min: i32, sec: i32) -> (r: i64)
    requires -1_000_000_000_000 <= d <= 1_000_000_000_000,
    ensures r == d as int*86400 + hour as int*3600 + min as int*60 + sec as int,
    opens_invariants none
{
    d*86400 + hour as i64*3600 + min as i64*60 + sec as i64
}
spec fn abs_year(y:int)->int { if y < 0 { -y } else { y } }
spec fn decimal_places(a:int)->int { if a<10 {1} else if a<100 {2} else if a<1000 {3} else {4} }
spec fn first_place(n:int)->int { if n==1 {1} else if n==2 {10} else if n==3 {100} else {1000} }

fn write_year(b:&mut [u8;26], year:i64) -> (used: usize)
    requires -999 <= year <= 9999,
    ensures
        forall|i:int| 0 <= i < 20 ==> #[trigger] final(b)@[i] == old(b)@[i],
        year < 0 ==> final(b)@[20] == 45,
        ({
            let magnitude=abs_year(year as int);
            let start=if year < 0 {21int} else {20int};
            let n=decimal_places(magnitude);
            &&& used == start+n+2 && used <= 26
            &&& final(b)@[start+n]==10
            &&& final(b)@[start+n+1]==0
            &&& forall|i:int| 0<=i<n ==> #[trigger] final(b)@[start+i] as int ==
                 magnitude/first_place(n-i)%10+48
            &&& forall|i:int| start+n+2<=i<26 ==> #[trigger] final(b)@[i] == old(b)@[i]
        }),
{
    let a=if year<0 {-year} else {year};
    let (th,rest)=floor_pair(a,1000);
    let (h,rest)=floor_pair(rest,100);
    let (t,u)=floor_pair(rest,10);
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(a as int,100,th as int*10+h as int,t as int*10+u as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(a as int,10,th as int*100+h as int*10+t as int,u as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(a as int,1,a as int,0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(th as int*10+h as int,10,th as int,h as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(th as int*100+h as int*10+t as int,10,th as int*10+h as int,t as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(a as int,10,th as int*100+h as int*10+t as int,u as int);
        assert(th as int == (a as int/1000)%10);
    }
    let th=48+th as u8;
    let h=48+h as u8;
    let t=48+t as u8;
    let u=48+u as u8;
    if year<0 {
        b[20]=45;
        if a<10 { b[21]=u; b[22]=10; b[23]=0; 24 }
        else if a<100 { b[21]=t; b[22]=u; b[23]=10; b[24]=0; 25 }
        else { b[21]=h; b[22]=t; b[23]=u; b[24]=10; b[25]=0; 26 }
    } else if a<10 { b[20]=u; b[21]=10; b[22]=0; 23 }
    else if a<100 { b[20]=t; b[21]=u; b[22]=10; b[23]=0; 24 }
    else if a<1000 { b[20]=h; b[21]=t; b[22]=u; b[23]=10; b[24]=0; 25 }
    else { b[20]=th; b[21]=h; b[22]=t; b[23]=u; b[24]=10; b[25]=0; 26 }
}

// March-based ordinal: placing February last makes the month offset uniform.
#[inline(always)]
pub open spec fn gregorian_epoch(y:int,m:int,d:int) -> int {
    let start=if m<=2 {y-1} else {y};
    let era=start/400;
    let yr=start%400;
    let mm=if m<=2 {m+9} else {m-3};
    era*146097 + yr*365 + yr/4 - yr/100 + (153*mm+2)/5 + d-1 - 719468
}
fn epoch_day(y:i64,m:i64,d:i64)-> (o:i64)
    requires -9_000_010_000 <= y <= 9_000_010_000, 1 <= m <= 12,
        i32::MIN as int <= d <= i32::MAX as int,
    ensures o == gregorian_epoch(y as int,m as int,d as int),
        -4_000_000_000_000 <= o <= 4_000_000_000_000,
        -2_500_000_000 <= y <= 2_500_000_000 ==> -1_000_000_000_000 <= o <= 1_000_000_000_000,
    opens_invariants none
{
    let start=if m<=2 {y-1} else {y};
    let (era,yr)=floor_pair(start,400);
    let mm=if m<=2 {m+9} else {m-3};
    let (ord,_)=floor_pair(153*mm+2,5);
    let (quarter,_)=floor_pair(yr,4);
    let (century,_)=floor_pair(yr,100);
    era*146097 + yr*365 + quarter - century + ord + d-1 - 719468
}

#[inline(always)]
pub open spec fn leap_spec(y:int)->bool {y%4==0 && (y%100!=0 || y%400==0)}
// Both native C ABIs have the same signed int intermediates.
#[inline(always)]
pub open spec fn int32(x:int)->bool { i32::MIN<=x<=i32::MAX }
#[inline(always)]
pub open spec fn legacy_year_domain(t:int)->bool {
    let x=t-100;
    let c=x/400;
    let r=x%400;
    let century=r/100;
    let rem=r%100;
    let l=if leap_spec(t+1900) {1int}else{0int};
    let a=97*c;
    let b=a+24*century;
    let d=b-l;
    &&& int32(a) && int32(b) && int32(d) && int32(d+rem/4)
}
#[allow(clippy::manual_range_contains)] // The range trait lacks an empty invariant mask.
fn fits_int32(x:i64)->(ok:bool)
    ensures ok==int32(x as int),
    opens_invariants none
{i32::MIN as i64 <= x && x <= i32::MAX as i64}
fn legacy_year(t:i64)->(r:Option<(i64,i32)>)
    ensures r.is_some()==legacy_year_domain(t as int),
        r.is_some() ==> r.unwrap().0==gregorian_epoch(t as int+1900,1,1)*86400,
        r.is_some() ==> r.unwrap().1==if leap_spec(t as int+1900){1i32}else{0i32},
{
    if !(-9_000_000_000..=9_000_000_000).contains(&t) {
        proof {
            let x=t as int-100;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x,400);
            assert(!int32(97*(x/400)));
        }
        return None;
    }
    let year=t+1900;
    let (_,y4)=floor_pair(year,4);
    let (_,y100)=floor_pair(year,100);
    let (_,y400)=floor_pair(year,400);
    let leap=if y4==0 && (y100!=0 || y400==0) {1} else {0};
    let (cycles,rem)=floor_pair(t-100,400);
    let (century,rem)=floor_pair(rem,100);
    let (quarter,_)=floor_pair(rem,4);
    let a=97*cycles;
    let b=a+24*century;
    let d=b-leap;
    if !fits_int32(a)||!fits_int32(b)||!fits_int32(d)||!fits_int32(d+quarter) {return None;}
    let days=epoch_day(year,1,1);
    Some((days*86400,leap as i32))
}
#[inline(always)]
pub open spec fn common_prefix(m:int)->int {
    if m==0 {0} else if m==1 {31} else if m==2 {59} else if m==3 {90}
    else if m==4 {120} else if m==5 {151} else if m==6 {181} else if m==7 {212}
    else if m==8 {243} else if m==9 {273} else if m==10 {304} else {334}
}
fn legacy_month(m:i32,leap:i32)->(r:i32)
    ensures r as int == if 0<=m<12 {
       (common_prefix(m as int)+if leap!=0 && m>=2 {1int}else{0int})*86400
    } else {0int},
{
    let days=match m {
        0=>0,1=>31,2=>59,3=>90,4=>120,5=>151,6=>181,7=>212,8=>243,9=>273,10=>304,11=>334,
        _=>return 0,
    };
    (days+if leap!=0 && m>=2 {1}else{0})*86400
}
spec fn year_length(y:int)->int { if leap_spec(y) {366} else {365} }
spec fn january(y:int)->int { gregorian_epoch(y,1,1) }
spec fn days_in_month(y:int,m:int)->int {
    if m==2 { if leap_spec(y) {29} else {28} }
    else if m==4 || m==6 || m==9 || m==11 {30} else {31}
}

proof fn january_closed(y:int)
    ensures january(y)==(y-1)*365+(y-1)/4-(y-1)/100+(y-1)/400+306-719468
{
    use vstd::arithmetic::div_mod::*;
    let a=y-1;
    let e=a/400;
    let r=a%400;
    lemma_fundamental_div_mod(a,400);
    lemma_fundamental_div_mod(r,4);
    lemma_fundamental_div_mod(r,100);
    lemma_fundamental_div_mod_converse(a,4,100*e+r/4,r%4);
    lemma_fundamental_div_mod_converse(a,100,4*e+r/100,r%100);
}

proof fn division_step(x:int,d:int)
    requires 0<d
    ensures x/d-(x-1)/d==if x%d==0 {1int}else{0int}
{
    use vstd::arithmetic::div_mod::*;
    lemma_fundamental_div_mod(x,d);
    let q=x/d;
    let r=x%d;
    assert(x==d*q+r);
    assert(d*q==q*d) by(nonlinear_arith);
    assert(x==q*d+r);
    if r==0 {
        assert(x-1==(q-1)*d+(d-1)) by(nonlinear_arith) requires x==q*d;
        lemma_fundamental_div_mod_converse(x-1,d,q-1,d-1);
    } else {
        assert(x-1==q*d+(r-1));
        lemma_fundamental_div_mod_converse(x-1,d,q,r-1);
    }
}

proof fn january_step(y:int)
    ensures january(y+1)==january(y)+year_length(y)
{
    use vstd::arithmetic::div_mod::*;
    january_closed(y); january_closed(y+1);
    division_step(y,4); division_step(y,100); division_step(y,400);
    if y%400==0 {
        lemma_fundamental_div_mod(y,400);
        lemma_fundamental_div_mod_converse(y,100,4*(y/400),0);
    }
    if y%100==0 {
        lemma_fundamental_div_mod(y,100);
        lemma_fundamental_div_mod_converse(y,4,25*(y/100),0);
    }
}

// The two branches and leap flag of musl's __year_to_secs. On both native
// reference compilers the signed right shift in the fast branch rounds down.
#[inline(always)]
pub open spec fn musl_year_leap(t:int)->int {
    let r=(t-100)%400;
    let s=r%100;
    if 2<=t<=138 { if (t-68)%4==0 {1} else {0} }
    else if r==0 || (s!=0 && s%4==0) {1} else {0}
}

#[inline(always)]
pub open spec fn musl_year_seconds(t:int)->int {
    let x=t-100;
    let r=x%400;
    let leap=musl_year_leap(t);
    if 2<=t<=138 {
        (t-70)*31536000+((t-68)/4-leap)*86400
    } else {
        x*31536000+(97*(x/400)+24*(r/100)-leap+(r%100)/4)*86400+946684800+86400
    }
}

// Signed long long operations after the int leap count is formed.
#[inline(always)]
pub open spec fn int64(x:int)->bool { i64::MIN<=x<=i64::MAX }

#[inline(always)]
pub open spec fn musl_year_defined(t:int)->bool {
    if 2<=t<=138 { true } else {
        let x=t-100;
        let c=x/400;
        let r=x%400;
        let a=97*c;
        let b=a+24*(r/100);
        let d=b-musl_year_leap(t);
        let leap_days=d+(r%100)/4;
        let seconds=x*31536000;
        &&& int64(x) && int64(seconds) && int32(c)
        &&& int32(a) && int32(b) && int32(d) && int32(leap_days)
        &&& int64(seconds+leap_days*86400)
        &&& int64(seconds+leap_days*86400+946684800)
        &&& int64(musl_year_seconds(t))
    }
}

proof fn year_matches_musl(t:int)
    ensures
        legacy_year_domain(t)==musl_year_defined(t),
        musl_year_seconds(t)==january(t+1900)*86400,
        musl_year_leap(t)==if leap_spec(t+1900) {1int} else {0int},
{
    use vstd::arithmetic::div_mod::*;
    let y=t+1900;
    january_closed(y);
    division_step(y,4); division_step(y,100); division_step(y,400);
    if 2<=t<=138 {
        let a=t-68;
        lemma_fundamental_div_mod(a,4);
        lemma_fundamental_div_mod_converse(y,4,492+a/4,a%4);
        if y<2000 {
            lemma_fundamental_div_mod_converse(y,100,19,y-1900);
            lemma_fundamental_div_mod_converse(y,400,4,y-1600);
        } else {
            lemma_fundamental_div_mod_converse(y,100,20,y-2000);
            lemma_fundamental_div_mod_converse(y,400,5,y-2000);
        }
    } else {
        let x=t-100;
        let c=x/400;
        let r=x%400;
        let s=r%100;
        lemma_fundamental_div_mod(x,400);
        lemma_fundamental_div_mod(r,100);
        lemma_fundamental_div_mod(s,4);
        lemma_fundamental_div_mod_converse(y,400,5+c,r);
        lemma_fundamental_div_mod_converse(y,100,20+4*c+r/100,s);
        lemma_fundamental_div_mod_converse(y,4,500+100*c+25*(r/100)+s/4,s%4);
        if legacy_year_domain(t) {
            assert(int32(97*c));
            assert(-23_000_000<c<23_000_000);
            assert(-9_200_000_000<x<9_200_000_000);
        }
    }
}

// The month table stores seconds rather than days in the pinned C source.
#[inline(always)]
pub open spec fn musl_month_seconds(m:int,leap:bool)->int {
    let seconds:int=if m==0 {0} else if m==1 {2678400} else if m==2 {5097600}
        else if m==3 {7776000} else if m==4 {10368000} else if m==5 {13046400}
        else if m==6 {15638400} else if m==7 {18316800} else if m==8 {20995200}
        else if m==9 {23587200} else if m==10 {26265600} else {28857600};
    seconds + if leap && m>=2 {86400int} else {0int}
}

proof fn january_order(min:int,max:int)
    requires min<=max
    ensures january(min)<=january(max), min<max ==> january(min)<january(max)
    decreases max-min
{
    if max>min {
        january_order(min,max-1);
        january_step(max-1);
    }
}

spec fn time_representable(t:int)->bool {
    january(i32::MIN as int+1900)*86400<=t<january(i32::MAX as int+1901)*86400
}

fn month_of_ordinal(ordinal:i64)->(out:(i64,i64))
    requires 0<=ordinal<=365,
    ensures 0<=out.0<12, 1<=out.1<=31,
        ordinal as int == (153*out.0 as int+2)/5+out.1 as int-1,
        out.0==11 ==> 1<=out.1<=29,
        (out.0>=10) == (ordinal>=306),
        (out.0==1 || out.0==3 || out.0==6 || out.0==8)
            ==> out.1<=30,
    opens_invariants none
{
    if ordinal<31 {(0,ordinal+1)}
    else if ordinal<61 {(1,ordinal-30)}
    else if ordinal<92 {(2,ordinal-60)}
    else if ordinal<122 {(3,ordinal-91)}
    else if ordinal<153 {(4,ordinal-121)}
    else if ordinal<184 {(5,ordinal-152)}
    else if ordinal<214 {(6,ordinal-183)}
    else if ordinal<245 {(7,ordinal-213)}
    else if ordinal<275 {(8,ordinal-244)}
    else if ordinal<306 {(9,ordinal-274)}
    else if ordinal<337 {(10,ordinal-305)}
    else {(11,ordinal-336)}
}

fn date_at(day:i64)->(o:Date)
    requires -800_000_000_000 <= day <= 800_000_000_000,
    ensures gregorian_epoch(o.year as int,o.month as int,o.day as int)==day,
        1 <= o.month <= 12,
        1 <= o.day <= (if o.month==2 {if leap_spec(o.year as int) {29i64} else {28i64}}
            else if o.month==4 || o.month==6 || o.month==9 || o.month==11 {30i64} else {31i64}),
        0 <= o.yday < year_length(o.year as int),
        o.yday as int == day as int - january(o.year as int),
        january(o.year as int)<=day<january(o.year as int+1),
        -2_500_000_000 <= o.year <= 2_500_000_000,
    opens_invariants none
{
    let (era,era_day)=floor_pair(day+719468,146097);
    let (c,_)=floor_pair(era_day,36524);
    let c=if c>3 {3} else {c};
    let cent_day=era_day-c*36524;
    let (q,quad_day)=floor_pair(cent_day,1461);
    let (k,_)=floor_pair(quad_day,365);
    let k=if k>3 {3} else {k};
    let ordinal=quad_day-k*365;
    let yr=c*100+q*4+k;
    let (m,d)=month_of_ordinal(ordinal);
    let month=if m<10 {m+3} else {m-9};
    let march_year=era*400+yr;
    let year=if month<=2 {march_year+1} else {march_year};
    let leap = yr%4==0 && (yr%100!=0 || yr==0);
    let yday=if month<=2 {ordinal-306} else if leap {ordinal+60} else {ordinal+59};
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(march_year as int,400,era as int,yr as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(yr as int,4,(c*25+q) as int,k as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(yr as int,100,c as int,(4*q+k) as int);
        if month<=2 {
            assert(year as int-1==march_year);
            assert(gregorian_epoch(year as int,1,1)==(era as int*146097 + yr as int*365 + yr as int/4 - yr as int/100 + 306 - 719468));
            assert(306 <= ordinal);
        } else {
            assert(ordinal<=305);
            if yr==0 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(march_year as int-1,400,era as int-1,399);
                assert(gregorian_epoch(year as int,1,1)==era as int*146097-719468-60);
            } else {
                let prev=yr as int-1;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(march_year as int-1,400,era as int,prev);
                let quarter=c as int*25+q as int;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(prev,4,if k==0 {quarter-1} else {quarter},if k==0 {3} else {k as int-1});
                let rem=4*q as int+k as int;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(prev,100,if rem==0 {c as int-1} else {c as int},if rem==0 {99} else {rem-1});
                assert(leap == (k==0 && rem!=0));
                assert(gregorian_epoch(year as int,1,1)==era as int*146097 + yr as int*365 + yr as int/4 - yr as int/100 - 719468 - (if leap {60int} else {59int}));
            }
        }
        if month>2 && leap {
            let quarter=yr as int/4;
            let century=yr as int/100;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(march_year as int,4,era as int*100+quarter,0);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(march_year as int,100,era as int*4+century,yr as int%100);
        }
        if month<=2 { assert(yday<=59); }
        assert(yday<year_length(year as int));
        january_step(year as int);
        if d==29 && month==2 {
            assert(ordinal==365);
            assert(k==3 && quad_day==1460);
            assert(year==march_year+1);
            assert(year as int == 4*(era as int*100+c as int*25+q as int+1));
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(year as int,4,era as int*100+c as int*25+q as int+1,0);
            if q<24 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(year as int,100,era as int*4+c as int,4*q as int+4);
            } else {
                assert(cent_day==36524);
                assert(c==3);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(year as int,400,era as int+1,0);
            }
        }
    }
    Date{year,month,day:d,yday}
}
struct Civil { date:Date, year:i32, hour:i32, min:i32, sec:i32, weekday:i32 }
#[allow(clippy::question_mark, clippy::manual_range_contains)] // Keep checks in the empty invariant mask.
fn decompose(t:i64)->(out:Option<Civil>)
    ensures match out {
        Some(v) => time_representable(t as int) && v.year as int==v.date.year as int-1900 &&
            v.weekday as int==(t as int/86400+4)%7 &&
            v.date.yday as int==t as int/86400-january(v.date.year as int) &&
            0<=v.hour<24 && 0<=v.min<60 && 0<=v.sec<60 &&
            1<=v.date.month<=12 && 1<=v.date.day<=days_in_month(v.date.year as int,v.date.month as int) &&
            0<=v.date.yday<year_length(v.date.year as int) &&
            gregorian_epoch(v.date.year as int,v.date.month as int,v.date.day as int)*86400
              + v.hour as int*3600+v.min as int*60+v.sec as int==t,
        None => !time_representable(t as int),
    },
    opens_invariants none
{
    let ghost first=i32::MIN as int+1900;
    let ghost past=i32::MAX as int+1901;
    proof {
        january_closed(first);
        january_closed(past);
        assert(january(first)==-784352321872int);
        assert(january(past)==784352270737int);
    }
    if !(i32::MIN as i64*31622400 <= t && t <= i32::MAX as i64*31622400) {return None;}
    let (days,rem)=split_day(t);
    let d=date_at(days);
    let (hour,min,sec)=clock_fields(rem);
    proof {
        let y=d.year as int;
        if y<first {
            january_order(y+1,first);
            assert(t<january(first)*86400);
        } else if y>=past {
            january_order(past,y);
            assert(t>=january(past)*86400);
        } else {
            january_order(first,y);
            january_order(y+1,past);
            assert(time_representable(t as int));
        }
        assert(t as int/86400==days);
    }
    let Some(year)=in_tm_year(d.year) else {return None;};
    Some(Civil{date:d,year,hour,min,sec,weekday:weekday(days)})
}

fn encode_fields(year:i32,mon:i32,mday:i32,hour:i32,min:i32,sec:i32)->(r:i64)
    ensures r == gregorian_epoch(year as int+1900+mon as int/12,mon as int%12+1,mday as int)*86400
        + hour as int*3600+min as int*60+sec as int,
    opens_invariants none
{
    let (year_inc,month)=month_parts(mon);
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(mon as int,12,year_inc as int,month as int-1);
    }
    let day=epoch_day(year as i64+1900+year_inc,month,mday as i64);
    normalized_secs(day,hour,min,sec)
}
}

verus! {
// Internal-musl ABI, with a zero disposition outside the reference domain.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __month_to_secs(month: c_int, is_leap: c_int) -> (r: c_int)
    ensures r as int == if 0 <= month < 12 {
        musl_month_seconds(month as int, is_leap != 0)
    } else { 0int },
{
    legacy_month(month, is_leap)
}

/// # Safety
/// A non-null output must point to writable storage for one C int on success.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __year_to_secs(year: i64, is_leap: *mut c_int,
    Tracked(slot): Tracked<&mut Option<PointsTo<i32>>>,
) -> (r: i64)
    requires musl_year_defined(year as int) && is_leap@.addr != 0 ==>
        *old(slot) is Some && old(slot)->0.ptr() == is_leap,
    ensures r == if musl_year_defined(year as int) {
            musl_year_seconds(year as int)
        } else { 0int },
        if musl_year_defined(year as int) && is_leap@.addr != 0 {
            &&& *final(slot) is Some && final(slot)->0.ptr() == is_leap
            &&& final(slot)->0.is_init()
            &&& final(slot)->0.value() == musl_year_leap(year as int)
        } else { *final(slot) == *old(slot) },
{
    proof { year_matches_musl(year as int); }
    match legacy_year(year) {
        None => 0,
        Some((seconds, leap)) => {
            if is_leap.addr() != 0 {
                ptr_mut_write(is_leap, Tracked(slot.tracked_borrow_mut()), leap);
            }
            seconds
        },
    }
}
}

verus! {
uninterp spec fn utc_address() -> *const c_char;

/// The address of the immutable C literal used by the UTC conversion.
#[verifier::external_body]
#[inline(always)]
fn utc_name() -> (p: *const c_char)
    ensures p == utc_address(),
    opens_invariants none
{
    UTC.as_ptr().cast()
}

spec fn utc_fields(x: Tm, t: int) -> bool {
    let y = x.year as int + 1900;
    let m = x.mon as int + 1;
    let d = t/86400;
    &&& 1 <= m <= 12 && 1 <= x.mday <= days_in_month(y,m)
    &&& 0 <= x.hour < 24 && 0 <= x.min < 60 && 0 <= x.sec < 60
    &&& gregorian_epoch(y,m,x.mday as int)*86400 + x.hour as int*3600 + x.min as int*60 + x.sec == t
    &&& x.wday as int == (d+4)%7 && x.yday as int == d-january(y)
    &&& x.isdst == 0 && x.gmtoff == 0 && x.zone == utc_address()
}

#[allow(clippy::question_mark)] // Explicit branch for the checked conversion.
fn tm_at(t: i64) -> (r: Option<Tm>)
    ensures r.is_some() == time_representable(t as int),
        r matches Some(x) ==> utc_fields(x,t as int),
    opens_invariants none
{
    let Some(v) = decompose(t) else { return None; };
    let d = v.date;
    Some(Tm {
        sec: v.sec,
        min: v.min,
        hour: v.hour,
        mday: d.day as i32,
        mon: (d.month - 1) as i32,
        year: v.year,
        wday: v.weekday,
        yday: d.yday as i32,
        isdst: 0,
        gmtoff: 0,
        zone: utc_name(),
    })
}

// The first six members may be initialized independently of the derived fields.
#[allow(dead_code)]
tracked struct Input {
    tracked fields: Cells<i32>,
    tracked rest: Option<PointsToRaw>,
}

spec fn reads_tm(c: Cells<i32>, p: *const Tm) -> bool {
    holds(c, p as *mut i32, 6) && valued(c, 6)
}

spec fn input_seconds(c: Cells<i32>) -> int {
    let y = c.map[5].value() as int;
    let m = c.map[4].value() as int;
    gregorian_epoch(y+1900+m/12, m%12+1, c.map[3].value() as int)*86400
        + c.map[2].value() as int*3600 + c.map[1].value() as int*60 + c.map[0].value()
}

#[inline(always)]
fn field<const I: usize>(p: *const Tm, Tracked(c): Tracked<&Cells<i32>>) -> (r: i32)
    requires I < 6, reads_tm(*c,p),
    ensures r == c.map[I as int].value(),
    opens_invariants none
{
    proof { layouts(); }
    let q = velc_base::heap::at(p as *mut i32,I);
    *ptr_ref(q as *const i32, Tracked(c.map.tracked_borrow(I as int)))
}

/// The seconds since 1970 of any members, also where no tm could hold the
/// normalized year. The derived members are not read.
///
/// # Safety
/// The input lends the six initialized calendar fields of a C tm.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tm_seconds(tm: *const Tm, Tracked(c): Tracked<&Cells<i32>>) -> (r: c_long)
    requires reads_tm(*c,tm),
    ensures r == input_seconds(*c),
    opens_invariants none
{
    let (year, mon, mday, hour, min, sec) = (
        field::<5>(tm, Tracked(c)), field::<4>(tm, Tracked(c)), field::<3>(tm, Tracked(c)),
        field::<2>(tm, Tracked(c)), field::<1>(tm, Tracked(c)), field::<0>(tm, Tracked(c)),
    );
    encode_fields(year, mon, mday, hour, min, sec)
}

spec fn writable_tm(p: *mut Tm, input: Input) -> bool {
    &&& p@.addr % 8 == 0 && p@.addr + 56 <= usize::MAX
    &&& input.fields.map.dom() == vstd::set_lib::set_int_range(0, 6)
    &&& input.rest is Some && input.rest->0.provenance() == p@.provenance
    &&& input.rest->0.is_range(p@.addr+24, 32)
}

/// Combine the original six fields and the writable tail only on the store path.
proof fn output_tm(p: *mut Tm, tracked input: Input) -> (tracked r: PointsTo<Tm>)
    requires reads_tm(input.fields, p as *const Tm), writable_tm(p,input),
    ensures r.ptr() == p,
{
    broadcast use {vstd::raw_ptr::group_raw_ptr_axioms, vstd::set_lib::range_set_properties};
    layouts();
    let tracked prefix = heap::bytes(input.fields.map, p as *mut i32, 6);
    let tracked all = prefix.join(input.rest.tracked_unwrap());
    assert(all.dom() =~= vstd::set_lib::set_int_range(p@.addr as int,p@.addr+56));
    all.into_typed::<Tm>(p@.addr)
}
}

unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
    #[link_name = "__gmtime_r"]
    fn unframed_gmtime_r(t: *const c_long, out: *mut Tm) -> *mut Tm;
}
fn overflow() {
    // Provided by the velc static runtime.
    unsafe {
        *__errno_location() = 75;
    }
}
static mut SAVED_TM: Tm = Tm {
    sec: 0,
    min: 0,
    hour: 0,
    mday: 0,
    mon: 0,
    year: 0,
    wday: 0,
    yday: 0,
    isdst: 0,
    gmtoff: 0,
    zone: core::ptr::null(),
};
static mut SAVED_TEXT: [c_char; 26] = [0; 26];

verus! {
/// # Safety
/// The input points to one readable time_t. A representable time needs a
/// writable, nonoverlapping tm; overflow does not access out.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __gmtime_r(t: *const c_long, out: *mut Tm,
    Tracked(input): Tracked<&PointsTo<i64>>, Tracked(slot): Tracked<&mut Option<PointsTo<Tm>>>,
    Tracked(errno): Tracked<&mut Frame>) -> (r: *mut Tm)
    requires input.ptr() as *const i64 == t, input.is_init(),
        time_representable(input.value() as int) ==> *old(slot) is Some && old(slot)->0.ptr() == out &&
            (t@.addr + 8 <= out@.addr || out@.addr + 56 <= t@.addr),
    ensures if time_representable(input.value() as int) {
        r == out && *final(slot) is Some && final(slot)->0.ptr() == out && final(slot)->0.is_init() &&
            utc_fields(final(slot)->0.value(),input.value() as int) && *final(errno) == *old(errno)
    } else {
        r@.addr == 0 && *final(slot) == *old(slot) && Frame::wrote(*old(errno),*final(errno),75)
    },
    opens_invariants none
{
    let t = *ptr_ref(t, Tracked(input));
    let Some(tm) = tm_at(t) else {
        set_framed(75, Tracked(errno));
        return null_mut();
    };
    ptr_mut_write(out, Tracked(slot.tracked_borrow_mut()), tm);
    out
}
}

/// # Safety
/// The input points to one readable time_t; the static result must not be used concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gmtime(t: *const c_long) -> *mut Tm {
    unsafe { unframed_gmtime_r(t, addr_of_mut!(SAVED_TM)) }
}

verus! {
/// # Safety
/// Only the six calendar fields need initialized values. Success needs writable
/// storage for the entire tm; overflow leaves it unchanged.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn timegm(tm: *mut Tm, Tracked(input): Tracked<&mut Option<Input>>,
    Tracked(out): Tracked<&mut Tracked<Option<PointsTo<Tm>>>>,
    Tracked(errno): Tracked<&mut Frame>) -> (r: c_long)
    requires *old(input) is Some && reads_tm(old(input)->0.fields,tm as *const Tm), old(out)@ is None,
        time_representable(input_seconds(old(input)->0.fields)) ==> writable_tm(tm,old(input)->0),
    ensures if time_representable(input_seconds(old(input)->0.fields)) {
        let slot = final(out)@;
        &&& r == input_seconds(old(input)->0.fields)
        &&& *final(input) is None && slot is Some && slot->0.ptr() == tm && slot->0.is_init()
        &&& utc_fields(slot->0.value(),r as int) && *final(errno) == *old(errno)
    } else {
        r == -1 && *final(input) == *old(input) && final(out)@ == old(out)@ &&
            Frame::wrote(*old(errno),*final(errno),75)
    },
    opens_invariants none
{
    let sec = unsafe { __velc_tm_seconds(tm, Tracked(&input.tracked_borrow().fields)) };
    let Some(next) = tm_at(sec) else {
        set_framed(75, Tracked(errno));
        return -1;
    };
    let tracked value = input.tracked_take();
    let tracked mut slot = output_tm(tm, value);
    ptr_mut_write(tm, Tracked(&mut slot), next);
    let r = sec;
    proof {
        assert(r == sec);
        *out.borrow_mut() = Some(slot);
    }
    r
}
}

struct DisplayTime {
    year: i32,
    mon: i32,
    mday: i32,
    hour: i32,
    min: i32,
    sec: i32,
    wday: i32,
}

const DAYS: [&[u8; 3]; 7] = [b"Sun", b"Mon", b"Tue", b"Wed", b"Thu", b"Fri", b"Sat"];
const MONTHS: [&[u8; 3]; 12] = [
    b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov", b"Dec",
];

fn format_time(tm: &DisplayTime) -> Option<([u8; 26], usize)> {
    let mut b = [0; 26];
    let day = *DAYS.get(weekday_index(tm.wday)?)?;
    let mon = *MONTHS.get(month_index(tm.mon)?)?;
    (b[0], b[1], b[2]) = (day[0], day[1], day[2]);
    b[3] = b' ';
    (b[4], b[5], b[6]) = (mon[0], mon[1], mon[2]);
    let year = 1900 + tm.year as i64;
    // Two digits fit even where the time is not valid. The reference stops the
    // program when the text does not fit.
    if [tm.mday, tm.hour, tm.min, tm.sec]
        .iter()
        .any(|n| !(0..=99).contains(n))
        || !(-999..=9999).contains(&year)
    {
        return None;
    }
    let (d0, d1) = two_digits(tm.mday);
    b[7] = b' ';
    b[8] = if tm.mday < 10 { b' ' } else { d0 };
    b[9] = d1;
    b[10] = b' ';
    (b[11], b[12]) = two_digits(tm.hour);
    b[13] = b':';
    (b[14], b[15]) = two_digits(tm.min);
    b[16] = b':';
    (b[17], b[18]) = two_digits(tm.sec);
    b[19] = b' ';
    let used = write_year(&mut b, year);
    Some((b, used))
}

verus! {
#[inline(always)]
fn publish_time(s: [u8; 26], used: usize, out: &mut [MaybeUninit<c_char>; 26])
    requires used <= 26,
    ensures forall|j: int| 0 <= j < 26 ==> (#[trigger] final(out)[j]).as_option() ==
        if j < used { Some(s[j] as c_char) } else { old(out)[j].as_option() },
{
    let mut i = 0;
    while i < used
        invariant i <= used <= 26,
            forall|j: int| 0 <= j < 26 ==> (#[trigger] out[j]).as_option() ==
                if j < i { Some(s[j] as c_char) } else { old(out)[j].as_option() },
        decreases used - i,
    {
        out[i] = MaybeUninit::new(s[i] as c_char);
        i += 1;
    }
}
}

/// # Safety
/// tm is readable and buffer is writable for 26 nonoverlapping bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __asctime_r(tm: *const Tm, buf: *mut c_char) -> *mut c_char {
    // Indeterminate timezone/DST/day-of-year fields are valid for this API.
    let display = unsafe {
        DisplayTime {
            year: (*tm).year,
            mon: (*tm).mon,
            mday: (*tm).mday,
            hour: (*tm).hour,
            min: (*tm).min,
            sec: (*tm).sec,
            wday: (*tm).wday,
        }
    };
    let Some((s, used)) = format_time(&display) else {
        overflow();
        return null_mut();
    };
    // SAFETY: the caller gives exclusive storage for 26 bytes, not necessarily initialized.
    let out = unsafe { &mut *buf.cast::<[MaybeUninit<c_char>; 26]>() };
    publish_time(s, used, out);
    buf
}

/// # Safety
/// tm is readable; the shared result buffer must not be used concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn asctime(tm: *const Tm) -> *mut c_char {
    unsafe { __asctime_r(tm, addr_of_mut!(SAVED_TEXT).cast()) }
}

core::arch::global_asm!(
    ".hidden __gmtime_r",
    ".weak gmtime_r",
    ".set gmtime_r, __gmtime_r",
    ".hidden __asctime_r",
    ".weak asctime_r",
    ".set asctime_r, __asctime_r",
);

core::arch::global_asm!(".hidden __velc_civil_utc_name", ".hidden __velc_tm_seconds");
#[unsafe(no_mangle)]
extern "C" fn __velc_civil_utc_name() -> *const c_char {
    UTC.as_ptr().cast()
}
