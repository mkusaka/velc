//! See `calls.rs`.
use crate::fsmeta::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

const HERE: i32 = -100;

point!(crate::arch::syscall);

calls! { all, crate::arch::native_syscall, velc_base::errno::__errno_location, crate::fsmeta::__velc_syscall_cp:
    call chown(p,u,g) => fchownat [HERE,p,u,g,0i32];
    call lchown(p,u,g) => fchownat [HERE,p,u,g,0x100i32];
    call fchownat(d,p,u,g,f) => fchownat [d,p,u,g,f];
    point fdatasync(d) => fdatasync [d];
    call syncfs(d) => syncfs [d];
}
