//! See `calls.rs`.
use crate::fsmeta::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {crate::fsmeta::raw as native, calls::words5 as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

calls! { all, native => model, velc_base::errno::__errno_location, velc_thread::cancel::syscall_cp:
    #[cfg(target_arch = "aarch64")]
    call chown(p,u,g) => fchownat [(-100i32),p,u,g,0i32];
    #[cfg(target_arch = "aarch64")]
    call lchown(p,u,g) => fchownat [(-100i32),p,u,g,0x100i32];
    #[cfg(target_arch = "x86_64")]
    call chown(p,u,g) => chown [p,u,g];
    #[cfg(target_arch = "x86_64")]
    call lchown(p,u,g) => lchown [p,u,g];
    call fchownat(d,p,u,g,f) => fchownat [d,p,u,g,f];
    point fdatasync(d) => fdatasync [d];
    call syncfs(d) => syncfs [d];
}

#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn sync_all() {
    let before = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    sync();
    calls::one_request("plain", numbers::sync, &[]);
    assert!(unsafe { calls::ERRNO } == before);
}
