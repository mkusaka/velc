//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

point!(crate::arch::syscall);
calls! { all, crate::arch::native_syscall, crate::__errno_location, velc_thread::cancel::syscall_cp:
    call msgget(k, f) => msgget [k, f];
    call msgctl(q, c, p) => msgctl [q, c, p];
    point msgsnd(q, p, n, f) => msgsnd [q, p, n, f];
    point msgrcv(q, p, n, t, f) => msgrcv [q, p, n, t, f];
    call semctl_native(i, n, c, a) => semctl [i, n, c, if matches!(c, 1 | 2 | 3 | 13 | 16 | 17 | 18 | 19 | 20) { a } else { 0 }];
    call semop(i, p, n) => semop [i, p, n];
    call semtimedop(i, p, n, t) => semtimedop [i, p, n, t];
    call shmget(k, n, f) => shmget [k, if n > isize::MAX as usize { usize::MAX } else { n }, f];
    call shmat(i, p, f) => shmat [i, p, f];
    call shmdt(p) => shmdt [p];
    call shmctl(i, c, p) => shmctl [i, c, p];
}

flows! { [crate::arch::native_syscall = calls::kernel, crate::__errno_location = calls::errno]
    semaphores {
        let (k, n, f): (i32, i32, i32) = (kani::any(), kani::any(), kani::any());
        calls::same(semget(k, n, f) as isize, |m| {
            if n > 0xffff {
                return m.ret(-22);
            }
            let r = m.call(numbers::semget, &[k.register(), n.register(), f.register()]);
            m.ret(r)
        });
    }
}
