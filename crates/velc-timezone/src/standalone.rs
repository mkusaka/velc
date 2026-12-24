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
    fn __errno_location() -> *mut c_int;
    fn __gmtime_r(time: *const c_long, out: *mut Tm) -> *mut Tm;
    fn __asctime_r(tm: *const Tm, buf: *mut c_char) -> *mut c_char;
    fn asctime(tm: *const Tm) -> *mut c_char;
    fn timegm(tm: *mut Tm) -> c_long;
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(name: *const c_char, flags: c_int, ...) -> c_int;
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: c_int, buf: *mut c_void, n: usize) -> isize;
    fn fstat(fd: c_int, out: *mut u64) -> c_int;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: c_int) -> c_int;
}

const CAP: usize = 256;

verus! {
#[derive(Clone,Copy)]
struct Rule { kind:u8, first:i64, nth:i64, weekday:i64, seconds:i64 }
#[derive(Clone,Copy)]
struct Tz {
    std:[u8;7], dst:[u8;7], west:i64, dst_west:i64,
    daylight:bool, start:Rule, end:Rule,
}
const ZERO_RULE:Rule=Rule{kind:0,first:0,nth:0,weekday:0,seconds:7200};

fn peek(s:&[u8],i:usize)->(b:u8)
    ensures i>=s.len() ==> b==0, i<s.len() ==> b==s@[i as int],
{
    if i<s.len() {s[i]} else {0}
}

spec fn digit_spec(b:u8)->bool { 48 <= b <= 57 }
fn digit(b:u8)->(v:bool)
    ensures v==digit_spec(b),
{ (48..=57).contains(&b) }

spec fn fold_digits(s:Seq<u8>,i:int,j:int)->int
    decreases j-i
{
    if j<=i {0} else {10*fold_digits(s,i,j-1)+s[j-1] as int-48}
}
fn number(s:&[u8],i:usize,max:i64)->(out:Option<(usize,i64)>)
    requires i<=s.len(), s.len()<=256, 0<=max<=1000,
    ensures match out {
        Some((j,n)) => i < j <= s.len() && 0<=n<=max && n==fold_digits(s@,i as int,j as int)
            && (j<s.len() ==> !digit_spec(s@[j as int]))
            && forall|k:int| i<=k<j ==> digit_spec(#[trigger] s@[k]),
        None => true,
    },
{
    if !digit(peek(s,i)) {return None;}
    let mut j=i;
    let mut n=0i64;
    while j<s.len() && digit(peek(s,j))
        invariant i<=j<=s.len(), s.len()<=256, 0<=n<=max<=1000, n==fold_digits(s@,i as int,j as int),
            forall|k:int| i<=k<j ==> digit_spec(#[trigger] s@[k]),
        decreases s.len()-j,
    {
        let b=s[j];
        let next=n*10+(b-48) as i64;
        if next>max {return None;}
        proof { reveal(fold_digits); }
        n=next;
        j+=1;
    }
    if j<=i {return None;}
    assert(j<=s.len() && 0<=n<=max);
    assert(n==fold_digits(s@,i as int,j as int));
    assert(j<s.len() ==> !digit_spec(s@[j as int]));
    assert(forall|k:int| i<=k<j ==> digit_spec(#[trigger] s@[k]));
    Some((j,n))
}

fn off(s:&[u8],i:usize,hlimit:i64)->(o:Option<(usize,i64)>)
    requires i<=s.len(),s.len()<=256,0<=hlimit<=167,
    ensures match o { Some((j,n))=>i<j<=s.len() && -(hlimit as int*3600+3599)<=n<=(hlimit as int*3600+3599),
      None=>true },
{
    let mut start=i;
    let mut negative=false;
    if i<s.len() && (s[i]==45 || s[i]==43) {
        negative=s[i]==45;
        start+=1;
    }
    let Some((mut end,hour))=number(s,start,hlimit) else {return None;};
    let mut m=0i64;
    let mut sec=0i64;
    if end<s.len() && s[end]==58 {
        let Some((j,n))=number(s,end+1,59) else {return None;};
        end=j;m=n;
        if end<s.len() && s[end]==58 {
            let Some((j,n))=number(s,end+1,59) else {return None;};
            end=j;sec=n;
        }
    }
    let absolute=hour*3600+m*60+sec;
    Some((end,if negative {-absolute} else {absolute}))
}

spec fn alpha_spec(b:u8)->bool {65<=b<=90 || 97<=b<=122}
fn alpha(b:u8)->(r:bool) ensures r==alpha_spec(b) {
    (65..=90).contains(&b)||(97..=122).contains(&b)
}
fn name_byte(b:u8,bracketed:bool)->(r:bool)
    ensures r==(alpha_spec(b) || bracketed&&(digit_spec(b)||b==43||b==45)),
{
    alpha(b)||bracketed&&(digit(b)||b==43||b==45)
}

fn designation(s:&[u8],i:usize)->(o:Option<(usize,[u8;7])>)
    requires i<=s.len(), s.len()<=256,
    ensures match o {Some((j,name))=> ({
        let bracket=i<s.len() && s@[i as int]==60;
        let begin=if bracket {i as int+1} else {i as int};
        let end=if bracket {j as int-1} else {j as int};
        &&& i+3<=j<=s.len() && begin+3<=end
        &&& name@[6]==0 && name@[0]!=0
        &&& bracket ==> s@[end]==62
        &&& forall|k:int| 0<=k<6 ==> #[trigger] name@[k] == if begin+k<end {s@[begin+k]} else {0}
      }), None=>true},
{
    let bracketed=peek(s,i)==60;
    let start=if i<s.len() && bracketed {i+1} else {i};
    let mut end=start;
    let mut arr=[0;7];
    while end<s.len()
        invariant i<=start<=end<=s.len(), s.len()<=256,
            bracketed==(i<s.len() && s@[i as int]==60),
            start==if bracketed {i as int+1} else {i as int},
            arr@[6]==0, end>start ==> arr@[0]!=0,
            forall|k:int| 0<=k<6 ==> #[trigger] arr@[k]==if start+k<end {s@[start+k]} else {0},
        decreases s.len()-end,
    {
        let b=s[end];
        if !name_byte(b,bracketed) {break;}
        let idx=end-start;
        if idx<6 {arr[idx]=b;}
        end+=1;
    }
    if end-start<3 {return None;}
    if bracketed {
        if end>=s.len() || s[end]!=62 {return None;}
        end+=1;
    }
    Some((end,arr))
}

spec fn rule_ok(r:Rule)->bool {
    -604799<=r.seconds<=604799 && (
        (r.kind==0 && 0<=r.first<=365)
        || (r.kind==1 && 1<=r.first<=365)
        || (r.kind==2 && 1<=r.first<=12 && 1<=r.nth<=5 && 0<=r.weekday<=6))
}
fn parse_rule(s:&[u8],i:usize)->(r:Option<(usize,Rule)>)
    requires i<=s.len(), s.len()<=256,
    ensures match r { Some((j,d))=>i<j<=s.len() && rule_ok(d), None=>true },
{
    let mut r=ZERO_RULE;
    let mut start=i;
    let marker=peek(s,i);
    if marker==77 && i<s.len() {r.kind=2;start+=1;}
    else if marker==74 && i<s.len() {r.kind=1;start+=1;}
    let Some((mut j,n))=number(s,start,if r.kind==2 {12} else {365}) else {return None;};
    r.first=n;
    if r.kind==1 && n==0 {return None;}
    if r.kind==2 {
        if n==0 || j>=s.len() || s[j]!=46 {return None;}
        let Some((k,w))=number(s,j+1,5) else {return None;};
        if w==0 || k>=s.len() || s[k]!=46 {return None;}
        let Some((k2,d))=number(s,k+1,6) else {return None;};
        j=k2;r.nth=w;r.weekday=d;
    }
    if j<s.len() && s[j]==47 {
        let Some((k,t))=off(s,j+1,167) else {return None;};
        j=k;r.seconds=t;
    }
    Some((j,r))
}

spec fn tz_ok(z:Tz)->bool {
    -89999<=z.west<=89999 && -93599<=z.dst_west<=93599 &&
    z.std@[6]==0 && z.dst@[6]==0 && z.std@[0]!=0 &&
    rule_ok(z.start) && rule_ok(z.end) && (z.daylight ==> z.dst@[0]!=0)
}

fn parse(s:&[u8])->(r:Option<Tz>)
    requires s.len()<=256,
    ensures match r {Some(z)=>tz_ok(z),None=>true},
{
    if s.is_empty() {
        return Some(Tz{std:[85,84,67,0,0,0,0],dst:[0;7],west:0,dst_west:0,daylight:false,start:ZERO_RULE,end:ZERO_RULE});
    }
    let Some((cursor,std))=designation(s,0) else {return None;};
    let mut z=Tz{std,dst:[0;7],west:0,dst_west:0,daylight:false,start:ZERO_RULE,end:ZERO_RULE};
    if cursor==s.len() && (s==b"UTC" || s==b"GMT") {return Some(z);}
    let Some((cursor,w))=off(s,cursor,24) else {return None;};
    z.west=w;z.dst_west=w;
    if cursor==s.len() {return Some(z);}
    let Some((mut j,dst))=designation(s,cursor) else {return None;};
    z.daylight=true;z.dst=dst;z.dst_west=w-3600;
    if j<s.len() && (digit(s[j])||s[j]==43||s[j]==45) {
        let Some((k,dst_w))=off(s,j,24) else {return None;};
        j=k;z.dst_west=dst_w;
    }
    if j>=s.len() || s[j]!=44 {return None;}
    let Some((k,first))=parse_rule(s,j+1) else {return None;};
    if k>=s.len() || s[k]!=44 {return None;}
    let Some((l,last))=parse_rule(s,k+1) else {return None;};
    if l!=s.len() {return None;}
    z.start=first;z.end=last;
    Some(z)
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
    requires -6<=first<=6,0<=w<7,1<=n<=5,28<=len<=31,
    ensures 0<=o<=34,o==month_day(first as int,w as int,n as int,len as int),
      (first as int+o as int)%7==w,
      0<=first && n<5 ==> 7*(n as int-1)<=o<7*n as int,
      0<=first && n==5 ==> o<len && o as int+7>=len,
{
    let ahead=w-first;
    let lead=if ahead<0 {ahead+7} else {ahead};
    let candidate=lead+7*(n-1);
    let o=if n==5 && candidate>=len {candidate-7} else {candidate};
    proof{ vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(first as int+o as int,7,
        ((first as int+o as int-w as int)/7),w as int); }
    o
}

spec fn days_in(m:int,l:bool)->int {
    if m==2 {if l {29int} else {28int}} else if m==4||m==6||m==9||m==11 {30int} else {31int}
}
spec fn local_transition(y:int,r:Rule)->int {
    let l=gregorian_leap(y);
    let d=if r.kind==2 {
        let first=month_first(y,r.first as int);
        first+month_day(weekday_for_rule(first),r.weekday as int,r.nth as int,days_in(r.first as int,l))
    } else {
        let ordinal=if r.kind==1 && (!l || r.first<60) {r.first as int-1} else {r.first as int};
        month_first(y,1)+ordinal
    };
    d*86400+r.seconds as int
}
fn rule_local(y:i64,r:Rule)->(o:i64)
    requires -3_000_000_000<=y<=3_000_000_000,rule_ok(r),
    ensures o==local_transition(y as int,r),
        -130_000_000_000_000_000<=o<=130_000_000_000_000_000,
{
    let l=leap(y);
    let day=if r.kind==2 {
        let first=month_start(y,r.first);
        let w=compat_weekday(first);
        first+target_month_day(w,r.weekday,r.nth,month_length(r.first,l))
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
        -93599<=o.1<=93599,
{
    if !z.daylight {return (false,-z.west);}
    let start=rule_local(y,z.start)+if local {0}else{z.west};
    let end=rule_local(y,z.end)+if local {0}else{z.dst_west};
    let d=if start<end {start<=t && t<end} else {t<end||t>=start};
    assert(d==dst_at(t as int,start as int,end as int));
    (d,if d {-z.dst_west} else {-z.west})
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
    requires -93599<=east<=93599,
    ensures west as int==(-east as int)%4294967296,
{
    if east>0 {4294967296-east}else{-east}
}

fn wall_to_utc(t:i64,isdst:i32,active:bool,east:i64,opposite:i64)->(o:i64)
    requires -71_000_000_000_000_000<=t<=71_000_000_000_000_000,
        -93599<=east<=93599,-93599<=opposite<=93599,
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
    requires -70_000_000_000_000_000<=t<=70_000_000_000_000_000,-93599<=east<=93599,
    ensures o as int==t as int+east,
{ t+east }
}

// Abbreviation bytes are immutable after interning, so previous tm_zone strings stay valid.
#[unsafe(no_mangle)]
static mut __tzname: [*const c_char; 2] = [null(); 2];
#[unsafe(no_mangle)]
static mut __timezone: c_long = 0;
#[unsafe(no_mangle)]
static mut __daylight: c_int = 0;
const NAME_POOL: usize = 1024;
#[unsafe(export_name = "__velc_timezone_lock")]
static LOCK: AtomicBool = AtomicBool::new(false);
static mut NAMES: [[u8; 7]; NAME_POOL] = [[0; 7]; NAME_POOL];
static mut USED: usize = 0;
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
fn intern_name(name: [u8; 7], _locked: &Lock) -> Option<*const c_char> {
    let base = addr_of_mut!(NAMES).cast::<[u8; 7]>();
    // USED and initialized entries are protected by the guard. Published bytes are immutable.
    let used = unsafe { addr_of!(USED).read() };
    for i in 0..used {
        let at = unsafe { base.add(i) };
        if unsafe { at.read() } == name {
            return Some(at.cast());
        }
    }
    if used >= NAME_POOL {
        return None;
    }
    let at = unsafe { base.add(used) };
    unsafe {
        at.write(name);
        addr_of_mut!(USED).write(used + 1);
    }
    Some(at.cast())
}

fn set_errno(e: c_int) {
    unsafe {
        __errno_location().write(e);
    }
}

#[derive(Clone, Copy)]
struct Active {
    z: Tz,
    std: *const c_char,
    dst: *const c_char,
}
struct Cached {
    input: [u8; CAP],
    len: usize,
    active: Active,
}
static mut CACHE: MaybeUninit<Cached> = MaybeUninit::uninit();
static mut CACHE_PRESENT: bool = false;

fn native_zone() -> Result<Active, c_int> {
    let raw = unsafe { getenv(c"TZ".as_ptr()) };
    // No TZif loader: refuse an absent default or explicit pathname, not fake UTC.
    if raw.is_null() {
        return Err(38);
    }
    let mut buf = [0u8; CAP];
    let mut n = 0;
    let mut slash = false;
    for (i, dst) in buf.iter_mut().enumerate() {
        // getenv's live NUL-terminated storage is a runtime/caller contract.
        let b = unsafe { raw.cast::<u8>().add(i).read() };
        if b == 0 {
            break;
        }
        if i == 0 && (b == b'/' || b == b':' || b == b'.') {
            return Err(38);
        }
        *dst = b;
        slash |= b == b'/';
        n += 1;
    }
    if n == CAP && unsafe { raw.add(n).read() } != 0 {
        return Err(75);
    }
    let Some(bytes) = buf.get(..n) else {
        return Err(75);
    };
    let lock = Lock::take();
    // CACHE_PRESENT is read/written under lock and published only after
    // CACHE is wholly initialized. No reference escapes this guard.
    if unsafe { addr_of!(CACHE_PRESENT).read() } {
        let cache = unsafe { (&*addr_of!(CACHE)).assume_init_ref() };
        if let Some(old) = cache.input.get(..cache.len)
            && same_tz(bytes, old)
        {
            let active = cache.active;
            set_globals(
                Choice {
                    dst: false,
                    east: -active.z.west,
                    name: active.std,
                },
                Choice {
                    dst: true,
                    east: -active.z.dst_west,
                    name: active.dst,
                },
                active.z.daylight,
            );
            return Ok(active);
        }
    }
    let Some(z) = parse(bytes) else {
        return Err(if slash { 38 } else { 22 });
    };
    let Some(std) = intern_name(z.std, &lock) else {
        return Err(75);
    };
    let Some(dst) = intern_name(z.dst, &lock) else {
        return Err(75);
    };
    let active = Active { z, std, dst };
    unsafe {
        addr_of_mut!(__timezone).write(z.west);
        addr_of_mut!(__daylight).write(c_int::from(z.daylight));
        addr_of_mut!(__tzname).write([std, dst]);
        addr_of_mut!(CACHE).write(MaybeUninit::new(Cached {
            input: buf,
            len: n,
            active,
        }));
        addr_of_mut!(CACHE_PRESENT).write(true);
    }
    Ok(active)
}
// The file cache and both staging banks are protected by LOCK. Only the
// inactive bank is written during a reload; errors preserve the active cache.
const PATH_CAP: usize = 512;
static mut BANKS: [[u8; tzif::MAX_BYTES]; 2] = [[0; tzif::MAX_BYTES]; 2];
static mut FILE: MaybeUninit<FileZone> = MaybeUninit::uninit();
static mut FILE_PRESENT: bool = false;

#[derive(Clone, Copy)]
struct Choice {
    dst: bool,
    east: i64,
    name: *const c_char,
}
const EMPTY_CHOICE: Choice = Choice {
    dst: false,
    east: 0,
    name: null(),
};
#[derive(Clone, Copy)]
struct ZoneChoice {
    now: Choice,
    opposite: i64,
}
struct FileZone {
    key: [u8; PATH_CAP],
    bank: usize,
    len: usize,
    layout: tzif::Layout,
    choices: [Choice; 256],
    standard: usize,
    summer: usize,
    footer: Option<Active>,
}

fn set_globals(std: Choice, dst: Choice, daylight: bool) {
    unsafe {
        addr_of_mut!(__timezone).write(-std.east);
        addr_of_mut!(__daylight).write(c_int::from(daylight));
        addr_of_mut!(__tzname).write([std.name, dst.name]);
    }
}

fn fallback_paths(raw: *const c_char) -> Result<([u8; PATH_CAP], usize, bool), c_int> {
    let mut key = [0u8; PATH_CAP];
    if raw.is_null() {
        let p = b"/etc/localtime";
        key[..p.len()].copy_from_slice(p);
        return Ok((key, p.len(), true));
    }
    let raw = if unsafe { raw.read() } == b':' as c_char {
        unsafe { raw.add(1) }
    } else {
        raw
    };
    let mut n = 0usize;
    for (i, at) in key.iter_mut().take(PATH_CAP - 1).enumerate() {
        let c = unsafe { raw.cast::<u8>().add(i).read() };
        if c == 0 {
            break;
        }
        *at = c;
        n += 1;
    }
    if n == 0 || n >= PATH_CAP - 1 {
        return Err(22);
    }
    let absolute = key[0] == b'/';
    if !absolute {
        let mut previous_separator = true;
        let Some(path) = key.get(..n) else {
            return Err(22);
        };
        for &c in path {
            let sep = c == b'/';
            if sep && previous_separator {
                return Err(22);
            }
            if !sep && !(c.is_ascii_alphanumeric() || c == b'_' || c == b'+' || c == b'-') {
                return Err(22);
            }
            previous_separator = sep;
        }
        if previous_separator {
            return Err(22);
        }
    }
    Ok((key, n, absolute))
}

fn open_zone(key: &[u8; PATH_CAP], n: usize, absolute: bool) -> Result<c_int, c_int> {
    const FLAGS: c_int = 0x80000 | 0x800; // O_CLOEXEC | O_NONBLOCK | O_RDONLY
    if absolute {
        let fd = unsafe { open(key.as_ptr().cast(), FLAGS) };
        if fd >= 0 {
            return Ok(fd);
        } else {
            return Err(unsafe { __errno_location().read() });
        }
    }
    let Some(key) = key.get(..n) else {
        return Err(22);
    };
    for prefix in [
        b"/usr/share/zoneinfo/".as_slice(),
        b"/share/zoneinfo/",
        b"/etc/zoneinfo/",
    ] {
        let mut path = [0u8; PATH_CAP];
        let split = prefix.len();
        let end = split + n;
        if end >= PATH_CAP {
            continue;
        }
        let Some(window) = path.get_mut(..split) else {
            continue;
        };
        window.copy_from_slice(prefix);
        let Some(window) = path.get_mut(split..end) else {
            continue;
        };
        window.copy_from_slice(key);
        let fd = unsafe { open(path.as_ptr().cast(), FLAGS) };
        if fd >= 0 {
            return Ok(fd);
        }
    }
    Err(2)
}

#[cfg(target_arch = "x86_64")]
const STAT_MODE: usize = 24;
#[cfg(target_arch = "aarch64")]
const STAT_MODE: usize = 16;
fn read_zone_file(
    key: &[u8; PATH_CAP],
    n: usize,
    absolute: bool,
    base: *mut u8,
) -> Result<usize, c_int> {
    let fd = open_zone(key, n, absolute)?;
    let r = (|| {
        // musl struct stat: at most 144 bytes, mode at +24 on x86_64 and +16
        // on AArch64.
        let mut st = [0u64; 18];
        if unsafe { fstat(fd, st.as_mut_ptr()) } != 0 {
            return Err(unsafe { __errno_location().read() });
        }
        if st[STAT_MODE / 8] as u32 & 0xf000 != 0x8000 {
            return Err(22);
        }
        let mut used = 0;
        while used < tzif::MAX_BYTES {
            let left = tzif::MAX_BYTES - used;
            let got = unsafe { read(fd, base.add(used).cast(), left) };
            if got == 0 {
                return Ok(used);
            }
            if got < 0 {
                let e = unsafe { __errno_location().read() };
                if e == 4 {
                    continue;
                }
                return Err(e);
            }
            if got as usize > left {
                return Err(5);
            }
            used += got as usize;
        }
        let mut extra = 0u8;
        loop {
            let n = unsafe { read(fd, core::ptr::from_mut(&mut extra).cast(), 1) };
            if n == 0 {
                return Ok(used);
            }
            if n < 0 && unsafe { __errno_location().read() } == 4 {
                continue;
            }
            return Err(if n > 0 {
                75
            } else {
                unsafe { __errno_location().read() }
            });
        }
    })();
    unsafe {
        close(fd);
    }
    r
}

fn footer(b: &[u8], l: tzif::Layout, locked: &Lock) -> Result<Option<Active>, c_int> {
    if l.width == 4 {
        return Ok(None);
    }
    let Some(footer) = b.get(l.end..) else {
        return Err(22);
    };
    if footer.len() < 2 || footer.first() != Some(&10) || footer.last() != Some(&10) {
        return Err(22);
    }
    let Some(text) = footer.get(1..footer.len() - 1) else {
        return Err(22);
    };
    if text.is_empty() {
        return Ok(None);
    }
    if text.len() > CAP {
        return Err(75);
    }
    let Some(z) = parse(text) else {
        return Err(38);
    };
    let Some(std) = intern_name(z.std, locked) else {
        return Err(75);
    };
    let Some(dst) = intern_name(z.dst, locked) else {
        return Err(75);
    };
    Ok(Some(Active { z, std, dst }))
}

fn bank_ptr(bank: usize) -> *mut u8 {
    let base = addr_of_mut!(BANKS).cast::<u8>();
    // bank is always 0 or 1, selected from a successfully published entry.
    unsafe { base.add(bank * tzif::MAX_BYTES) }
}

fn file(locked: &Lock) -> Result<&FileZone, c_int> {
    let raw = unsafe { getenv(c"TZ".as_ptr()) };
    let (key, n, absolute) = fallback_paths(raw)?;
    let mut bank = 0;
    if unsafe { addr_of!(FILE_PRESENT).read() } {
        let old = unsafe { (&*addr_of!(FILE)).assume_init_ref() };
        if old.key == key {
            return Ok(old);
        }
        bank = 1 - old.bank;
    }
    let base = bank_ptr(bank);
    let len = read_zone_file(&key, n, absolute, base)?;
    let b = unsafe { core::slice::from_raw_parts(base, len) };
    let Some(l) = tzif::layout(b) else {
        return Err(22);
    };
    if !tzif::validate_events(b, l) {
        return Err(22);
    }
    let mut choices = [EMPTY_CHOICE; 256];
    let mut standard = None;
    let mut summer = None;
    for (i, choice) in choices.iter_mut().enumerate().take(l.kinds) {
        let Some(kind) = tzif::kind(b, l, i) else {
            return Err(22);
        };
        let Some(name) = tzif::abbreviation(b, l, kind.abbr) else {
            return Err(38);
        };
        let Some(name) = intern_name(name, locked) else {
            return Err(75);
        };
        *choice = Choice {
            dst: kind.dst,
            east: kind.east,
            name,
        };
        if kind.dst && summer.is_none() {
            summer = Some(i);
        }
        if !kind.dst && standard.is_none() {
            standard = Some(i);
        }
    }
    let standard = standard.unwrap_or(summer.unwrap_or(0));
    let summer = summer.unwrap_or(standard);
    let footer = footer(b, l, locked)?;
    let state = FileZone {
        key,
        bank,
        len,
        layout: l,
        choices,
        standard,
        summer,
        footer,
    };
    unsafe {
        addr_of_mut!(FILE).write(MaybeUninit::new(state));
        addr_of_mut!(FILE_PRESENT).write(true);
        Ok((&*addr_of!(FILE)).assume_init_ref())
    }
}

fn publish_file(f: &FileZone) {
    if let Some(a) = f.footer {
        set_globals(
            Choice {
                dst: false,
                east: -a.z.west,
                name: a.std,
            },
            Choice {
                dst: true,
                east: -a.z.dst_west,
                name: a.dst,
            },
            a.z.daylight,
        );
    } else {
        let Some(&std) = f.choices.get(f.standard) else {
            return;
        };
        let Some(&dst) = f.choices.get(f.summer) else {
            return;
        };
        set_globals(std, dst, dst.dst);
        // The historical reference computes this legacy global from an
        // unsigned u32 before widening. Preserve it for its accepted version
        // byte and for footerless extended files, not for RFC's NUL v1 case.
        if f.layout.version != 0 {
            unsafe {
                addr_of_mut!(__timezone).write(legacy_timezone(std.east));
            }
        }
    }
}

fn year_for(t: i64) -> Result<i64, c_int> {
    let mut utc = MaybeUninit::<Tm>::uninit();
    if unsafe { __gmtime_r(&t, utc.as_mut_ptr()) }.is_null() {
        return Err(75);
    }
    let year = unsafe { (*utc.as_ptr()).year as i64 } + 1900;
    Ok(transition_year(t, year))
}

fn from_posix(a: Active, t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let (dst, east) = if a.z.daylight {
        selected(t, year_for(t)?, a.z, local)
    } else {
        (false, -a.z.west)
    };
    Ok(ZoneChoice {
        now: Choice {
            dst,
            east,
            name: if dst { a.dst } else { a.std },
        },
        opposite: if dst { -a.z.west } else { -a.z.dst_west },
    })
}

fn file_kind(f: &FileZone, b: &[u8], i: usize) -> Result<Choice, c_int> {
    if i >= f.layout.events {
        return Err(22);
    }
    f.choices
        .get(tzif::event_kind(b, f.layout, i))
        .copied()
        .ok_or(22)
}

fn from_file(f: &FileZone, t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let b = unsafe { core::slice::from_raw_parts(bank_ptr(f.bank), f.len) };
    let l = f.layout;
    let choose = |idx: usize| f.choices.get(idx).copied().ok_or(22);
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
    if after == 0 {
        return Ok(ZoneChoice {
            now: choose(f.standard)?,
            opposite: file_kind(f, b, 0)?.east,
        });
    }
    if after == l.events
        && let Some(p) = f.footer
    {
        return from_posix(p, t, local);
    }
    let idx = after - 1;
    let now = file_kind(f, b, idx)?;
    if idx > 0 {
        let left = file_kind(f, b, idx - 1)?;
        if left.dst != now.dst {
            return Ok(ZoneChoice {
                now,
                opposite: left.east,
            });
        }
    }
    if idx + 1 < l.events {
        let right = file_kind(f, b, idx + 1)?;
        if right.dst != now.dst {
            return Ok(ZoneChoice {
                now,
                opposite: right.east,
            });
        }
    }
    Ok(ZoneChoice {
        now,
        opposite: now.east,
    })
}

fn resolve(t: i64, local: bool) -> Result<ZoneChoice, c_int> {
    let errno = unsafe { __errno_location().read() };
    let out = if let Ok(a) = native_zone() {
        from_posix(a, t, local)
    } else {
        let lock = Lock::take();
        file(&lock).and_then(|f| {
            publish_file(f);
            from_file(f, t, local)
        })
    };
    if out.is_ok() {
        set_errno(errno);
    }
    out
}

#[inline(never)]
extern "C" fn tzset_core() {
    let errno = unsafe { __errno_location().read() };
    if native_zone().is_err() {
        let lock = Lock::take();
        if let Ok(f) = file(&lock) {
            publish_file(f);
        } else {
            set_errno(errno);
            return;
        }
    }
    set_errno(errno);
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
/// Accept only runtime-owned abbreviations of the active timezone or UTC.
/// The returned interned text has static lifetime; an external pointer is never read.
#[unsafe(no_mangle)]
extern "C" fn __velc_current_zone_name(p: *const c_char) -> *const c_char {
    if p.is_null() {
        return c"".as_ptr();
    }
    if p == unsafe { __velc_civil_utc_name() } {
        return p;
    }
    let saved = unsafe { __errno_location().read() };
    let is_native = native_zone().is_ok();
    let lock = Lock::take();
    let mut file_name = false;
    if !is_native {
        let Ok(f) = file(&lock) else {
            set_errno(saved);
            return c"".as_ptr();
        };
        publish_file(f);
        file_name = f.choices.iter().any(|choice| choice.name == p);
    }
    let names = unsafe { addr_of!(__tzname).read() };
    set_errno(saved);
    if file_name || names.contains(&p) {
        p
    } else {
        c"".as_ptr()
    }
}
