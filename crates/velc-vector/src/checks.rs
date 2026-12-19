use vstd::prelude::*;
verus! {
pub const ERR_START:usize=usize::MAX-4094;
pub const EINVAL:i32=22;
pub const EOPNOTSUPP:i32=95;
pub const ENOSYS:i32=38;
pub const O_APPEND:usize=0x400;
pub const RWF_NOAPPEND:i32=0x20;
pub const KERNEL_SIGSET_SIZE:usize=8;
pub const IOV_BYTES:usize=16;
#[allow(dead_code)] // Native accepted-count bound used by the Verus contract.
pub const IOV_MAX:i32=1024;
pub const UNIT:i64=4294967296;
pub const MICRO:i64=1_000_000;

#[inline(always)]
pub fn raw_errno(r:usize)->(e:i32)
    ensures if r>=ERR_START { 1<=e<=4095 && r as int+e as int==usize::MAX as int+1 } else {e==0}
{
    if r>=ERR_START { (usize::MAX-r+1) as i32 } else { 0 }
}

#[inline(always)]
pub fn i64_word(n:i64)->(r:u64)
    ensures r as int == if n>=0 {n as int} else {n as int+u64::MAX as int+1},
{
    if n>=0 { n as u64 }
    else {
        let magnitude = (-(n+1)) as u64;
        u64::MAX-magnitude
    }
}

#[inline(always)]
pub fn count_word(count:i32)->(r:u64)
    ensures r as int==if count>=0 {count as int} else {count as int+u64::MAX as int+1},
        0<=count<=IOV_MAX ==> r as int*IOV_BYTES as int <= 16384,
{
    i64_word(count as i64)
}

#[inline(always)]
pub fn floor32(ofs:i64)->(r:i64)
    ensures r as int==ofs as int/UNIT as int,
{
    if ofs>=0 { ofs/UNIT }
    else {
        let shifted=-(ofs+1);
        let q=shifted/UNIT;
        let v=-1-q;
        proof {
            let m=UNIT as int;
            let n=ofs as int;
            let k=v as int;
            let rem=n-k*m;
            assert(0<=rem<m);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                n,m,k,rem
            );
        }
        v
    }
}
pub struct OffsetWords { pub lo:u64, pub hi:u64 }

#[inline(always)]
pub fn offset_words(ofs:i64)->(r:OffsetWords)
    ensures
        r.lo as int==if ofs>=0 {ofs as int} else {ofs as int+u64::MAX as int+1},
        r.hi as int==if ofs>=0 {ofs as int/UNIT as int}
            else {ofs as int/UNIT as int+u64::MAX as int+1},
{
    OffsetWords{lo:i64_word(ofs),hi:i64_word(floor32(ofs))}
}

#[inline(always)]
pub fn positional_write(ofs:i64)->(r:i64)
    ensures r == if ofs == -1 { -2i64 } else { ofs }, r != -1,
{
    if ofs == -1 { -2 } else { ofs }
}

#[inline(always)]
pub fn retry_old(r:usize)->(retry:bool)
    ensures retry <==> r>=ERR_START && (r as int+EOPNOTSUPP as int==usize::MAX as int+1
        || r as int+ENOSYS as int==usize::MAX as int+1),
{
    let e=raw_errno(r);
    e==EOPNOTSUPP||e==ENOSYS
}

/// F_GETFL is translated by the native wrapper before this decision.
#[inline(always)]
pub fn legacy_write_error(fl:isize)->(r:Option<i32>)
    ensures
        r == if (fl & 1024) != 0 { Some(EOPNOTSUPP) } else { None },
        fl == -1 ==> r == Some(EOPNOTSUPP),
        r.is_some() <==> (fl & 2047) >= 1024,
{
    let mask = O_APPEND as isize;
    proof {
        assert((-1isize & 1024) != 0) by(bit_vector);
        assert(((fl & 1024) != 0) == ((fl & 2047) >= 1024)) by(bit_vector);
    }
    if fl & mask != 0 { Some(EOPNOTSUPP) } else { None }
}

pub enum Dispatch { Sequential, Position, Flagged }
#[inline(always)]
pub fn dispatch2(ofs:i64,flags:i32)->(r:Dispatch)
    ensures
        matches!(r,Dispatch::Sequential) <==> flags==0 && ofs == -1,
        matches!(r,Dispatch::Position) <==> flags==0 && ofs != -1,
        matches!(r,Dispatch::Flagged) <==> flags!=0,
{
    if flags!=0 { Dispatch::Flagged }
    else if ofs == -1 { Dispatch::Sequential }
    else { Dispatch::Position }
}

#[repr(C)]
pub struct Timeval { pub sec:i64,pub usec:i64 }
#[repr(C)]
pub struct Timespec { pub sec:i64,pub nsec:i64 }

#[inline(always)]
pub fn normalize_select(s:i64,us:i64)->(r:Option<Timeval>)
    ensures match r {
        Some(t)=> s>=0 && us>=0 && 0<=t.sec<=i64::MAX && 0<=t.usec<MICRO
            && if (s as int+us as int/MICRO as int)<=i64::MAX as int {
                t.sec as int==s as int+us as int/MICRO as int
                && t.usec as int==us as int%MICRO as int
                && t.sec as int*MICRO as int+t.usec as int==s as int*MICRO as int+us as int
            } else { t.sec==i64::MAX && t.usec==MICRO-1 },
        None=>s<0||us<0,
    },
{
    if s<0||us<0 { return None; }
    let carry=us/MICRO;
    if carry>i64::MAX-s { Some(Timeval{sec:i64::MAX,usec:MICRO-1}) }
    else {
        let sec=s+carry;
        let usec=us%MICRO;
        proof { assert(us as int==carry as int*MICRO as int+usec as int); }
        Some(Timeval{sec,usec})
    }
}

#[inline(always)]
pub fn copy_timespec(t:&Timespec)->(r:Timespec)
    ensures r.sec==t.sec,r.nsec==t.nsec,
{
    Timespec{sec:t.sec,nsec:t.nsec}
}

#[repr(C)]
pub struct KernelMask { pub pointer:usize,pub size:usize }

#[inline(always)]
pub fn kernel_mask(p:usize)->(r:KernelMask)
    ensures r.pointer==p,r.size==8,
{ KernelMask{pointer:p,size:KERNEL_SIGSET_SIZE} }
}
