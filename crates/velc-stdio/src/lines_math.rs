//! Delimiter searches and the storage of growing lines.
use vstd::prelude::*;

verus! {
/// Bytes of the unread window `at..end` that fit in a line with `i` of `room`
/// bytes used, leaving one byte for the terminator.
pub fn line_window(at:usize,end:usize,i:usize,room:usize)->(r:usize)
 requires at<=end
 ensures r<=end-at, r>0 ==> i as int+r<room,
         r==0 <==> at==end || i as int+1>=room,
         r==end-at || i as int+r+1>=room
{
    if i>=room {return 0;}
    let budget=room-i-1;
    let avail=end-at;
    if avail<budget {avail} else {budget}
}
/// Bytes through the first delimiter, or all of them if there is none.
pub fn delimiter_span(bytes:&[u8], delim:u8)->(r:(usize,bool))
 ensures r.0<=bytes.len(),
         r.1 ==> 0<r.0 && bytes[r.0-1]==delim,
         !r.1 ==> r.0==bytes.len(),
         forall |j:int| 0<=j<(if r.1{r.0-1}else{r.0 as int}) ==> bytes[j]!=delim
{
    let mut i=0;
    while i<bytes.len()
        invariant i<=bytes.len(), forall |j:int| 0<=j<i ==> bytes[j]!=delim
        decreases bytes.len()-i
    {
        if bytes[i]==delim {return (i+1,true);}
        i+=1;
    }
    (i,false)
}
/// Bytes through the last newline, zero if there is none.
pub fn whole_lines(bytes:&[u8])->(r:usize)
 ensures r<=bytes.len(), r>0 ==> bytes[r-1]==10u8,
         forall |j:int| r<=j<bytes.len() ==> bytes[j]!=10u8
{
    let mut i=bytes.len();
    while i>0
        invariant i<=bytes.len(), forall |j:int| i<=j<bytes.len() ==> bytes[j]!=10u8
        decreases i
    {
        if bytes[i-1]==b'\n' {return i;}
        i-=1;
    }
    0
}
/// Growth of a line with `i` bytes that takes `k` more: the least and the
/// preferred new size, both zero if nothing has to grow.
pub fn line_growth(i:usize,k:usize,room:usize,found:bool)->(r:Option<(usize,usize)>)
    ensures r.is_some() <==> (i as int+k<=isize::MAX && (i as int+k<room || i as int+k+2<=isize::MAX)),
      r.is_some() ==> {
        let (min, wanted)=r.unwrap();
        if i as int+k<room {min==0 && wanted==0} else {
          min==i as int+k+2 && min<=wanted<=isize::MAX &&
          wanted==if !found && min < usize::MAX/4 {min as int+min as int/2} else {min as int}
        }
      }
{
    let max=isize::MAX as usize;
    if i>max || k>max-i {return None}
    let used=i+k;
    if used<room {return Some((0,0))}
    if used>max-2 {return None}
    let min=used+2;
    let wanted=if !found && min<usize::MAX/4 {min+min/2} else {min};
    Some((min,wanted))
}
/// Whether one more byte and the terminator fit.
pub fn line_admits(i:usize,room:usize)->(r:bool)
    ensures r <==> i as int+1<room,
{ i<room && room-i>1 }
/// getdelim's comparison of a byte that did not come from the buffer. With a
/// signed char it never finds a delimiter above 127.
#[cfg(velc_getdelim_musl126)]
pub fn fresh_equal(c:u8,delim:i32)->(r:bool)
    ensures 0<=delim<=255 ==> r==(c==delim && c<128)
{
    let signed=c as i8 as i32;
    assert(signed==(if c<128 {c as i32} else {(c as i32-256) as i32})) by(bit_vector)
        requires signed==(c as i8 as i32);
    signed==delim
}
#[cfg(not(velc_getdelim_musl126))]
pub fn fresh_equal(c:u8,delim:i32)->(r:bool)
    ensures r==(c as int==delim)
{c as i32==delim}
}
