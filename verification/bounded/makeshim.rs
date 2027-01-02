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
static mut LOGIN_REPLY: usize = 0;
static mut BEFORE: i32 = 0;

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
        assert!(calls::ERRNO == BEFORE);
        core::ptr::without_provenance_mut(LOGIN_REPLY)
    }
}

#[kani::proof]
#[kani::stub(super::getenv, login_env)]
#[kani::stub(super::__errno_location, calls::errno)]
fn login_name() {
    let (reply, before): (usize, i32) = kani::any();
    unsafe {
        LOGIN_REPLY = reply;
        BEFORE = before;
        calls::ERRNO = before;
    }
    let result = getlogin();
    assert!(result.addr() == reply && unsafe { LOGIN_SEEN && calls::ERRNO == before });
}

static mut TTY_REQUEST: Option<(i32, *mut u8, usize)> = None;
static mut TTY_REPLY: (i32, bool, usize, u8) = (0, false, 0, 0);
static mut TTY_PRIOR: (usize, u8) = (0, 0);

unsafe extern "C" fn tty_reply(fd: i32, p: *mut c_char, n: usize) -> i32 {
    let out = p.cast::<u8>();
    unsafe {
        let previous = TTY_REQUEST;
        kani::assert(previous.is_none(), "ttyname calls ttyname_r once");
        TTY_REQUEST = Some((fd, out, n));
        let (i, old) = TTY_PRIOR;
        kani::assert(out.add(i).read() == old, "ttyname buffer before its call");
        assert!(calls::ERRNO == BEFORE);
        let (r, writes_errno, count, byte) = TTY_REPLY;
        if i < count {
            out.add(i).write(byte);
        }
        if r != 0 && writes_errno {
            calls::ERRNO = r;
        }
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
    let (fd, before): (i32, i32) = kani::any();
    let r = calls::possible_errno().unwrap_or(0);
    let count = if r == 0 {
        usize::from(kani::any::<u8>() % 32) + 1
    } else {
        usize::from(kani::any::<u8>() % 33)
    };
    let byte: u8 = if r == 0 && at + 1 == count {
        0
    } else {
        kani::any()
    };
    unsafe {
        calls::ERRNO = before;
        BEFORE = before;
        TTY_PRIOR = (at, 0);
        let prior = if kani::any() {
            let prior_error = calls::possible_errno().unwrap_or(0);
            let old_count = if prior_error == 0 {
                usize::from(kani::any::<u8>() % 32) + 1
            } else {
                usize::from(kani::any::<u8>() % 33)
            };
            let old = if at >= old_count || (prior_error == 0 && at + 1 == old_count) {
                0
            } else {
                kani::any()
            };
            TTY_REPLY = (prior_error, kani::any(), old_count, old);
            let result = ttyname(kani::any()).cast::<u8>();
            let (_, p, _) = TTY_REQUEST.unwrap();
            assert!(
                result
                    == if prior_error == 0 {
                        p
                    } else {
                        core::ptr::null_mut()
                    }
            );
            assert!(p.add(at).read() == old);
            TTY_PRIOR = (at, old);
            TTY_REQUEST = None;
            Some(p)
        } else {
            None
        };
        // A failed first call may have set errno; the second caller's value is independent.
        calls::ERRNO = before;
        TTY_REPLY = (r, kani::any(), count, byte);
        let result = ttyname(fd).cast::<u8>();
        let Some((got, p, capacity)) = TTY_REQUEST else {
            panic!()
        };
        kani::assert(
            got == fd && capacity == 32 && prior.is_none_or(|old| old == p),
            "ttyname descriptor, extent and stable buffer",
        );
        let (_, old) = TTY_PRIOR;
        assert!(p.add(at).read() == if at < count { byte } else { old });
        if r == 0 {
            assert!(result == p && calls::ERRNO == before);
        } else {
            assert!(result.is_null() && calls::ERRNO == r);
        }
    }
}
