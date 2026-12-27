//! hooks: spawn crates/velc-spawn/src/child.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    fn signal(s: i32, f: usize) -> usize;
    fn sigprocmask(how: i32, set: *const [u64; 16], old: *mut [u64; 16]) -> i32;
    fn getuid() -> u32;
    fn getgid() -> u32;
    fn getpgid(pid: i32) -> i32;
    fn getsid(pid: i32) -> i32;
    fn getpid() -> i32;
    fn umask(mask: u32) -> u32;
}
/// SIGKILL and SIGSTOP, for which nothing can be changed.
const FIXED: u64 = 1 << 8 | 1 << 18;
/// The signals of the library itself.
const INNER: u64 = 7 << 31;

extern "C" fn nothing(_: i32) {}
fn no_error(r: usize) -> bool {
    r <= isize::MAX as usize
}

check!(number_calls, 1000, |d| {
    // The kernel gets no address, so the answers are all there is to see.
    let mut fds = [0; 2];
    c::pipe2(fds.as_mut_ptr(), 0);
    let (r, w) = (fds[0] as usize, fds[1] as usize);
    ensure!(ask(72, r, 1, 0) == 0 && ask(72, r, 2, 1) == 0 && ask(72, r, 1, 0) == 1);
    let low = d.size(3, 200);
    let high = ask(72, w, 1030, low);
    ensure!(high >= low && high < 1024 && ask(72, high, 1, 0) == 1);
    let to = d.size(300, 400);
    ensure!(ask(33, r, to, 0) == to && ask(72, to, 1, 0) == 0 && is_open(to as i32));
    ensure!(c::write(high as i32, b"x".as_ptr(), 1) == 1 && c::read(to as i32, fds.as_mut_ptr().cast(), 9) == 1);
    for fd in [r, w, high, to] {
        ensure!(ask(3, fd, 0, 0) == 0 && !is_open(fd as i32) && err(ask(3, fd, 0, 0)) == 9);
    }
    ensure!(err(ask(33, r, to, 0)) == 9 && err(ask(72, r, 1, 0)) == 9 && err(ask(81, r, 0, 0)) == 9);
    let root = c::open(c"/".as_ptr().cast(), 0x80000);
    ensure!(ask(81, root as usize, 0, 0) == 0 && is_here(b"/\0"));
    c::close(root);
    ensure!(ask(102, 0, 0, 0) == getuid() as usize && ask(104, 0, 0, 0) == getgid() as usize);
    ensure!(ask(105, getuid() as usize, 0, 0) == 0 && ask(106, getgid() as usize, 0, 0) == 0);
    let pid = c::fork();
    if pid == 0 {
        let me = getpid();
        let good = if d.bool() {
            ask(109, 0, 0, 0) == 0 && getpgid(0) == me && getsid(0) != me
        } else {
            ask(112, 0, 0, 0) == me as usize && getsid(0) == me && err(ask(112, 0, 0, 0)) == 1
        };
        c::_exit(if good { 7 } else { 1 });
    }
    let mut status = 0;
    ensure!(c::waitpid(pid, &mut status, 0) == pid && status == 7 << 8);
});

check!(signal_actions, 2000, |d| {
    let s = d.pick(&[1u32, 2, 3, 8, 9, 10, 13, 17, 19, 28, 31, 35, 50, 63, 64]);
    let fixed = FIXED >> (s - 1) & 1 == 1;
    let f = nothing as *const () as usize;
    if !fixed {
        // What the program installs is seen, and its bit is set.
        signal(s as i32, f);
        ensure!(handled() >> (s - 1) & 1 == 1 && handler(s).is_some_and(|h| h > 1));
        signal(s as i32, 1);
        ensure!(handler(s) == Some(1));
    }
    for ignore in [d.bool(), d.bool(), false] {
        let before = handled();
        set_handler(s, ignore);
        ensure!(handler(s) == Some(usize::from(ignore && !fixed)) && handled() == before);
    }
    for bad in [0, 65, u32::MAX, d.size(65, u32::MAX as usize) as u32] {
        set_handler(bad, true);
        ensure!(handler(bad).is_none());
    }
});

check!(signal_mask, 5000, |d| {
    let mask = d.number();
    let mut before = [0; 16];
    let mut now = [0; 16];
    sigprocmask(0, core::ptr::null(), &mut before);
    ensure!(set_mask(mask) == 0);
    sigprocmask(0, core::ptr::null(), &mut now);
    ensure!((now[0] ^ mask) & !(FIXED | INNER) == 0 && now[0] & FIXED == 0);
    ensure!(set_mask(before[0]) == 0);
});

check!(child_files, 500, |d| {
    let f = Folder::new();
    let (name, inner) = (f.name(1), f.name(2));
    let text = |all: &[u8]| Text::bytes(all.as_ptr());
    let mode = d.size(0, 0o777) as u32;
    let old = umask(0);
    let fd = open(text(&name), 0o102 | 0x80000, mode | 0o400);
    umask(old);
    ensure!(no_error(fd) && c::fcntl(fd as i32, 1) == 1 && c::write(fd as i32, b"abc".as_ptr(), 3) == 3);
    c::close(fd as i32);
    // statx: the mode is at 28.
    let mut all = [0u16; 128];
    ensure!(c::syscall(if cfg!(target_arch = "x86_64") { 332 } else { 291 }, -100i64, name.as_ptr(), 0i64, 0x7ffi64, all.as_mut_ptr()) == 0);
    ensure!(u32::from(all[14]) == 0o100400 | mode);
    ensure!(err(open(text(&name), 0o302, 0o600)) == 17 && err(open(text(&inner), 0, 0)) == 2);
    c::mkdir(inner.as_ptr(), 0o700);
    ensure!(chdir(text(f.path())) == 0 && is_here(f.path()));
    ensure!(chdir(text(b"2\0")) == 0 && is_here(&inner[..25]));
    // A name is looked up from here.
    let fd = open(text(b"../1\0"), 0x80000, 0);
    ensure!(no_error(fd));
    c::close(fd as i32);
    ensure!(err(chdir(text(b"3\0"))) == 2 && err(chdir(text(&name))) == 20 && is_here(&inner[..25]));
    ensure!(chdir(text(b"/\0")) == 0 && is_here(b"/\0"));
});

check!(program_start, 100, |d| {
    let search = d.bool();
    let digit = [b'0' + d.size(0, 9) as u8, 0];
    let var = [b'V', b'=', b'0' + d.size(0, 9) as u8, 0];
    let argv = [c"sh".as_ptr(), c"-c".as_ptr(), c"exit $1$V".as_ptr(), c"sh".as_ptr(), digit.as_ptr().cast(), core::ptr::null()];
    let env = [var.as_ptr().cast(), core::ptr::null()];
    let start = |file: *const c_char| {
        let pid = c::fork();
        if pid == 0 {
            put_errno(0);
            let e = replace(&Program { file, search, argv: argv.as_ptr(), env: env.as_ptr() });
            // Only a failure comes back.
            c::_exit(if e == errno_now() { 100 + e } else { 99 });
        }
        let mut status = 0;
        c::waitpid(pid, &mut status, 0);
        status
    };
    let want = i32::from(digit[0] - b'0') * 10 + i32::from(var[2] - b'0');
    ensure!(start(if search { c"sh".as_ptr() } else { c"/bin/sh".as_ptr() }) == want << 8);
    ensure!(start(c"/nothing/here".as_ptr()) == 102 << 8);
    // One that cannot start comes back, and the first of the two calls sets errno itself.
    let missing = Program { file: c"/nothing/here".as_ptr(), search, argv: argv.as_ptr(), env: env.as_ptr() };
    ensure!(err(execute(&missing)) == 2);
    put_errno(0);
    super::search(&missing);
    ensure!(errno_now() == 2);
    ensure!(start(if search { c"velc-no-such-program".as_ptr() } else { c"".as_ptr() }) == 102 << 8);
    ensure!(start(c"/etc".as_ptr()) == 113 << 8);
});
