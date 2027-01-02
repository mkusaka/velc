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
static mut STAT_PATH: Option<usize> = None;
static mut STAT_VALUES: (u64, u64) = (0, 0);
static mut STAT_ERROR: Option<i32> = None;
static mut STAT_BEFORE: i32 = 0;

unsafe extern "C" fn describe(path: *const c_char, out: *mut Stat) -> i32 {
    unsafe {
        let previous = STAT_PATH;
        assert!(previous.is_none() && calls::ERRNO == STAT_BEFORE);
        STAT_PATH = Some(path.addr());
        if let Some(errno) = STAT_ERROR {
            calls::ERRNO = errno;
            -1
        } else {
            let (dev, ino) = STAT_VALUES;
            out.write(Stat { dev, ino, tail: [MaybeUninit::uninit(); 16] });
            0
        }
    }
}

#[kani::proof]
#[kani::stub(super::stat, describe)]
#[kani::stub(super::__errno_location, calls::errno)]
fn file_key() {
    use calls::Argument;
    let path = Argument::free();
    let (id, before, dev, ino): (i32, i32, u64, u64) = kani::any();
    let error = calls::possible_errno();
    unsafe {
        STAT_VALUES = (dev, ino);
        STAT_ERROR = error;
        STAT_BEFORE = before;
        calls::ERRNO = before;
        let actual = ftok(path, id);
        let request = STAT_PATH;
        assert!(request == Some(path.addr()));
        let [low, high] = (ino as u16).to_le_bytes();
        let key = i32::from_le_bytes([low, high, dev as u8, id as u8]);
        kani::assert(actual == if error.is_some() { -1 } else { key }, "ftok joins the inode, device and project bits");
        assert!(calls::ERRNO == error.unwrap_or(before));
    }
}

// musl src/ipc/semget.c has one direct native request or rejects n early.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(crate::__errno_location, calls::errno)]
fn semaphores() {
    use calls::Argument;
    let (k, n, f, before): (i32, i32, i32, i32) = kani::any();
    unsafe { calls::ERRNO = before };
    let result = semget(k, n, f);
    if n > 0xffff {
        kani::assert(unsafe { calls::COUNT == 0 } && result == -1 && unsafe { calls::ERRNO == 22 },
                     "semget rejects counts greater than USHRT_MAX");
    } else {
        let want = calls::one_call("call", numbers::semget, &[k.register(), n.register(), f.register()], before);
        assert!(result == want as i32);
    }
}
