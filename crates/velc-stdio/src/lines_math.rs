use vstd::prelude::*;

verus! {
pub fn project(flag:bool)->(r:i32) ensures r==if flag{1i32}else{0i32} { if flag{1}else{0} }
pub fn clear_projection()->(r:(bool,bool)) ensures !r.0&&!r.1 {(false,false)}
pub fn flush_status(ok:bool)->(r:i32) ensures r==if ok{0i32}else{-1i32} {if ok{0}else{-1}}
pub fn pushed(n:usize)->(r:Option<usize>)
 requires n<=8
 ensures r.is_some()==(n<8),r.is_some() ==> r.unwrap()==n+1 && r.unwrap()<=8
{if n==8{None}else{Some(n+1)}}
pub fn popped(n:usize)->(r:Option<usize>)
 requires n<=8
 ensures r.is_some()==(n>0),r.is_some() ==> r.unwrap()+1==n
{if n==0{None}else{Some(n-1)}}
pub fn line_room(i:usize,n:usize)->(r:Option<(usize,usize)>)
 ensures r.is_none()==(i as int+2>isize::MAX),
         r.is_some() ==> {let (minimum,next)=r.unwrap();minimum==i+2 && next>=minimum && next<=isize::MAX &&
            (n>=minimum ==> next==n || n>isize::MAX)},
{
    let max=isize::MAX as usize;
    if i>max-2 {return None}
    let min=i+2;
    if n>=min && n<=max{return Some((min,n))}
    let chunk=if min<64{64}else if min<=max/2{min*2}else{min};
    Some((min,chunk))
}
// The returned range starts at the unread cursor and leaves a destination
// byte available for the trailing NUL. No pushback bytes are in this range.
pub fn line_window(at:usize,end:usize,capacity:usize,i:usize,room:usize)->(r:usize)
 ensures r>0 ==> at<end<=capacity && r<=end-at &&
                    i as int+r<room<=isize::MAX,
         r==0 <==> (at>=end || end>capacity || room>isize::MAX || i as int+1>=room)
{
    if at>=end || end>capacity || room>isize::MAX as usize || i>=room || room-i<=1 {return 0;}
    let avail=end-at;
    let budget=room-i-1;
    if avail<budget {avail} else {budget}
}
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
pub fn counter_position(pos:i64,pushed:usize)->(r:Option<i64>)
 requires pushed<=8
 ensures r.is_some() ==> r.unwrap() as int==pos as int-pushed,
         r.is_none()==(pos as int-pushed<i64::MIN)
{let n=pushed as i64;if pos<i64::MIN+n{None}else{Some(pos-n)}}
}
