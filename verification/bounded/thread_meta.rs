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

#[kani::proof]
#[kani::stub(crate::__errno_location, calls::errno)]
fn thread_clock_id() {
    use core::sync::atomic::{AtomicI32, Ordering};
    use vstd::prelude::Tracked;

    #[repr(C)]
    struct Handle {
        prefix: [u32; 12],
        tid: AtomicI32,
        after: u32,
    }
    let (tid, errno): (i32, i32) = (kani::any(), kani::any());
    let handle = Handle {
        prefix: kani::any(),
        tid: AtomicI32::new(tid),
        after: kani::any(),
    };
    let mut words: [i32; 3] = kani::any();
    let old = words;
    unsafe {
        calls::ERRNO = errno;
    }
    let result = unsafe {
        pthread_getcpuclockid(
            (&raw const handle).cast(),
            &mut words[1],
            Tracked::assume_new(),
            Tracked::assume_new(),
        )
    };
    let clock = ((!tid as u32) << 3) | 6;
    kani::assert(
        result == 0 && words[1] as u32 == clock,
        "pthread CPU clock ID uses native TID",
    );
    assert!(words[0] == old[0] && words[2] == old[2] && unsafe { calls::ERRNO } == errno);
    assert!(handle.tid.load(Ordering::Relaxed) == tid);
}

static mut NICE_GET: Option<(i32, u32)> = None;
static mut NICE_SET: Option<(i32, u32, i32)> = None;
static mut NICE_REPLY: (i32, i32, i32, i32) = (0, 0, 0, 0);

unsafe extern "C" fn read_priority(which: i32, who: u32) -> i32 {
    unsafe {
        let (get, set) = (NICE_GET, NICE_SET);
        kani::assert(
            get.is_none() && set.is_none(),
            "nice reads old priority only before setting it",
        );
        NICE_GET = Some((which, who));
        let (result, errno, _, _) = NICE_REPLY;
        calls::ERRNO = errno;
        result
    }
}

unsafe extern "C" fn write_priority(which: i32, who: u32, priority: i32) -> i32 {
    unsafe {
        let previous = NICE_SET;
        kani::assert(previous.is_none(), "nice sets priority once");
        NICE_SET = Some((which, who, priority));
        let (_, _, result, errno) = NICE_REPLY;
        calls::ERRNO = errno;
        result
    }
}

#[kani::proof]
#[kani::stub(crate::nice::getpriority, read_priority)]
#[kani::stub(crate::nice::setpriority, write_priority)]
#[kani::stub(crate::nice::__errno_location, calls::errno)]
fn adjust_nice() {
    let (inc, current, get_errno, status, set_errno): (i32, i32, i32, i32, i32) = kani::any();
    unsafe {
        NICE_REPLY = (current, get_errno, status, set_errno);
        calls::ERRNO = kani::any();
    }
    let r = crate::nice::nice(inc);
    let query = inc > -40 && inc < 40;
    let sum = inc as i64 + if query { current as i64 } else { 0 };
    let requested = sum.clamp(-20, 19) as i32;
    let (get, set) = unsafe { (NICE_GET, NICE_SET) };
    kani::assert(
        get == query.then_some((0, 0)) && set == Some((0, 0, requested)),
        "nice query and set arguments",
    );
    let expected_errno = if status != 0 && set_errno == 13 {
        1
    } else {
        set_errno
    };
    assert!(r == if status == 0 { requested } else { -1 });
    assert!(unsafe { calls::ERRNO } == expected_errno);
}

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::array6 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { all, native => model, crate::__errno_location:
    call sched_yield() => sched_yield [];
    call sched_get_priority_min(p) => sched_get_priority_min [p];
    call sched_get_priority_max(p) => sched_get_priority_max [p];
    call sched_rr_get_interval(p, o) => sched_rr_get_interval [p, o];
    call sched_setaffinity(p, n, s) => sched_setaffinity [p, n, s];
}
