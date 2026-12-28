//! See `calls.rs`.
use super::*;
use crate::directory::getdents;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

const HERE: i32 = -100;
calls! { all, crate::arch::native_syscall, velc_base::errno::__errno_location:
    plain getuid() => getuid [];
    plain getgid() => getgid [];
    plain geteuid() => geteuid [];
    plain getegid() => getegid [];
    plain getpgrp() => getpgid [0];
    call getpgid(p) => getpgid [p];
    call setpgid(p, g) => setpgid [p, g];
    call setpgrp() => setpgid [0, 0];
    call getsid(p) => getsid [p];
    call setsid() => setsid [];
    call mknod(p, m, d) => mknodat [HERE, p, m, d];
    call mknodat(f, p, m, d) => mknodat [f, p, m, d];
    call mkfifo(p, m) => mknodat [HERE, p, m | 0o10000, 0];
    call mkfifoat(f, p, m) => mknodat [f, p, m | 0o10000, 0];
    call getdents(f, p, n) => getdents64 [f, p, if n > 0x7fff_ffff { 0x7fff_ffff } else { n }];
    call __velc_ioctl(f, r, a) => ioctl [f, r, a];
}

flows! { [crate::arch::native_syscall = calls::kernel, velc_base::errno::__errno_location = calls::errno]
    third_descriptor {
        let (old, new, flags): (i32, i32, i32) = (kani::any(), kani::any(), kani::any());
        // The kernel refuses equal descriptors itself, with the same error.
        kani::assume(old != new);
        calls::same(__dup3(old, new, flags) as isize, |m| loop {
            let r = m.call(numbers::dup3, &[old.register(), new.register(), flags.register()]);
            if r != -16 {
                return m.ret(r);
            }
        });
    }
}
