#![no_std]
// Verus reasons over explicit branches and indices.
#![allow(
    clippy::byte_char_slices,
    clippy::manual_range_contains,
    clippy::question_mark
)]
// `c_char` is signed on one of the two architectures only.
#![allow(clippy::unnecessary_cast)]
#![deny(unsafe_op_in_unsafe_fn)]
use core::ffi::{CStr, c_char, c_long, c_void};
use core::marker::PhantomData;
use core::ptr::null;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
use caller::{Room, Text, at};
#[path = "../../velc-mb/src/translate.rs"]
mod translate;
use translate::{LC_TIME, translated};

#[repr(C)]
#[derive(Clone, Copy)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    yr: i32,
    wday: i32,
    yday: i32,
    dst: i32,
    off: c_long,
    zone: *const c_char,
}
const _: () = assert!(core::mem::offset_of!(Tm, dst) == 32 && core::mem::offset_of!(Tm, off) == 40);

unsafe extern "C" {
    fn __velc_current_zone_name(p: *const c_char) -> *const c_char;
    fn timegm(tm: *mut Tm) -> c_long;
    fn __errno_location() -> *mut i32;
}
verus! {
fn slot(used:usize,n:usize)->(r:Option<usize>)
    ensures match r {Some(k)=>k==used&&k<n,None=>used>=n},
{ if used<n {Some(used)} else {None} }
fn terminator(used:usize,n:usize)->(r:Option<usize>)
    ensures match r {Some(k)=>k<n&&k==if used<n {used as int} else {n-1},None=>n==0},
{ if n==0 {None} else if used<n {Some(used)} else {Some(n-1)} }
fn next_used(used:usize,n:usize)->(r:(usize,bool))
    requires used<n
    ensures r.0 as int==used as int+1, r.0<=n, r.1==(r.0<n)
{ (used+1,used+1<n) }
fn format_result(used:usize,n:usize,complete:bool)->(r:usize)
    ensures r==if complete&&used<n {used}else{0usize},
        r>0 ==> r<n
{ if complete&&used<n {used}else{0} }
spec fn role(b:int)->int {
    if b==0 {0} else if b==45||b==95||b==48 {1} else if b==43||48<=b<=57 {2}
    else if b==69||b==79 {3} else {4}
}
fn classify(b:u8)->(r:u8) ensures r==role(b as int) {
    if b==0 {0} else if b==45||b==95||b==48 {1}
    else if b==43||(48..=57).contains(&b) {2} else if b==69||b==79 {3} else {4}
}
fn width_digit(b:u8)->(r:bool) ensures r==(48<=b<=57) { (48..=57).contains(&b) }
#[allow(clippy::question_mark)] // keep checked arithmetic branches explicit for Verus
fn width_step(w:usize,d:u8)->(r:Option<usize>)
    requires 48<=d<=57,
    ensures match r {Some(k)=>k as int==w as int*10+d as int-48,
        None=>w as int*10+d as int-48>usize::MAX},
{
    let Some(m)=w.checked_mul(10)else{return None;};
    m.checked_add((d-48) as usize)
}
fn year_pad(width:usize,len:usize,digits:usize,is_century:bool,negative:bool,plus:bool)->(plan:(u8,usize))
    requires width>0,digits<=len,
    ensures plan.0==if negative {45u8} else if plus&&digits as int+(if width>=len {width as int}else{len as int})-len
        >=if is_century {3int}else{5int} {43u8}else{0u8},
      plan.1 as int==(if width>=len {width as int}else{len as int})-(if plan.0!=0 {1int}else{0int}),
{
    let width=if width>=len {width}else{len};
    let sign=if negative {45} else if plus&&digits+(width-len)>=if is_century {3}else{5}{43}else{0};
    (sign,if sign!=0{width-1}else{width})
}

fn digit_step(n:u64)->(out:(u64,u8))
    ensures out.0==n as int/10, out.1 as int==48+(n as int)%10,
        48<=out.1<=57,
{ (n/10,48+(n%10) as u8) }

spec fn week_rule(w:int,d:int,cur:bool,prev:bool)->int {
    let jan=(w+371-d)%7;
    let raw=(d+7-(w+6)%7)/7+(if (w+369-d)%7<=2 {1int}else{0int});
    if raw==0 {if (jan+6)%7==4||((jan+6)%7==5&&prev){53int}else{52int}}
    else if raw>=53 {if jan==4||(jan==3&&cur){53int}else{1int}}
    else {raw}
}
fn iso_week(w:i64,d:i64,cur:bool,prev:bool)->(r:i64)
    requires 0<=w<=6,0<=d<=365,
    ensures 1<=r<=53,r==week_rule(w as int,d as int,cur,prev),
{
    let w=w as u64;
    let d=d as u64;
    let j=(w+371-d)%7;
    let weekday=(w+6)%7;
    let mut k=(d+7-weekday)/7;
    if (w+369-d)%7<=2 {k+=1;}
    if k==0 {
        let dec=(j+6)%7;
        return if dec==4 || (dec==5 && prev) {53} else {52};
    }
    if k>=53 { if j==4 || (j==3 && cur) {53}else{1} } else {k as i64}
}
}

/// Abbreviated and full names, the keys of the locale's translations.
const DAYS: [[&CStr; 2]; 7] = [
    [c"Sun", c"Sunday"],
    [c"Mon", c"Monday"],
    [c"Tue", c"Tuesday"],
    [c"Wed", c"Wednesday"],
    [c"Thu", c"Thursday"],
    [c"Fri", c"Friday"],
    [c"Sat", c"Saturday"],
];
const MONTHS: [[&CStr; 2]; 12] = [
    [c"Jan", c"January"],
    [c"Feb", c"February"],
    [c"Mar", c"March"],
    [c"Apr", c"April"],
    [c"May", c"May"],
    [c"Jun", c"June"],
    [c"Jul", c"July"],
    [c"Aug", c"August"],
    [c"Sep", c"September"],
    [c"Oct", c"October"],
    [c"Nov", c"November"],
    [c"Dec", c"December"],
];
const HALVES: [[&CStr; 2]; 2] = [[c"AM"; 2], [c"PM"; 2]];

/// A name in the locale `loc`, or None for a number that has none.
fn name_of(names: &'static [[&'static CStr; 2]], i: i32, full: bool, loc: Locale) -> Option<Words> {
    let [short, long] = names.get(i as usize)?;
    // SAFETY: the locale is live. The text is a permanent C string.
    Some(unsafe {
        Text::bytes(translated(if full { long } else { short }, LC_TIME, loc.0.cast()).cast())
    })
}

/// `timegm` with a clean errno, which tells a failure from the second before 1970.
fn seconds_of(t: Date<'_>) -> Option<i64> {
    let mut v = Tm {
        sec: t.get(Field::Sec),
        min: t.get(Field::Min),
        hour: t.get(Field::Hour),
        mday: t.get(Field::Mday),
        mon: t.get(Field::Mon),
        yr: t.get(Field::Year),
        wday: 0,
        yday: 0,
        dst: 0,
        off: 0,
        zone: null(),
    };
    // SAFETY: the runtime owns an errno slot for every thread, and `v` is live.
    unsafe {
        let errno = __errno_location();
        let saved = errno.read();
        errno.write(0);
        let tick = timegm(&mut v);
        let fail = tick == -1 && errno.read() != 0;
        errno.write(saved);
        if fail { None } else { Some(tick) }
    }
}

verus! {
/// Whether the first `n` elements have a value.
spec fn known<T>(now:Seq<MemContents<T>>,n:int)->bool {
    forall|i:int|0<=i<n ==> #[trigger] now[i]!=MemContents::<T>::Uninit
}
/// Where the zero is after `used` of `n` elements were stored.
spec fn end_of(used:int,n:int)->int {if used<n {used} else {n-1}}
/// The array holds a string, whose zero is where `end_of` says.
spec fn closed_by<T>(now:Seq<MemContents<T>>,used:int,zero:T)->bool {
    now.len()>0 ==> known(now,end_of(used,now.len() as int))
        && now[end_of(used,now.len() as int)]==MemContents::Init(zero)
}
/// What strftime and wcsftime return: zero, or the length of the string.
spec fn length_of<T>(now:Seq<MemContents<T>>,r:int,zero:T)->bool {
    r!=0 ==> 0<r<now.len() && known(now,r) && now[r]==MemContents::Init(zero)
}

/// The output: the first `u` bytes of the room have a value.
struct Out<'a> {room:Room<'a,u8>,u:usize}
impl<'a> Out<'a> {
    spec fn size(self)->int {self.room.all().len() as int}
    spec fn fine(self)->bool {self.u<=self.size() && known(self.room.all(),self.u as int)}
    /// More was stored behind what was there.
    spec fn after(self,before:Self)->bool {
        self.fine() && self.size()==before.size() && self.u>=before.u
    }

    /// Stores one byte. False if there is no place for another one.
    fn byte(&mut self,b:u8)->(r:bool)
        requires old(self).fine(),
        ensures final(self).after(*old(self)),r==(old(self).u+1<old(self).size()),
            r ==> final(self).u==old(self).u+1
                && final(self).room.all()[old(self).u as int]==MemContents::Init(b),
    {
        let n=self.room.len();
        let Some(k)=slot(self.u,n) else {return false;};
        self.room.set(k,b);
        let (used,rest)=next_used(k,n);
        self.u=used;
        rest
    }
    fn bytes(&mut self,s:&[u8])->(r:bool)
        requires old(self).fine(),
        ensures final(self).after(*old(self)),r ==> final(self).u==old(self).u+s.len(),
    {
        let mut i=0;
        while i<s.len()
            invariant i<=s.len(),self.after(*old(self)),self.u==old(self).u+i,
            decreases s.len()-i
        {
            if !self.byte(*at(s,i)) {return false;}
            i+=1;
        }
        true
    }
    fn text(&mut self,words:Text<'_,u8>)->(r:bool)
        requires old(self).fine(),
        ensures final(self).after(*old(self)),r ==> final(self).u==old(self).u+words.rest().len(),
    {
        let mut s=words;
        loop
            invariant self.after(*old(self)),self.u+s.rest().len()==old(self).u+words.rest().len(),
            decreases s.rest().len()
        {
            let b= *s.peek();
            if b==0 {return true;}
            if !self.byte(b) {return false;}
            s.skip();
        }
    }
    fn repeat(&mut self,b:u8,count:usize)->(r:bool)
        requires old(self).fine(),
        ensures final(self).after(*old(self)),r ==> final(self).u==old(self).u+count,
    {
        let mut i=0;
        while i<count
            invariant i<=count,self.after(*old(self)),self.u==old(self).u+i,
            decreases count-i
        {
            if !self.byte(b) {return false;}
            i+=1;
        }
        true
    }
    /// The zero at the end, over the last byte if there is no more place.
    fn stop(&mut self)
        requires old(self).fine(),
        ensures final(self).u==old(self).u,final(self).size()==old(self).size(),
            closed_by(final(self).room.all(),final(self).u as int,0u8),
    {
        if let Some(k)=terminator(self.u,self.room.len()) {self.room.set(k,0);}
    }
    fn number(&mut self,value:i64,width:usize,pad:u8,force_sign:bool)->(r:bool)
        requires old(self).fine(),
        ensures final(self).after(*old(self)),r ==> final(self).u>old(self).u,
    {
        let mut bytes=[0u8;20];
        let mut m=if value<0 {0u64.wrapping_sub(value as u64)} else {value as u64};
        let mut digits=0usize;
        // 20 digits are enough for every m.
        while digits<20
            invariant digits<=20,
            ensures 0<digits<=20,
            decreases 20-digits
        {
            let (q,b)=digit_step(m);
            bytes[digits]=b;
            m=q;
            digits+=1;
            if m==0 {break;}
        }
        let sign=if value<0 {b'-'} else if force_sign {b'+'} else {0};
        let padding=if pad==b'-' {0} else {
            width.saturating_sub(digits+if sign!=0 {1usize} else {0})
        };
        if pad==b'_' && !self.repeat(b' ',padding) {return false;}
        if sign!=0 && !self.byte(sign) {return false;}
        if pad!=b'_' && !self.repeat(b'0',padding) {return false;}
        let ghost start=self.u;
        let ghost all=digits;
        while digits>0
            invariant digits<=all<=20,self.after(*old(self)),self.u==start+(all-digits),start>=old(self).u,
            decreases digits
        {
            digits-=1;
            if !self.byte(*at(&bytes,digits)) {return false;}
        }
        true
    }
}

/// A text of a locale or a time zone. It lives as long as the process.
type Words=Text<'static,u8>;

/// Null for the locale of the calling thread, or a live locale object.
#[derive(Clone,Copy)]
struct Locale(*const u8);

/// The `int` members of a `struct tm`, in their order.
#[derive(Clone,Copy)]
enum Field {Sec,Min,Hour,Mday,Mon,Year,Wday,Yday,Dst}

/// The `struct tm` of a C caller. Only the members that a conversion uses need
/// to have a value, so there is no reference to it.
#[derive(Clone,Copy)]
struct Date<'a>(*const i32,PhantomData<&'a i32>);

impl<'a> Date<'a> {
    /// The member `f`, which may have any value.
    #[verifier::external_body]
    #[inline(always)]
    fn get(self,f:Field)->i32 {
        // SAFETY: the caller of strftime gives the members that the conversion
        // uses a value; the first nine are an array of int.
        unsafe {self.0.add(f as usize).read()}
    }
    #[verifier::external_body]
    #[inline(always)]
    fn offset(self)->i64 {
        // SAFETY: as for `get`.
        unsafe {(&raw const (*self.0.cast::<Tm>()).off).read()}
    }
    /// The name of the time zone.
    #[verifier::external_body]
    #[inline(always)]
    fn zone(self)->Words {
        // SAFETY: as for `get`. The timezone owner looks for the pointer among
        // its own names and never reads through a foreign one. What it returns is
        // immutable and stays.
        unsafe {Text::bytes(__velc_current_zone_name((*self.0.cast::<Tm>()).zone).cast())}
    }
    /// The seconds since 1970, if they fit.
    #[verifier::external_body]
    #[inline(always)]
    fn seconds(self)->Option<i64> {seconds_of(self)}
}

/// Sets errno to ERANGE.
#[verifier::external_body]
#[inline(always)]
fn too_wide() {
    // SAFETY: the runtime owns an errno slot for every thread.
    unsafe {__errno_location().write(34)}
}

#[verifier::external_body]
#[inline(always)]
fn day(i:i32,full:bool,loc:Locale)->Option<Words> {name_of(&DAYS,i,full,loc)}
#[verifier::external_body]
#[inline(always)]
fn month(i:i32,full:bool,loc:Locale)->Option<Words> {name_of(&MONTHS,i,full,loc)}
#[verifier::external_body]
#[inline(always)]
fn half(afternoon:bool,loc:Locale)->Option<Words> {name_of(&HALVES,afternoon as i32,true,loc)}
/// The locale's own format for %c, %x, %X or %r, if it has one.
#[verifier::external_body]
fn format_of(c:u8,loc:Locale)->Option<Words> {
    let s=match c {
        b'c'=>c"%a %b %e %T %Y",
        b'x'=>c"%m/%d/%y",
        b'X'=>c"%H:%M:%S",
        _=>c"%I:%M:%S %p",
    };
    // SAFETY: the locale is live. The text is a permanent C string.
    unsafe {
        let format=translated(s,LC_TIME,loc.0.cast());
        if core::ptr::eq(format,s.as_ptr()) {None} else {Some(Text::bytes(format.cast()))}
    }
}

fn leap(y:i64)->bool {y%4==0 && (y%100!=0 || y%400==0)}

fn num(o:&mut Out<'_>,v:i64,w:usize,pad:u8)->(r:bool)
    requires old(o).fine(),
    ensures final(o).after(*old(o)),
{o.number(v,w,pad,false)}

/// The text of a day, month or half-day conversion, or None for another
/// conversion or a member out of range.
fn name_text(t:Date<'_>,c:u8,loc:Locale)->(r:Option<Words>)
    ensures r.is_some() ==> c!=0,
{
    match c {
        b'a' | b'A'=>day(t.get(Field::Wday),c==b'A',loc),
        b'b' | b'B' | b'h'=>month(t.get(Field::Mon),c==b'B',loc),
        b'p'=>half(t.get(Field::Hour)>=12,loc),
        _=>None,
    }
}

/// Expands a locale's own format. An untranslated one is expanded in place by
/// the caller; a translation goes through the 100-byte buffer musl uses, so
/// an empty or overlong expansion fails.
#[verifier::exec_allows_no_decreases_clause]
fn format_translation(o:&mut Out<'_>,t:Date<'_>,format:Words,loc:Locale)->(r:bool)
    requires old(o).fine(),
    ensures final(o).after(*old(o)),
{
    let mut buffer=[0u8;100];
    let mut part=Out{room:Room::over(&mut buffer),u:0};
    let n=run(&mut part,format,t,loc);
    if n==0 {return false;}
    let Some(s)=buffer.get(..n) else {return false;};
    o.bytes(s)
}

/// Pairs of a percent sign and a conversion, or of any byte and a byte to copy.
#[verifier::exec_allows_no_decreases_clause]
fn pieces(o:&mut Out<'_>,t:Date<'_>,s:&[u8],loc:Locale)->(r:bool)
    requires old(o).fine(),
    ensures final(o).after(*old(o)),
{
    let mut i=0;
    while i<s.len() && s.len()-i>=2
        invariant i<=s.len(),o.after(*old(o)),
        decreases s.len()-i
    {
        let b= *at(s,i+1);
        let good=if *at(s,i)==b'%' {expansion(o,t,b,0,loc)} else {o.byte(b)};
        if !good {return false;}
        i+=2;
    }
    true
}

/// One of the four formats that a locale may replace.
#[verifier::exec_allows_no_decreases_clause]
fn localized(o:&mut Out<'_>,t:Date<'_>,c:u8,s:&[u8],loc:Locale)->(r:bool)
    requires old(o).fine(),
    ensures final(o).after(*old(o)),
{
    match format_of(c,loc) {
        Some(format)=>format_translation(o,t,format,loc),
        None=>pieces(o,t,s,loc),
    }
}

/// The conversions that count weeks.
fn week(o:&mut Out<'_>,t:Date<'_>,c:u8,pad:u8)->(r:bool)
    requires old(o).fine(),
    ensures final(o).after(*old(o)),
{
    let w=t.get(Field::Wday) as i64;
    let d=t.get(Field::Yday) as i64;
    let y=t.get(Field::Year) as i64+1900;
    if w<0 || w>6 || d<0 || d>365 {return false;}
    if c==b'U' || c==b'W' {
        return num(o,(d+7-if c==b'U' {w} else {(w+6)%7})/7,2,pad);
    }
    let week=iso_week(w,d,leap(y),leap(y-1));
    let iso=if d<3 && week!=1 {y-1} else if d>360 && week==1 {y+1} else {y};
    if c==b'V' {num(o,week,2,pad)} else if c==b'g' {num(o,iso%100,2,pad)} else {num(o,iso,4,pad)}
}

/// Appends one conversion. False if it is unknown, fails or fills the room.
#[verifier::exec_allows_no_decreases_clause]
fn expansion(o:&mut Out<'_>,t:Date<'_>,c:u8,pad:u8,loc:Locale)->(r:bool)
    requires old(o).fine(),
    ensures final(o).after(*old(o)),r ==> c!=0,
{
    match c {
        b'a' | b'A' | b'b' | b'B' | b'h' | b'p'=>match name_text(t,c,loc) {
            Some(s)=>o.text(s),
            None=>o.byte(b'-'),
        },
        b'c'=>localized(o,t,c,&[b'%',b'a',b' ',b' ',b'%',b'b',b' ',b' ',b'%',b'e',b' ',b' ',b'%',b'T',b' ',b' ',b'%',b'Y'],loc),
        b'x'=>localized(o,t,c,&[b'%',b'm',b' ',b'/',b'%',b'd',b' ',b'/',b'%',b'y'],loc),
        b'D'=>pieces(o,t,&[b'%',b'm',b' ',b'/',b'%',b'd',b' ',b'/',b'%',b'y'],loc),
        b'F'=>pieces(o,t,&[b'%',b'Y',b' ',b'-',b'%',b'm',b' ',b'-',b'%',b'd'],loc),
        b'R'=>pieces(o,t,&[b'%',b'H',b' ',b':',b'%',b'M'],loc),
        b'T'=>pieces(o,t,&[b'%',b'H',b' ',b':',b'%',b'M',b' ',b':',b'%',b'S'],loc),
        b'X'=>localized(o,t,c,&[b'%',b'H',b' ',b':',b'%',b'M',b' ',b':',b'%',b'S'],loc),
        b'r'=>localized(o,t,c,&[b'%',b'I',b' ',b':',b'%',b'M',b' ',b':',b'%',b'S',b' ',b' ',b'%',b'p'],loc),
        b'n'=>o.byte(10),
        b't'=>o.byte(9),
        b'%'=>o.byte(b'%'),
        b'Y'=>{
            let y=t.get(Field::Year) as i64+1900;
            o.number(y,4,pad,y>=10000)
        }
        b'y'=>{
            let y=(t.get(Field::Year) as i64+1900)%100;
            num(o,if y<0 {-y} else {y},2,pad)
        }
        b'C'=>num(o,(t.get(Field::Year) as i64+1900)/100,2,pad),
        b'e' | b'd'=>num(o,t.get(Field::Mday) as i64,2,if c==b'e' && pad==0 {b'_'} else {pad}),
        b'H'=>num(o,t.get(Field::Hour) as i64,2,pad),
        b'I'=>{
            let h=t.get(Field::Hour) as i64;
            num(o,if h==0 {12} else if h>12 {h-12} else {h},2,pad)
        }
        b'j'=>num(o,t.get(Field::Yday) as i64+1,3,pad),
        b'm'=>num(o,t.get(Field::Mon) as i64+1,2,pad),
        b'M'=>num(o,t.get(Field::Min) as i64,2,pad),
        b'S'=>num(o,t.get(Field::Sec) as i64,2,pad),
        b'w' | b'u'=>{
            let w=t.get(Field::Wday) as i64;
            num(o,if w==0 && c==b'u' {7} else {w},1,pad)
        }
        b'U' | b'W' | b'V' | b'g' | b'G'=>week(o,t,c,pad),
        b'z'=>{
            if t.get(Field::Dst)<0 {return true;}
            let x=t.offset();
            o.number(x/3600*100+x%3600/60,5,b'0',true)
        }
        b'Z'=>{
            if t.get(Field::Dst)<0 {return true;}
            o.text(t.zone())
        }
        b's'=>{
            let Some(tick)=t.seconds() else {return false;};
            match tick.checked_sub(t.offset()) {
                Some(k)=>num(o,k,1,pad),
                None=>false,
            }
        }
        _=>false,
    }
}

/// %C, %F, %G and %Y with a width.
#[verifier::exec_allows_no_decreases_clause]
fn year_width(o:&mut Out<'_>,t:Date<'_>,c:u8,pad:u8,width:usize,plus:bool,loc:Locale)->(r:bool)
    requires old(o).fine(),width>0,
    ensures final(o).after(*old(o)),r ==> c!=0,
{
    let mut tmp=[0u8;100];
    let mut part=Out{room:Room::over(&mut tmp),u:0};
    if !expansion(&mut part,t,c,pad,loc) {return false;}
    let end=part.u;
    let Some(all)=tmp.get(..end) else {return false;};
    let mut from=0;
    if end>0 && (*at(all,0)==b'+' || *at(all,0)==b'-') {from=1;}
    while from<end && end-from>=2 && *at(all,from)==b'0' && width_digit(*at(all,from+1))
        invariant from<=end==all.len(),
        decreases end-from
    {
        from+=1;
    }
    let Some(content)=all.get(from..) else {return false;};
    let total=content.len();
    let mut count=0;
    while count<total && width_digit(*at(content,count))
        invariant count<=total==content.len(),
        decreases total-count
    {
        count+=1;
    }
    let negative=t.get(Field::Year)< -1900;
    let (sign,width)=year_pad(width,total,count,c==b'C',negative,plus);
    if sign!=0 && !o.byte(sign) {return false;}
    if !o.repeat(b'0',width.saturating_sub(total)) {return false;}
    o.bytes(content)
}

/// What strftime returns: zero, or the length of the string in the room. The
/// room holds a string in both cases, unless it is empty.
#[verifier::exec_allows_no_decreases_clause]
fn run(o:&mut Out<'_>,mut f:Text<'_,u8>,t:Date<'_>,loc:Locale)->(r:usize)
    requires old(o).fine(),old(o).u==0,
    ensures final(o).size()==old(o).size(),length_of(final(o).room.all(),r as int,0u8),
        closed_by(final(o).room.all(),final(o).u as int,0u8),
        r!=0 ==> r==final(o).u,
{
    let n=o.room.len();
    while o.u<n
        invariant o.fine(),o.size()==n==old(o).size(),
        decreases f.rest().len()
    {
        let v= *f.peek();
        if v==0 {
            o.stop();
            return format_result(o.u,n,true);
        }
        f.skip();
        if v!=b'%' {
            if !o.byte(v) {break;}
            continue;
        }
        let mut c= *f.peek();
        let mut pad=0;
        if classify(c)==1 {
            pad=c;
            f.skip();
            c= *f.peek();
        }
        let plus=c==b'+';
        if plus {f.skip();}
        let (w,seen)=field_digits(&mut f);
        c= *f.peek();
        let width=if !(c==b'C' || c==b'F' || c==b'G' || c==b'Y') {0} else if w==0 && seen {1} else {w};
        if classify(c)==3 {
            f.skip();
            c= *f.peek();
        }
        if c==0 {break;}
        let good=if width==0 {expansion(o,t,c,pad,loc)} else {year_width(o,t,c,pad,width,plus,loc)};
        if !good {break;}
        f.skip();
    }
    o.stop();
    0
}

/// The digits of a width, and whether there are any. ERANGE if it is too large.
fn field_digits(f:&mut Text<'_,u8>)->(r:(usize,bool))
    ensures final(f).rest().len()<=old(f).rest().len(),
{
    let mut width=0usize;
    let mut seen=false;
    let mut overflow=false;
    loop
        invariant f.rest().len()<=old(f).rest().len(),
        decreases f.rest().len()
    {
        let c= *f.peek();
        if !width_digit(c) {return (width,seen);}
        seen=true;
        if !overflow {
            if let Some(w)=width_step(width,c) {width=w;} else {
                width=usize::MAX;
                too_wide();
                overflow=true;
            }
        }
        f.skip();
    }
}
}

/// # Safety
/// Valid non-overlapping buffers, a NUL-terminated format, initialized relevant tm fields,
/// and a null pointer for the calling thread's locale or a live locale object.
/// Its LC_TIME catalogue may replace names and formats; there are no eras.
/// A tm_zone pointer is inspected for identity, never dereferenced directly.
#[unsafe(no_mangle)]
unsafe extern "C" fn __strftime_l(
    dst: *mut c_char,
    n: usize,
    format: *const c_char,
    t: *const Tm,
    loc: *mut c_void,
) -> usize {
    // SAFETY: the same contract.
    let (room, format) = unsafe { (Room::new(dst.cast(), n), Text::bytes(format.cast())) };
    run(
        &mut Out { room, u: 0 },
        format,
        Date(t.cast(), PhantomData),
        Locale(loc.cast()),
    )
}

core::arch::global_asm!(
    ".hidden __strftime_l",
    ".weak strftime_l",
    ".set strftime_l,__strftime_l"
);

/// # Safety
/// Same buffer and calendar preconditions as the locale-taking form.
#[unsafe(no_mangle)]
unsafe extern "C" fn strftime(
    dst: *mut c_char,
    n: usize,
    format: *const c_char,
    t: *const Tm,
) -> usize {
    // SAFETY: the same contract; null is the locale of the thread.
    unsafe { __strftime_l(dst, n, format, t, core::ptr::null_mut()) }
}

mod wide;
