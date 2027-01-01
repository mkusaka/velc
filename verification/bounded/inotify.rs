//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::native_call as native, model_native as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

#[cfg(target_arch = "x86_64")]
fn model_native(n: u64, a: u64, b: u64, c: u64) -> u64 {
    calls::words3(n as usize, a as usize, b as usize, c as usize) as u64
}

calls! { all, native => model, velc_base::errno::__errno_location:
    #[cfg(target_arch = "aarch64")]
    call inotify_init() => inotify_init1 [0i32];
    #[cfg(target_arch = "aarch64")]
    call inotify_init1(f) => inotify_init1 [f];
    call inotify_add_watch(d,p,m) => inotify_add_watch [d,p,m];
    call inotify_rm_watch(d,w) => inotify_rm_watch [d,w];
}

#[cfg(target_arch = "x86_64")]
flows! { [native = model, velc_base::errno::__errno_location = calls::errno]
    fallbacks {
        let mut flags: i32 = kani::any();
        let r = if kani::any() { flags = 0; inotify_init() } else { inotify_init1(flags) };
        calls::same(r as isize, |m| {
            let r = m.call(numbers::inotify_init1, &[flags.register()]);
            let r = if r == -38 && flags == 0 { m.call(numbers::inotify_init, &[]) } else { r };
            m.ret(r)
        });
    }
}
