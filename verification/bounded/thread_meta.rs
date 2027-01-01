//! Functions that musl 1.2.6 answers with a constant.
use super::{reference_disposition::*, sched_reference::*, *};
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[kani::proof]
#[kani::stub(crate::__errno_location, calls::errno)]
fn constants() {
    let (p, out, n) = (
        core::ptr::without_provenance_mut(kani::any()),
        core::ptr::without_provenance_mut(kani::any()),
        kani::any(),
    );
    unsafe { calls::ERRNO = 0 };
    let refused = |r: i32| unsafe {
        assert!(r == -1 && calls::ERRNO == 38);
        calls::ERRNO = 0;
    };
    refused(sched_getparam(n, p));
    refused(sched_getscheduler(n));
    refused(unsafe { sched_setparam(n, p) });
    refused(unsafe { sched_setscheduler(n, kani::any(), p) });
    assert!(pthread_getconcurrency() == 0);
    assert!(
        pthread_setconcurrency(n)
            == if n < 0 {
                22
            } else if n > 0 {
                11
            } else {
                0
            }
    );
    assert!(
        pthread_mutex_getprioceiling(p.cast(), out) == 22
            && pthread_mutex_setprioceiling(p.cast(), n, out) == 22
    );
}

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::array6 as model};

calls! { all, native => model, crate::__errno_location:
    call sched_yield() => sched_yield [];
    call sched_get_priority_min(p) => sched_get_priority_min [p];
    call sched_get_priority_max(p) => sched_get_priority_max [p];
    call sched_rr_get_interval(p, o) => sched_rr_get_interval [p, o];
    call sched_setaffinity(p, n, s) => sched_setaffinity [p, n, s];
}
