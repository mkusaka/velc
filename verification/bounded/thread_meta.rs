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

static mut NICE_GET: Option<(i32, u32, i32)> = None;
static mut NICE_SET: Option<(i32, u32, i32, i32)> = None;
static mut NICE_REPLY: (i32, Option<i32>, Option<i32>) = (0, None, None);

unsafe extern "C" fn read_priority(which: i32, who: u32) -> i32 {
    unsafe {
        let (get, set) = (NICE_GET, NICE_SET);
        kani::assert(
            get.is_none() && set.is_none(),
            "nice reads old priority only before setting it",
        );
        NICE_GET = Some((which, who, calls::ERRNO));
        let (result, error, _) = NICE_REPLY;
        if let Some(errno) = error {
            calls::ERRNO = errno;
            -1
        } else {
            result
        }
    }
}

unsafe extern "C" fn write_priority(which: i32, who: u32, priority: i32) -> i32 {
    unsafe {
        let previous = NICE_SET;
        kani::assert(previous.is_none(), "nice sets priority once");
        NICE_SET = Some((which, who, priority, calls::ERRNO));
        if let Some(errno) = NICE_REPLY.2 {
            calls::ERRNO = errno;
            -1
        } else {
            0
        }
    }
}

#[kani::proof]
#[kani::stub(crate::nice::getpriority, read_priority)]
#[kani::stub(crate::nice::setpriority, write_priority)]
#[kani::stub(crate::nice::__errno_location, calls::errno)]
fn adjust_nice() {
    let (inc, before): (i32, i32) = kani::any();
    let current = i32::from(kani::any::<u8>() % 40) - 20;
    let (get_error, set_error) = (calls::possible_errno(), calls::possible_errno());
    unsafe {
        NICE_REPLY = (current, get_error, set_error);
        calls::ERRNO = before;
    }
    let r = crate::nice::nice(inc);
    let query = inc > -40 && inc < 40;
    let queried = if get_error.is_some() { -1 } else { current };
    let requested = (inc + if query { queried } else { 0 }).clamp(-20, 19);
    let before_set = if query {
        get_error.unwrap_or(before)
    } else {
        before
    };
    let (get, set) = unsafe { (NICE_GET, NICE_SET) };
    kani::assert(
        get.map(|(which, who, _)| (which, who)) == query.then_some((0, 0))
            && set.map(|(which, who, prio, _)| (which, who, prio)) == Some((0, 0, requested)),
        "nice query and set arguments",
    );
    kani::assert(
        get.map(|(_, _, errno)| errno) == query.then_some(before),
        "nice preserves errno at getpriority entry",
    );
    kani::assert(
        set.map(|(_, _, _, errno)| errno) == Some(before_set),
        "nice preserves errno at setpriority entry",
    );
    let expected_errno = match set_error {
        Some(13) => 1,
        Some(error) => error,
        None => before_set,
    };
    assert!(r == if set_error.is_none() { requested } else { -1 });
    kani::assert(
        unsafe { calls::ERRNO } == expected_errno,
        "nice preserves errno after successful setpriority",
    );
}

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::array6 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

// musl src/sched/sched_getcpu.c, after the optional vDSO path.
static mut CPU_REPLY: u32 = 0;
unsafe fn cpu_kernel(
    n: usize,
    out: usize,
    node: usize,
    cache: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        let r = calls::kernel(n, out, node, cache, d, e, f);
        if r == 0 {
            core::ptr::with_exposed_provenance_mut::<u32>(out).write(CPU_REPLY);
        }
        r
    }
}

#[cfg(target_arch = "x86_64")]
fn cpu_native(n: usize, [a, b, c, d, e, f]: [usize; 6]) -> usize {
    unsafe { cpu_kernel(n, a, b, c, d, e, f) }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, cpu_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, cpu_native))]
#[kani::stub(crate::__errno_location, calls::errno)]
fn current_cpu() {
    let (cpu, before): (u32, i32) = kani::any();
    unsafe {
        CPU_REPLY = cpu;
        calls::ERRNO = before;
    }
    let result = sched_getcpu();
    let [number, out, node, cache, _, _, _] = unsafe { calls::CALLS[0] };
    kani::assert(
        number == numbers::getcpu && node == 0 && cache == 0,
        "getcpu requests only the CPU index",
    );
    assert!(out != 0);
    let status = calls::one_call("status", numbers::getcpu, &[out, 0, 0], before);
    assert!(result == if status == 0 { cpu as i32 } else { -1 });
}

calls! { all, native => model, crate::__errno_location:
    call sched_yield() => sched_yield [];
    call sched_get_priority_min(p) => sched_get_priority_min [p];
    call sched_get_priority_max(p) => sched_get_priority_max [p];
    call sched_rr_get_interval(p, o) => sched_rr_get_interval [p, o];
    call sched_setaffinity(p, n, s) => sched_setaffinity [p, n, s];
}
