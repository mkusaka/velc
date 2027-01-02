//! Result and ownership adapters from musl src/dirent/{dirfd,telldir,closedir,rewinddir,seekdir}.c.
use super::*;
#[path = "calls.rs"]
mod calls;

fn stream() -> Dir {
    let (fd, tell, pos, end, reserved): (i32, i64, i32, i32, i32) = kani::any();
    Dir {
        meta: DirMeta {
            fd: fd & i32::MAX,
            tell,
            pos,
            end,
            reserved,
        },
        bytes: checks::Buffer(kani::any()),
        lock: Lock::new(),
    }
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn metadata() {
    let d = stream();
    let before = kani::any();
    unsafe { calls::ERRNO = before };
    kani::assert(
        dirfd(&d.meta) == d.meta.fd && telldir(&d.meta) == d.meta.tell,
        "directory accessors return the cached descriptor and position",
    );
    assert!(unsafe { calls::ERRNO } == before);
}

static mut CLOSE: Option<i32> = None;
static mut FREE: Option<usize> = None;
static mut CLOSE_REPLY: (i32, i32) = (0, 0);

unsafe extern "C" fn close_dir(fd: i32) -> i32 {
    unsafe {
        let (close, free) = (CLOSE, FREE);
        assert!(close.is_none() && free.is_none());
        CLOSE = Some(fd);
        let (result, errno) = CLOSE_REPLY;
        calls::ERRNO = errno;
        result
    }
}

unsafe extern "C" fn free_dir(ptr: *mut c_void) {
    unsafe {
        let (close, free) = (CLOSE, FREE);
        kani::assert(
            close.is_some() && free.is_none(),
            "closedir frees once after close",
        );
        FREE = Some(ptr.addr());
    }
}

#[kani::proof]
#[kani::stub(close, close_dir)]
#[kani::stub(free, free_dir)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn closes_handle() {
    let mut d = stream();
    let (status, errno): (i32, i32) = kani::any();
    let fd = d.meta.fd;
    let ptr = &raw mut d;
    unsafe {
        CLOSE_REPLY = (status, errno);
        calls::ERRNO = kani::any();
        let r = closedir(ptr);
        let (close, free) = (CLOSE, FREE);
        kani::assert(
            close == Some(fd) && free == Some(ptr.addr()),
            "closedir closes the descriptor and frees the handle",
        );
        assert!(r == status && calls::ERRNO == errno);
    }
}

static mut SEEK: Option<(i32, i64, i32)> = None;
static mut SEEK_REPLY: (i64, i32) = (0, 0);
unsafe extern "C" fn seek(fd: i32, offset: i64, whence: i32) -> i64 {
    unsafe {
        let previous = SEEK;
        assert!(previous.is_none());
        SEEK = Some((fd, offset, whence));
        let (result, errno) = SEEK_REPLY;
        calls::ERRNO = errno;
        result
    }
}

#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(lseek, seek)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn sets_position() {
    let mut d = stream();
    let (rewind, offset, reply, errno): (bool, i64, i64, i32) = kani::any();
    let fd = d.meta.fd;
    let reserved = d.meta.reserved;
    let at: usize = kani::any();
    kani::assume(at < d.bytes.0.len());
    let old = d.bytes.0[at];
    unsafe {
        SEEK_REPLY = (reply, errno);
        if rewind {
            rewinddir(&raw mut d)
        } else {
            seekdir(&raw mut d, offset)
        };
        let called = SEEK;
        kani::assert(
            called == Some((fd, if rewind { 0 } else { offset }, 0)),
            "directory repositioning uses SEEK_SET",
        );
        assert!(d.meta.tell == if rewind { 0 } else { reply });
        assert!(
            d.meta.pos == 0 && d.meta.end == 0 && d.meta.fd == fd && d.meta.reserved == reserved
        );
        assert!(d.bytes.0[at] == old && calls::ERRNO == errno);
    }
    assert!(!d.lock.held());
}
