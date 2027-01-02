//! Native group-list adapter (musl src/unistd/getgroups.c).
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
fn groups_native(number: usize, count: usize, out: *mut u32) -> usize {
    unsafe { calls::kernel(number, count, out.addr(), 0, 0, 0, 0) }
}

#[cfg(target_arch = "x86_64")]
use {super::groups_call as native, groups_native as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { group_list, native => model, crate::__errno_location:
    call getgroups(n, out) => getgroups [n, out];
}

// Empty dispositions in musl src/passwd/getspent.c and src/legacy/utmpx.c.
#[kani::proof]
#[kani::stub(crate::__errno_location, calls::errno)]
fn empty_databases() {
    let before: i32 = kani::any();
    unsafe { calls::ERRNO = before };
    match kani::any::<u8>() {
        0 => crate::reference_empty::setspent(),
        1 => crate::reference_empty::endspent(),
        2 => crate::utmp::endutxent(),
        3 => crate::utmp::setutxent(),
        _ => crate::utmp::updwtmpx(calls::Argument::free(), calls::Argument::free()),
    }
    kani::assert(
        unsafe { calls::ERRNO } == before,
        "empty account database entries preserve errno",
    );
}
