//! hooks: execpath crates/velc-execpath/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(exec_attempt, 300, |d| {
    let (path, wanted): (&[u8], i32) = d.pick(&[
        (b"/proc/self/nothing\0", 2),
        (b"\0", 2),
        (b"/\0", 13),
        (b"/proc/self/status/x\0", 20),
        (b"/proc/self/exe\0", 0),
    ]);
    let p = d.place(0, path.len(), 1);
    core::ptr::copy_nonoverlapping(path.as_ptr(), p, path.len());
    let room = Room::new(p, path.len());
    // This program, asked for a check that it does not have: it ends well at once.
    let argv = [c"x".as_ptr(), c"no-such-check".as_ptr(), core::ptr::null()];
    if wanted != 0 {
        start(&room, ghost(), argv.as_ptr(), argv.as_ptr().add(2));
        ensure!(errno_now() == wanted);
        return Outcome::Good;
    }
    let pid = c::fork();
    if pid == 0 {
        start(&room, ghost(), argv.as_ptr(), argv.as_ptr().add(2));
        c::_exit(9);
    }
    let mut status = -1;
    ensure!(c::waitpid(pid, &mut status, 0) == pid && status == 0);
});

unsafe extern "C" {
    fn execl(path: *const core::ffi::c_char, first: *const core::ffi::c_char, ...) -> c_int;
    fn setrlimit(what: c_int, limits: *const [u64; 2]) -> c_int;
}

// A long list needs memory of its own. musl puts it on the stack instead.
check!(exec_no_memory, 20, |d| {
    let many = d.size(0, 1) == 1;
    let pid = c::fork();
    if pid == 0 {
        // RLIMIT_AS
        if setrlimit(9, &[0, 0]) != 0 {
            c::_exit(100);
        }
        put_errno(0);
        let (p, x) = (c"/proc/self/nothing".as_ptr(), c"x".as_ptr());
        let end = core::ptr::null::<core::ffi::c_char>();
        let r = if many {
            execl(p, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, end)
        } else {
            execl(p, x, x, x, end)
        };
        c::_exit(if r == -1 { errno_now() } else { 101 });
    }
    let mut status = -1;
    ensure!(c::waitpid(pid, &mut status, 0) == pid);
    ensure!(status == (if many { 12 } else { 2 }) << 8);
});
