//! Checked transfer and lifecycle decisions used by the static stdio runtime.
use vstd::prelude::*;

verus! {

// C getw/putw observe completion of exactly one machine int. A partial
// or absent item is not a word even when its initial bytes were written.
#[inline(always)]
pub fn word_input(items:usize,value:i32)->(r:i32)
    ensures r==if items==1 {value}else{-1i32}
{if items==1{value}else{-1}}
#[inline(always)]
pub fn word_output(items:usize)->(r:i32)
    ensures r==if items==1 {0i32}else{-1i32}
{if items==1{0}else{-1}}

pub const EVENT_OK:u8=0;
pub const EVENT_EOF:u8=1;
pub const EVENT_ERR:u8=2;
pub const EVENT_WRITE_ZERO:u8=3;

pub struct Transfer {
    pub done: usize,
    pub event: u8,
}

#[verifier::external_body]
#[inline(always)]
unsafe fn transfer_tail(fd:i32,p:*mut u8,at:usize,cap:usize,writing:bool)->(r:isize)
    requires fd>=0,at<cap<=isize::MAX
    ensures r <= cap-at
{
    // C supplies a live window; Linux read/write returns a nonnegative
    // count no larger than the requested length, or a negative error.
    // The retry may block or be interrupted indefinitely.
    unsafe{super::streams::sys_transfer(fd,p.add(at),cap-at,writing)}
}

#[inline(always)]
pub unsafe fn transfer(
    fd:i32, p:*mut u8, cap:usize, writing:bool, was_eof:bool,
)->(r:Transfer)
    requires fd>=0, cap<=isize::MAX,
    ensures r.done<=cap,
            r.event==EVENT_OK <==> r.done==cap,
            r.event==EVENT_EOF ==> !writing,
            r.event==EVENT_WRITE_ZERO ==> writing,
            r.event<=EVENT_WRITE_ZERO,
            (!writing && was_eof && cap!=0) ==> r.done==0 && r.event==EVENT_EOF,
{
    let mut at=0;
    if !writing && was_eof && cap!=0{
        return Transfer{done:0,event:EVENT_EOF};
    }
    while at<cap
        invariant fd>=0,at<=cap<=isize::MAX,
                  !writing && was_eof ==> cap==0,
        decreases cap-at,
    {
        let bytes=unsafe{transfer_tail(fd,p,at,cap,writing)};
        if bytes<0 {return Transfer{done:at,event:EVENT_ERR}}
        if bytes==0 {
            return Transfer{done:at,event:if writing{EVENT_WRITE_ZERO}else{EVENT_EOF}}
        }
        at+=bytes as usize;
    }
    Transfer{done:at,event:EVENT_OK}
}

#[inline(always)]
pub fn accepts_fd(fd:i32, access:u8, required:u8)->(yes:bool)
    ensures yes == (fd>=0 && (access & required)!=0)
{
    fd>=0 && access & required != 0
}

#[inline(always)]
pub fn close_plan(fd:i32, owned:bool)->(r:Option<(i32,bool)>)
    ensures r.is_none() == (fd<0),
            r.is_some() ==> r.unwrap().0==fd && r.unwrap().1==owned,
{
    if fd<0{None}else{Some((fd,owned))}
}

#[inline(always)]
pub fn update_status(eof:bool,error:bool,event:u8)->(r:(bool,bool))
    requires event<=EVENT_WRITE_ZERO,
    ensures r.0==(eof || event==EVENT_EOF),
            r.1==(error || event==EVENT_ERR || event==EVENT_WRITE_ZERO),
{
    (eof || event==EVENT_EOF,error || event==EVENT_ERR || event==EVENT_WRITE_ZERO)
}

#[inline(always)]
pub fn cleanup_plan(created_fd:bool,alloc_ok:bool,configured:bool)->(r:(bool,bool))
    ensures
        r.0==(created_fd && (!alloc_ok || !configured)),
        r.1==(alloc_ok && !configured),
{
    // A descriptor created by fopen belongs to us. A descriptor provided
    // to fdopen stays with its caller until the FILE setup succeeds.
    let success=alloc_ok&&configured;
    (!success&&created_fd,!success&&alloc_ok)
}

}

verus! {
#[inline(always)]
pub(super) fn close_route(owned:bool,popen:bool)->(r:(bool,bool,bool))
 ensures r.0==owned,r.1==popen,r.2==!popen,
    !r.0 && !r.1 ==> r.2,
    r.0 && !r.2 ==> r.1
{(owned,popen,!popen)}
}
