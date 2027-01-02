//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {calls::array6 as model, velc_base::gate::raw as native};
#[cfg(target_arch = "aarch64")]
use {calls::kernel as model, velc_base::arch::native_syscall as native};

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

static mut SET_CLOCK: Option<(i32, i64, i64)> = None;
static mut CLOCK_REPLY: Option<i32> = None;
static mut CLOCK_BEFORE: i32 = 0;

unsafe extern "C" fn set_clock(clock: i32, time: *const Pair) -> i32 {
    unsafe {
        let previous = SET_CLOCK;
        kani::assert(previous.is_none(), "time setter calls clock_settime once");
        SET_CLOCK = Some((clock, (*time).sec, (*time).sub));
        assert!(calls::ERRNO == CLOCK_BEFORE);
        if let Some(errno) = CLOCK_REPLY {
            calls::ERRNO = errno;
            -1
        } else {
            0
        }
    }
}

#[kani::proof]
#[kani::stub(super::clock_settime, set_clock)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn time_setters() {
    use calls::Argument;
    let (sec, us, before): (i64, i64, i32) = kani::any();
    let reply = calls::possible_errno();
    let (result, errno) = if let Some(error) = reply {
        (-1, error)
    } else {
        (0, before)
    };
    let value = Pair { sec, sub: us };
    let zone: *const c_void = Argument::free();
    unsafe {
        calls::ERRNO = before;
        CLOCK_REPLY = reply;
        CLOCK_BEFORE = before;
        let (r, expected, allow, error) = match kani::any::<u8>() {
            0 => (settimeofday(core::ptr::null(), zone), None, 0, before),
            1 => (stime(&sec), Some((0, sec, 0)), result, errno),
            _ => {
                let r = settimeofday(&value, zone);
                if (us as u64) < 1_000_000 {
                    (r, Some((0, sec, us * 1000)), result, errno)
                } else {
                    (r, None, -1, 22)
                }
            }
        };
        let call = SET_CLOCK;
        kani::assert(
            call == expected,
            "time setter forwards realtime and timespec",
        );
        assert!(r == allow && calls::ERRNO == error);
    }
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
