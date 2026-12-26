//! See `calls.rs`.
use crate::sockets::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

point!(crate::arch::syscall);

calls! { all, crate::arch::native_syscall, crate::sockets::__errno_location, crate::sockets::__velc_syscall_cp:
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
