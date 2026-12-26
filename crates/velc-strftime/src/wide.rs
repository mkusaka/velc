//! Wide calendar formatting uses the same LC_TIME data as strftime.
use super::{
    Date, Field, Locale, Out, Tm,
    caller::{Room, Text, at, at_mut, ended},
    expansion, name_text, slot, terminator,
};
#[cfg(verus_keep_ghost)]
use super::{closed_by, known, length_of};
use core::ffi::{c_char, c_void};
use core::marker::PhantomData;
use core::ptr::null_mut;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
unsafe extern "C" {
    fn wcstoul(s: *const i32, end: *mut *mut i32, base: i32) -> usize;
    fn mbstowcs(dst: *mut i32, s: *const c_char, n: usize) -> usize;
}
core::arch::global_asm!(".weak wcsftime_l", ".set wcsftime_l,__wcsftime_l");
verus! {
fn field_width(c:i32, width:usize, consumed:bool)->(r:usize)
    ensures
        r==if c==67||c==70||c==71||c==89 {if width==0&&consumed {1usize}else{width}}else{0usize},
{
    if c==67||c==70||c==71||c==89 {
        if width==0&&consumed {1}else{width}
    }else{0}
}
fn year_prefix(y:i32, plus:bool, width:usize)->(r:(i32,usize))
    requires width>0,
    ensures r.0==if y < -1900 {45i32}else if plus&&y>=8100 {43i32}else{0i32},
        r.1 as int==width as int-if r.0==0 {0int}else{1int},
{
    if y < -1900 {(45,width-1)} else if plus&&y>=8100 {(43,width-1)} else {(0,width)}
}

/// The output: the first `used` elements of the room have a value.
struct WideOut<'a> {room:Room<'a,i32>,used:usize}
impl<'a> WideOut<'a> {
    spec fn size(self)->int {self.room.all().len() as int}
    spec fn fine(self)->bool {self.used<=self.size() && known(self.room.all(),self.used as int)}
    /// More was stored behind what was there.
    spec fn after(self,before:Self)->bool {
        self.fine() && self.size()==before.size() && self.used>=before.used
    }

    /// False if the room was full.
    #[inline(always)]
    fn push(&mut self,c:i32)->(r:bool)
        requires old(self).fine(),
        ensures final(self).after(*old(self)),r==(old(self).used<old(self).size()),
            r ==> final(self).used==old(self).used+1
                && final(self).room.all()[old(self).used as int]==MemContents::Init(c),
    {
        let Some(i)=slot(self.used,self.room.len()) else {return false;};
        self.room.set(i,c);
        self.used=i+1;
        true
    }
    /// `count` zeros, then the elements of `s` from `from` on.
    fn put(&mut self,count:usize,s:&[i32],from:usize)->(r:bool)
        requires old(self).fine(),from<=s.len(),
        ensures final(self).after(*old(self)),r ==> final(self).used==old(self).used+count+(s.len()-from),
    {
        let mut i=0;
        while i<count
            invariant i<=count,self.after(*old(self)),self.used==old(self).used+i,
            decreases count-i
        {
            if !self.push(48) {return false;}
            i+=1;
        }
        let mut i=from;
        while i<s.len()
            invariant from<=i<=s.len(),self.after(*old(self)),self.used==old(self).used+count+(i-from),
            decreases s.len()-i
        {
            if !self.push(*at(s,i)) {return false;}
            i+=1;
        }
        true
    }
    /// The zero at the end, over the last element if there is no more place.
    fn finish(&mut self)
        requires old(self).fine(),
        ensures final(self).used==old(self).used,final(self).size()==old(self).size(),
            closed_by(final(self).room.all(),final(self).used as int,0i32),
    {
        if let Some(i)=terminator(self.used,self.room.len()) {self.room.set(i,0);}
    }
}

/// `wcstoul` at the start of `f`: the number, whether there is one, and what is
/// behind it.
#[verifier::external_body]
#[inline(always)]
fn parse<'a>(f:Text<'a,i32>)->(r:(usize,bool,Text<'a,i32>))
    ensures r.2.rest().len()<=f.rest().len(),
{
    let start=f.place();
    let mut next=null_mut();
    // SAFETY: a string that ends. `next` is set to a place in it, at most to its end.
    unsafe {
        let parsed=wcstoul(start,&mut next,10);
        (parsed,!core::ptr::eq(start,next),Text::wide(next))
    }
}

/// `mbstowcs` for up to 100 characters. The result is `usize::MAX` if the text
/// is not valid in the locale.
#[verifier::external_body]
#[inline(always)]
fn widen(to:&mut [i32;100],s:&Text<'_,u8>)->(r:usize)
    ensures r<=100 || r==usize::MAX,
{
    // SAFETY: a string that ends, and an array of 100 elements.
    unsafe {mbstowcs(to.as_mut_ptr(),s.place().cast(),100)}
}

/// Appends the text of one conversion. None if the text is not valid in the
/// locale, and false if the room is full.
fn append(out:&mut WideOut<'_>,s:Text<'_,u8>,year:i32,plus:bool,width:usize)->(r:Option<bool>)
    requires old(out).fine(),
    ensures final(out).after(*old(out)),
{
    let mut wide=[0i32;100];
    let count=widen(&mut wide,&s);
    let Some(text)=wide.get(..count) else {return None;};
    let mut from=0;
    let mut zeros=0;
    if width!=0 {
        while from<count && (*at(text,from)==43 || *at(text,from)==45 || *at(text,from)==48 && count-from>=2)
            invariant from<=count==text.len(),
            decreases count-from
        {
            from+=1;
        }
        let (sign,width)=year_prefix(year,plus,width);
        if sign!=0 && !out.push(sign) {return Some(false);}
        zeros=width.saturating_sub(count-from);
    }
    Some(out.put(zeros,text,from))
}

/// Appends one conversion. None ends the call at once, without a string.
#[verifier::exec_allows_no_decreases_clause]
fn convert(out:&mut WideOut<'_>,tm:Date<'_>,key:u8,pad:u8,plus:bool,width:usize,loc:Locale)->(r:Option<bool>)
    requires old(out).fine(),
    ensures final(out).after(*old(out)),r==Some(true) ==> key!=0,
{
    let year=tm.get(Field::Year);
    if key==b'Z' && tm.get(Field::Dst)>=0 {
        return append(out,tm.zone(),year,plus,width);
    }
    if let Some(name)=name_text(tm,key,loc) {
        return append(out,name,year,plus,width);
    }
    let mut bytes=[0u8;100];
    let mut part=Out{room:Room::over(&mut bytes),u:0};
    if !expansion(&mut part,tm,key,pad,loc) {return Some(false);}
    let end=part.u;
    if end>=100 {return Some(false);}
    *at_mut(&mut bytes,end)=0;
    append(out,ended(&bytes,Ghost(end as int)),year,plus,width)
}

/// What wcsftime returns: zero, or the length of the string in the room.
#[verifier::exec_allows_no_decreases_clause]
fn run(out:&mut WideOut<'_>,mut f:Text<'_,i32>,tm:Date<'_>,loc:Locale)->(r:usize)
    requires old(out).fine(),old(out).used==0,
    ensures final(out).size()==old(out).size(),length_of(final(out).room.all(),r as int,0i32),
        r!=0 ==> r==final(out).used,
{
    let n=out.room.len();
    while out.used<n
        invariant out.fine(),out.size()==n==old(out).size(),
        decreases f.rest().len()
    {
        let ch= *f.peek();
        if ch==0 {
            out.finish();
            return out.used;
        }
        f.skip();
        if ch!=37 {
            out.push(ch);
            continue;
        }
        let mut c= *f.peek();
        let mut pad=0;
        if c==45 || c==95 || c==48 {
            pad=c as u8;
            f.skip();
            c= *f.peek();
        }
        let plus=c==43;
        if plus {f.skip();}
        let (parsed,seen,behind)=parse(f);
        f=behind;
        c= *f.peek();
        let width=field_width(c,parsed,seen);
        if c==69 || c==79 {
            f.skip();
            c= *f.peek();
        }
        if c<=0 || c>255 {break;}
        match convert(out,tm,c as u8,pad,plus,width,loc) {
            Some(true)=>{},
            Some(false)=>{break;}
            None=>{return 0;}
        }
        f.skip();
    }
    out.finish();
    0
}
}
/// # Safety
/// Live writable wchar_t[*n*], disjoint NUL-terminated wchar_t format and
/// initialized calendar fields. A zone name used by %Z is validated against runtime-owned names.
/// The locale is null for the calling thread's one, or a live object.
#[unsafe(no_mangle)]
unsafe extern "C" fn __wcsftime_l(
    dst: *mut i32,
    n: usize,
    f: *const i32,
    tm: *const Tm,
    loc: *mut c_void,
) -> usize {
    // SAFETY: the same contract.
    let (room, f) = unsafe { (Room::new(dst, n), Text::wide(f)) };
    run(
        &mut WideOut { room, used: 0 },
        f,
        Date(tm.cast(), PhantomData),
        Locale(loc.cast()),
    )
}
/// # Safety
/// Same C buffer and calendar contracts as __wcsftime_l.
#[unsafe(no_mangle)]
unsafe extern "C" fn wcsftime(dst: *mut i32, n: usize, f: *const i32, tm: *const Tm) -> usize {
    // SAFETY: the same contract; null is the locale of the thread.
    unsafe { __wcsftime_l(dst, n, f, tm, null_mut()) }
}
