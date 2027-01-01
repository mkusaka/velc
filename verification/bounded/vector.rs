//! See `calls.rs`.
use crate::vector::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {crate::vector::raw as native, calls::words6 as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

calls! { all, native => model, crate::vector::__errno_location, velc_thread::cancel::syscall_cp:
    point readv(d, v, n) => readv [d, v, n];
    point writev(d, v, n) => writev [d, v, n];
    call __velc_writev_plain(d, v, n) => writev [d, v, n];
    point preadv(d, v, n, o) => preadv [d, v, n, o, o >> 32];
}

flows! { [native = model, crate::vector::__errno_location = calls::errno,
          velc_thread::cancel::syscall_cp = point]
    write_at {
        let (fd, v, n, mut at): (i32, *const Iovec, i32, i64) = (kani::any(), Argument::free(), kani::any(), kani::any());
        let r = pwritev(fd, v, n, at);
        if at == -1 {
            at -= 1;
        }
        calls::same(r, |m| {
            let words = [fd.register(), v.addr(), n.register(), at as usize, (at >> 32) as usize, 0x20];
            let r = m.point(numbers::pwritev2, &words);
            if r != -95 && r != -38 {
                return m.ret(r);
            }
            let flags = m.call(numbers::fcntl, &[fd.register(), 3]);
            if m.ret(flags) & 0x400 != 0 {
                return m.ret(-95);
            }
            let r = m.point(numbers::pwritev, &words[..5]);
            m.ret(r)
        });
    }
    with_flags {
        let (fd, v, n, at, flags): (i32, *const Iovec, i32, i64, i32) =
            (kani::any(), Argument::free(), kani::any(), kani::any(), kani::any());
        let write: bool = kani::any();
        let r = if write { pwritev2(fd, v, n, at, flags) } else { preadv2(fd, v, n, at, flags) };
        calls::same(r, |m| {
            let pick = |a, b| if write { a } else { b };
            let words = [fd.register(), v.addr(), n.register(), at as usize, (at >> 32) as usize, flags.register()];
            let r = if flags != 0 {
                m.point(pick(numbers::pwritev2, numbers::preadv2), &words)
            } else if at == -1 {
                m.point(pick(numbers::writev, numbers::readv), &words[..3])
            } else {
                m.point(pick(numbers::pwritev, numbers::preadv), &words[..5])
            };
            m.ret(r)
        });
    }
}
