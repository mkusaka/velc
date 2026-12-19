use vstd::prelude::*;
verus! {
pub(super) fn default_extent(base:usize,fd:i32)->(r:Option<(usize,usize)>)
    ensures r.is_some()==(base as int+(if fd<0{0int}else{1032int})<=usize::MAX),
        r.is_some() ==> r.unwrap().0==if fd<0{0usize}else{1032usize},
        r.is_some() ==> r.unwrap().1 as int==base as int+r.unwrap().0
{
    let tail=if fd<0{0usize}else{1032usize};
    if base<=usize::MAX-tail{Some((tail,base+tail))}else{None}
}
// readv places up to n-1 bytes in caller storage, then completes the
// requested amount with one byte from the private read-ahead window.
pub(super) fn default_read_split(n:usize,cap:usize,got:usize)->(r:Option<(usize,usize)>)
    ensures r.is_some()==(n>0 && got as int<=(n as int-1)+cap),
       r.is_some() ==> r.unwrap().0<=n && r.unwrap().1<=cap,
       r.is_some() && got<n ==> r.unwrap()==(got,0usize),
       r.is_some() && got>=n ==> r.unwrap().0==n &&
          r.unwrap().1 as int==got as int-n+1 && r.unwrap().1>0
{
    if n==0{return None;}
    let front=n-1;
    if got<=front{Some((got,0))}
    else if got-front<=cap{Some((n,got-front))}
    else{None}
}
#[inline(always)]
pub(super) fn next_cached(at:usize,end:usize,cap:usize)->(r:Option<usize>)
    ensures r.is_some()==(at<end<=cap),
        r.is_some() ==> r.unwrap()==at+1 && r.unwrap()<=end
{if at<end&&end<=cap{Some(at+1)}else{None}}
#[inline(always)]
pub(super) fn buffer_append(used:usize,cap:usize,count:usize)->(r:Option<usize>)
    ensures r.is_some()==(used as int+count<=cap),
        r.is_some() ==> r.unwrap() as int==used as int+count && r.unwrap()<=cap
{ if used<=cap && count<=cap-used{Some(used+count)}else{None} }

pub fn append_amount(used:usize,cap:usize,available:usize)->(r:usize)
 requires used<=cap
 ensures r<=available,used+r<=cap,r==available||used+r==cap
{
 let room=cap-used;
 if available<room {available}else{room}
}
pub fn drained(used:usize,sent:usize)->(r:usize)
 requires sent<=used
 ensures sent+r==used
{ used-sent }
// First component: new used length. Second: exact nonzero source offset
// for an overlapping copy, or None if the buffer need not be touched.
#[inline(always)]
pub(super) fn retain_pending(used:usize,sent:usize,discard:bool)->(r:(usize,Option<usize>))
 requires sent<=used
 ensures
    r.0 <= used,
    r.0 == (if discard {0int} else {used as int-sent as int}),
    r.1.is_some() == (!discard && 0<sent<used),
    r.1.is_some() ==> r.1.unwrap()==sent && r.0>0,
    r.1.is_some() ==> sent as int+r.0 as int==used as int
{
    if discard { return (0,None); }
    let left=drained(used,sent);
    if left!=0 && sent!=0 {(left,Some(sent))}else{(left,None)}
}
#[allow(clippy::implicit_saturating_sub)]
pub fn external_capacity(size:usize)->(r:usize)
 ensures r<=size, (size<=8 ==> r==0), (size>8 ==> r+8==size)
{ if size<=8 {0}else{size-8} }
}
verus! {
pub fn failed_tail(old:usize,new:usize,left:usize)->(r:(usize,usize))
 requires old as int+new<=usize::MAX,0<left<=old+new
 ensures r.0<=old, r.1<=new, r.0<=left, left as int-r.0==new as int-r.1
{
 let sent=old+new-left;
 if sent>old {(0,sent-old)}else{(old-sent,0)}
}
}

verus! {
pub(super) fn write_batch(old:usize,new:usize)->(r:bool)
 ensures r==(old>0 && new>0 && old as int+new<=isize::MAX)
{old>0 && new>0 && new<=isize::MAX as usize && old<=isize::MAX as usize-new}
pub(super) fn write_batch_progress(old:usize,new:usize,sent:usize,shipped:usize,done:usize)->(r:Option<(usize,usize)>)
 requires sent<=old,shipped<=new, shipped>0 ==> sent==old
 ensures r.is_some()==(0<done<=(old as int-sent)+(new as int-shipped)),
    r.is_some() ==> sent<=r.unwrap().0<=old && shipped<=r.unwrap().1<=new &&
       (r.unwrap().0 as int-sent)+(r.unwrap().1 as int-shipped)==done &&
       (r.unwrap().1>0 ==> r.unwrap().0==old)
{
 if done==0{return None;}
 let buffered=old-sent;
 if done<=buffered{return Some((sent+done,shipped));}
 let body=done-buffered;
 if body<=new-shipped{Some((old,shipped+body))}else{None}
}
}

verus! {
pub(super) fn wide_buffer_plan(mode:i32, supplied:bool, size:usize, cap:usize)->(r:(bool,usize,bool))
 requires 0<=mode<=2
 ensures r.0==(mode==2 || supplied && size>=8),
   r.1==(if mode==2 {0int} else if supplied && size>=8 {size as int-8} else {cap as int}),
   r.2==(mode==1 && r.1>0)
{
    if mode==2 { (true,0,false) }
    else if supplied && size>=8 {
        let n=size-8;
        (true,n,mode==1 && n>0)
    } else { (false,cap,mode==1 && cap>0) }
}
}
