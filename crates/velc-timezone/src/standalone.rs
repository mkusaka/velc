#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::question_mark)] // Explicit fallible paths are checked by Verus.

use core::ffi::{c_char, c_int, c_long, c_void};
use core::mem::MaybeUninit;
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicI32, AtomicI64, AtomicPtr, AtomicU8, Ordering::Relaxed};
use velc_base::auxv;
use velc_base::caller;
use velc_base::errno::{errno, set_errno};
use velc_base::files;
use velc_lock::sleeping;
use vstd::prelude::*;
mod tzif;
use caller::{Text, measured};
use files::__velc_open_plain;

verus! {
/// The `struct tm` of the caller, whose members need not have a value.
#[repr(C)]
struct Tm {
    /// Second, minute, hour, day, month, year, day of the week and of the year.
    date: [MaybeUninit<c_int>; 8],
    isdst: MaybeUninit<c_int>,
    gmtoff: MaybeUninit<c_long>,
    zone: MaybeUninit<*const c_char>,
}
}
impl Tm {
    const NEW: Self = Self {
        date: [MaybeUninit::uninit(); 8],
        isdst: MaybeUninit::uninit(),
        gmtoff: MaybeUninit::uninit(),
        zone: MaybeUninit::uninit(),
    };
}
const _: () = assert!(
    core::mem::size_of::<Tm>() == 56
        && core::mem::align_of::<Tm>() == 8
        && core::mem::offset_of!(Tm, isdst) == 32
        && core::mem::offset_of!(Tm, gmtoff) == 40
        && core::mem::offset_of!(Tm, zone) == 48
);

unsafe extern "C" {
    fn getenv(name: *const c_char) -> *mut c_char;
    fn __gmtime_r(time: *const c_long, out: *mut Tm) -> *mut Tm;
    fn __asctime_r(tm: *const Tm, buf: *mut c_char) -> *mut c_char;
    fn asctime(tm: *const Tm) -> *mut c_char;
    fn __velc_tm_seconds(tm: *const Tm) -> c_long;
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
    #[cfg_attr(not(test), link_name = "__fstat")]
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

spec fn wrapped(n:int)->int { if n%4294967296>2147483647 {n%4294967296-4294967296} else {n%4294967296} }
/// The int that C arithmetic modulo 2^32 gives.
fn low32(n:i64)->(o:i64)
    requires -0x4000_0000_0000_0000<=n<=0x4000_0000_0000_0000,
    ensures o==wrapped(n as int), int_ok(o as int), (n as int-o as int)%4294967296==0,
        int_ok(n as int) ==> o==n,
{
    let o=n as i32 as i64;
    proof {
        use vstd::arithmetic::div_mod::{lemma_fundamental_div_mod, lemma_fundamental_div_mod_converse};
        let shifted=n as int+2147483648;
        lemma_fundamental_div_mod(shifted,4294967296);
        let q=(shifted/4294967296) as i64;
        let r=(shifted%4294967296-2147483648) as i64;
        assert(n as int==r as int+q as int*4294967296);
        assert(o==r) by(bit_vector)
            requires o==n as i32 as i64, n==(r+q*4294967296i64) as i64,
                i32::MIN as i64<=r<=i32::MAX as i64;
        if r<0 {
            lemma_fundamental_div_mod_converse(n as int,4294967296,q as int-1,r as int+4294967296);
        } else {
            lemma_fundamental_div_mod_converse(n as int,4294967296,q as int,r as int);
        }
        lemma_fundamental_div_mod_converse(n as int-o as int,4294967296,q as int,0);
    }
    o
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

spec fn designation_at(s:Seq<u8>,i:int,j:int,name:Seq<u8>)->bool {
    let bracket=i<s.len() && s[i]==60;
    let begin=if bracket {i+1} else {i};
    let end=if bracket && j>begin && s[j-1]==62 {j-1} else {j};
    &&& i<=j<=s.len() && begin<=end
    &&& name[6]==0
    &&& forall|k:int| begin<=k<end ==> name_spec(#[trigger] s[k],bracket)
    &&& end<s.len() ==> !name_spec(s[end],bracket)
    &&& bracket && end<s.len() ==> j==end+1
    &&& forall|k:int| 0<=k<6 ==> #[trigger] name[k] == if begin+k<end {s[begin+k]} else {0}
}

/// A name is a run of letters or anything between < and >. It can be empty
/// or unclosed. Six bytes are kept.
fn designation(s:&[u8],i:usize)->(o:(usize,[u8;7]))
    requires i<=s.len(), s.len()<=TEXT,
    ensures designation_at(s@,i as int,o.0 as int,o.1@),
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

spec fn rule_after_name(s:Seq<u8>,j:int,name:Seq<u8>)->bool {
    let b=if j<s.len() {s[j]} else {0u8};
    j>0 && (b==43 || b==45 || digit_spec(b)
        || name.take(4)==seq![85u8,84u8,67u8,0u8]
        || name.take(4)==seq![71u8,77u8,84u8,0u8])
}

/// Whether TZ is a rule string and not the name of a file.
fn rule_text(s:&[u8])->(r:bool)
    requires s.len()<=TEXT,
    ensures
        s.len()>0 && s@[0]==58 ==> !r,
        !(s.len()>0 && s@[0]==58) ==> exists|j:int,name:Seq<u8>|
            #[trigger] designation_at(s@,0,j,name) && name.len()==7
            && r==rule_after_name(s@,j,name),
{
    if peek(s,0)==58 {return false;}
    let (j,name)=designation(s,0);
    let b=peek(s,j);
    let utc=name[0]==85 && name[1]==84 && name[2]==67 && name[3]==0;
    let gmt=name[0]==71 && name[1]==77 && name[2]==84 && name[3]==0;
    proof {
        assert(name@.take(4).len()==4);
        assert(utc==(name@.take(4) =~= seq![85u8,84u8,67u8,0u8]));
        assert(gmt==(name@.take(4) =~= seq![71u8,77u8,84u8,0u8]));
    }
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

spec fn march_base(y:int)->int {
    let era=y/400;
    let part=y%400;
    era*146097+part*365+part/4-part/100
}
spec fn month_first(y:int,m:int)->int {
    let hy=if m<=2 {y-1} else {y};
    let mp=if m<=2 {m+9} else {m-3};
    march_base(hy)+(153*mp+2)/5-719468
}
/// January is the only month computed directly; the others use its offsets.
#[inline(never)]
fn month_start(y:i64)->(o:i64)
    requires -3_000_000_000<=y<=3_000_000_000,
    ensures o==month_first(y as int,1),-1_400_000_000_000<=o<=1_400_000_000_000,
{
    let (era,part)=floor_pair(y-1,400);
    let (q,_)=floor_pair(part,4);
    let (c,_)=floor_pair(part,100);
    era*146097+part*365+q-c-719162
}

spec fn gregorian_leap(y:int)->bool { y%4==0 && (y%100!=0 || y%400==0) }

// The floor divisions count the leap days preceding a March year boundary.
proof fn march_closed(y:int)
    ensures march_base(y)==365*y+y/4-y/100+y/400,
{
    use vstd::arithmetic::div_mod::*;
    let e=y/400;
    let r=y%400;
    lemma_fundamental_div_mod(y,400);
    lemma_fundamental_div_mod(r,4);
    lemma_fundamental_div_mod(r,100);
    lemma_fundamental_div_mod_converse(y,4,100*e+r/4,r%4);
    lemma_fundamental_div_mod_converse(y,100,4*e+r/100,r%100);
}

proof fn leap_day_step(y:int,d:int)
    requires d>0,
    ensures y/d-(y-1)/d == if y%d==0 {1int} else {0int},
{
    use vstd::arithmetic::div_mod::*;
    lemma_fundamental_div_mod(y,d);
    let q=y/d;
    let r=y%d;
    assert(d*q==q*d) by(nonlinear_arith);
    assert(y==d*q+r);
    if r==0 {
        assert(y-1==d*(q-1)+(d-1)) by(nonlinear_arith) requires y==d*q,d>0;
        lemma_fundamental_div_mod_converse(y-1,d,q-1,d-1);
    } else {
        lemma_fundamental_div_mod_converse(y-1,d,q,r-1);
    }
}

const MONTH_PREFIX:[i64;12]=[0,31,59,90,120,151,181,212,243,273,304,334];

proof fn relative_month(y:int,m:int)
    requires 1<=m<=12,
    ensures month_first(y,m)==month_first(y,1)+MONTH_PREFIX@[m-1]
        + if m>2 && gregorian_leap(y) {1int} else {0int},
{
    assert(MONTH_PREFIX@ == seq![0i64,31,59,90,120,151,181,212,243,273,304,334]);
    if m<=2 {
        assert(m==1 || m==2);
    } else {
        march_closed(y);
        march_closed(y-1);
        leap_day_step(y,4);
        leap_day_step(y,100);
        leap_day_step(y,400);
        if y%400==0 {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(y,400);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(y,100,4*(y/400),0);
        }
        if y%100==0 {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(y,100);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(y,4,25*(y/100),0);
        }
        assert(m==3 || m==4 || m==5 || m==6 || m==7 || m==8 || m==9 || m==10 || m==11 || m==12);
    }
}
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
    let ahead=wrapped(w-first);
    let lead=if ahead<0 {ahead+7} else {ahead};
    let cand=wrapped(lead+7*(n-1));
    if n==5 && cand>=len {cand-7} else {cand}
}
fn target_month_day(first:i64, w:i64, n:i64, len:i64)->(o:i64)
    requires -6<=first<=6,int_ok(w as int),int_ok(n as int),28<=len<=31,
    ensures -20_000_000_000<=o<=20_000_000_000,
      0<=w<7 && 1<=n<=5 ==> 0<=o<=34,o==month_day(first as int,w as int,n as int,len as int),
      // Outside of these weeks the day wraps, and with it the day of the week.
      0<=w<7 && -306_783_377<=n<=306_783_377 ==> (first as int+o as int)%7==w,
      0<=first && 0<=w<7 && 1<=n<5 ==> 7*(n as int-1)<=o<7*n as int,
      0<=first && 0<=w<7 && n==5 ==> o<len && o as int+7>=len,
{
    let ahead=low32(w-first);
    let lead=if ahead<0 {ahead+7} else {ahead};
    let candidate=low32(lead+7*(n-1));
    let o=if n==5 && candidate>=len {candidate-7} else {candidate};
    proof {
        if 0<=w<7 && -306_783_377<=n<=306_783_377 {
            assert(ahead==w-first && candidate==lead+7*(n-1));
            let weeks=n as int-1+if lead==ahead {0int} else {1int}-if o==candidate {0int} else {1int};
            assert(first as int+o as int==7*weeks+w as int);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(first as int+o as int,7,weeks,w as int);
        }
    }
    o
}

spec fn days_in(m:int,l:bool)->int {
    if m==2 {if l {29int} else {28int}} else if m==4||m==6||m==9||m==11 {30int} else {31int}
}
// The reference reads outside a table for other months; no result is right.
// It counts the seconds of the days in an int, which wraps.
spec fn rule_month(m:int)->int { if 1<=m<=12 {m} else {1} }
spec fn local_transition(y:int,r:Rule)->int {
    let l=gregorian_leap(y);
    let (first,days)=if r.kind==2 {
        let m=rule_month(r.first as int);
        let first=month_first(y,m);
        (first,month_day(weekday_for_rule(first),r.weekday as int,r.nth as int,days_in(m,l)))
    } else {
        let ordinal=if r.kind==1 && (!l || r.first<60) {r.first as int-1} else {r.first as int};
        (month_first(y,1),ordinal)
    };
    first*86400+wrapped(days*86400)+r.seconds as int
}
fn rule_local(Ghost(y):Ghost<i64>,r:Rule,jan:i64,l:bool)->(o:i64)
    requires -3_000_000_000<=y<=3_000_000_000,rule_ok(r),
        jan==month_first(y as int,1),-1_400_000_000_000<=jan<=1_400_000_000_000,
        l==gregorian_leap(y as int),
    ensures o==local_transition(y as int,r),
        -140_000_000_000_000_000<=o<=140_000_000_000_000_000,
{
    hide(wrapped);
    let (first,days)=if r.kind==2 {
        let m=if (1..=12).contains(&r.first) {r.first} else {1};
        let i=(m-1) as usize;
        let offset=MONTH_PREFIX.as_slice().get(i).copied().unwrap_or(0);
        assert(0<=offset<=334);
        proof { relative_month(y as int,m as int); }
        let first=jan+offset+if l && m>2 {1}else{0};
        let w=compat_weekday(first);
        (first,target_month_day(w,r.weekday,r.nth,month_length(m,l)))
    }else{
        let n=if r.kind==1 && (!l || r.first<60) {r.first-1} else {r.first};
        (jan,n)
    };
    first*86400+low32(days*86400)+r.seconds
}

spec fn dst_at(t:int,a:int,b:int)->bool {
    if a<b {a<=t<b} else {t<b||t>=a}
}
/// The offset of daylight time. The reference negates an int, and the lowest one stays as it is.
fn summer_east(west:i64)->(east:i64)
    requires west_ok(west as int),
    ensures int_ok(east as int), east==wrapped(-west), int_ok(-west) ==> east==-west,
{ low32(-west) }

fn selected(t:i64,y:i64,z:Tz,local:bool)->(o:(bool,i64))
    requires -3_000_000_000<=y<=3_000_000_000,tz_ok(z),
    ensures o.0 == (z.daylight && dst_at(t as int,local_transition(y as int,z.start)+(if local {0int}else{z.west as int}),
        local_transition(y as int,z.end)+(if local {0int}else{z.dst_west as int}))),
        o.0 ==> z.daylight && o.1==wrapped(-z.dst_west),
        !o.0 ==> o.1==-z.west,
        west_ok(o.1 as int),
{
    if !z.daylight {return (false,-z.west);}
    let jan=month_start(y);
    let l=leap(y);
    let start=rule_local(Ghost(y),z.start,jan,l)+if local {0}else{z.west};
    let end=rule_local(Ghost(y),z.end,jan,l)+if local {0}else{z.dst_west};
    let d=if start<end {start<=t && t<end} else {t<end||t>=start};
    assert(d==dst_at(t as int,start as int,end as int));
    (d,if d {summer_east(z.dst_west)} else {-z.west})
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
    while y>-2_500_000_000 && month_start(y)*86400>t
        invariant -2_500_000_000<=y<=2_500_000_000,
        ensures -2_500_000_000<=y<=2_500_000_000,
            y>-2_500_000_000 ==> month_first(y as int,1)*86400<=t,
        decreases y+2_500_000_000,
    { y-=1; }
    while y<2_500_000_000 && month_start(y+1)*86400<=t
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
    if t==month_start(y)*86400 && guess<y {y-1}else{y}
}

/// The year whose rules are used. The reference hands it on as an int that counts from 1900,
/// so the rules of the first year follow on those of the last one.
fn rule_year(y:i64)->(o:i64)
    requires -3_000_000_000<=y<=3_000_000_000,
    ensures int_ok(o as int-1900), (y as int-o as int)%4294967296==0, int_ok(y as int-1900) ==> o==y,
{ low32(y-1900)+1900 }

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
static __tzname: [AtomicPtr<c_char>; 2] = [const { AtomicPtr::new(null_mut()) }; 2];
#[unsafe(no_mangle)]
static __timezone: AtomicI64 = AtomicI64::new(0);
#[unsafe(no_mangle)]
static __daylight: AtomicI32 = AtomicI32::new(0);
static NAMES: [[AtomicU8; 7]; 2] = [const { [const { AtomicU8::new(0) }; 7] }; 2];
#[unsafe(export_name = "__velc_timezone_lock")]
static LOCK: sleeping::Lock = sleeping::Lock::new();
static mut SAVED: Tm = Tm::NEW;

/// The lock of this thread, given back at the end.
struct Lock {
    _held: sleeping::Guard<'static>,
}
impl Lock {
    fn take() -> Self {
        Self {
            _held: LOCK.guard(),
        }
    }
    /// What the lock protects.
    #[inline(always)]
    fn zone(&mut self) -> &mut Zone {
        let zone = &raw mut ZONE;
        // SAFETY: only here, by the owner of the lock, and this borrows it.
        unsafe { &mut *zone }
    }
}
/// The names of the zone, which the program may change.
#[inline(always)]
fn public_names() -> [*const c_char; 2] {
    [
        __tzname[0].load(Relaxed).cast_const(),
        __tzname[1].load(Relaxed).cast_const(),
    ]
}
/// Close the lock for fork (-1), then open it in the parent (0) or child (1).
#[unsafe(no_mangle)]
extern "C" fn __velc_timezone_fork_gate(phase: i32) {
    if phase < 0 {
        LOCK.close();
    } else {
        // SAFETY: fork calls this in pairs.
        unsafe { LOCK.reopen() };
    }
}
core::arch::global_asm!(".hidden __velc_timezone_fork_gate");

/// One mapped zone file. The bytes stay valid until TZ changes.
struct ZoneFile {
    mapping: Mapping,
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
struct ZoneChoice {
    now: Choice,
    opposite: i64,
}

verus! {
/// Assemble a pathname while leaving the next zero untouched.
#[inline(always)]
fn file_name(buf:&mut[u8],prefix:&[u8],path:&[u8])->(fits:bool)
    requires forall|i:int| 0<=i<old(buf).len() ==> #[trigger] old(buf)@[i]==0,
    ensures final(buf).len()==old(buf).len(),
        fits==(prefix.len() as int+path.len()<old(buf).len()),
        fits ==> final(buf)@.take(prefix.len() as int+path.len() as int)==prefix@+path@
            && final(buf)@[prefix.len() as int+path.len() as int]==0,
{
    let start=prefix.len();
    if start>=buf.len() || path.len()>=buf.len()-start {return false;}
    let end=start+path.len();
    let Some(head)=buf.get_mut(..start) else {return false;};
    head.copy_from_slice(prefix);
    let Some(tail)=buf.get_mut(start..end) else {return false;};
    tail.copy_from_slice(path);
    assert(buf@.take(end as int)==prefix@+path@);
    true
}
}

/// Map a whole file. Failures leave their errno, as in the reference.
#[inline(never)]
fn map_file(prefix: &[u8], path: &[u8]) -> Option<Mapping> {
    const FLAGS: c_int = 0x80000 | 0x800; // O_CLOEXEC | O_NONBLOCK | O_RDONLY
    let mut name = [0u8; TEXT + 32];
    if !file_name(&mut name, prefix, path) {
        return None;
    }
    let fd = open_file(&name, FLAGS)?;
    let found = size_of_file(fd).and_then(|size| Mapping::map(fd, size));
    // SAFETY: this function opened the descriptor.
    unsafe { close(fd) };
    found
}
fn open_file(name: &[u8; TEXT + 32], flags: c_int) -> Option<c_int> {
    // SAFETY: `map_file` leaves a zero at the end of the name.
    let fd = unsafe { __velc_open_plain(name.as_ptr().cast(), flags, 0) };
    (fd >= 0).then_some(fd)
}
fn size_of_file(fd: c_int) -> Option<usize> {
    // struct stat is 144 bytes on x86_64 and 128 on AArch64; st_size is the
    // seventh word on both.
    let mut stat = [0u64; 18];
    // SAFETY: the array has room for a struct stat.
    let r = unsafe { fstat(fd, stat.as_mut_ptr()) };
    let [_, _, _, _, _, _, size, ..] = stat;
    (r == 0).then_some(size as usize)
}
mod mapping {
    use super::{c_int, mmap, munmap, null_mut};
    use core::ptr::NonNull;

    /// A live mapping. Slice borrows cannot outlive its owner.
    pub(super) struct Mapping {
        at: NonNull<u8>,
        len: usize,
    }

    impl Mapping {
        pub(super) fn map(fd: c_int, size: usize) -> Option<Self> {
            // SAFETY: a new mapping, at a place that the kernel chooses.
            let at = unsafe { mmap(null_mut(), size, 1, 1, fd, 0) };
            if at.addr() == usize::MAX {
                return None;
            }
            Some(Self {
                at: NonNull::new(at.cast())?,
                len: size,
            })
        }

        pub(super) fn bytes(&self) -> &[u8] {
            // SAFETY: I3 requires the saved extent to be live, initialized and
            // readable when borrowed, even if the file changes between fstat and
            // mmap. Its bytes cannot change during this borrow; unmap needs ownership.
            unsafe { core::slice::from_raw_parts(self.at.as_ptr().cast_const(), self.len) }
        }

        /// Old tm names can still point here, as in the reference.
        pub(super) fn unmap(self) {
            // SAFETY: the whole mapping is owned, and there are no slice borrows.
            unsafe { munmap(self.at.as_ptr().cast(), self.len) };
        }
    }
}
use mapping::Mapping;

/// The file that a TZ value names. Only the standard places are searched for
/// a relative name, and only they are read by a privileged process.
fn find_file(name: &[u8]) -> Option<Mapping> {
    match name.first() {
        Some(b'/' | b'.') => {
            if auxv::value(23) != 0 && name != b"/etc/localtime" {
                return None;
            }
            map_file(b"", name)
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
        .find_map(|directory| map_file(directory, name)),
    }
}

fn abbreviation(bytes: &[u8], l: tzif::Layout, at: usize) -> *const c_char {
    bytes.as_ptr().wrapping_add(l.char0 + at).cast()
}

/// The rule and the two names that a file gives, and its reader state.
fn read_file(bytes: &[u8]) -> Option<(tzif::Layout, usize, Tz, [*const c_char; 2])> {
    if bytes.len() > tzif::MAX_BYTES {
        return None;
    }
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
    let first_standard = standard.map_or(0, |(i, _)| i);
    if l.width == 8 && bytes.last() == Some(&b'\n') {
        let tail = bytes.get(l.end..bytes.len() - 1)?;
        let start = tail.iter().rposition(|&b| b == b'\n')? + 1;
        let text = tail.get(start..)?;
        let text = text.split(|&b| b == 0).next()?;
        return Some((
            l,
            first_standard,
            parse(text.get(..text.len().min(TEXT))?),
            [null(); 2],
        ));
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
        .unwrap_or(__velc_civil_utc_name());
    let rule = Tz {
        std: [0; 7],
        dst: [0; 7],
        west,
        dst_west: low32(summer.map_or(west, |(_, k)| -k.east)),
        daylight: summer.is_some(),
        start: ABSENT_RULE,
        end: ABSENT_RULE,
    };
    Some((
        l,
        first_standard,
        rule,
        [first, name(summer).unwrap_or(first)],
    ))
}

verus! {
spec fn cache_hit(key:Seq<u8>,text:Seq<u8>)->bool {
    0<text.len()<key.len() && key[text.len() as int]==0
    && (forall|k:int| 0<=k<text.len() ==> #[trigger] key[k]==text[k])
}

const UTC_KEY:[u8;3]=[85,84,67]; // UTC

spec fn normalized_tz(text:Seq<u8>)->Seq<u8> {
    if text.len()==0 {UTC_KEY@} else {text}
}

/// Keep an exact cache hit; otherwise return the text whose state will be installed.
#[inline(always)]
fn refresh_text<'a>(key:&[u8],known:bool,raw:&'a[u8])->(r:Option<&'a[u8]>)
    ensures
        r.is_none()==(known && cache_hit(key@,normalized_tz(raw@))),
        r matches Some(text) ==> 0<text.len()<=TEXT
            && text@==if normalized_tz(raw@).len()>TEXT {normalized_tz(seq![])} else {normalized_tz(raw@)},
{
    let text=if raw.is_empty() {&UTC_KEY} else {raw};
    let n=text.len();
    proof {
        assert(text@ =~= normalized_tz(raw@));
        assert(n>0);
        if n<key.len() {
            assert((key@.take(n as int)==text@) <==>
                (forall|k:int| 0<=k<n ==> #[trigger] key@[k]==text@[k])) by {
                if forall|k:int| 0<=k<n ==> #[trigger] key@[k]==text@[k] {
                    assert(key@.take(n as int) =~= text@);
                }
            }
        }
    }
    if known && match key.get(..n) {Some(prefix)=>same_tz(prefix,text),None=>false}
        && matches!(key.get(n),Some(&0))
    {
        return None;
    }
    Some(if n>TEXT {&UTC_KEY} else {text})
}

// Both cache checks stop at the first NUL; the old suffix is unused.
#[inline(always)]
fn write_cache_key(key:&mut[u8],text:&[u8])
    requires 0<text.len()<old(key).len(),
    ensures cache_hit(final(key)@,text@),
{
    let n=text.len();
    if let Some(prefix)=key.get_mut(..n) {
        prefix.copy_from_slice(text);
    }
    assert(key@.take(n as int)==text@);
    if let Some(end)=key.get_mut(n) {
        *end=0;
    }
}

/// Whether the TZ value is still the one that the zone was made from. An empty
/// value means UTC and is never a key.
#[inline(always)]
fn unchanged(key:&[u8],input:Text<'_,u8>)->(same:bool)
    ensures same==cache_hit(key@,input.rest()),
{
    let ghost text=input.rest();
    let mut value=input.again();
    let mut i=0;
    while i<key.len()
        invariant i<=key.len(), i<=text.len(), text==input.rest(), value.rest()==text.skip(i as int),
            forall|k:int| 0<=k<i ==> #[trigger] key@[k]==text[k],
        decreases key.len()-i
    {
        let new=*value.peek();
        let byte=key[i];
        proof {
            assert(value.rest().len()==text.len()-i);
            if i<text.len() {assert(new!=0 && new==text[i as int]);}
            else {assert(i==text.len() && new==0);}
        }
        if new!=byte {
            proof {
                if i<text.len() {
                    assert(key@[i as int]!=text[i as int]);
                    assert(!(forall|k:int| 0<=k<text.len() ==> #[trigger] key@[k]==text[k]));
                } else {
                    assert(key@[text.len() as int]!=0);
                }
            }
            return false;
        }
        proof {
            if new==0 {
                assert(i==text.len() && key@[text.len() as int]==0);
                assert forall|k:int| 0<=k<text.len() implies #[trigger] key@[k]==text[k] by {};
                assert(cache_hit(key@,text)==(i>0));
            }
        }
        if new==0 {return i>0;}
        value.skip();
        proof { assert(value.rest() =~= text.skip(i as int+1)); }
        i+=1;
    }
    false
}
}

/// Follow a change of TZ.
fn current(locked: &mut Lock) -> &Zone {
    // SAFETY: the name is a string.
    let raw = unsafe { getenv(c"TZ".as_ptr()) }.cast_const();
    let zone = locked.zone();
    // SAFETY: the environment has strings, which stay during the call.
    if !zone.known || raw.is_null() || !unchanged(&zone.key, unsafe { Text::bytes(raw.cast()) }) {
        follow(zone, raw);
    }
    zone
}

#[inline(never)]
fn follow(zone: &mut Zone, raw: *const c_char) {
    let observed = if raw.is_null() {
        b"/etc/localtime"
    } else {
        // SAFETY: as in `current`.
        unsafe { measured(raw.cast()) }
    };
    let Some(text) = refresh_text(&zone.key, zone.known, observed) else {
        return;
    };
    if let Some(old) = zone.file.take() {
        old.mapping.unmap();
    }
    write_cache_key(&mut zone.key, text);
    zone.known = true;
    let mut names = [null(); 2];
    if rule_text(text) {
        zone.rule = parse(text);
    } else {
        let name = text.strip_prefix(b":").unwrap_or(text);
        zone.rule = parse(b"UTC");
        if let Some(mapping) = find_file(name) {
            if let Some((layout, standard, rule, labels)) = read_file(mapping.bytes()) {
                zone.file = Some(ZoneFile {
                    mapping,
                    layout,
                    standard,
                });
                zone.rule = rule;
                names = labels;
            } else {
                mapping.unmap();
            }
        }
    }
    if names[0].is_null() {
        for (to, from) in NAMES.iter().zip([&zone.rule.std, &zone.rule.dst]) {
            for (to, from) in to.iter().zip(from) {
                to.store(*from, Relaxed);
            }
        }
        names = NAMES.each_ref().map(|name| name.as_ptr().cast());
    }
    for (to, name) in __tzname.iter().zip(names) {
        to.store(name.cast_mut(), Relaxed);
    }
    __timezone.store(zone.rule.west, Relaxed);
    __daylight.store(c_int::from(zone.rule.daylight), Relaxed);
}

/// The reference takes the offsets and names from the public variables here,
/// so a program that stores to them changes the result.
fn from_rule(rule: &Tz, t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let daylight = __daylight.load(Relaxed);
    let names = public_names();
    let west = __timezone.load(Relaxed);
    let west = west.clamp(-WEST_LIMIT, WEST_LIMIT);
    let (dst, east) = if daylight != 0 {
        let rule = Tz {
            west,
            daylight: true,
            ..*rule
        };
        selected(t, rule_year(transition_year(t, year_of(t))), rule, local)
    } else {
        (false, -west)
    };
    Ok(ZoneChoice {
        now: Choice {
            dst,
            east,
            name: names[usize::from(dst)],
        },
        opposite: if dst {
            -west
        } else {
            summer_east(rule.dst_west)
        },
    })
}

fn from_file(f: &ZoneFile, rule: &Tz, t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let (b, l) = (f.mapping.bytes(), f.layout);
    let Some((ty, opposite)) = tzif::file_type(b, l, f.standard, t, local).map_err(|_| 22)? else {
        return from_rule(rule, t, local);
    };
    Ok(ZoneChoice {
        now: Choice {
            dst: ty.dst,
            east: ty.east,
            name: abbreviation(b, l, ty.abbr),
        },
        opposite,
    })
}

fn resolve(t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let mut lock = Lock::take();
    let zone = current(&mut lock);
    match &zone.file {
        Some(file) => from_file(file, &zone.rule, t, local),
        None => from_rule(&zone.rule, t, local),
    }
}

#[inline(never)]
extern "C" fn tzset_core() {
    current(&mut Lock::take());
}

verus! {
#[derive(Clone, Copy)]
struct Choice {
    dst: bool,
    east: i64,
    name: *const c_char,
}
/// Stores the zone. As in musl this happens also when the date does not fit into the
/// structure, which then keeps the old one; `dated` says that a date was stored.
fn answer(out:&mut Tm,dated:bool,now:Choice)->(r:Result<(),c_int>)
    ensures
        final(out).date==old(out).date,
        final(out).isdst.as_option()==Some(if now.dst {1 as c_int} else {0}),
        final(out).gmtoff.as_option()==Some(now.east),
        final(out).zone.as_option()==Some(now.name),
        r==(if dated {Ok::<(),c_int>(())} else {Err(75)}),
{
    out.isdst=MaybeUninit::new(if now.dst {1} else {0});
    out.gmtoff=MaybeUninit::new(now.east);
    out.zone=MaybeUninit::new(now.name);
    if dated {Ok(())} else {Err(75)}
}
}

fn convert(t: i64, out: &mut Tm) -> Result<(), c_int> {
    if !(i32::MIN as i64 * 31622400..=i32::MAX as i64 * 31622400).contains(&t) {
        return Err(75);
    }
    let choice = resolve(t, false)?.now;
    let adjusted = add_offset(t, choice.east);
    // SAFETY: references to a number and a struct tm.
    let dated = !unsafe { __gmtime_r(&adjusted, out) }.is_null();
    answer(out, dated, choice)
}

/// # Safety
/// Input points at readable time_t; output at one writable disjoint LP64 tm.
#[unsafe(no_mangle)]
unsafe extern "C" fn __localtime_r(time: *const c_long, out: *mut Tm) -> *mut Tm {
    // SAFETY: the contract.
    match convert(unsafe { time.read() }, unsafe { &mut *out }) {
        Ok(()) => out,
        Err(e) => {
            set_errno(e);
            null_mut()
        }
    }
}

verus! {
/// Commit the caller's date only after conversion and choose the errno to write.
#[inline(always)]
fn commit_time(tm:&mut Tm,temp:Tm,t:i64,saved:c_int,status:Result<(),c_int>)->(r:(i64,c_int))
    ensures match status {
        Ok(()) => *final(tm)==temp && r==(t,saved),
        Err(e) => *final(tm)==*old(tm) && r==(-1i64,e),
    },
{
    match status {
        Ok(()) => {
            *tm=temp;
            (t,saved)
        },
        Err(e)=>(-1,e),
    }
}
}

/// # Safety
/// Input valid writable tm with initialized C clock, calendar and DST fields.
#[unsafe(no_mangle)]
unsafe extern "C" fn mktime(tm: *mut Tm) -> c_long {
    let saved = errno();
    // SAFETY: the contract.
    let tm = unsafe { &mut *tm };
    // SAFETY: the contract.
    let (isdst, naive) = unsafe { (tm.isdst.assume_init_read(), __velc_tm_seconds(tm)) };
    // No offset brings such a time back into the years of struct tm.
    if naive.unsigned_abs() > 70_000_000_000_000_000 {
        set_errno(75);
        return -1;
    }
    let mut temp = Tm::NEW;
    let rule = match resolve(naive, true) {
        Ok(r) => r,
        Err(e) => {
            set_errno(e);
            return -1;
        }
    };
    let t = wall_to_utc(naive, isdst, rule.now.dst, rule.now.east, rule.opposite);
    let status = convert(t, &mut temp);
    let (seconds, error) = commit_time(tm, temp, t, saved, status);
    set_errno(error);
    seconds
}

/// # Safety
/// Input is readable and use of the shared buffer is serialized.
#[unsafe(no_mangle)]
unsafe extern "C" fn localtime(time: *const c_long) -> *mut Tm {
    // SAFETY: the contract.
    unsafe { __localtime_r(time, &raw mut SAVED) }
}

/// # Safety
/// Input is readable and output writable for 26 disjoint bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn ctime_r(time: *const c_long, buf: *mut c_char) -> *mut c_char {
    let mut tm = Tm::NEW;
    // SAFETY: the contract.
    let tm = unsafe { __localtime_r(time, &mut tm) };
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
    safe fn __velc_civil_utc_name() -> *const c_char;
}
core::arch::global_asm!(".hidden __velc_current_zone_name");
/// Accept only the abbreviations of the active zone or UTC. Another pointer
/// is never read.
#[unsafe(no_mangle)]
extern "C" fn __velc_current_zone_name(p: *const c_char) -> *const c_char {
    let mut lock = Lock::take();
    let zone = current(&mut lock);
    let names = public_names();
    let own = zone.file.as_ref().is_some_and(|f| {
        p.addr()
            .wrapping_sub(abbreviation(f.mapping.bytes(), f.layout, 0).addr())
            < f.layout.chars
    });
    if own || names.contains(&p) || p == __velc_civil_utc_name() {
        p
    } else {
        c"".as_ptr()
    }
}
