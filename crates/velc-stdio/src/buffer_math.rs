//! Cursor and transfer arithmetic of a stream buffer. Positions are addresses
//! or offsets in one live buffer; the pointer accesses stay with the caller.
use vstd::prelude::*;

verus! {
/// Bytes in front of a buffer that are reserved for ungetc.
pub(super) const UNGET:usize=8;
/// Take at most `want` bytes of the window `at..end`: count and new cursor.
pub(super) fn pull(at:usize,end:usize,want:usize)->(r:(usize,usize))
 requires at<=end
 ensures r.0<=want,r.1==at+r.0,r.1<=end,r.0==want||r.1==end
{let room=end-at; let used=if room<want{room}else{want}; (used,at+used)}

/// Move the read cursor down by `n` pushed bytes without passing `floor`.
pub(super) fn push_down(at:usize,floor:usize,n:usize)->(r:Option<usize>)
 ensures r.is_some()==(floor as int+n<=at),
   r.is_some() ==> floor<=r.unwrap()<=at && r.unwrap() as int+n==at
{if floor<=at && n<=at-floor{Some(at-n)}else{None}}

/// Bytes a read puts in the caller's memory itself. A buffered stream gets
/// the last requested byte through its buffer, together with the read-ahead.
pub(super) fn read_front(n:usize,cap:usize)->(r:usize)
 requires n>0
 ensures r<=n, (r==n)==(cap==0), cap>0 ==> r+1==n
{if cap==0{n}else{n-1}}

/// Split `got` bytes of a read of `n` into those delivered to the caller and
/// those in the buffer, of which the first one is also the caller's last.
pub(super) fn read_split(n:usize,cap:usize,got:usize)->(r:Option<(usize,usize)>)
 requires n>0
 ensures r.is_some()==(got as int<=(if cap==0{n as int}else{n as int-1})+cap),
    r.is_some() ==> r.unwrap().0<=n && r.unwrap().1<=cap,
    r.is_some() && r.unwrap().1==0 ==> r.unwrap().0==got && (cap>0 ==> got<n),
    r.is_some() && r.unwrap().1>0 ==> r.unwrap().0==n && r.unwrap().1 as int==got as int-n+1
{
    let front=read_front(n,cap);
    if got<=front{Some((got,0))}
    else if got-front<=cap{Some((n,got-front))}
    else{None}
}

/// Accounting of one gathered write of `first` buffered and `second` new
/// bytes. `both` says that the buffer still takes part. None means complete;
/// otherwise the same three values for the rest.
pub(super) fn write_step(both:bool,first:usize,second:usize,sent:usize)->(r:Option<(bool,usize,usize)>)
 requires !both ==> first==0
 ensures r.is_none()==(sent as int>=first as int+second),
    r.is_some() ==> {
        let (left,a,b)=r.unwrap();
        &&& a as int+b+sent==first as int+second
        &&& a<=first && b<=second
        &&& left ==> both && b==second
        &&& !left ==> a==0
    }
{
    if sent>=first && sent-first>=second {None}
    else if both && sent<=first {Some((true,first-sent,second))}
    else {Some((false,0,second-(sent-first)))}
}

/// setvbuf: whether the caller's storage replaces the buffer, the resulting
/// capacity, and whether a newline writes the buffer. None is an invalid mode.
pub(super) fn buffer_plan(mode:i32,supplied:bool,size:usize,cap:usize)->(r:Option<(bool,usize,bool)>)
 ensures r.is_some()==(0<=mode<=2),
   r.is_some() ==> {
     let (replace,n,line)=r.unwrap();
     &&& replace==(mode!=2 && supplied && size>=UNGET)
     &&& n==(if mode==2 {0int} else if replace {size as int-UNGET} else {cap as int})
     &&& line==(mode==1 && n>0)
   }
{
    if mode==2 {Some((false,0,false))}
    else if mode!=0 && mode!=1 {None}
    else {
        let replace=supplied && size>=UNGET;
        let n=if replace{size-UNGET}else{cap};
        Some((replace,n,mode==1 && n>0))
    }
}

/// Orientation of a stream after a byte operation: a wide one stays wide.
pub(super) fn byte_orientation(old:i32)->(r:i32)
 requires -1<=old<=1
 ensures r==if old==1{1i32}else{-1i32}
{if old==1{1}else{-1}}
/// Orientation after fwide: only an undecided stream changes.
pub(super) fn choose_orientation(old:i32,requested:i32)->(r:i32)
 requires -1<=old<=1
 ensures -1<=r<=1,old!=0||requested==0 ==> r==old,
   old==0&&requested!=0 ==> r==if requested<0{-1i32}else{1i32}
{if old!=0||requested==0{old}else if requested<0{-1}else{1}}
}
