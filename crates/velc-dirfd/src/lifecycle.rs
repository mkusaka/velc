//! Executable metadata and syscall-result plans for native directory handles.
//! The Linux descriptor mapping, raw DIR pointer and allocation lifetime are
//! external obligations; this module does not assert their correctness.
use crate::checks::{self, Cursor};
use vstd::prelude::*;

verus! {

#[repr(C)]
pub struct DirMeta {
    pub tell: i64,
    pub fd: i32,
    pub pos: i32,
    pub end: i32,
    pub reserved: i32,
}

pub open spec fn buffer_ok(meta: DirMeta) -> bool {
    0 <= meta.pos <= meta.end <= checks::DIR_CAP && meta.pos % 8 == 0
}

#[inline(always)]
pub fn initial(fd:i32)->(r:DirMeta)
    requires fd>=0,
    ensures r.fd==fd && r.tell==0 && r.pos==0 && r.end==0 && r.reserved==0 && buffer_ok(r),
{
    DirMeta{tell:0,fd,pos:0,end:0,reserved:0}
}

#[inline(always)]
pub fn descriptor(meta:&DirMeta)->(r:i32)
    ensures r==meta.fd,
{ meta.fd }

#[inline(always)]
pub fn position(meta:&DirMeta)->(r:i64)
    ensures r==meta.tell,
{ meta.tell }

#[inline(always)]
pub fn state(meta:&DirMeta)->(r:Cursor)
    ensures
        match r {
            Cursor::Corrupt => !buffer_ok(*meta),
            Cursor::Refill => buffer_ok(*meta) && meta.pos==meta.end,
            Cursor::Use(v) => buffer_ok(*meta) && v.cursor as int==meta.pos as int
                && v.filled as int==meta.end as int && v.cursor<v.filled,
        },
{
    checks::cursor_plan(meta.pos,meta.end)
}

#[inline(always)]
pub fn discard(meta:&mut DirMeta)
    ensures
        final(meta).pos==0 && final(meta).end==0 && buffer_ok(*final(meta)),
        final(meta).tell==old(meta).tell && final(meta).fd==old(meta).fd
            && final(meta).reserved==old(meta).reserved,
{
    meta.pos=0;
    meta.end=0;
}

#[inline(always)]
pub fn refill(meta:&mut DirMeta,filled:usize)
    requires filled<=checks::DIR_CAP,
    ensures
        final(meta).pos==0 && final(meta).end as int==filled as int && buffer_ok(*final(meta)),
        final(meta).tell==old(meta).tell && final(meta).fd==old(meta).fd
            && final(meta).reserved==old(meta).reserved,
{
    meta.pos=0;
    meta.end=filled as i32;
}

#[inline(always)]
pub fn advance(meta:&mut DirMeta,next:usize,offset:i64)
    requires buffer_ok(*old(meta)), (old(meta).pos as int) < next as int <= old(meta).end as int,
        next % 8==0,
    ensures buffer_ok(*final(meta)) && final(meta).pos as int==next as int
        && final(meta).end==old(meta).end && final(meta).tell==offset
        && final(meta).fd==old(meta).fd && final(meta).reserved==old(meta).reserved,
{
    meta.pos=next as i32;
    meta.tell=offset;
}

pub struct CloseFd { pub fd:i32 }

#[inline(always)]
pub fn take_close(meta:&mut DirMeta)->(r:Option<CloseFd>)
    ensures
        final(meta).fd == -1i32 && final(meta).pos==0 && final(meta).end==0 && buffer_ok(*final(meta)),
        final(meta).tell==old(meta).tell && final(meta).reserved==old(meta).reserved,
        match r {
            Some(fd)=> old(meta).fd>=0 && fd.fd==old(meta).fd,
            None=> old(meta).fd<0,
        },
{
    let fd=meta.fd;
    meta.fd = -1;
    discard(meta);
    if fd>=0 { Some(CloseFd{fd}) } else { None }
}

#[derive(Clone,Copy)]
pub enum Position { Rewind, Seek(i64) }

pub struct SeekCall { pub offset:i64,pub whence:i32 }

#[inline(always)]
pub fn seek_call(op:Position)->(r:SeekCall)
    ensures r.whence==0, r.offset==match op {Position::Rewind=>0,Position::Seek(off)=>off},
{
    let offset=match op {Position::Rewind=>0, Position::Seek(off)=>off};
    SeekCall{offset,whence:0}
}

#[inline(always)]
pub fn seek_complete(meta:&mut DirMeta,op:Position,kernel_result:i64)
    ensures
        final(meta).pos==0 && final(meta).end==0 && buffer_ok(*final(meta)),
        final(meta).fd==old(meta).fd && final(meta).reserved==old(meta).reserved,
        final(meta).tell==match op {Position::Rewind=>0, Position::Seek(_)=>kernel_result},
{
    discard(meta);
    meta.tell=match op {Position::Rewind=>0, Position::Seek(_)=>kernel_result};
}

pub enum Identity { User, Group, EffectiveUser, EffectiveGroup, ProcessGroup }
pub struct IdCall { pub nr:usize,pub a0:usize }

pub open spec fn identity_number(id: Identity) -> usize {
    match id {
        Identity::User => 102usize, Identity::Group => 104usize,
        Identity::EffectiveUser => 107usize, Identity::EffectiveGroup => 108usize,
        Identity::ProcessGroup => 121usize,
    }
}

#[inline(always)]
pub fn identity_call(id:Identity)->(r:IdCall)
    ensures r.a0==0, r.nr==identity_number(id),
{
    let nr=match id {
        Identity::User=>102, Identity::Group=>104,
        Identity::EffectiveUser=>107, Identity::EffectiveGroup=>108,
        Identity::ProcessGroup=>121,
    };
    IdCall{nr,a0:0}
}

#[inline(always)]
pub fn unsigned_id(raw:u64)->(r:u32)
    ensures r as int==raw as int % 4294967296int,
{
    (raw%4294967296u64) as u32
}

#[inline(always)]
pub fn signed_id(raw:u64)->(r:i32)
    ensures
        if raw as int%4294967296int<=i32::MAX as int { r as int==raw as int%4294967296int }
        else { r as int+4294967296int==raw as int%4294967296int },
{
    let low=unsigned_id(raw);
    if low<=i32::MAX as u32 { low as i32 }
    else { (low as i64-4294967296i64) as i32 }
}
}
