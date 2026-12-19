use vstd::prelude::*;
verus! {
pub fn pull(at:usize,end:usize,available:usize)->(r:(usize,usize))
 requires at<=end
 ensures r.0<=available,r.1==at+r.0,r.1<=end,r.0==available||r.1==end
{let room=end-at; let used=if room<available{room}else{available}; (used,at+used)}
pub fn unread_total(unread:u64,pushed:u64)->(r:Option<i64>)
 ensures r.is_none()==(unread as int+pushed>i64::MAX),
         r.is_some() ==> r.unwrap() as int==unread as int+pushed,
{
 let max=i64::MAX as u64;
 if unread>max || pushed>max-unread{None}else{Some((unread+pushed) as i64)}
}
pub fn read_bypass(cap:usize,remaining:usize)->(r:bool)
 ensures r==(remaining>cap || cap==0)
{remaining>cap||cap==0}
}
