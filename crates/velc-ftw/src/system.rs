//! The C functions that a walk needs. Each function here is one of them, with a contract
//! that says which strings and objects it gets.
use super::{caller::Text, chain::Stat, path::Path};
use core::{
    ffi::{c_char, c_void},
    ptr::{NonNull, null_mut},
};
use vstd::prelude::*;

#[cfg(target_arch = "x86_64")]
const DIRECTORY: i32 = 0x10000;
#[cfg(target_arch = "aarch64")]
const DIRECTORY: i32 = 0x4000;
#[repr(C)]
pub struct Ftw {
    base: i32,
    level: i32,
}
#[repr(C)]
struct Dirent {
    ino: u64,
    off: i64,
    len: u16,
    kind: u8,
    name: [u8; 256],
}
const _: () = assert!(core::mem::offset_of!(Dirent, name) == 19);
pub type Plain = unsafe extern "C" fn(*const c_char, *const c_void, i32) -> i32;
pub type Extended = unsafe extern "C" fn(*const c_char, *const c_void, i32, *mut Ftw) -> i32;
pub enum Kind {
    Plain(Plain),
    Extended(Extended),
}
unsafe extern "C" {
    safe fn __errno_location() -> *mut i32;
    fn stat(p: *const u8, s: *mut Stat) -> i32;
    fn lstat(p: *const u8, s: *mut Stat) -> i32;
    fn dirfd(d: *mut c_void) -> i32;
    fn fstat(fd: i32, s: *mut Stat) -> i32;
    fn opendir(p: *const u8) -> *mut c_void;
    fn readdir(d: *mut c_void) -> *mut Dirent;
    fn closedir(d: *mut c_void) -> i32;
    fn telldir(d: *mut c_void) -> i64;
    fn seekdir(d: *mut c_void, n: i64);
    fn open(p: *const c_char, f: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn chdir(p: *const u8) -> i32;
    fn fchdir(fd: i32) -> i32;
}

verus! {

/// errno of this thread. Nothing is claimed about its value.
#[verifier::external_body]
#[inline]
pub fn err() -> i32 {
    // SAFETY: errno of this thread.
    unsafe { __errno_location().read() }
}

#[verifier::external_body]
#[inline]
pub fn seterr(e: i32) {
    // SAFETY: errno of this thread.
    unsafe { __errno_location().write(e) }
}

/// A directory stream that only its owner has.
#[repr(transparent)]
#[verifier::external_body]
pub struct Dir(NonNull<c_void>);

impl Dir {
    #[verifier::external_body]
    #[inline(always)]
    pub fn open(path: &Path) -> Option<Self>
        requires path.wf(),
    {
        // SAFETY: the path is a string.
        NonNull::new(unsafe { opendir(path.start()) }).map(Self)
    }

    /// The name of the next entry. It is there until the next call.
    #[verifier::external_body]
    #[inline(always)]
    pub fn read(&mut self) -> Option<Text<'_, u8>> {
        // SAFETY: the stream is open, and nobody else has it.
        let e = unsafe { readdir(self.0.as_ptr()) };
        if e.is_null() {
            return None;
        }
        // SAFETY: an entry has a string, and the borrow ends before the next call.
        Some(unsafe { Text::bytes((&raw const (*e).name).cast()) })
    }

    /// What kind of file the stream is.
    #[verifier::external_body]
    #[inline(always)]
    pub fn status(&self, to: &mut Stat) -> bool {
        // SAFETY: the stream is open, and the object has the size of struct stat.
        unsafe { fstat(dirfd(self.0.as_ptr()), to) == 0 }
    }

    #[verifier::external_body]
    #[inline(always)]
    pub fn tell(&self) -> i64 {
        // SAFETY: the stream is open.
        unsafe { telldir(self.0.as_ptr()) }
    }

    #[verifier::external_body]
    #[inline(always)]
    pub fn seek(&mut self, to: i64) {
        // SAFETY: the stream is open, and nobody else has it.
        unsafe { seekdir(self.0.as_ptr(), to) }
    }

    #[verifier::external_body]
    #[inline(always)]
    pub fn close(self) {
        // SAFETY: the stream is open, and this was its only owner.
        unsafe { closedir(self.0.as_ptr()) };
    }
}

/// The file at the path, or the link itself. False with errno if there is none.
#[verifier::external_body]
#[inline(always)]
pub fn look(path: &Path, link: bool, to: &mut Stat) -> bool
    requires path.wf(),
{
    // SAFETY: a string, and an object of the size of struct stat.
    unsafe { (if link { lstat(path.start(), to) } else { stat(path.start(), to) }) == 0 }
}

/// Goes to the directory at the path.
#[verifier::external_body]
#[inline(always)]
pub fn enter(path: &Path) -> bool
    requires path.wf(),
{
    // SAFETY: a string.
    unsafe { chdir(path.start()) == 0 }
}

#[verifier::external_body]
#[inline(always)]
pub fn enter_root() -> bool {
    // SAFETY: a constant string.
    unsafe { chdir(c"/".as_ptr().cast()) == 0 }
}

/// A descriptor of the directory where the walk began, which only its owner has.
#[repr(transparent)]
#[verifier::external_body]
pub struct Here(i32);

impl Here {
    #[verifier::external_body]
    #[inline(always)]
    pub fn new() -> Option<Self> {
        // SAFETY: a constant string.
        let fd = unsafe { open(c".".as_ptr(), 0x80000 | DIRECTORY | 0x200000) };
        if fd < 0 { None } else { Some(Self(fd)) }
    }

    /// Goes to this directory again.
    #[verifier::external_body]
    #[inline(always)]
    pub fn go_back(&self) -> bool {
        // SAFETY: no memory is used.
        unsafe { fchdir(self.0) == 0 }
    }

    #[verifier::external_body]
    #[inline(always)]
    pub fn leave(self) {
        // SAFETY: the descriptor is open, and this was its only owner.
        unsafe { close(self.0) };
    }
}

/// The function of the C caller.
#[repr(transparent)]
#[verifier::external_body]
pub struct Callback(pub Kind);

impl Callback {
    /// What it says about this file. That may be anything.
    #[verifier::external_body]
    #[inline(always)]
    pub fn visit(&self, path: &Path, metadata: &Stat, typ: i32, base: i32, level: i32) -> i32
        requires path.wf(),
    {
        let mut data = Ftw { base, level };
        let m = (&raw const *metadata).cast();
        // SAFETY: the caller of ftw gave a function that takes a string and these
        // objects, which it neither changes nor keeps.
        unsafe {
            match self.0 {
                Kind::Plain(f) => f(path.start().cast(), m, typ),
                Kind::Extended(f) => f(path.start().cast(), m, typ, &raw mut data),
            }
        }
    }
}

}

unsafe extern "C" {
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
}
/// The walk holds descriptors, so it is no cancellation point. The callback runs
/// with cancellation disabled too.
#[inline(always)]
pub fn uncancelled<T>(run: impl FnOnce() -> T) -> T {
    let mut state = 0;
    // SAFETY: a live local word.
    unsafe { pthread_setcancelstate(1, &raw mut state) };
    let r = run();
    // SAFETY: the state that the call above returned.
    unsafe { pthread_setcancelstate(state, null_mut()) };
    r
}
