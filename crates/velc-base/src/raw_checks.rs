//! Error decisions, offsets in the thread record and the argument plan for open.
use vstd::prelude::*;

verus! {
pub const TCB_BYTES: usize = 2640;
pub const ERRNO_OFFSET: usize = 52;
pub const ERR_LIMIT: usize = 4095;
pub const ERR_START: usize = usize::MAX - ERR_LIMIT + 1;

#[inline(always)]
pub(super) fn errno_from_raw(raw: usize) -> (r: i32)
    ensures
        if raw >= ERR_START {
            1 <= r <= ERR_LIMIT && r as int == usize::MAX as int + 1 - raw as int
        } else { r == 0 }
{
    if raw >= ERR_START {
        (usize::MAX - raw + 1) as i32
    } else {
        0
    }
}

/// A zero errno action preserves the previous TLS errno; a nonzero action
/// reports the exact Linux error and returns -1. Successful high raw values
/// retain their two's-complement signed interpretation.
#[inline(always)]
pub(super) fn wrap_result(raw:usize) -> (r:(isize,i32))
    ensures
        raw >= ERR_START ==> r.0 == -1 && 1<=r.1<=ERR_LIMIT &&
            r.1 as int == usize::MAX as int + 1 - raw,
        raw < ERR_START ==> r.1 == 0 && r.0 as int ==
            (if raw<=isize::MAX { raw as int } else { raw as int-usize::MAX as int-1 })
{
    let error=errno_from_raw(raw);
    if error!=0 { (-1,error) }
    else if raw<=isize::MAX as usize { (raw as isize,0) }
    else { (-1-((usize::MAX-raw) as isize),0) }
}

#[inline(always)]
pub(super) fn host_error_offset(stack:usize)->(r:Option<usize>)
 ensures r.is_none()==(stack==0),
   r.is_some() ==> r.unwrap()==160 && r.unwrap()%4==0 && r.unwrap()+4<=TCB_BYTES
{if stack==0 {None}else{Some(160)}}
}

verus! {
#[cfg(target_arch = "x86_64")]
pub const LARGEFILE: i32 = 0o100000;
#[cfg(target_arch = "aarch64")]
pub const LARGEFILE: i32 = 0o400000;

pub struct OpenArgs {
    pub nr: usize,
    pub a: usize,
    pub b: usize,
    pub c: usize,
    pub d: usize,
}

#[inline(always)]
pub fn open_args(dir:Option<i32>, path:usize, flags:i32, mode:u32)->(r:OpenArgs)
    ensures
        match dir {
            None => r.nr==2 && r.a==path && r.b==(flags | LARGEFILE) as usize &&
                    r.c==mode as usize && r.d==0,
            Some(fd) => r.nr==257 && r.a==fd as usize && r.b==path &&
                        r.c==(flags | LARGEFILE) as usize && r.d==mode as usize,
        }
{
    match dir {
        None => OpenArgs { nr:2,a:path,b:(flags | LARGEFILE) as usize,c:mode as usize,d:0 },
        Some(fd) => {
            let fd_word=fd as usize;
            OpenArgs { nr:257,a:fd_word,b:path,c:(flags | LARGEFILE) as usize,d:mode as usize }
        }
    }
}
}
