//! Format a wide C argument as multibyte bytes into narrow printf sinks.
#![allow(clippy::implicit_saturating_sub)] // as the verifier reads them
#[cfg(verus_keep_ghost)]
use super::arguments::fits_wide;
use super::arguments::promised;
use super::{__errno_location, EINVAL, EOVERFLOW, Out, Res, Spec, head, width_padding};
use crate::caller::Cells;
#[cfg(verus_keep_ghost)]
use crate::caller::{lendable, place};
#[cfg(verus_keep_ghost)]
use crate::format_grammar::BIG_L;
use crate::format_grammar::{L, LEFT, PLAIN};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::PointsTo;
use vstd::raw_ptr::ptr_ref;

unsafe extern "C" {
    fn wctomb(dst: *mut u8, wc: i32) -> i32;
}

verus! {

const EILSEQ:i32=84;
pub(super) fn route(conv:u8,len:u8)->(r:u8)
    ensures r<=2,
        (r==1)==(conv==b'c'&&len==L||conv==b'C'&&len==PLAIN),
        (r==2)==(conv==b's'&&len==L||conv==b'S'&&len==PLAIN),
{
    if conv==b'c'&&len==L||conv==b'C'&&len==PLAIN {1}
    else if conv==b's'&&len==L||conv==b'S'&&len==PLAIN {2}
    else {0}
}

// Stop before an unrepresentable partial encoding. Overflow of the overall
// C int result is checked separately from a precision that stops normally.
enum Projection {
    Stop,
    Overflow,
    Next(usize,usize),
}
fn project(bytes:usize,count:usize,n:usize,limit:usize)->(r:Projection)
    requires count<=bytes<=2147483647,bytes<=limit,1<=n<=4,
    ensures match r {
        Projection::Stop => bytes as int+n>limit,
        Projection::Overflow => 2147483647<bytes as int+n<=limit,
        Projection::Next(next,chars) => {
            &&& next as int==bytes as int+n
            &&& chars as int==count as int+1
            &&& chars<=next<=2147483647
            &&& next<=limit
        },
    },
{
    if limit-bytes<n {Projection::Stop}
    else if 2147483647usize-bytes<n {Projection::Overflow}
    else {Projection::Next(bytes+n,count+1)}
}

#[allow(clippy::manual_range_contains)]
fn ascii_byte(c:i32)->(r:Option<u8>)
    ensures r.is_some()==(0<=c<128),r.is_some() ==> r.unwrap()==c,
{ if 0<=c && c<128 {Some(c as u8)}else{None} }

fn fits(width:usize,content:usize,prior:usize)->(r:bool)
    requires prior<=2147483647,
    ensures r==(width as int+prior<=2147483647&&content as int+prior<=2147483647),
{
    let avail=2147483647usize-prior;
    width<=avail&&content<=avail
}

fn length(n:i32)->(r:Option<usize>)
    ensures r.is_some()==(1<=n<=4),r.is_some() ==> r.unwrap()==n,
{
    if n==1||n==2||n==3||n==4 {Some(n as usize)} else {None}
}

fn can_read(bytes:usize,limit:usize)->(r:bool)
    ensures r==(bytes<limit),
{bytes<limit}

/// This thread keeps its locale while this is there. It ends with the printf that asked for
/// it, as it borrows from a variable of that call, and it does not go to another thread.
#[allow(dead_code)] // Only the proof has one.
#[verifier::external_body]
pub(super) tracked struct Here<'a> {no_copy:NoCopy,call:core::marker::PhantomData<(&'a mut &'a (),*mut ())>}
impl Here<'_> {
    /// The locale. It says nothing without a `Here`, for a later one can have another number.
    pub(super) uninterp spec fn which(self)->int;
}
/// The bytes in that locale of a character that is not ASCII.
uninterp spec fn encoding(here:int,c:i32)->int;
/// The bytes of a character.
spec fn size_of_char(here:int,c:i32)->int {if 0<=c<128 {1} else {encoding(here,c)}}
/// The bytes of all these characters.
spec fn size_of_text(here:int,s:Seq<i32>)->int
    decreases s.len(),
{if s.len()==0 {0} else {size_of_text(here,s.drop_last())+size_of_char(here,s.last())}}
/// # Safety
/// Nobody changes the locale of this thread during the printf that asks: no other thread
/// calls `setlocale`, and what a stream calls while it is written does not change it.
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn locale<'a>(Tracked(_call):Tracked<&'a mut ()>)->(r:Tracked<Here<'a>>)
{Tracked::assume_new()}

/// The wide string of an argument. It need not end if its characters have `limit`
/// bytes before: an element is there as long as those in front of it have fewer
/// bytes and none of them is zero.
#[allow(dead_code)] // Only the proof reads the fields.
tracked struct Letters<'a> {
    tracked cells:&'a Cells<i32>,
    ghost at:*const i32,
    ghost limit:int,
    /// The locale in which the bytes are counted.
    ghost locale:int,
    /// The elements in front of the zero.
    ghost text:Seq<i32>,
}
impl<'a> Letters<'a> {
    spec fn there(self,i:int)->bool {
        0<=i<=self.text.len() && size_of_text(self.locale,self.text.take(i))<self.limit
    }
    /// Each element that is there has a right and its value.
    spec fn whole(self)->bool {
        forall |i:int| #[trigger] self.there(i) ==> {
            &&& self.cells.map.dom().contains(i) && self.cells.map[i].ptr()==place(self.at as *mut i32,i)
            &&& self.cells.map[i].is_init() && self.at@.addr+(i+1)*4<=usize::MAX
            &&& i==self.text.len() ==> self.cells.map[i].value()==0
            &&& i<self.text.len() ==> self.cells.map[i].value()==self.text[i] && self.cells.map[i].value()!=0
        }
    }
}
/// # Safety
/// `at` is such a string, and nobody changes it during `'a`.
#[verifier::external_body]
#[inline(always)]
unsafe fn letters<'a>(at:*const i32,limit:usize,Tracked(_here):Tracked<&'a Here<'_>>)->(r:Tracked<Letters<'a>>)
    requires limit==0 || lendable(at as *mut i32,1),
    ensures r@.at==at,r@.limit==limit,r@.locale==_here.which(),r@.whole(),
{
    let _=(at,limit);
    Tracked::assume_new()
}
/// Element `i`, or the zero.
proof fn letter<'a>(tracked s:&Letters<'a>,i:int)->(tracked r:&'a PointsTo<i32>)
    requires s.whole(),s.there(i),
    ensures
        r.ptr()==place(s.at as *mut i32,i),r.is_init(),s.at@.addr+(i+1)*4<=usize::MAX,
        i==s.text.len() ==> r.value()==0,
        i<s.text.len() ==> r.value()==s.text[i] && r.value()!=0,
{s.cells.map.tracked_borrow(i)}
#[inline(always)]
fn item(at:*const i32,i:usize,Tracked(s):Tracked<&Letters<'_>>)->(r:i32)
    requires s.whole(),s.there(i as int),s.at==at,
    ensures i==s.text.len() ==> r==0,i<s.text.len() ==> r==s.text[i as int] && r!=0,
{
    broadcast use vstd::layout::layout_of_primitives;
    let tracked one=letter(s,i as int);
    assert(crate::caller::width::<i32>()==4);
    *ptr_ref(at.with_addr(at.addr()+i*4),Tracked(one))
}

/// `wctomb`.
#[verifier::external_body]
#[inline(always)]
fn write_char(to:&mut [u8;4],wc:i32,Tracked(_here):Tracked<&Here<'_>>)->(r:i32)
    requires !(0<=wc<128),
    ensures r>=0 ==> r==encoding(_here.which(),wc),
{
    // SAFETY: no character has more bytes than this array.
    unsafe{wctomb(to.as_mut_ptr(),wc)}
}
#[verifier::external_body]
#[inline(always)]
fn last_error()->i32 {
    // SAFETY: the runtime owns one slot for each thread.
    unsafe{*__errno_location()}
}
/// The bytes of a character.
fn encoded(wc:i32,Tracked(here):Tracked<&Here<'_>>)->(r:Result<([u8;4],usize),i32>)
    ensures r matches Ok(x) ==> 1<=x.1<=4 && x.1==size_of_char(here.which(),wc),
{
    if let Some(b)=ascii_byte(wc) {return Ok(([b,0,0,0],1));}
    let mut data=[0u8;4];
    let n=write_char(&mut data,wc,Tracked(here));
    if n<0 {return Err(last_error());}
    match length(n) {Some(n)=>Ok((data,n)),None=>Err(EILSEQ)}
}
pub(super) fn character(sp:&Spec,out:&mut Out<'_>,wc:i32,Tracked(here):Tracked<&Here<'_>>)->Res
{
    let (data,n)=encoded(wc,Tracked(here))?;
    // %lc of a zero wchar emits one NUL byte, not an empty string, and is counted first as %c.
    if wc==0 && !fits(sp.width,n,out.len()) {return Err(EOVERFLOW);}
    let pad=width_padding(sp.width,n);
    let long=out.begin(pad+n)?;
    sp.placed(out,head(&data,n),pad)?;
    if long {Err(EOVERFLOW)} else {Ok(())}
}

/// # Safety
/// `s` is null or as for `promised` and `letters`, with the precision as the limit.
pub(super) unsafe fn string(sp:&Spec,out:&mut Out<'_>,s:*const i32,Tracked(here):Tracked<&Here<'_>>)->Res
{
    let limit=match sp.prec {Some(p)=>p,None=>usize::MAX};
    if s.addr()==0 && limit!=0 {return Err(EINVAL);}
    unsafe{promised(s as *const u8,Ghost(if limit==0 {BIG_L} else {PLAIN}))};
    proof {if limit!=0 {fits_wide(s as *const u8);}}
    let Tracked(all)=unsafe{letters(s,limit,Tracked(here))};
    let mut bytes:usize=0;
    let mut count:usize=0;
    proof {assert(all.text.take(0)=~=Seq::<i32>::empty());}
    // Measure the whole accepted field before writing padding or bytes.
    // A precision ending exactly at a codepoint boundary must not touch
    // a subsequent scalar (or even require it to be mapped).
    while can_read(bytes,limit)
        invariant
            all.whole(),all.at==s,all.limit==limit,all.locale==here.which(),count<=bytes<=2147483647,bytes<=limit,count<=all.text.len(),
            size_of_text(here.which(),all.text.take(count as int))==bytes,
            forall |i:int| 0<=i<count ==> all.there(i),
        decreases 2147483647-bytes,
    {
        let c=item(s,count,Tracked(&all));
        if c==0 {break;}
        let (_,n)=encoded(c,Tracked(here))?;
        match project(bytes,count,n,limit) {
            Projection::Stop=>break,
            Projection::Overflow=>return Err(EOVERFLOW),
            Projection::Next(next,chars)=>{
                proof {
                    let now=all.text.take(count+1);
                    assert(now.drop_last()=~=all.text.take(count as int));
                }
                bytes=next;
                count=chars;
            }
        }
    }
    let pad=width_padding(sp.width,bytes);
    let long=out.begin(pad+bytes)?;
    if sp.flags&LEFT==0 {out.repeat(b' ',pad)?;}
    let mut i=0;
    while i<count
        invariant all.whole(),all.at==s,i<=count,forall |i:int| 0<=i<count ==> all.there(i),
        decreases count-i,
    {
        let c=item(s,i,Tracked(&all));
        let (data,n)=encoded(c,Tracked(here))?;
        out.bytes(head(&data,n))?;
        i+=1;
    }
    if sp.flags&LEFT!=0 {out.repeat(b' ',pad)?;}
    if long {Err(EOVERFLOW)} else {Ok(())}
}
}
