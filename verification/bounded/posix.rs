//! See `calls.rs`.
use crate::posix::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;


const HERE: i32 = -100;
calls! { all, crate::arch::native_syscall, crate::posix::__errno_location:
    call access(p, m) => faccessat [HERE, p, m, 0i32];
    call chdir(p) => chdir [p];
    call mkdir(p, m) => mkdirat [HERE, p, m];
    call mkdirat(d, p, m) => mkdirat [d, p, m];
    call rmdir(p) => unlinkat [HERE, p, 0x200i32];
    call rename(o, n) => renameat [HERE, o, HERE, n];
    call renameat(d, o, e, n) => renameat [d, o, e, n];
    call link(o, n) => linkat [HERE, o, HERE, n, 0i32];
    call linkat(d, o, e, n, f) => linkat [d, o, e, n, f];
    call symlink(o, n) => symlinkat [o, HERE, n];
    call symlinkat(o, d, n) => symlinkat [o, d, n];
    call truncate(p, n) => truncate [p, n];
    call ftruncate(d, n) => ftruncate [d, n];
    call chmod(p, m) => fchmodat [HERE, p, m];
    call uname(o) => uname [o];
    call clock_settime(c, t) => clock_settime [c, t];
    call adjtimex(t) => adjtimex [t];
    call getitimer(w, o) => getitimer [w, o];
    call setitimer(w, n, o) => setitimer [w, n, o];
    plain umask(m) => umask [m];
}

/// The older call takes no flags.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, calls::kernel)]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn rename_with_flags() {
    use calls::Argument;
    let (d, e, flags, before): (i32, i32, u32, i32) = (kani::any(), kani::any(), kani::any(), kani::any());
    let (o, n): (*const core::ffi::c_char, *const core::ffi::c_char) = (Argument::free(), Argument::free());
    unsafe { calls::ERRNO = before };
    let r = unsafe { renameat2(d, o, e, n, flags) };
    let (number, words) = if flags == 0 { (numbers::renameat, 4) } else { (numbers::renameat2, 5) };
    let all = [d.register(), o.register(), e.register(), n.register(), flags.register()];
    assert!(r == calls::one_call("call", number, &all[..words], before) as i32);
}

/// CLOCK_REALTIME has its own call.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, calls::kernel)]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn adjusted_clock() {
    use calls::Argument;
    let (clock, before, t): (i32, i32, *mut core::ffi::c_void) = (kani::any(), kani::any(), Argument::free());
    unsafe { calls::ERRNO = before };
    let r = unsafe { clock_adjtime(clock, t) };
    let want = if clock == 0 {
        calls::one_call("call", numbers::adjtimex, &[t.addr()], before)
    } else {
        calls::one_call("call", numbers::clock_adjtime, &[clock.register(), t.addr()], before)
    };
    assert!(r == want as i32);
}
