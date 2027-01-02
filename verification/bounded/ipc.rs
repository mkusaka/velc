//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

// musl's x86-64 syscall_arch.h sets IPC_64 to zero and has no SYS_ipc.
#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words5 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);
calls! { all, native => model, crate::__errno_location, velc_thread::cancel::syscall_cp:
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

// musl src/ipc/ftok.c combines the low inode, device and project bits.
static mut STAT_CALLED: bool = false;
static mut STAT_PATH: usize = 0;
static mut STAT_VALUES: (u64, u64) = (0, 0);
static mut STAT_FAILURE: bool = false;
static mut STAT_ERRNO: i32 = 0;
static mut STAT_BEFORE: i32 = 0;

unsafe extern "C" fn describe(path: *const c_char, out: *mut Stat) -> i32 {
    unsafe {
        kani::assert(
            !STAT_CALLED && calls::ERRNO == STAT_BEFORE,
            "ftok delegate sees the caller errno",
        );
        STAT_CALLED = true;
        STAT_PATH = path.addr();
        calls::ERRNO = STAT_ERRNO;
        if STAT_FAILURE {
            // The common delegate can fail after writing part of its local output.
            if kani::any() {
                let at = usize::from(kani::any::<u8>()) % size_of::<Stat>();
                out.cast::<u8>().add(at).write(kani::any());
            }
            -1
        } else {
            let (dev, ino) = STAT_VALUES;
            out.write(Stat {
                dev,
                ino,
                tail: [MaybeUninit::uninit(); 16],
            });
            0
        }
    }
}

#[kani::proof]
#[kani::stub(super::stat, describe)]
#[kani::stub(super::__errno_location, calls::errno)]
fn file_key() {
    let (id, before, dev, ino): (i32, i32, u64, u64) = kani::any();
    let (first, second, failure, changes_errno): (u8, u8, bool, bool) = kani::any();
    let after = if changes_errno { kani::any() } else { before };
    let mut name = [first, second, 0];
    let path = name.as_mut_ptr().cast();
    unsafe {
        STAT_VALUES = (dev, ino);
        STAT_FAILURE = failure;
        STAT_ERRNO = after;
        STAT_BEFORE = before;
        calls::ERRNO = before;
        let actual = ftok(path, id);
        assert!(STAT_CALLED && STAT_PATH == path.addr());
        let [low, high] = (ino as u16).to_le_bytes();
        let key = i32::from_le_bytes([low, high, dev as u8, id as u8]);
        kani::assert(
            actual == if failure { -1 } else { key },
            "ftok joins the inode, device and project bits",
        );
        kani::assert(calls::ERRNO == after, "ftok retains the delegate errno");
        assert!(name[0] == first && name[1] == second && name[2] == 0);
    }
}

flows! { [native = model, crate::__errno_location = calls::errno]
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
