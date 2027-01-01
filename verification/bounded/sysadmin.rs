//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {velc_base::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {velc_base::gate::raw as native, calls::array6 as model};

calls! { all, native => model, velc_base::errno::__errno_location:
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

static mut VECTOR: [usize; 5] = [0; 5];
fn vector(kind: usize) -> (usize, i32) {
    let at = match kind {
        23 => 0,
        11..=14 => kind - 10,
        _ => panic!(),
    };
    (unsafe { VECTOR[at] }, 0)
}
/// The answer to `issetugid` is `libc.secure`, for every auxiliary vector.
#[kani::proof]
#[kani::stub(velc_base::auxv::find, vector)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn secure() {
    let ([safe, uid, euid, gid, egid], before): ([usize; 5], i32) = (kani::any(), kani::any());
    unsafe {
        VECTOR = [safe, uid, euid, gid, egid];
        calls::ERRNO = before;
    }
    assert!(
        issetugid()
            == if uid == euid && gid == egid && safe == 0 {
                0
            } else {
                1
            }
    );
    assert!(unsafe { calls::ERRNO } == before);
}
