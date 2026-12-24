#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::question_mark)] // Explicit fallible paths are checked by Verus.

use core::ffi::{c_char, c_int, c_long, c_void};
use core::mem::MaybeUninit;
use core::ptr::{addr_of, addr_of_mut, null, null_mut};
use core::sync::atomic::{AtomicBool, Ordering};
use vstd::prelude::*;
mod tzif;

#[repr(C)]
struct Tm {
    sec: c_int,
    min: c_int,
    hour: c_int,
    mday: c_int,
    mon: c_int,
    year: c_int,
    wday: c_int,
    yday: c_int,
    isdst: c_int,
    gmtoff: c_long,
    zone: *const c_char,
}

unsafe extern "C" {
    fn getenv(name: *const c_char) -> *mut c_char;
    fn __getauxval(key: usize) -> usize;
    fn __errno_location() -> *mut c_int;
    fn __gmtime_r(time: *const c_long, out: *mut Tm) -> *mut Tm;
    fn __asctime_r(tm: *const Tm, buf: *mut c_char) -> *mut c_char;
    fn asctime(tm: *const Tm) -> *mut c_char;
    fn timegm(tm: *mut Tm) -> c_long;
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(name: *const c_char, flags: c_int, ...) -> c_int;
    #[link_name = "__mmap"]
    fn mmap(
        at: *mut c_void,
        n: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        off: c_long,
    ) -> *mut c_void;
    #[link_name = "__munmap"]
    fn munmap(at: *mut c_void, n: usize) -> c_int;
    fn fstat(fd: c_int, out: *mut u64) -> c_int;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: c_int) -> c_int;
}

verus! {
#[derive(Clone,Copy)]
struct Rule { kind:u8, first:i64, nth:i64, weekday:i64, seconds:i64 }
#[derive(Clone,Copy)]
struct Tz {
    std:[u8;7], dst:[u8;7], west:i64, dst_west:i64,
    daylight:bool, start:Rule, end:Rule,
}
const ABSENT_RULE:Rule=Rule{kind:0,first:0,nth:0,weekday:0,seconds:0};
const WEST_LIMIT:i64=4294967296;

fn peek(s:&[u8],i:usize)->(b:u8)
    ensures i>=s.len() ==> b==0, i<s.len() ==> b==s@[i as int],
{
    if i<s.len() {s[i]} else {0}
}

spec fn digit_spec(b:u8)->bool { 48 <= b <= 57 }
fn digit(b:u8)->(v:bool)
    ensures v==digit_spec(b),
{ (48..=57).contains(&b) }

/// Longest TZ value or zone file rule text that is read (PATH_MAX+1).
const TEXT: usize = 4097;
/// Values of C type int, and of the legacy globals, which can hold one read
/// as an unsigned word.
spec fn int_ok(n:int)->bool { -2147483648<=n<=2147483647 }
spec fn west_ok(n:int)->bool { -4294967296<=n<=4294967296 }

/// The int that C arithmetic modulo 2^32 gives.
fn low32(n:i64)->(o:i64)
    requires -0x4000_0000_0000_0000<=n<=0x4000_0000_0000_0000,
    ensures int_ok(o as int), (n as int-o as int)%4294967296==0,
        int_ok(n as int) ==> o==n,
{
    let (_,r)=floor_pair(n,4294967296);
    if r>2147483647 {r-4294967296} else {r}
}

proof fn next_digit(f:int,n:int,d:int)
    requires n==f%4294967296,
    ensures (10*n+d)%4294967296==(10*f+d)%4294967296,
{
    let q=f/4294967296;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(f,4294967296);
    assert(10*f+d==(10*n+d)+(10*q)*4294967296) by(nonlinear_arith)
        requires f==4294967296*q+n;
    vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(10*q,10*n+d,4294967296);
}

spec fn fold_digits(s:Seq<u8>,i:int,j:int)->int
    decreases j-i
{
    if j<=i {0} else {10*fold_digits(s,i,j-1)+s[j-1] as int-48}
}
/// All digits at i, modulo 2^32. No digits give zero.
fn number(s:&[u8],i:usize)->(out:(usize,i64))
    requires i<=s.len(), s.len()<=TEXT,
    ensures i<=out.0<=s.len(), 0<=out.1<4294967296,
        out.1==fold_digits(s@,i as int,out.0 as int)%4294967296,
        out.0<s.len() ==> !digit_spec(s@[out.0 as int]),
        forall|k:int| i<=k<out.0 ==> digit_spec(#[trigger] s@[k]),
{
    let mut j=i;
    let mut n=0u64;
    while j<s.len() && digit(s[j])
        invariant i<=j<=s.len(), s.len()<=TEXT, 0<=n<4294967296,
            n==fold_digits(s@,i as int,j as int)%4294967296,
            forall|k:int| i<=k<j ==> digit_spec(#[trigger] s@[k]),
        decreases s.len()-j,
    {
        let d=(s[j]-48) as u64;
        proof {
            reveal(fold_digits);
            next_digit(fold_digits(s@,i as int,j as int),n as int,d as int);
        }
        n=(n*10+d)%4294967296;
        j+=1;
    }
    (j,n as i64)
}

/// The position after one byte that is not checked, or the end.
fn skip(s:&[u8],i:usize)->(j:usize)
    requires i<=s.len(),
    ensures i<=j<=s.len(), i<s.len() ==> j==i+1,
{
    if i<s.len() {i+1} else {i}
}

/// [+-]h[:m[:s]] in seconds. Every part can be missing.
fn off(s:&[u8],i:usize)->(o:(usize,i64))
    requires i<=s.len(),s.len()<=TEXT,
    ensures i<=o.0<=s.len(), int_ok(o.1 as int),
{
    let sign=peek(s,i);
    let start=if sign==45 || sign==43 {skip(s,i)} else {i};
    let (mut end,hour)=number(s,start);
    let mut total=hour*3600;
    if peek(s,end)==58 {
        let (j,m)=number(s,skip(s,end));
        end=j;
        total+=m*60;
        if peek(s,end)==58 {
            let (j,n)=number(s,skip(s,end));
            end=j;
            total+=n;
        }
    }
    (end,low32(if sign==45 {-total} else {total}))
}

spec fn alpha_spec(b:u8)->bool {65<=b<=90 || 97<=b<=122}
fn alpha(b:u8)->(r:bool) ensures r==alpha_spec(b) {
    (65..=90).contains(&b)||(97..=122).contains(&b)
}
spec fn name_spec(b:u8,bracketed:bool)->bool { if bracketed {b!=62} else {alpha_spec(b)} }

/// A name is a run of letters or anything between < and >. It can be empty
/// or unclosed. Six bytes are kept.
fn designation(s:&[u8],i:usize)->(o:(usize,[u8;7]))
    requires i<=s.len(), s.len()<=TEXT,
    ensures ({
        let (j,name)=o;
        let bracket=i<s.len() && s@[i as int]==60;
        let begin=if bracket {i as int+1} else {i as int};
        let end=if bracket && j>begin && s@[j as int-1]==62 {j as int-1} else {j as int};
        &&& i<=j<=s.len() && begin<=end
        &&& name@[6]==0
        &&& forall|k:int| begin<=k<end ==> name_spec(#[trigger] s@[k],bracket)
        &&& end<s.len() ==> !name_spec(s@[end],bracket)
        &&& forall|k:int| 0<=k<6 ==> #[trigger] name@[k] == if begin+k<end {s@[begin+k]} else {0}
      }),
{
    let bracketed=peek(s,i)==60;
    let start=if i<s.len() && bracketed {i+1} else {i};
    let mut end=start;
    let mut arr=[0;7];
    while end<s.len()
        invariant_except_break i<=start<=end<=s.len(),
        invariant i<=start<=end<=s.len(), s.len()<=TEXT,
            bracketed==(i<s.len() && s@[i as int]==60),
            start==if bracketed {i as int+1} else {i as int},
            arr@[6]==0,
            forall|k:int| start<=k<end ==> name_spec(#[trigger] s@[k],bracketed),
            forall|k:int| 0<=k<6 ==> #[trigger] arr@[k]==if start+k<end {s@[start+k]} else {0},
        ensures end<s.len() ==> !name_spec(s@[end as int],bracketed),
        decreases s.len()-end,
    {
        let b=s[end];
        if !(if bracketed {b!=62} else {alpha(b)}) {break;}
        let idx=end-start;
        if idx<6 {arr[idx]=b;}
        end+=1;
    }
    (if bracketed {skip(s,end)} else {end},arr)
}

spec fn rule_ok(r:Rule)->bool {
    int_ok(r.first as int) && int_ok(r.nth as int) && int_ok(r.weekday as int) && int_ok(r.seconds as int)
}
/// Mm.n.d, Jn or n, then an optional /time. Separators are not checked.
fn parse_rule(s:&[u8],i:usize)->(r:(usize,Rule))
    requires i<=s.len(), s.len()<=TEXT,
    ensures i<=r.0<=s.len(), rule_ok(r.1),
{
    let mut r=ABSENT_RULE;
    r.seconds=7200;
    let marker=peek(s,i);
    let mut j;
    if marker==77 {
        r.kind=2;
        let (a,first)=number(s,skip(s,i));
        let (b,nth)=number(s,skip(s,a));
        let (c,weekday)=number(s,skip(s,b));
        r.first=low32(first);r.nth=low32(nth);r.weekday=low32(weekday);
        j=c;
    } else {
        if marker==74 {r.kind=1;}
        let (a,first)=number(s,if marker==74 {skip(s,i)} else {i});
        r.first=low32(first);
        j=a;
    }
    if peek(s,j)==47 {
        let (k,t)=off(s,skip(s,j));
        j=k;r.seconds=t;
    }
    (j,r)
}

spec fn tz_ok(z:Tz)->bool {
    west_ok(z.west as int) && west_ok(z.dst_west as int) &&
    z.std@[6]==0 && z.dst@[6]==0 && rule_ok(z.start) && rule_ok(z.end)
}

/// Read a POSIX rule string as the reference does: nothing is an error, and
/// text that does not fit ends the part it is found in.
fn parse(s:&[u8])->(z:Tz)
    requires s.len()<=TEXT,
    ensures tz_ok(z), z.daylight==(z.dst@[0]!=0),
{
    let (cursor,std)=designation(s,0);
    let (cursor,west)=off(s,cursor);
    let (mut j,dst)=designation(s,cursor);
    let mut z=Tz{std,dst,west,dst_west:west,daylight:dst[0]!=0,start:ABSENT_RULE,end:ABSENT_RULE};
    if z.daylight {
        let b=peek(s,j);
        if digit(b)||b==43||b==45 {
            let (k,w)=off(s,j);
            j=k;z.dst_west=w;
        } else {
            z.dst_west=low32(west-3600);
        }
    }
    if peek(s,j)==44 {
        let (k,first)=parse_rule(s,skip(s,j));
        j=k;z.start=first;
    }
    if peek(s,j)==44 {
        let (_,last)=parse_rule(s,skip(s,j));
        z.end=last;
    }
    z
}

/// Whether TZ is a rule string and not the name of a file.
fn rule_text(s:&[u8])->(r:bool)
    requires s.len()<=TEXT,
{
    if peek(s,0)==58 {return false;}
    let (j,name)=designation(s,0);
    let b=peek(s,j);
    let utc=name[0]==85 && name[1]==84 && name[2]==67 && name[3]==0;
    let gmt=name[0]==71 && name[1]==77 && name[2]==84 && name[3]==0;
    j>0 && (b==43 || b==45 || digit(b) || utc || gmt)
}

fn floor_pair(n:i64,d:i64)->(o:(i64,i64))
    requires i64::MIN<n<i64::MAX,1<=d,
    ensures 0<=o.1<d, o.0==n as int/d as int, o.1==n as int%d as int,
        n as int==d as int*o.0 as int+o.1 as int,
{
    let a=if n<0 {-1-n} else {n};
    let k=d as u64;
    if k==0 {return (0,0);}
    let q=(a as u64/k) as i64;
    let r=(a as u64%k) as i64;
    proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod(a as int,d as int); }
    if n<0 {
        let j=-1-q;
        let m=d-1-r;
        proof {
            assert(n as int==d as int*j as int+m) by(nonlinear_arith)
                requires a as int==d as int*q as int+r, a as int==-1-n as int, j as int==-1-q as int,
                    m as int==d as int-1-r as int;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n as int,d as int,j as int,m as int);
        }
        (j,m)
    }else{(q,r)}
}

spec fn month_first(y:int,m:int)->int {
    let hy=if m<=2 {y-1} else {y};
    let era=hy/400;
    let part=hy%400;
    let mp=if m<=2 {m+9} else {m-3};
    era*146097+part*365+part/4-part/100+(153*mp+2)/5-719468
}
fn month_start(y:i64,m:i64)->(o:i64)
    requires -3_000_000_000<=y<=3_000_000_000,1<=m<=12,
    ensures o==month_first(y as int,m as int),-1_500_000_000_000<=o<=1_500_000_000_000,
{
    let (era,part)=floor_pair(if m<=2 {y-1} else {y},400);
    let mp=if m<=2 {m+9} else {m-3};
    let (ord,_)=floor_pair(153*mp+2,5);
    let (q,_)=floor_pair(part,4);
    let (c,_)=floor_pair(part,100);
    era*146097+part*365+q-c+ord-719468
}

spec fn gregorian_leap(y:int)->bool { y%4==0 && (y%100!=0 || y%400==0) }
fn leap(y:i64)->(o:bool)
    requires -3_000_000_000<=y<=3_000_000_000,
    ensures o==gregorian_leap(y as int),
{
    let (_,q)=floor_pair(y,4);
    let (_,c)=floor_pair(y,100);
    let (_,e)=floor_pair(y,400);
    q==0&&(c!=0||e==0)
}

fn month_length(m:i64,l:bool)->(o:i64)
    requires 1<=m<=12,
    ensures 28<=o<=31,
      o==if m==2 {if l {29i64} else {28i64}} else if m==4||m==6||m==9||m==11 {30i64} else {31i64},
{
    if m==2 {if l {29} else {28}} else if m==4||m==6||m==9||m==11 {30} else {31}
}


// Native reference uses the signed remainder here. Preserve its pre-epoch
// transition rule behavior instead of silently using an ISO week residue.
spec fn weekday_for_rule(day:int)->int {
    let shifted=day+4;
    let positive=shifted%7;
    if shifted<0 && positive!=0 {positive-7} else {positive}
}
fn compat_weekday(day:i64)->(w:i64)
    requires -1_500_000_000_000<=day<=1_500_000_000_000,
    ensures -6<=w<=6,w==weekday_for_rule(day as int),
{
    let d=day+4;
    let (_,rem)=floor_pair(d,7);
    if d<0&&rem!=0 {rem-7} else {rem}
}
spec fn month_day(first:int,w:int,n:int,len:int)->int {
    let ahead=w-first;
    let lead=if ahead<0 {ahead+7} else {ahead};
    let cand=lead+7*(n-1);
    if n==5 && cand>=len {cand-7} else {cand}
}
fn target_month_day(first:i64, w:i64, n:i64, len:i64)->(o:i64)
    requires -6<=first<=6,int_ok(w as int),int_ok(n as int),28<=len<=31,
    ensures -20_000_000_000<=o<=20_000_000_000,
      0<=w<7 && 1<=n<=5 ==> 0<=o<=34,o==month_day(first as int,w as int,n as int,len as int),
      0<=w<7 ==> (first as int+o as int)%7==w,
      0<=first && 0<=w<7 && 1<=n<5 ==> 7*(n as int-1)<=o<7*n as int,
      0<=first && 0<=w<7 && n==5 ==> o<len && o as int+7>=len,
{
    let ahead=w-first;
    let lead=if ahead<0 {ahead+7} else {ahead};
    let candidate=lead+7*(n-1);
    let o=if n==5 && candidate>=len {candidate-7} else {candidate};
    proof{ if 0<=w<7 { vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(first as int+o as int,7,
        ((first as int+o as int-w as int)/7),w as int); } }
    o
}

spec fn days_in(m:int,l:bool)->int {
    if m==2 {if l {29int} else {28int}} else if m==4||m==6||m==9||m==11 {30int} else {31int}
}
// The reference reads outside a table for other months; no result is right.
spec fn rule_month(m:int)->int { if 1<=m<=12 {m} else {1} }
spec fn local_transition(y:int,r:Rule)->int {
    let l=gregorian_leap(y);
    let d=if r.kind==2 {
        let m=rule_month(r.first as int);
        let first=month_first(y,m);
        first+month_day(weekday_for_rule(first),r.weekday as int,r.nth as int,days_in(m,l))
    } else {
        let ordinal=if r.kind==1 && (!l || r.first<60) {r.first as int-1} else {r.first as int};
        month_first(y,1)+ordinal
    };
    d*86400+r.seconds as int
}
fn rule_local(y:i64,r:Rule)->(o:i64)
    requires -3_000_000_000<=y<=3_000_000_000,rule_ok(r),
    ensures o==local_transition(y as int,r),
        -140_000_000_000_000_000<=o<=140_000_000_000_000_000,
{
    let l=leap(y);
    let day=if r.kind==2 {
        let m=if (1..=12).contains(&r.first) {r.first} else {1};
        let first=month_start(y,m);
        let w=compat_weekday(first);
        first+target_month_day(w,r.weekday,r.nth,month_length(m,l))
    }else{
        let n=if r.kind==1 && (!l || r.first<60) {r.first-1} else {r.first};
        month_start(y,1)+n
    };
    day*86400+r.seconds
}

spec fn dst_at(t:int,a:int,b:int)->bool {
    if a<b {a<=t<b} else {t<b||t>=a}
}
fn selected(t:i64,y:i64,z:Tz,local:bool)->(o:(bool,i64))
    requires -3_000_000_000<=y<=3_000_000_000,tz_ok(z),
    ensures o.0 == (z.daylight && dst_at(t as int,local_transition(y as int,z.start)+(if local {0int}else{z.west as int}),
        local_transition(y as int,z.end)+(if local {0int}else{z.dst_west as int}))),
        o.0 ==> z.daylight && o.1==-z.dst_west,
        !o.0 ==> o.1==-z.west,
        west_ok(o.1 as int),
{
    if !z.daylight {return (false,-z.west);}
    let start=rule_local(y,z.start)+if local {0}else{z.west};
    let end=rule_local(y,z.end)+if local {0}else{z.dst_west};
    let d=if start<end {start<=t && t<end} else {t<end||t>=start};
    assert(d==dst_at(t as int,start as int,end as int));
    (d,if d {-z.dst_west} else {-z.west})
}

/// The year that contains a second, found as in the reference from the mean
/// length of a year.
fn year_of(t:i64)->(y:i64)
    requires -70_000_000_000_000_000<=t<=70_000_000_000_000_000,
    ensures -2_500_000_000<=y<=2_500_000_000,
        y>-2_500_000_000 ==> month_first(y as int,1)*86400<=t,
        y<2_500_000_000 ==> t<month_first(y as int+1,1)*86400,
{
    let (q,_)=floor_pair(t,31556952);
    let mut y=1970+q;
    while y>-2_500_000_000 && month_start(y,1)*86400>t
        invariant -2_500_000_000<=y<=2_500_000_000,
        ensures -2_500_000_000<=y<=2_500_000_000,
            y>-2_500_000_000 ==> month_first(y as int,1)*86400<=t,
        decreases y+2_500_000_000,
    { y-=1; }
    while y<2_500_000_000 && month_start(y+1,1)*86400<=t
        invariant -2_500_000_000<=y<=2_500_000_000,
            y>-2_500_000_000 ==> month_first(y as int,1)*86400<=t,
        ensures -2_500_000_000<=y<=2_500_000_000,
            y>-2_500_000_000 ==> month_first(y as int,1)*86400<=t,
            y<2_500_000_000 ==> t<month_first(y as int+1,1)*86400,
        decreases 2_500_000_000-y,
    { y+=1; }
    y
}

spec fn initial_year(t:int)->int {
    if t<0 {1900+70-((-t)/31556952)} else {1900+70+t/31556952}
}
fn transition_year(t:i64,y:i64)->(o:i64)
    requires -70_000_000_000_000_000<=t<=70_000_000_000_000_000,
      -2_500_000_000<=y<=2_500_000_000,
    ensures -3_000_000_000<=o<=3_000_000_000,
        o == if t as int==month_first(y as int,1)*86400 && initial_year(t as int)<y as int
          {y as int-1} else {y as int},
{
    let abs_t=if t<0 {-t} else {t};
    let (q,_)=floor_pair(abs_t,31556952);
    let guess=1970+if t<0 {-q} else {q};
    if t==month_start(y,1)*86400 && guess<y {y-1}else{y}
}

fn legacy_timezone(east:i64)->(west:i64)
    requires int_ok(east as int),
    ensures 0<=west<4294967296,west as int==(-east as int)%4294967296,
{
    if east>0 {4294967296-east}else{-east}
}

fn wall_to_utc(t:i64,isdst:i32,active:bool,east:i64,opposite:i64)->(o:i64)
    requires -71_000_000_000_000_000<=t<=71_000_000_000_000_000,
        west_ok(east as int),west_ok(opposite as int),
    ensures o as int == t as int - (if isdst>=0 && isdst as int != (if active {1int}else{0int})
        {opposite as int} else {east as int}),
{
    if isdst>=0 && isdst != if active {1} else {0} {t-opposite} else {t-east}
}

fn same_tz(a:&[u8],b:&[u8])->(r:bool)
    ensures r==(a@==b@),
{
    if a.len()!=b.len() {return false;}
    let mut i=0;
    while i<a.len()
        invariant i<=a.len(),a.len()==b.len(),
            forall|k:int| 0<=k<i ==> #[trigger] a@[k]==b@[k],
        decreases a.len()-i,
    {
        if a[i]!=b[i] {return false;}
        i+=1;
    }
    proof { assert(a@ =~= b@); }
    true
}

fn add_offset(t:i64,east:i64)->(o:i64)
    requires -70_000_000_000_000_000<=t<=70_000_000_000_000_000,west_ok(east as int),
    ensures o as int==t as int+east,
{ t+east }
}

// tzname and the zone of a tm point at these names or into the mapped file,
// as in the reference, so an old tm follows a later change of TZ.
#[unsafe(no_mangle)]
static mut __tzname: [*const c_char; 2] = [null(); 2];
#[unsafe(no_mangle)]
static mut __timezone: c_long = 0;
#[unsafe(no_mangle)]
static mut __daylight: c_int = 0;
static mut NAMES: [[u8; 7]; 2] = [[0; 7]; 2];
#[unsafe(export_name = "__velc_timezone_lock")]
static LOCK: AtomicBool = AtomicBool::new(false);
static mut SAVED: MaybeUninit<Tm> = MaybeUninit::uninit();

struct Lock;
impl Lock {
    fn take() -> Self {
        while LOCK
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        Self
    }
}
impl Drop for Lock {
    #[inline(always)]
    fn drop(&mut self) {
        LOCK.store(false, Ordering::Release);
    }
}
/// Close the lock for fork (-1), then open it in the parent (0) or child (1).
#[unsafe(no_mangle)]
extern "C" fn __velc_timezone_fork_gate(phase: i32) {
    let lock = if phase < 0 { Lock::take() } else { Lock };
    if phase < 0 {
        core::mem::forget(lock);
    }
}
core::arch::global_asm!(".hidden __velc_timezone_fork_gate");

fn set_errno(e: c_int) {
    unsafe {
        __errno_location().write(e);
    }
}

/// One mapped zone file. The bytes stay valid until TZ changes.
#[derive(Clone, Copy)]
struct ZoneFile {
    bytes: &'static [u8],
    layout: tzif::Layout,
    /// First type without daylight saving time, or the first type.
    standard: usize,
}
/// What the current TZ value means. The rule applies after the last
/// transition of a file, or always.
struct Zone {
    key: [u8; TEXT + 1],
    known: bool,
    file: Option<ZoneFile>,
    rule: Tz,
}
static mut ZONE: Zone = Zone {
    key: [0; TEXT + 1],
    known: false,
    file: None,
    rule: Tz {
        std: [0; 7],
        dst: [0; 7],
        west: 0,
        dst_west: 0,
        daylight: false,
        start: ABSENT_RULE,
        end: ABSENT_RULE,
    },
};

#[derive(Clone, Copy)]
struct Choice {
    dst: bool,
    east: i64,
    name: *const c_char,
}
#[derive(Clone, Copy)]
struct ZoneChoice {
    now: Choice,
    opposite: i64,
}

fn text_of<'a>(p: *const c_char) -> &'a [u8] {
    // SAFETY: getenv gives null or live terminated storage.
    unsafe { core::ffi::CStr::from_ptr(p) }.to_bytes()
}

/// Map a whole file. Failures leave their errno, as in the reference.
fn map_file(path: &[&[u8]]) -> Option<&'static [u8]> {
    const FLAGS: c_int = 0x80000 | 0x800; // O_CLOEXEC | O_NONBLOCK | O_RDONLY
    let mut name = [0u8; TEXT + 32];
    let mut used = 0;
    for part in path {
        let end = used + part.len();
        name.get_mut(used..end)?.copy_from_slice(part);
        used = end;
    }
    if used >= name.len() {
        return None;
    }
    // SAFETY: the terminated name and the local stat buffer are live.
    unsafe {
        let fd = open(name.as_ptr().cast(), FLAGS);
        if fd < 0 {
            return None;
        }
        // struct stat is 144 bytes on x86_64 and 128 on AArch64; st_size is
        // the seventh word on both.
        let mut stat = [0u64; 18];
        let mut found = None;
        if fstat(fd, stat.as_mut_ptr()) == 0 {
            let [_, _, _, _, _, _, size, ..] = stat;
            let size = size as usize;
            let at = mmap(null_mut(), size, 1, 1, fd, 0);
            if at.addr() != usize::MAX {
                found = Some(core::slice::from_raw_parts(at.cast_const().cast(), size));
            }
        }
        close(fd);
        found
    }
}

/// The file that a TZ value names. Only the standard places are searched for
/// a relative name, and only they are read by a privileged process.
fn find_file(name: &[u8]) -> Option<&'static [u8]> {
    match name.first() {
        Some(b'/' | b'.') => {
            if unsafe { __getauxval(23) } != 0 && name != b"/etc/localtime" {
                return None;
            }
            map_file(&[name])
        }
        // `contains` would need the memchr of core, which is not linked.
        #[allow(clippy::manual_contains)]
        _ if name.len() > 255 || name.iter().any(|&b| b == b'.') => None,
        _ => [
            b"/usr/share/zoneinfo/".as_slice(),
            b"/share/zoneinfo/",
            b"/etc/zoneinfo/",
        ]
        .into_iter()
        .find_map(|directory| map_file(&[directory, name])),
    }
}

fn abbreviation(bytes: &'static [u8], l: tzif::Layout, at: usize) -> *const c_char {
    bytes.as_ptr().wrapping_add(l.char0 + at).cast()
}

/// The rule and the two names that a file gives, and its reader state.
fn read_file(bytes: &'static [u8]) -> Option<(ZoneFile, Tz, [*const c_char; 2])> {
    let l = tzif::layout(bytes)?;
    if !tzif::validate_events(bytes, l) {
        return None;
    }
    let mut standard = None;
    let mut summer = None;
    for i in 0..l.kinds {
        let kind = tzif::kind(bytes, l, i)?;
        let place = if kind.dst { &mut summer } else { &mut standard };
        if place.is_none() {
            *place = Some((i, kind));
        }
    }
    let file = ZoneFile {
        bytes,
        layout: l,
        standard: standard.map_or(0, |(i, _)| i),
    };
    if l.width == 8 && bytes.last() == Some(&b'\n') {
        let tail = bytes.get(l.end..bytes.len() - 1)?;
        let start = tail.iter().rposition(|&b| b == b'\n')? + 1;
        let text = tail.get(start..)?;
        let text = text.split(|&b| b == 0).next()?;
        return Some((file, parse(text.get(..text.len().min(TEXT))?), [null(); 2]));
    }
    // Without a rule the reference takes the first type of each kind. It
    // reads the standard offset as an unsigned word; that is kept for files
    // it can read, which excludes version 1 as it is defined now.
    let name = |i: Option<(usize, tzif::TypeInfo)>| i.map(|(_, k)| abbreviation(bytes, l, k.abbr));
    let east = standard.map_or(0, |(_, k)| k.east);
    let west = if l.version == 0 {
        -east
    } else {
        legacy_timezone(east)
    };
    let first = name(standard)
        .or(name(summer))
        .unwrap_or(unsafe { __velc_civil_utc_name() });
    let rule = Tz {
        std: [0; 7],
        dst: [0; 7],
        west,
        dst_west: low32(summer.map_or(west, |(_, k)| -k.east)),
        daylight: summer.is_some(),
        start: ABSENT_RULE,
        end: ABSENT_RULE,
    };
    Some((file, rule, [first, name(summer).unwrap_or(first)]))
}

/// Whether the TZ value is still the one that the zone was made from.
#[inline(always)]
unsafe fn unchanged(zone: &Zone, raw: *const c_char) -> bool {
    if !zone.known || raw.is_null() {
        return false;
    }
    for (i, &old) in zone.key.iter().enumerate() {
        // SAFETY: every byte before this one was equal and not the last.
        let new = unsafe { raw.cast::<u8>().add(i).read() };
        if new != old {
            return false;
        }
        if new == 0 {
            // An empty value means UTC and is never a key.
            return i > 0;
        }
    }
    false
}

/// Follow a change of TZ.
fn current(locked: &Lock) -> &Zone {
    let raw = unsafe { getenv(c"TZ".as_ptr()) };
    // SAFETY: the lock serializes every use of the state.
    let zone = unsafe { &*addr_of!(ZONE) };
    if unsafe { unchanged(zone, raw) } {
        return zone;
    }
    follow(locked, raw)
}

#[inline(never)]
fn follow(_locked: &Lock, raw: *const c_char) -> &Zone {
    let mut text = if raw.is_null() {
        b"/etc/localtime"
    } else {
        text_of(raw)
    };
    if text.is_empty() {
        text = b"UTC";
    }
    // SAFETY: the lock serializes every use of the state and the names.
    unsafe {
        let zone = &mut *addr_of_mut!(ZONE);
        if zone.known
            && zone
                .key
                .get(..text.len())
                .is_some_and(|key| same_tz(key, text))
            && zone.key.get(text.len()) == Some(&0)
        {
            return zone;
        }
        if text.len() > TEXT {
            text = b"UTC";
        }
        if let Some(old) = zone.file.take() {
            munmap(old.bytes.as_ptr().cast_mut().cast(), old.bytes.len());
        }
        zone.key.fill(0);
        if let Some(key) = zone.key.get_mut(..text.len()) {
            key.copy_from_slice(text);
        }
        zone.known = true;
        let mut names = [null(); 2];
        if rule_text(text) {
            zone.rule = parse(text);
        } else {
            let name = text.strip_prefix(b":").unwrap_or(text);
            zone.rule = parse(b"UTC");
            if let Some(bytes) = find_file(name) {
                if let Some((file, rule, labels)) = read_file(bytes) {
                    zone.file = Some(file);
                    zone.rule = rule;
                    names = labels;
                } else {
                    munmap(bytes.as_ptr().cast_mut().cast(), bytes.len());
                }
            }
        }
        if names[0].is_null() {
            addr_of_mut!(NAMES).write([zone.rule.std, zone.rule.dst]);
            let first = addr_of!(NAMES).cast::<[u8; 7]>();
            names = [first.cast(), first.add(1).cast()];
        }
        addr_of_mut!(__tzname).write(names);
        addr_of_mut!(__timezone).write(zone.rule.west);
        addr_of_mut!(__daylight).write(c_int::from(zone.rule.daylight));
        zone
    }
}

/// The reference takes the offsets and names from the public variables here,
/// so a program that stores to them changes the result.
fn from_rule(rule: Tz, t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let (west, daylight, names) = unsafe {
        (
            addr_of!(__timezone).read(),
            addr_of!(__daylight).read(),
            addr_of!(__tzname).read(),
        )
    };
    let rule = Tz {
        west: west.clamp(-WEST_LIMIT, WEST_LIMIT),
        daylight: daylight != 0,
        ..rule
    };
    let (dst, east) = if rule.daylight {
        selected(t, transition_year(t, year_of(t)), rule, local)
    } else {
        (false, -rule.west)
    };
    Ok(ZoneChoice {
        now: Choice {
            dst,
            east,
            name: names[usize::from(dst)],
        },
        opposite: if dst { -rule.west } else { -rule.dst_west },
    })
}

fn from_file(f: &ZoneFile, rule: Tz, t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let (b, l) = (f.bytes, f.layout);
    let choose = |i: usize| {
        if i >= l.kinds {
            return Err(22);
        }
        let kind = tzif::kind(b, l, i).ok_or(22)?;
        Ok(Choice {
            dst: kind.dst,
            east: kind.east,
            name: abbreviation(b, l, kind.abbr),
        })
    };
    let event = |i: usize| {
        if i >= l.events {
            return Err(22);
        }
        choose(tzif::event_kind(b, l, i))
    };
    if l.events == 0 {
        let now = choose(0)?;
        return Ok(ZoneChoice {
            now,
            opposite: now.east,
        });
    }
    let after = if !local {
        tzif::upper_bound(b, l, t)
    } else {
        tzif::historical_wall_band(b, l, t, choose(f.standard)?.east).ok_or(22)?
    };
    let index = after.saturating_sub(1);
    // The rule also applies before the only transition of a file.
    if index + 1 == l.events {
        return from_rule(rule, t, local);
    }
    if after == 0 {
        return Ok(ZoneChoice {
            now: choose(f.standard)?,
            opposite: event(0)?.east,
        });
    }
    let now = event(index)?;
    let mut opposite = now.east;
    let right = event(index + 1)?;
    if right.dst != now.dst {
        opposite = right.east;
    }
    if index > 0 {
        let left = event(index - 1)?;
        if left.dst != now.dst {
            opposite = left.east;
        }
    }
    Ok(ZoneChoice { now, opposite })
}

fn resolve(t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let lock = Lock::take();
    let zone = current(&lock);
    match &zone.file {
        Some(file) => from_file(file, zone.rule, t, local),
        None => from_rule(zone.rule, t, local),
    }
}

#[inline(never)]
extern "C" fn tzset_core() {
    current(&Lock::take());
}

fn convert(t: i64, out: *mut Tm) -> Result<(), c_int> {
    if !(i32::MIN as i64 * 31622400..=i32::MAX as i64 * 31622400).contains(&t) {
        return Err(75);
    }
    let choice = resolve(t, false)?.now;
    let adjusted = add_offset(t, choice.east);
    if unsafe { __gmtime_r(&adjusted, out) }.is_null() {
        return Err(75);
    }
    unsafe {
        (*out).isdst = c_int::from(choice.dst);
        (*out).gmtoff = choice.east;
        (*out).zone = choice.name;
    }
    Ok(())
}

/// # Safety
/// Input points at readable time_t; output at one writable disjoint LP64 tm.
#[unsafe(no_mangle)]
unsafe extern "C" fn __localtime_r(time: *const c_long, out: *mut Tm) -> *mut Tm {
    match convert(unsafe { time.read() }, out) {
        Ok(()) => out,
        Err(e) => {
            set_errno(e);
            null_mut()
        }
    }
}

/// # Safety
/// Input valid writable tm with initialized C clock, calendar and DST fields.
#[unsafe(no_mangle)]
unsafe extern "C" fn mktime(tm: *mut Tm) -> c_long {
    let saved = unsafe { __errno_location().read() };
    let isdst = unsafe { (*tm).isdst };
    let temp = unsafe {
        Tm {
            sec: (*tm).sec,
            min: (*tm).min,
            hour: (*tm).hour,
            mday: (*tm).mday,
            mon: (*tm).mon,
            year: (*tm).year,
            wday: 0,
            yday: 0,
            isdst: 0,
            gmtoff: 0,
            zone: null(),
        }
    };
    let mut temp = temp;
    set_errno(0);
    let naive = unsafe { timegm(&mut temp) };
    if naive == -1 && unsafe { __errno_location().read() } != 0 {
        return -1;
    }
    let rule = match resolve(naive, true) {
        Ok(r) => r,
        Err(e) => {
            set_errno(e);
            return -1;
        }
    };
    let t = wall_to_utc(naive, isdst, rule.now.dst, rule.now.east, rule.opposite);
    match convert(t, &mut temp) {
        Ok(()) => {
            unsafe {
                tm.write(temp);
            }
            set_errno(saved);
            t
        }
        Err(e) => {
            set_errno(e);
            -1
        }
    }
}

/// # Safety
/// Input is readable and use of the shared buffer is serialized.
#[unsafe(no_mangle)]
unsafe extern "C" fn localtime(time: *const c_long) -> *mut Tm {
    unsafe { __localtime_r(time, addr_of_mut!(SAVED).cast()) }
}

/// # Safety
/// Input is readable and output writable for 26 disjoint bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn ctime_r(time: *const c_long, buf: *mut c_char) -> *mut c_char {
    let mut tm = MaybeUninit::<Tm>::uninit();
    let tm = unsafe { __localtime_r(time, tm.as_mut_ptr()) };
    if tm.is_null() {
        return null_mut();
    }
    unsafe { __asctime_r(tm, buf) }
}

/// # Safety
/// Input is readable and use of the shared buffer is serialized.
#[unsafe(no_mangle)]
unsafe extern "C" fn ctime(time: *const c_long) -> *mut c_char {
    let tm = unsafe { localtime(time) };
    if tm.is_null() {
        return null_mut();
    }
    unsafe { asctime(tm) }
}

core::arch::global_asm!(
    ".hidden __velc_timezone_lock",
    ".hidden __localtime_r", ".weak localtime_r", ".set localtime_r,__localtime_r",
    ".weak tzset", ".set tzset,{zt}",
    ".weak tzname", ".set tzname,__tzname",
    ".weak timezone", ".set timezone,__timezone",
    ".weak daylight", ".set daylight,__daylight",
    zt=sym tzset_core,
);

unsafe extern "C" {
    fn __velc_civil_utc_name() -> *const c_char;
}
core::arch::global_asm!(".hidden __velc_current_zone_name");
/// Accept only the abbreviations of the active zone or UTC. Another pointer
/// is never read.
#[unsafe(no_mangle)]
extern "C" fn __velc_current_zone_name(p: *const c_char) -> *const c_char {
    let lock = Lock::take();
    let zone = current(&lock);
    let names = unsafe { addr_of!(__tzname).read() };
    let own = zone.file.is_some_and(|f| {
        p.addr()
            .wrapping_sub(abbreviation(f.bytes, f.layout, 0).addr())
            < f.layout.chars
    });
    if own || names.contains(&p) || p == unsafe { __velc_civil_utc_name() } {
        p
    } else {
        c"".as_ptr()
    }
}
