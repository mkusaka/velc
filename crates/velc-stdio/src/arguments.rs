//! The arguments of a printf, and what the program promises about them.
#![allow(clippy::needless_lifetimes)] // as the verifier reads them
use super::super::caller::{Cells, Room, length, prefix};
#[cfg(verus_keep_ghost)]
use super::super::caller::{bounded, content, holds};
use super::super::format_grammar::{BIG_L, H, HH, J, L, LL, PLAIN, T, Z};
use super::super::streams::__errno_location;
use super::{EINVAL, Res, Significand, VaList};
use core::slice;
use vstd::prelude::*;

unsafe extern "C" {
    fn strerror(e: i32) -> *const u8;
}

verus! {

/// The arguments that are not taken yet. A copy of the list that the program gave.
#[verifier::external_body]
pub(super) struct Args(VaList);
/// Each function takes the next argument. A register that is not one is an error.
///
/// # Safety
/// The format names an argument of this kind here, and the program gave it.
impl Args {
    #[verifier::external_body]
    #[inline(always)]
    pub(super) unsafe fn int(&mut self)->Result<i32,i32> {self.0.int()}
    #[verifier::external_body]
    #[inline(always)]
    pub(super) unsafe fn word(&mut self)->Result<u64,i32> {self.0.word()}
    #[verifier::external_body]
    #[inline(always)]
    pub(super) unsafe fn pointer(&mut self)->Result<*const u8,i32> {self.0.pointer()}
    #[verifier::external_body]
    #[inline(always)]
    pub(super) unsafe fn double_bits(&mut self)->Result<u64,i32> {self.0.double_bits()}
    #[verifier::external_body]
    #[inline(always)]
    pub(super) unsafe fn long_double_bits(&mut self)->(Significand,u16) {self.0.long_double_bits()}
    /// The same arguments from the next one on.
    #[verifier::external_body]
    #[inline(always)]
    fn again(&self)->Self {Self(self.0)}
    /// Argument `position`, counted from the next one, which stays the next one. All
    /// up to it are pointers.
    pub(super) unsafe fn distant(&self,position:u8)->Result<*const u8,i32> {
        let mut args=self.again();
        let mut i=1;
        while i<position
            decreases position-i,
        {
            let _=unsafe{args.pointer()};
            i+=1;
        }
        unsafe{args.pointer()}
    }
}

/// `n` bytes that this call may read.
#[verifier::external_body]
#[inline(always)]
fn view<'a>(at:*const u8,n:usize,Tracked(cells):Tracked<&'a Cells<u8>>)->(r:&'a [u8])
    requires holds(*cells,at as *mut u8,n as int),forall |i:int| 0<=i<n ==> (#[trigger] cells.map[i]).is_init(),
    ensures r@==content(*cells,n as int),
{
    // SAFETY: the precondition; an object has at most `isize::MAX` bytes.
    unsafe{slice::from_raw_parts(at,n)}
}
/// The string of an argument, or its first `most` bytes.
///
/// # Safety
/// As for `caller::prefix`.
#[inline(always)]
pub(super) unsafe fn string<'a>(at:*const u8,most:usize)->(r:&'a [u8])
    ensures r.len()<=most,forall |i:int| 0<=i<r.len() ==> #[trigger] r@[i]!=0,
{
    let (n,cells)=unsafe{prefix(at,most)};
    let len=length(at,most,n,cells);
    view(at,len,cells)
}
/// The text for the error number of this thread.
#[verifier::external_body]
#[inline(always)]
pub(super) fn error_text()->*const u8 {
    // SAFETY: the runtime owns one slot for each thread.
    unsafe{strerror(*__errno_location())}
}
/// Its first `most` bytes.
#[inline(always)]
pub(super) fn message<'a>(most:usize)->(r:&'a [u8])
    ensures r.len()<=most,
{
    // SAFETY: a string that ends and does not change before the next `strerror`.
    unsafe{string(error_text(),most)}
}
/// Stores what `%n` asks for.
///
/// # Safety
/// The program gave an object of the size that `len` names, and nobody else uses it.
pub(super) unsafe fn save_count(p:*const u8,len:u8,count:usize)->(r:Res)
    ensures r.is_err() ==> r==Err::<(),i32>(EINVAL),
{
    match len {
        HH=>{
            let mut to=unsafe{Room::new(p as *mut u8,1)};
            to.set(0,count as u8);
        }
        H=>{
            let mut to=unsafe{Room::new(p as *mut u16,1)};
            to.set(0,count as u16);
        }
        PLAIN=>{
            let mut to=unsafe{Room::new(p as *mut u32,1)};
            to.set(0,count as u32);
        }
        L|LL|J|Z|T=>{
            let mut to=unsafe{Room::new(p as *mut u64,1)};
            to.set(0,count as u64);
        }
        // The reference takes the pointer and stores nothing.
        BIG_L=>{}
        _=>return Err(EINVAL),
    }
    Ok(())
}
}
impl Args {
    /// # Safety
    /// `args` is a list that stays as it is during the call.
    #[inline(always)]
    pub(super) unsafe fn new(args: *const VaList) -> Self {
        // SAFETY: the contract.
        Self(unsafe { args.read() })
    }
}
