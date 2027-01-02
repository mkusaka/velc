//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words3 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { memory_descriptor, native => model, crate::__errno_location:
    call memfd_create(p, flags) => memfd_create [p, flags];
}

flows! { [native = model, crate::__errno_location = calls::errno]
    file_or_directory {
        let path: *const c_char = Argument::free();
        calls::same(remove(path) as isize, |m| {
            #[cfg(target_arch = "aarch64")]
            let mut remove = |flags| m.call(numbers::unlinkat, &[(-100i32) as usize, path.addr(), flags]);
            // musl uses the old calls when SYS_unlink and SYS_rmdir exist.
            #[cfg(target_arch = "x86_64")]
            let mut remove = |flags| m.call(if flags == 0 { numbers::unlink } else { numbers::rmdir }, &[path.addr()]);
            let r = remove(0);
            let r = if r == -21 { remove(0x200) } else { r };
            m.ret(r)
        });
    }
}
