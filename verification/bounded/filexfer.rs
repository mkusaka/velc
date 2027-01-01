//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::native_call as native, calls::u64_words6 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { all, native => model, crate::__errno_location:
    call copy_file_range(i,a,o,b,n,f) => copy_file_range [i,a,o,b,n,f];
    call sendfile(o,i,p,n) => sendfile [o,i,p,n];
    error posix_fadvise(d,b,n,a) => fadvise64 [d,b,n,a];
    error posix_fallocate(d,b,n) => fallocate [d,0i32,b,n];
    call fallocate(d,m,b,n) => fallocate [d,m,b,n];
    call readahead(d,p,n) => readahead [d,p,n];
    call sync_file_range(d,p,n,f) => sync_file_range [d,p,n,f];
    call splice(i,a,o,b,n,f) => splice [i,a,o,b,n,f];
    call tee(i,o,n,f) => tee [i,o,n,f];
    call vmsplice(d,v,n,f) => vmsplice [d,v,n,f];
}
