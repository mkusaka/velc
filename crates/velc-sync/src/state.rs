//! A lock word uses the low 31 bits for the reader count or an exclusive
//! sentinel. The high bit advertises possible kernel sleepers. Successful
//! CAS operations are the linearization points; state proofs below describe a
//! single transition, not scheduler fairness or an x86 memory-model proof.
use vstd::prelude::*;

verus! {
pub(super) const EXCLUSIVE:u32=0x7fff_ffff;
pub(super) const BLOCKED:u32=0x8000_0000;
pub(super) const BUSY:i32=16;
pub(super) const AGAIN:i32=11;
pub(super) const INVALID:i32=22;
pub(super) const TIMED_OUT:i32=110;

pub(super) open spec fn holders(word:u32)->int {
    if word>=BLOCKED {word as int - BLOCKED} else {word as int}
}

#[inline(always)]
fn count(word:u32)->(n:u32)
    ensures n as int==holders(word),n<=EXCLUSIVE
{
    if word>=BLOCKED { word-BLOCKED } else { word }
}

/// A reader never enters a writer state or overflows into the writer
/// sentinel. An exclusive acquisition consumes only an empty word.
#[inline(always)]
pub(super) fn attempt(word:u32,writer:bool)->(r:Result<u32,i32>)
    ensures
        r.is_err() && r.unwrap_err()==BUSY <==>
            (writer && word!=0) || (!writer && holders(word)==EXCLUSIVE),
        r.is_err() && r.unwrap_err()==AGAIN <==>
            !writer && holders(word)==EXCLUSIVE-1,
        r.is_err() ==> r.unwrap_err()==BUSY || r.unwrap_err()==AGAIN,
        r.is_ok() && writer ==> word==0 && r.unwrap()==EXCLUSIVE,
        r.is_ok() && !writer ==> {
            &&& holders(r.unwrap())==holders(word)+1
            &&& 0<holders(r.unwrap())<EXCLUSIVE
            &&& (word>=BLOCKED)==(r.unwrap()>=BLOCKED)
        }
{
    if writer {
        return if word==0 {Ok(EXCLUSIVE)} else {Err(BUSY)};
    }
    let n=count(word);
    if n==EXCLUSIVE {Err(BUSY)}
    else if n==EXCLUSIVE-1 {Err(AGAIN)}
    else {Ok(word+1)}
}

#[inline(always)]
pub(super) fn leave(word:u32)->(r:Option<(u32,bool)>)
    ensures
        r.is_none()<==>holders(word)==0,
        r.is_some() ==> {
            let (next,wake)=r.unwrap();
            &&& (next==0)==(holders(word)==1 || holders(word)==EXCLUSIVE)
            &&& next!=0 ==> holders(next)+1==holders(word)
            &&& next!=0 ==> (next>=BLOCKED)==(word>=BLOCKED)
            &&& wake==(next==0 && word>=BLOCKED)
        }
{
    let n=count(word);
    if n==0 {None}
    else if n==1 || n==EXCLUSIVE {Some((0,word>=BLOCKED))}
    else {Some((word-1,false))}
}

#[inline(always)]
pub(super) fn announce(word:u32)->(next:u32)
    ensures next>=BLOCKED,holders(next)==holders(word),
        word>=BLOCKED ==> next==word
{
    if word<BLOCKED { word+BLOCKED } else { word }
}

/// The high bit can never turn a held lock into an empty one. Sleeping
/// after publishing it therefore cannot bypass a conflicting owner.
proof fn announcement_preserves_conflict(word:u32,writer:bool,next:u32)
    requires next>=BLOCKED,holders(next)==holders(word),
        (writer && word!=0) || (!writer && holders(word)==EXCLUSIVE)
    ensures (writer && next!=0) || (!writer && holders(next)==EXCLUSIVE)
{}

#[inline(always)]
pub(super) fn sharing(mode:i32)->(r:Option<u32>)
    ensures
        r.is_some()==(mode==0 || mode==1),
        r.is_some() ==> r.unwrap() as int==mode as int*128
{
    match mode {0=>Some(0),1=>Some(128),_=>None}
}

#[inline(always)]
pub(super) fn command(shared:u32,wake:bool)->(r:usize)
    ensures
        shared==0 ==> r==if wake {129usize}else{393usize},
        shared==128 ==> r==if wake {1usize}else{265usize}
{
    let private=if shared==0{128usize}else{0};
    // FUTEX_WAKE or FUTEX_WAIT_BITSET | FUTEX_CLOCK_REALTIME.
    private+if wake {1}else{265}
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
pub(super) fn deadline(sec:i64,nsec:i64)->(r:i32)
    ensures r==if nsec<0 || nsec>=1000000000 {INVALID}
               else if sec<0 {TIMED_OUT}else{0i32}
{
    if nsec<0 || nsec>=1000000000 {INVALID}
    else if sec<0 {TIMED_OUT} else {0}
}

/// A transient interruption, changed expected word, or successful wake must
/// retry the lock operation. Do not write the calling thread's errno.
#[inline(always)]
#[allow(clippy::manual_range_contains)]
pub(super) fn waited(r:isize)->(code:i32)
    ensures
        r==0 || r== -4 || r== -11 ==> code==0,
        -4095<=r<0 && r!= -4 && r!= -11 ==> code as int== -(r as int),
        0<=code<=4095
{
    if r==0 || r== -4 || r== -11 {0}
    else if r<0 && r>= -4095 {-(r as i32)}
    else {INVALID}
}
}
verus! {
pub(super) enum Intent {
    Acquire(u32),
    Sleep(u32),
    Return(i32),
}

pub(super) open spec fn conflict(word:u32,writer:bool)->bool {
    (writer && word!=0) || (!writer && holders(word)==EXCLUSIVE)
}

#[inline(always)]
pub(super) fn choose(word:u32,writer:bool,blocking:bool)->(r:Intent)
    ensures
        matches!(r,Intent::Sleep(_)) <==> blocking && conflict(word,writer),
        match r {
            Intent::Acquire(next) => if writer {word==0 && next==EXCLUSIVE}
                else {0<holders(next)<EXCLUSIVE && holders(next)==holders(word)+1 &&
                      (word>=BLOCKED)==(next>=BLOCKED)},
            Intent::Sleep(next) => next>=BLOCKED && holders(next)==holders(word)
                && conflict(next,writer),
            Intent::Return(code) =>
                (code==BUSY && !blocking && conflict(word,writer)) ||
                (code==AGAIN && !writer && holders(word)==EXCLUSIVE-1),
        }
{
    match attempt(word,writer) {
        Ok(next)=>Intent::Acquire(next),
        Err(code)=>{
            if !blocking || code!=BUSY {return Intent::Return(code);}
            let marked=announce(word);
            proof {announcement_preserves_conflict(word,writer,marked);}
            Intent::Sleep(marked)
        }
    }
}

/// Native pthread_rwlockattr_t is two 32-bit slots. Only the first is
/// interpreted by this profile. A successful update leaves the tail intact;
/// a rejected process-shared mode must not change the object at all.
#[repr(C)]
pub struct Attribute {
    pub shared:u32,
    pub reserved:u32,
}

#[inline(always)]
pub(super) fn fresh_attribute()->(r:Attribute)
    ensures r.shared==0 && r.reserved==0
{
    Attribute{shared:0,reserved:0}
}

#[inline(always)]
pub(super) fn configure(a:&mut Attribute,mode:i32)->(rc:i32)
    ensures
        final(a).reserved==old(a).reserved,
        mode==0 || mode==1 ==> rc==0 && final(a).shared as int==mode as int,
        mode!=0 && mode!=1 ==> rc==INVALID && final(a).shared==old(a).shared,
{
    if sharing(mode).is_none(){return INVALID;}
    a.shared=mode as u32;
    0
}

#[inline(always)]
pub(super) fn shared_value(a:&Attribute)->(mode:i32)
    ensures
        a.shared<=2147483647 ==> mode as int==a.shared as int,
        a.shared>2147483647 ==> mode as int==a.shared as int-4294967296
{
    if a.shared<=2147483647 {a.shared as i32}
    else {(a.shared as i64-4294967296) as i32}
}

// For this ABI destruction is exactly a successful no-op: it is not a
// check that the application has released every live reader or waiter.
// Neither opaque object is dereferenced; raw pointer argument width and the
// named exports are checked by the independently compiled C clients.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_rwlockattr_destroy")]
pub unsafe extern "C" fn pthread_rwlockattr_destroy(_a:*mut Attribute)->(rc:i32)
    ensures rc==0
{
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_rwlock_destroy")]
pub unsafe extern "C" fn pthread_rwlock_destroy(_lock:*mut u8)->(rc:i32)
    ensures rc==0
{
    0
}

}
