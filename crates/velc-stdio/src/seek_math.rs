use vstd::prelude::*;
verus! {
#[allow(clippy::manual_range_contains)]
pub fn seek_origin(whence:i32)->(ok:bool) ensures ok==(0<=whence<=2) { 0<=whence && whence<=2 }
pub fn tell_origin(pending:usize,append:bool)->(r:i32)
 ensures r==if pending!=0&&append{2i32}else{1i32}
{ if pending!=0&&append{2}else{1} }
pub fn logical_position(physical:i64,pending:u64)->(r:Option<i64>)
 requires physical>=0
 ensures r.is_some() <==> physical as int+pending<=i64::MAX,
         r.is_some() ==> r.unwrap() as int==physical as int+pending
{
 if pending>(i64::MAX-physical) as u64 {None}else{Some(physical+pending as i64)}
}
pub fn move_descriptor(old:i32,new:i32)->(need_copy:bool)
 requires old>=0,new>=0
 ensures need_copy==(old!=new)
{ old!=new }
}

verus! {
pub fn save_position(offset:i64)->(r:Option<i64>)
 ensures r.is_some()==(offset>=0), r.is_some() ==> r.unwrap()==offset
{ if offset<0{None}else{Some(offset)} }

pub fn restore_position(word:i64)->(r:(i64,i32))
 ensures r.0==word,r.1==0
{ (word,0) }
}

verus! {
pub(super) fn reopen_status(flags:i32)->(r:i32)
 ensures r==flags & !(0o100i32 | 0o200i32 | 0o2000000i32),
   r & 0o2000i32 == flags & 0o2000i32
{
 let status=flags & !(0o100i32 | 0o200i32 | 0o2000000i32);
 assert((status & 0o2000i32)==(flags & 0o2000i32)) by(bit_vector)
   requires status==flags & !(0o100i32 | 0o200i32 | 0o2000000i32);
 status
}
pub(super) fn ignore_reopen_input_error(named:bool,fd_backed:bool,err:i32)->(r:bool)
 ensures r==(err==29 && (!named || fd_backed))
{err==29 && (!named || fd_backed)}
}
