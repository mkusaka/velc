//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

flows! { [crate::arch::native_syscall = calls::kernel, crate::__errno_location = calls::errno]
    file_or_directory {
        let path: *const c_char = Argument::free();
        let here = -100i32 as usize;
        calls::same(remove(path) as isize, |m| {
            let mut r = m.call(numbers::unlinkat, &[here, path.addr(), 0]);
            if r == -21 {
                r = m.call(numbers::unlinkat, &[here, path.addr(), 0x200]);
            }
            m.ret(r)
        });
    }
}
