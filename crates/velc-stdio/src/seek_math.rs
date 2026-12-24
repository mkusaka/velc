//! Logical stream positions and the arguments of the calls that change them.
use vstd::prelude::*;
verus! {
#[allow(clippy::manual_range_contains)]
pub fn seek_origin(whence:i32)->(ok:bool) ensures ok==(0<=whence<=2) { 0<=whence && whence<=2 }

/// An offset from the logical position as one from the physical position,
/// which is `unread` bytes ahead.
pub fn relative(off:i64,unread:u64)->(r:Option<i64>)
 ensures r.is_some()==(unread<=i64::MAX && off as int-unread>=i64::MIN),
         r.is_some() ==> r.unwrap() as int==off as int-unread
{
 if unread>i64::MAX as u64 {return None;}
 let n=unread as i64;
 if off<i64::MIN+n {None} else {Some(off-n)}
}

/// Only pending output of an appending stream lands at the end of the file.
pub fn tell_origin(pending:usize,append:bool)->(r:i32)
 ensures r==if pending!=0&&append{2i32}else{1i32}
{ if pending!=0&&append{2}else{1} }

/// Unread input lies behind the physical position, pending output ahead.
pub fn logical_position(physical:i64,unread:u64,pending:u64)->(r:Option<i64>)
 requires physical>=0, unread==0||pending==0
 ensures r.is_some() ==> r.unwrap() as int==physical as int+pending-unread,
         r.is_some() <==> physical as int+pending<=i64::MAX && unread<=i64::MAX
{
 if pending>(i64::MAX-physical) as u64 || unread>i64::MAX as u64 {None}
 else {Some(physical+pending as i64-unread as i64)}
}

/// Status flags for F_SETFL: those that only open interprets are dropped.
pub(super) fn reopen_status(flags:i32)->(r:i32)
 ensures r==flags & !(0o100i32 | 0o200i32 | 0o2000000i32),
   r & 0o2000i32 == flags & 0o2000i32
{
 let status=flags & !(0o100i32 | 0o200i32 | 0o2000000i32);
 assert((status & 0o2000i32)==(flags & 0o2000i32)) by(bit_vector)
   requires status==flags & !(0o100i32 | 0o200i32 | 0o2000000i32);
 status
}
}
