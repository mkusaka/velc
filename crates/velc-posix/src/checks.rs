//! Pure syscall plans shared by the actual static POSIX object.
use vstd::prelude::*;

verus! {
pub const EBADF: i32 = 9;
pub const EINVAL: i32 = 22;
pub const ENOSYS: i32 = 38;
pub const ERR_START: usize = usize::MAX - 4094;
pub const AT_FDCWD: i32 = -100;
pub const AT_SYMLINK_NOFOLLOW: i32 = 0x100;
pub const AT_EMPTY_PATH: i32 = 0x1000;
pub const CLOCK_REALTIME: i32 = 0;
pub const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

#[inline(always)]
pub fn raw_errno(raw: usize) -> (r: i32)
    ensures if raw >= ERR_START {
        1 <= r <= 4095 && raw as int + r as int == usize::MAX as int + 1
    } else { r == 0 },
{
    if raw >= ERR_START { (usize::MAX - raw + 1) as i32 } else { 0 }
}

pub fn statx_legacy(raw: usize) -> (r: bool)
    ensures r <==> raw == usize::MAX-37
{ raw_errno(raw)==ENOSYS }

pub fn statx_device(dev:u64) -> (r:(u32,u32))
    ensures r.0 as u64 == (((dev>>32) & 0xfffff000u64) | ((dev>>8) & 0xfffu64)),
            r.1 as u64 == (((dev>>12) & 0xffffff00u64) | (dev & 0xffu64))
{
    let a= ((dev>>32) & 0xfffff000u64) | ((dev>>8) & 0xfffu64);
    let b= ((dev>>12) & 0xffffff00u64) | (dev & 0xffu64);
    assert(a<=u32::MAX as u64 && b<=u32::MAX as u64) by(bit_vector)
        requires a==(((dev>>32) & 0xfffff000u64) | ((dev>>8) & 0xfffu64)),
                 b==(((dev>>12) & 0xffffff00u64) | (dev & 0xffu64));
    (a as u32,b as u32)
}
pub fn statx_mask() -> (r:u32)
 ensures r==0x7ff
{ 0x7ff }

pub enum StatRoute { Stat, Lstat, Fstat, Fstatat }

#[inline(always)]
pub fn stat_route(fd: i32, head: u8, flags: i32) -> (r: StatRoute)
    ensures
        matches!(r, StatRoute::Fstat) <==>
            fd >= 0 && head == 0 && flags == AT_EMPTY_PATH,
        matches!(r, StatRoute::Lstat) <==>
            (fd == AT_FDCWD || head == b'/') && flags == AT_SYMLINK_NOFOLLOW,
        matches!(r, StatRoute::Stat) <==>
            (fd == AT_FDCWD || head == b'/') && flags == 0,
{
    if fd >= 0 && head == 0 && flags == AT_EMPTY_PATH {
        StatRoute::Fstat
    } else if fd == AT_FDCWD || head == b'/' {
        match flags {
            0 => StatRoute::Stat,
            AT_SYMLINK_NOFOLLOW => StatRoute::Lstat,
            _ => StatRoute::Fstatat,
        }
    } else {
        StatRoute::Fstatat
    }
}

pub enum SleepRoute { Reject, Nanosleep, ClockNanosleep }

#[inline(always)]
pub fn sleep_route(clock: i32, flags: i32) -> (r: SleepRoute)
    ensures
        matches!(r, SleepRoute::Reject) <==> clock == CLOCK_THREAD_CPUTIME_ID,
        matches!(r, SleepRoute::Nanosleep) <==> clock == CLOCK_REALTIME && flags == 0,
{
    if clock == CLOCK_THREAD_CPUTIME_ID { SleepRoute::Reject }
    else if clock == CLOCK_REALTIME && flags == 0 { SleepRoute::Nanosleep }
    else { SleepRoute::ClockNanosleep }
}

#[inline(always)]
pub fn readlink_len(user_len: usize) -> (r: usize)
    ensures r >= 1, r == if user_len == 0 { 1 } else { user_len },
{
    if user_len == 0 { 1 } else { user_len }
}

#[inline(always)]
pub fn readlink_result(raw: usize, user_len: usize) -> (r: usize)
    ensures
        if raw > 0 && raw < ERR_START && user_len == 0 { r == 0 } else { r == raw },
{
    if raw > 0 && raw < ERR_START && user_len == 0 { 0 } else { raw }
}

#[inline(always)]
pub fn micros(ns: i64) -> (r: i64)
    requires 0 <= ns < 1_000_000_000
    ensures 0 <= r < 1_000_000,
        r as int * 1000 <= ns as int && (ns as int) < r as int * 1000 + 1000,
{
    let r = ns / 1000;
    assert(ns as int % 1000int == ns as int - r as int * 1000);
    r
}

#[inline(always)]
#[allow(clippy::manual_range_contains)] // Keep the Verus-mode range formula explicit.
pub fn normal_ns(ns: i64) -> (r: bool)
    ensures r <==> 0 <= ns < 1_000_000_000,
{
    0 <= ns && ns < 1_000_000_000
}

pub const UTIME_NOW: i64 = 1_073_741_823;
pub const UTIME_OMIT: i64 = 1_073_741_822;

#[inline(always)]
pub fn current_times(first_ns: i64, second_ns: i64) -> (r: bool)
    ensures r <==> first_ns == UTIME_NOW && second_ns == UTIME_NOW,
{
    first_ns == UTIME_NOW && second_ns == UTIME_NOW
}

#[inline(always)]
pub fn valid_or_special(ns: i64) -> (r: i32)
    ensures r == if 0 <= ns < 1_000_000_000 { 0 }
        else if ns == UTIME_NOW || ns == UTIME_OMIT { ENOSYS } else { EINVAL },
{
    if normal_ns(ns) { 0 }
    else if ns == UTIME_NOW || ns == UTIME_OMIT { ENOSYS }
    else { EINVAL }
}

#[inline(always)]
#[allow(clippy::manual_range_contains)] // Keep the Verus-mode range formula explicit.
pub fn nanos_from_micros(us: i64) -> (r: Option<i64>)
    ensures
        if 0 <= us < 1_000_000 { exists |v:i64| r == Some(v) && v as int == us as int * 1000
            && 0 <= v < 1_000_000_000 }
        else { r == None },
{
    if 0 <= us && us < 1_000_000 { Some(us * 1000) } else { None }
}

#[inline(always)]
pub fn error_raw(err: i32) -> (r: usize)
    requires 1 <= err <= 4095,
    ensures r >= ERR_START, r as int + err as int == usize::MAX as int + 1,
{
    usize::MAX - err as usize + 1
}

// The native time_t ABI has a signed 64-bit second count. Relative delays
// and timers are unsigned 32-bit caller values. Widen before multiplication.
pub fn subsecond(us:u32) -> (r:(i64,i64))
    ensures
        0 <= r.0 <= 4294,
        0 <= r.1 < 1000000000,
        r.1 % 1000 == 0,
        r.0 * 1000000 + r.1 / 1000 == us as int,
{
    let seconds=us/1000000;
    let remainder=us%1000000;
    (seconds as i64,(remainder*1000) as i64)
}

pub fn remainder(status:i32,seconds:i64) -> (r:u32)
    ensures status==0 ==> r==0,
        status!=0 && seconds>=0 ==> r as int == seconds as int % 4294967296,
        seconds<0 ==> r==0
{
    if status==0 || seconds<0 {0} else {(seconds%4294967296) as u32}
}

pub fn previous_alarm(sec:i64,us:i64,fine:bool) -> (r:u32)
    ensures
        sec>=0 && 0<=us<1000000 && fine ==>
            r as int == (sec as int * 1000000 + us as int) % 4294967296,
        sec>=0 && 0<=us<1000000 && !fine ==>
            r as int == (sec as int + if us==0 {0int}else{1int}) % 4294967296,
        sec<0 || us<0 || us>=1000000 ==> r==0
{
    if sec<0 || us<0 {return 0;}
    if us>=1000000 {return 0;}
    let low=sec%4294967296;
    proof {
        use vstd::arithmetic::div_mod::{lemma_fundamental_div_mod,lemma_mod_multiples_vanish};
        let q=sec as int/4294967296;
        lemma_fundamental_div_mod(sec as int,4294967296);
        lemma_mod_multiples_vanish(q*1000000,low*1000000+us,4294967296);
        lemma_mod_multiples_vanish(q,if us==0 {low as int} else {low+1},4294967296);
        assert(sec*1000000+us==4294967296*(q*1000000)+(low*1000000+us));
    }
    let total=if fine {low*1000000+us} else if us==0 {low} else {low+1};
    (total%4294967296) as u32
}

pub fn utc_result(base:i32,status:i32)->(r:i32)
    ensures r == if base==1 && status==0 {1int}else{0int}
{
    if base==1 && status==0 {1} else {0}
}

pub struct Name {
    pub bytes:[u8;65],
    pub count:usize,
    #[allow(dead_code)]
    pub source_len:usize,
}

pub open spec fn field_len(a:Seq<u8>, n:int)->bool {
    &&& 0<=n<=a.len()
    &&& forall|i:int| 0<=i<n ==> #[trigger] a[i]!=0
    &&& n<a.len() ==> a[n]==0
}

pub fn bounded_field(src:&[u8;65])->(n:usize)
    ensures field_len(src@,n as int)
{
    let mut i=0usize;
    while i<65
        invariant i<=65, forall|j:int| 0<=j<i ==> #[trigger] src@[j]!=0,
        decreases 65-i
    {
        if src[i]==0 {return i;}
        i+=1;
    }
    i
}

/// A hostname truncates with a NUL, whereas a too-small domain buffer must
/// be rejected without writing at all. The kernel fields are bounded even
/// if a corrupted synthetic record has no terminal NUL.
pub fn materialize(src:&[u8;65], cap:usize, domain:bool)->(r:Option<Name>)
    ensures
        r.is_none() ==> domain && (exists|n:int| field_len(src@,n) && (n>=cap || n==65)),
        r.is_some() ==> {
            let t=r.unwrap();
            &&& field_len(src@,t.source_len as int)
            &&& t.count<=cap && t.count<=65
            &&& t.count==0 <==> cap==0
            &&& domain ==> (t.source_len<65 && t.source_len<cap && t.count==t.source_len+1)
            &&& t.count>0 ==> t.bytes@[t.count as int-1]==0
            &&& t.count<=t.source_len+1
            &&& t.count==cap || t.count==65 || t.count==t.source_len+1
            &&& forall|i:int| 0<=i<t.count as int-1 ==> #[trigger] t.bytes@[i]==src@[i]
        }
{
    let len=bounded_field(src);
    if domain && (len>=cap || len==65) {
        assert(exists|n:int| field_len(src@,n) && (n>=cap || n==65)) by {
            assert(field_len(src@,len as int));
        }
        return None;
    }
    let limit=if cap<65 {cap}else{65usize};
    let count=if len<limit {len+1}else{limit};
    let mut bytes=[0u8;65];
    let mut cursor=0usize;
    while cursor<64 && cursor+1<count
        invariant
            cursor<=64, count<=65, count<=len+1, count>0 ==> cursor<count,
            forall|k:int| 0<=k<cursor ==> #[trigger] bytes@[k]==src@[k],
            forall|k:int| cursor<=k<65 ==> #[trigger] bytes@[k]==0,
        decreases 65-cursor
    {
        bytes[cursor]=src[cursor];
        cursor+=1;
    }
    Some(Name{bytes,count,source_len:len})
}


/// Compare two independently observed filesystem identities, not spelling.
#[inline(always)]
pub fn same_directory(adev:u64,aino:u64,bdev:u64,bino:u64)->(r:bool)
    ensures r == (adev == bdev && aino == bino),
            !r == (adev != bdev || aino != bino),
{
    adev == bdev && aino == bino
}


// The actual syscall entry consumes this tuple. Linux sees signed directory
// descriptors, the exact two path addresses, and all 32 unsigned flag bits.
#[inline(always)]
pub fn rename_plan(oldfd:i32,old:usize,newfd:i32,new:usize,flags:u32)
 ->(r:(usize,usize,usize,usize,usize,usize))
 ensures r.0==if flags==0{264usize}else{316usize},
         r.1==oldfd as usize,r.2==old,r.3==newfd as usize,r.4==new,
         r.5 as int==flags as int,
{
 (if flags==0{264}else{316},oldfd as usize,old,newfd as usize,new,flags as usize)
}
}

verus! {
// Query uses a distinct plan and never accepts a caller's update fields.
#[inline(always)]
pub fn adjtime_plan(query: bool, sec: i64, usec: i64) -> (r: Option<(u32, i64)>)
    ensures
        query ==> r == Some((0u32, 0i64)),
        !query ==> (r.is_some() <==> sec <= 1000 && usec <= 1_000_000_000
            && i64::MIN as int <= sec as int * 1_000_000 <= i64::MAX as int
            && i64::MIN as int <= sec as int * 1_000_000 + usec as int <= i64::MAX as int),
        !query && r.is_some() ==> r.unwrap().0 == 0x8001
            && r.unwrap().1 as int == sec as int * 1_000_000 + usec as int,
{
    if query {
        return Some((0, 0));
    }
    if sec > 1000 || usec > 1_000_000_000 {
        return None;
    }
    let scaled = (sec as i128) * 1_000_000;
    if scaled < i64::MIN as i128 || scaled > i64::MAX as i128 {
        return None;
    }
    let total = scaled + (usec as i128);
    if total < i64::MIN as i128 || total > i64::MAX as i128 {
        None
    } else {
        Some((0x8001, total as i64))
    }
}

#[inline(always)]
pub fn adjtime_split(offset: i64) -> (r: (i64, i64))
    ensures 0 <= r.1 < 1_000_000,
        r.0 as int * 1_000_000 + r.1 as int == offset as int,
{
    if offset >= 0 {
        proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod(offset as int, 1_000_000); }
        (offset / 1_000_000, offset % 1_000_000)
    } else {
        // This magnitude is representable even when offset is i64::MIN.
        let magnitude = -(offset + 1);
        proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod(magnitude as int, 1_000_000); }
        (-(magnitude / 1_000_000) - 1, 999_999 - magnitude % 1_000_000)
    }
}

// Native Linux x86-64 syscall words (syscalls 159 and 305).
#[inline(always)]
pub fn timex_route(clock: i32, tx: usize) -> (p: (usize, usize, usize))
    ensures
        clock == CLOCK_REALTIME ==> p == (159usize, tx, 0usize),
        clock != CLOCK_REALTIME ==> p.0 == 305 && p.2 == tx,
        clock > 0 ==> p.1 as int == clock as int,
        clock < 0 ==> p.1 as int - usize::MAX as int - 1 == clock as int,
{
    if clock == CLOCK_REALTIME {
        (159, tx, 0)
    } else {
        // Mathematical sign extension into the native word. The complement
        // is nonnegative and representable even for the minimum signed ID.
        let word = if clock < 0 {
            usize::MAX - (-(clock + 1)) as usize
        } else {
            clock as usize
        };
        (305, word, tx)
    }
}
}
