use crate::caller::{Room, head, tail};
use crate::checks::{self, Cursor, Fetch};
use crate::errno::Errno;
use crate::io::{entries, errno, raw, ret, stat_mode};
use crate::lifecycle::{self as state, DirMeta, Position};
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
use velc_lock::sleeping::Lock;
use vstd::prelude::*;

#[cfg(kani)]
#[path = "../../../verification/bounded/directory.rs"]
mod bounded;

// O_CLOEXEC | O_DIRECTORY | O_LARGEFILE
#[cfg(target_arch = "x86_64")]
const OPEN_FLAGS: c_int = 0x98000;
#[cfg(target_arch = "aarch64")]
const OPEN_FLAGS: c_int = 0xa4000;

unsafe extern "C" {
    safe fn calloc(items: usize, count: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn fstat(fd: c_int, output: *mut c_void) -> c_int;
    safe fn lseek(fd: c_int, offset: i64, whence: c_int) -> i64;
}

#[repr(C)]
pub struct Dirent {
    ino: u64,
    off: i64,
    pub(super) reclen: u16,
    kind: u8,
    /// A few file systems have longer names, which run past the end.
    pub(super) name: [c_char; 256],
}

#[repr(C)]
pub struct Dir {
    pub(super) meta: DirMeta,
    pub(super) bytes: checks::Buffer,
    /// Of readdir_r, rewinddir and seekdir.
    lock: Lock,
}

const _: () = assert!(size_of::<Dirent>() == 280);
const _: () =
    assert!(align_of::<Dirent>() == 8 && core::mem::offset_of!(Dirent, name) == checks::HEADER);
const _: () =
    assert!(core::mem::offset_of!(Dirent, reclen) == 16 && core::mem::offset_of!(Dirent, off) == 8);
const _: () = assert!(size_of::<DirMeta>() == 24 && align_of::<DirMeta>() == 8);
const _: () =
    assert!(core::mem::offset_of!(DirMeta, tell) == 0 && core::mem::offset_of!(DirMeta, fd) == 8);
const _: () =
    assert!(core::mem::offset_of!(DirMeta, pos) == 12 && core::mem::offset_of!(DirMeta, end) == 16);
const _: () = assert!(size_of::<Dir>() == 2080 && core::mem::offset_of!(Dir, bytes) == 24);
const _: () = assert!(core::mem::offset_of!(Dir, meta) == 0);

#[inline]
fn new_dir(fd: c_int) -> *mut Dir {
    if fd < 0 {
        errno(checks::EBADF);
        return ptr::null_mut();
    }
    // SAFETY: null, or a new block of this size. It is aligned, and zeros are a stream.
    match unsafe { calloc(1, size_of::<Dir>()).cast::<Dir>().as_mut() } {
        Some(d) => {
            d.meta = state::initial(fd);
            &raw mut *d
        }
        None => ptr::null_mut(),
    }
}

/// # Safety
/// path is a valid readable NUL-terminated string. The returned handle
/// belongs to the caller and must be closed exactly once.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn opendir(path: *const c_char) -> *mut Dir {
    // A cancellation point, like the close in closedir.
    let fd = unsafe { open(path, OPEN_FLAGS) };
    if fd < 0 {
        return ptr::null_mut();
    }
    let p = new_dir(fd);
    if p.is_null() {
        let _ = raw(3, fd as usize, 0, 0, 0);
    }
    p
}

/// # Safety
/// fd is an owned descriptor. A successful call transfers ownership.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn fdopendir(fd: c_int) -> *mut Dir {
    let mut st = [0u64; 18];
    if unsafe { fstat(fd, st.as_mut_ptr().cast()) } != 0 {
        return ptr::null_mut();
    }
    let d = fd as usize;
    let flags = raw(72, d, 3, 0, 0);
    if flags & 0x200000 != 0 {
        errno(checks::EBADF);
        return ptr::null_mut();
    }
    if !checks::mode_is_dir(stat_mode(&st)) {
        errno(checks::ENOTDIR);
        return ptr::null_mut();
    }
    let p = new_dir(fd);
    if !p.is_null() {
        let _ = raw(72, d, 2, 1, 0);
    }
    p
}

verus! {
/// The place and the length of the next record in the buffer. At the end there is none, and
/// after an error there is none and errno is set.
#[inline]
pub(super) fn next(meta: &mut DirMeta, bytes: &mut checks::Buffer) -> (r: Option<(usize, usize)>)
    ensures r matches Some((at, n)) ==> checks::entry(final(bytes).0@, at as int, n as int),
{
    let (pos, filled) = match state::state(meta) {
        Cursor::Use(b) => (b.cursor, b.filled),
        Cursor::Corrupt => {
            state::discard(meta);
            errno(checks::EIO);
            return None;
        }
        Cursor::Refill => match checks::fetch(entries(state::descriptor(meta), &mut bytes.0)) {
            Fetch::Eof => return None,
            Fetch::Error(e) => {
                errno(e);
                return None;
            }
            Fetch::Filled(n) => {
                state::refill(meta, n);
                (0, n)
            }
        },
    };
    let bytes = bytes.0.as_slice();
    let Some(record) = checks::record(bytes, pos, filled) else {
        // Kernel records should always satisfy the checked shape. Fail closed
        // rather than use an invalid header, length or name.
        state::discard(meta);
        errno(checks::EIO);
        return None;
    };
    state::advance(meta, record.next, checks::little_i64(bytes, record.off_at));
    Some((pos, record.len))
}
}

/// # Safety
/// d is a live owned directory and not being used by another thread or signal.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn readdir(d: *mut Dir) -> *mut Dirent {
    // SAFETY: the stream of the C caller, which nobody else uses now. The record is in it.
    unsafe {
        match next(&mut (*d).meta, &mut (*d).bytes) {
            Some((at, _)) => (&raw mut (*d).bytes).cast::<u8>().add(at).cast(),
            None => ptr::null_mut(),
        }
    }
}

/// # Safety
/// d is a live directory; buf and result are valid writable nonoverlapping
/// objects. buf must have space for the longest record of the file system.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn readdir_r(
    d: *mut Dir,
    buf: *mut Dirent,
    result: *mut *mut Dirent,
) -> c_int {
    let mut error = Errno::for_this_thread();
    let saved = error.get();
    error.set(0);
    // SAFETY: the stream of the C caller, whose other members only the owner of the lock uses.
    let (lock, meta, bytes) = unsafe { (&(*d).lock, &raw mut (*d).meta, &raw mut (*d).bytes) };
    let guard = lock.guard();
    // SAFETY: the same.
    let bytes = unsafe { &mut *bytes };
    // SAFETY: the same.
    let record = next(unsafe { &mut *meta }, bytes);
    let e = error.get();
    if e != 0 {
        drop(guard);
        return e;
    }
    error.set(saved);
    let output = if let Some((at, n)) = record {
        // SAFETY: the C caller gives room for the longest record.
        unsafe { Room::new(buf.cast(), n) }.copy(head(tail(&bytes.0, at), n));
        buf
    } else {
        ptr::null_mut()
    };
    drop(guard);
    // SAFETY: the object of the C caller.
    unsafe { result.write(output) };
    0
}

/// # Safety
/// d is live and owned. It is consumed even if close reports an error.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn closedir(d: *mut Dir) -> c_int {
    let ticket = state::take_close(unsafe { &mut (*d).meta });
    let r = match ticket {
        Some(fd) => unsafe { close(fd.fd) },
        None => errno(checks::EBADF) as c_int,
    };
    // Even a close error consumes the object. Neither the ticket nor a
    // pointer derived from metadata is used after releasing the storage.
    unsafe { free(d.cast()) };
    r
}

verus! {
/// Borrow only the metadata prefix of the live directory. It retains ownership of the fd.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn dirfd(d: &DirMeta) -> (r: c_int)
    ensures r == d.fd,
{
    state::descriptor(d)
}
}

#[inline(always)]
unsafe fn reposition(d: *mut Dir, op: Position) {
    let _guard = unsafe { &(*d).lock }.guard();
    let meta = unsafe { &mut (*d).meta };
    let plan = state::seek_call(op);
    let t = lseek(state::descriptor(meta), plan.offset, plan.whence);
    state::seek_complete(meta, op, t);
}

/// # Safety
/// d is a live directory; no concurrent readdir or signal handler may use it.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn rewinddir(d: *mut Dir) {
    unsafe { reposition(d, Position::Rewind) };
}

/// # Safety
/// d is a live directory; off is a previously returned telldir position.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn seekdir(d: *mut Dir, off: i64) {
    unsafe { reposition(d, Position::Seek(off)) };
}

verus! {
/// The logical position is in the same prefix, not the kernel's read-ahead offset.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn telldir(d: &DirMeta) -> (r: i64)
    ensures r == d.tell,
{
    state::position(d)
}
}

/// # Safety
/// buf is writable for min(n, INT_MAX) bytes as native directory record storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn getdents(fd: c_int, buf: *mut Dirent, n: usize) -> c_int {
    ret(raw(
        217,
        fd as usize,
        buf as usize,
        checks::clamp_dent_size(n),
        0,
    )) as c_int
}
