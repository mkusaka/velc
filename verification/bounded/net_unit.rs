//! See `calls.rs`.
use crate::sockets::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {crate::sockets::raw as native, calls::words6 as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

calls! { all, native => model, velc_base::errno::__errno_location, velc_thread::cancel::syscall_cp:
    point connect(d, a, n) => connect [d, a, n, 0, 0, 0];
    call bind(d, a, n) => bind [d, a, n, 0, 0, 0];
    point accept(d, a, n) => accept [d, a, n, 0, 0, 0];
    call listen(d, n) => listen [d, n, 0, 0, 0, 0];
    call shutdown(d, h) => shutdown [d, h, 0, 0, 0, 0];
    call getsockopt(d, l, o, v, n) => getsockopt [d, l, o, v, n];
    call setsockopt(d, l, o, v, n) => setsockopt [d, l, o, v, n];
    call getsockname(d, a, n) => getsockname [d, a, n, 0, 0, 0];
    call getpeername(d, a, n) => getpeername [d, a, n, 0, 0, 0];
    point sendto(d, b, n, f, a, l) => sendto [d, b, n, f, a, l];
    point recvfrom(d, b, n, f, a, l) => recvfrom [d, b, n, f, a, l];
    point send(d, b, n, f) => sendto [d, b, n, f, 0, 0];
    point recv(d, b, n, f) => recvfrom [d, b, n, f, 0, 0];
}

const CLOSE_ON_EXEC: i32 = 0o2000000;
const NO_WAIT: i32 = 0o4000;
/// The flags of a descriptor from a kernel that does not know them.
fn flags(m: &mut calls::Musl, fd: isize, kind: i32) {
    if kind & CLOSE_ON_EXEC != 0 {
        m.call(numbers::fcntl, &[fd as usize, 2, 1]);
    }
    if kind & NO_WAIT != 0 {
        m.call(numbers::fcntl, &[fd as usize, 4, NO_WAIT as usize]);
    }
}
flows! { [native = model, velc_base::errno::__errno_location = calls::errno,
          velc_thread::cancel::syscall_cp = point]
    new_socket {
        let (d, t, p): (i32, i32, i32) = (kani::any(), kani::any(), kani::any());
        calls::same(socket(d, t, p) as isize, |m| {
            let mut s = m.call(numbers::socket, &[d.register(), t.register(), p.register()]);
            if (s == -22 || s == -93) && t & (CLOSE_ON_EXEC | NO_WAIT) != 0 {
                let plain = t & !(CLOSE_ON_EXEC | NO_WAIT);
                s = m.call(numbers::socket, &[d.register(), plain.register(), p.register()]);
                if s >= 0 {
                    flags(m, s, t);
                }
            }
            m.ret(s)
        });
    }
    accept_with_flags {
        let (d, f): (i32, i32) = (kani::any(), kani::any());
        let (a, n): (*mut SockAddr, *mut SockLen) = (Argument::free(), Argument::free());
        calls::same(accept4(d, a, n, f) as isize, |m| {
            let words = [d.register(), a.register(), n.register(), f.register()];
            if f != 0 {
                let r = m.point(numbers::accept4, &words);
                if r != -38 && r != -22 {
                    return m.ret(r);
                }
                m.ret(r);
                if f & !(CLOSE_ON_EXEC | NO_WAIT) != 0 {
                    return m.ret(-22);
                }
            }
            let r = m.point(numbers::accept, &words[..3]);
            if r >= 0 {
                flags(m, r, f);
            }
            m.ret(r)
        });
    }
}
