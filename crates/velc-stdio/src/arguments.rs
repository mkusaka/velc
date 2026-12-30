//! The arguments of a printf, and what the program promises about them.
#![allow(clippy::needless_lifetimes)] // as the verifier reads them
use super::super::caller::{Room, limited, look, show};
#[cfg(verus_keep_ghost)]
use super::super::caller::{layouts, lendable, pointing};
use super::super::format_grammar::{BIG_L, H, HH, J, L, LL, PLAIN, T, Z};
use super::super::streams::__errno_location;
use super::{EINVAL, Res, Significand, VaList};
use vstd::prelude::*;

unsafe extern "C" {
    fn strerror(e: i32) -> *const u8;
}

verus! {

global layout u16 is size==2,align==2;
global layout u32 is size==4,align==4;
global layout u64 is size==8,align==8;
global layout i32 is size==4,align==4;
/// The arguments that are not taken yet. A copy of the list that the program gave.
#[repr(transparent)]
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
    /// # Safety
    /// The caller lends one initialized cursor until it has been copied.
    #[inline(always)]
    pub(super) unsafe fn copy_from(args:*const Self)->Self
        requires pointing(args as *mut Self),
    {
        let cells=unsafe{show(args,1)};
        look(args,0,Ghost(1),cells).again()
    }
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

/// The text for the error number of this thread.
#[verifier::external_body]
#[inline(always)]
pub(super) fn error_text()->(r:*const u8)
    ensures lendable(r as *mut u8,1),
{
    // SAFETY: the runtime owns one slot for each thread.
    unsafe{strerror(*__errno_location())}
}
/// Its first `most` bytes.
#[inline(always)]
pub(super) fn message<'a>(most:usize)->(r:&'a [u8])
    ensures r.len()<=most,
{
    // SAFETY: a string that ends and does not change before the next `strerror`.
    unsafe{limited(error_text(),most)}
}
/// The object of a long double, for `fits`. No format has this length.
pub(super) spec const LONG_DOUBLE:u8=255;
/// The bytes of an integer for `%n`, and none if nothing is stored.
spec fn extent(len:u8)->int {
    if len==HH {1} else if len==H {2} else if len==PLAIN {4}
    else if len==L || len==LL || len==J || len==Z || len==T {8} else if len==LONG_DOUBLE {16} else {0}
}
/// An integer of the size that `len` names can be here.
pub(super) closed spec fn fits(p:*const u8,len:u8)->bool {
    extent(len)>0 ==> p@.addr!=0 && p@.addr as int%extent(len)==0 && p@.addr+extent(len)<=usize::MAX
}
/// A pointer has the size of a long integer.
pub(super) proof fn fits_pointer(p:*const u8)
    requires fits(p,L),
    ensures lendable(p as *mut u8 as *mut *mut u8,1),
{layouts();}
/// A character of a wide string has the size of an `int`.
pub(super) proof fn fits_wide(p:*const u8)
    requires fits(p,PLAIN),
    ensures lendable(p as *mut u8 as *mut i32,1),vstd::layout::align_of::<i32>()==4,
{layouts();}
/// The first byte of a string.
pub(super) proof fn fits_byte(p:*const u8)
    requires fits(p,HH),
    ensures lendable(p as *mut u8,1),
{layouts();}
/// The units that a wide scan stores need no more alignment than `malloc` gives.
pub(super) proof fn units()
    ensures vstd::layout::align_of::<i32>()==4,vstd::layout::align_of::<u8>()==1,
{layouts();}
/// What the program promises about an argument that leads to an object.
///
/// # Safety
/// The program gave an object of the size that `len` names. That of a wide string is the
/// size of an `int`, and that of a string is one byte. So the address is not null and a
/// multiple of the alignment of its type. Nothing here can show that of a variable
/// argument, so it stays an assumption: where it does not hold, false follows.
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn promised(p:*const u8,Ghost(len):Ghost<u8>)
    ensures fits(p,len),
{let _=p;}
/// A string of the program has a first byte, unless nobody reads one.
///
/// # Safety
/// As for `promised`, if `most` is not zero.
#[inline(always)]
pub(super) unsafe fn text_promised(p:*const u8,Ghost(most):Ghost<usize>)
    requires most==0 || p@.addr!=0,
    ensures most==0 || pointing(p as *mut u8),
{
    unsafe{promised(p,Ghost(if most==0 {BIG_L} else {HH}))};
    proof {if most!=0 {fits_byte(p);}}
}
/// Stores what `%n` asks for.
///
/// # Safety
/// As for `promised`, and nobody else uses the object.
pub(super) unsafe fn save_count(p:*const u8,len:u8,count:usize)->(r:Res)
    ensures r.is_err() ==> r==Err::<(),i32>(EINVAL),
{
    unsafe{promised(p,Ghost(len))};
    proof {layouts();}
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
