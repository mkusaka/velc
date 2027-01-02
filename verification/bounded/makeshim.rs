//! See musl 1.2.6 src/unistd/ctermid.c.
use super::*;
use core::mem::MaybeUninit;
#[path = "calls.rs"]
mod calls;

#[kani::proof]
#[kani::stub(super::__errno_location, calls::errno)]
fn terminal_name() {
    let at: usize = kani::any();
    kani::assume(at < 9);
    let before = kani::any();
    let expected = b"/dev/tty\0";
    unsafe {
        calls::ERRNO = before;
        if kani::any() {
            // No call has published or overwritten this static path.
            let p = ctermid(core::ptr::null_mut(), Tracked::assume_new()).cast::<u8>();
            kani::assert(
                !p.is_null() && p.add(at).read() == expected[at],
                "ctermid static path on first use",
            );
        } else {
            let mut bytes = MaybeUninit::<[u8; 11]>::uninit();
            let data = bytes.as_mut_ptr().cast::<u8>();
            let (left, right): (u8, u8) = kani::any();
            if kani::any() {
                bytes.write(kani::any());
            }
            data.write(left);
            data.add(10).write(right);
            let out = data.add(1).cast();
            let p = ctermid(out, Tracked::assume_new());
            kani::assert(
                p == out && out.cast::<u8>().add(at).read() == expected[at],
                "ctermid caller path",
            );
            assert!(data.read() == left && data.add(10).read() == right);
        }
        assert!(calls::ERRNO == before);
    }
}

static mut LOGIN_SEEN: bool = false;
static mut LOGIN_REPLY: (usize, i32) = (0, 0);

unsafe extern "C" fn login_env(name: *const c_char) -> *mut c_char {
    unsafe {
        kani::assert(!LOGIN_SEEN, "getlogin asks the environment once");
        LOGIN_SEEN = true;
        let at: usize = kani::any();
        kani::assume(at < 8);
        kani::assert(
            name.cast::<u8>().add(at).read() == b"LOGNAME\0"[at],
            "getlogin asks for LOGNAME",
        );
        let (reply, errno) = LOGIN_REPLY;
        calls::ERRNO = errno;
        core::ptr::without_provenance_mut(reply)
    }
}

#[kani::proof]
#[kani::stub(super::getenv, login_env)]
#[kani::stub(super::__errno_location, calls::errno)]
fn login_name() {
    let (reply, before, after): (usize, i32, i32) = kani::any();
    unsafe {
        LOGIN_REPLY = (reply, after);
        calls::ERRNO = before;
    }
    let result = getlogin();
    assert!(result.addr() == reply && unsafe { LOGIN_SEEN && calls::ERRNO == after });
}

static mut TTY_REQUEST: Option<(i32, *mut u8, usize)> = None;
static mut TTY_REPLY: (i32, i32, [u8; 32]) = (0, 0, [0; 32]);
static mut TTY_PRIOR: (usize, u8) = (0, 0);

unsafe extern "C" fn tty_reply(fd: i32, p: *mut c_char, n: usize) -> i32 {
    let out = p.cast::<u8>();
    unsafe {
        let previous = TTY_REQUEST;
        kani::assert(previous.is_none(), "ttyname calls ttyname_r once");
        TTY_REQUEST = Some((fd, out, n));
        let (i, old) = TTY_PRIOR;
        kani::assert(out.add(i).read() == old, "ttyname buffer before its call");
        let (r, errno, bytes) = TTY_REPLY;
        out.cast::<[u8; 32]>().write(bytes);
        calls::ERRNO = errno;
        r
    }
}

#[kani::proof]
#[kani::unwind(33)]
#[kani::stub(super::ttyname_r, tty_reply)]
#[kani::stub(super::__errno_location, calls::errno)]
fn tty_name() {
    let at: usize = kani::any();
    kani::assume(at < 32);
    let (fd, r, before, after): (i32, i32, i32, i32) = kani::any();
    let bytes: [u8; 32] = kani::any();
    unsafe {
        TTY_PRIOR = (at, 0);
        let prior = if kani::any() {
            let old: [u8; 32] = kani::any();
            TTY_REPLY = (0, 0, old);
            let p = ttyname(kani::any()).cast::<u8>();
            assert!(!p.is_null() && p.add(at).read() == old[at]);
            TTY_PRIOR = (at, old[at]);
            TTY_REQUEST = None;
            Some(p)
        } else {
            None
        };
        calls::ERRNO = before;
        TTY_REPLY = (r, after, bytes);
        let result = ttyname(fd).cast::<u8>();
        let Some((got, p, count)) = TTY_REQUEST else {
            panic!()
        };
        kani::assert(
            got == fd && count == 32 && prior.is_none_or(|old| old == p),
            "ttyname descriptor, extent and stable buffer",
        );
        if r == 0 {
            assert!(result == p && calls::ERRNO == after && result.add(at).read() == bytes[at]);
        } else {
            assert!(result.is_null() && calls::ERRNO == r);
        }
    }
}
