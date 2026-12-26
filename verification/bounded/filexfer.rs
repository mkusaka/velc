//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::arch::native_syscall, crate::__errno_location:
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
