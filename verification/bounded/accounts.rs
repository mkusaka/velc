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
