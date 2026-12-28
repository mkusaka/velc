//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::arch::native_syscall, velc_base::errno::__errno_location:
    call inotify_init() => inotify_init1 [0i32];
    call inotify_init1(f) => inotify_init1 [f];
    call inotify_add_watch(d,p,m) => inotify_add_watch [d,p,m];
    call inotify_rm_watch(d,w) => inotify_rm_watch [d,w];
}
