//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::gate::arch::native_syscall, crate::gate::__errno_location:
    call acct(p) => acct [p];
    call capset(h, d) => capset [h, d];
    call delete_module(n, f) => delete_module [n, f];
    call init_module(i, n, a) => init_module [i, n, a];
    call fanotify_init(f, e) => fanotify_init [f, e];
    call fanotify_mark(d, f, m, a, p) => fanotify_mark [d, f, m, a, p];
    call klogctl(k, b, n) => syslog [k, b, n];
    call mount(s, d, t, f, x) => mount [s, d, t, f, x];
    call umount(d) => umount2 [d, 0i32];
    call umount2(d, f) => umount2 [d, f];
    call name_to_handle_at(d, p, h, i, f) => name_to_handle_at [d, p, h, i, f];
    call open_by_handle_at(d, h, f) => open_by_handle_at [d, h, f];
    call pivot_root(n, o) => pivot_root [n, o];
    call process_vm_readv(p, l, n, r, m, f) => process_vm_readv [p, l, n, r, m, f];
    call process_vm_writev(p, l, n, r, m, f) => process_vm_writev [p, l, n, r, m, f];
    call quotactl(c, s, i, a) => quotactl [c, s, i, a];
    call reboot(t) => reboot [0xfee1_deadusize, 672_274_793usize, t];
    call setdomainname(n, l) => setdomainname [n, l];
    call sethostname(n, l) => sethostname [n, l];
    call setfsgid(g) => setfsgid [g];
    call setfsuid(u) => setfsuid [u];
    call setns(d, t) => setns [d, t];
    call swapoff(p) => swapoff [p];
    call swapon(p, f) => swapon [p, f];
    call unshare(f) => unshare [f];
    call vhangup() => vhangup [];
}
