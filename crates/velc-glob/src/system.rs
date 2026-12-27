//! The C functions that glob needs. Each function here is one of them, with a contract that
//! says which strings and objects it gets.
use super::{caller::Text, path::Path};
use core::ffi::{c_char, c_void};
use vstd::prelude::*;

pub type ErrFn = unsafe extern "C" fn(*const u8, i32) -> i32;
#[repr(C)]
struct Entry {
    ino: u64,
    off: i64,
    len: u16,
    kind: u8,
    name: [u8; 256],
}
unsafe extern "C" {
    fn opendir(p: *const u8) -> *mut c_void;
    fn readdir(d: *mut c_void) -> *mut Entry;
    fn closedir(d: *mut c_void) -> i32;
    fn fnmatch(a: *const u8, b: *const u8, flags: i32) -> i32;
    fn stat(p: *const u8, s: *mut Status) -> i32;
    fn lstat(p: *const u8, s: *mut Status) -> i32;
    fn strndup(p: *const c_char, n: usize) -> *mut c_char;
    fn free(p: *mut c_void);
    safe fn __errno_location() -> *mut i32;
}
#[cfg(target_arch = "x86_64")]
const STAT_MODE: usize = 6;
#[cfg(target_arch = "aarch64")]
const STAT_MODE: usize = 4;
/// struct stat, as words.
#[repr(C, align(8))]
struct Status([u32; 36]);

verus! {
/// A directory stream that only its owner has.
#[repr(transparent)]
#[verifier::external_body]
pub struct Dir(*mut c_void);
/// A copy of a component, which only its owner has.
#[repr(transparent)]
#[verifier::external_body]
pub struct Pattern(*mut c_char);
/// errno of this thread. A thread has one of these at a time only by convention; a value
/// that was stored may change at every call of C.
#[repr(transparent)]
#[verifier::external_body]
pub struct Errno(*mut i32);
impl Dir {
    /// The directory at the path, or the current one.
    #[verifier::external_body]
    #[inline(always)]
    pub fn open(path:&Path,here:bool)->Option<Self>
        requires path.wf()
    {
        // SAFETY: the path is a string.
        let d=unsafe {opendir(if here {c".".as_ptr().cast()} else {path.start()})};
        if d.is_null() {None} else {Some(Self(d))}
    }
    /// The type and the name of the next entry. The name is there until the next call.
    #[verifier::external_body]
    #[inline(always)]
    pub fn read(&mut self)->Option<(u8,Text<'_,u8>)>
    {
        // SAFETY: the stream is open, and nobody else has it.
        let e=unsafe {readdir(self.0)};
        if e.is_null() {return None;}
        // SAFETY: an entry has a type and a string, and the borrow ends before the next call.
        Some(unsafe {((*e).kind,Text::bytes((&raw const (*e).name).cast()))})
    }
    #[verifier::external_body]
    #[inline(always)]
    pub fn close(self)
    {
        // SAFETY: the stream is open, and this was its only owner.
        unsafe {closedir(self.0)};
    }
}
impl Pattern {
    /// A copy of the text up to its first zero, if there is memory.
    #[verifier::external_body]
    #[inline(always)]
    pub fn new(text:&[u8])->Option<Self>
    {
        // SAFETY: no byte behind the slice is read.
        let p=unsafe {strndup(text.as_ptr().cast(),text.len())};
        if p.is_null() {None} else {Some(Self(p))}
    }
    #[verifier::external_body]
    #[inline(always)]
    pub fn matches(&self,name:&Text<'_,u8>,flags:i32)->bool
    {
        // SAFETY: both are strings.
        unsafe {fnmatch(self.0.cast(),name.pointer(),flags)==0}
    }
    #[verifier::external_body]
    #[inline(always)]
    pub fn free(self)
    {
        // SAFETY: the copy is a block of the allocator, and this was its only owner.
        unsafe {free(self.0.cast())}
    }
}
impl Errno {
    #[verifier::external_body]
    #[inline(always)]
    pub fn new()->Self {Self(__errno_location())}
    #[verifier::external_body]
    #[inline(always)]
    pub fn get(&self)->i32
    {
        // SAFETY: errno of this thread.
        unsafe {*self.0}
    }
    #[verifier::external_body]
    #[inline(always)]
    pub fn set(&mut self,e:i32)
    {
        // SAFETY: errno of this thread.
        unsafe {*self.0=e}
    }
}
/// The mode of the file at the path, behind symbolic links.
#[verifier::external_body]
#[inline(always)]
pub fn mode(path:&Path)->Option<u32>
    requires path.wf()
{
    let mut s=Status([0;36]);
    // SAFETY: a string, and an object of the size of struct stat.
    if unsafe {stat(path.start(),&mut s)}==0 {Some(s.0[STAT_MODE])} else {None}
}
/// Whether there is a file or a symbolic link.
#[verifier::external_body]
#[inline(always)]
pub fn there(path:&Path)->bool
    requires path.wf()
{
    let mut s=Status([0;36]);
    // SAFETY: a string, and an object of the size of struct stat.
    unsafe {lstat(path.start(),&mut s)==0}
}
/// The function of the C caller for errors.
#[repr(transparent)]
#[verifier::external_body]
pub struct Handler(pub ErrFn);
impl Handler {
    /// What it says about this error of the path. That may be anything.
    #[verifier::external_body]
    #[inline(always)]
    fn ask(&self,path:&Path,e:i32)->i32
        requires path.wf()
    {
        // SAFETY: the caller of glob gave a function that takes a string and a number.
        unsafe {(self.0)(path.start(),e)}
    }
}
/// The function of the C caller, if there is one, and whether every error ends the call.
pub struct Report {pub call:Option<Handler>,pub always:bool}
impl Report {
    /// Whether this error of the path ends the call. The function hears of it in any case.
    #[inline(always)]
    pub fn stop(&self,path:&Path,e:i32)->(r:bool)
        requires path.wf()
        ensures self.always ==> r,self.call is None ==> r==self.always
    {
        let wanted=match &self.call {Some(f)=>f.ask(path,e)!=0,None=>false};
        wanted||self.always
    }
}
}
