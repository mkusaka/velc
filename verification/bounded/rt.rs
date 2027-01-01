//! See `calls.rs`.
use crate::runtime::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {calls::array6 as model, velc_base::gate::raw as native};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(vectors);

calls! { all, native => model, velc_base::raw::errno_pointer, velc_thread::cancel::syscall_cp:
    point read(d,b,n) => read [d,b,n];
    point write(d,b,n) => write [d,b,n];
    point pread(d,b,n,o) => pread64 [d,b,n,o];
    call lseek(d,o,w) => lseek [d,o,w];
    plain getpid() => getpid [];
    plain getppid() => getppid [];
    call dup(d) => dup [d];
    call unlinkat(d,p,f) => unlinkat [d,p,f];
    #[cfg(target_arch = "aarch64")]
    call unlink(p) => unlinkat [(-100i32),p,0i32];
    #[cfg(target_arch = "x86_64")]
    call unlink(p) => unlink [p];
    #[cfg(target_arch = "aarch64")]
    call pipe(p) => pipe2 [p,0i32];
    #[cfg(target_arch = "x86_64")]
    call pipe(p) => pipe [p];
    point fsync(d) => fsync [d];
}

static mut AIO_CLOSE: Option<i32> = None;
unsafe extern "C" fn no_operations(fd: i32) -> i32 {
    unsafe {
        let previous = AIO_CLOSE;
        kani::assert(
            previous.is_none() && calls::COUNT == 0,
            "AIO close precedes the kernel call once",
        );
        AIO_CLOSE = Some(fd);
    }
    fd
}
/// What the kernel reads at the time of the call.
static mut PART: [usize; 2] = [0; 2];
unsafe fn vectors(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        if n == numbers::pwritev2 {
            PART = core::ptr::with_exposed_provenance::<[usize; 2]>(b).read();
        }
        calls::kernel(n, a, b, c, d, e, f)
    }
}
#[cfg(target_arch = "x86_64")]
use calls::array6 as flow_model;
#[cfg(target_arch = "aarch64")]
use vectors as flow_model;

flows! { [native = flow_model, velc_base::raw::errno_pointer = calls::errno_pointer,
          velc_thread::cancel::syscall_cp = point, crate::runtime::__velc_aio_close = no_operations]
    closing {
        let fd: i32 = kani::any();
        let result = close(fd);
        let hook = AIO_CLOSE;
        kani::assert(hook == Some(fd), "AIO close receives the descriptor");
        calls::same(result as isize, |m| match m.point(numbers::close, &[fd.register()]) {
            -4 => 0,
            r => m.ret(r),
        });
    }
    second_descriptor {
        let (old, new): (i32, i32) = (kani::any(), kani::any());
        let r = dup2(old, new);
        #[cfg(target_arch = "aarch64")]
        {
            // F_GETFD gives a flag of an open descriptor, or EBADF.
            let answer = calls::ANSWERS[0] as isize;
            kani::assume(old != new || answer == -9 || (old >= 0 && (answer == 0 || answer == 1)));
        }
        calls::same(r as isize, |m| {
            #[cfg(target_arch = "aarch64")]
            if old == new {
                return match m.call(numbers::fcntl, &[old.register(), 1]) {
                    0.. => old as isize,
                    r => m.ret(r),
                };
            }
            loop {
                #[cfg(target_arch = "aarch64")]
                let r = m.call(numbers::dup3, &[old.register(), new.register(), 0]);
                // musl src/unistd/dup2.c uses SYS_dup2 even for equal descriptors.
                #[cfg(target_arch = "x86_64")]
                let r = m.call(numbers::dup2, &[old.register(), new.register()]);
                if r != -16 {
                    return m.ret(r);
                }
            }
        });
    }
    write_at {
        let (fd, buffer, n, mut at): (i32, *const u8, usize, i64) = (kani::any(), Argument::free(), kani::any(), kani::any());
        let r = pwrite(fd, buffer.cast(), n, at);
        assert!(PART[0] == buffer.addr() && PART[1] == n);
        if at == -1 {
            at -= 1;
        }
        calls::same(r, |m| {
            let part = calls::CALLS[0][2];
            let r = m.point(numbers::pwritev2, &[fd.register(), part, 1, at as usize, (at >> 32) as usize, 0x20]);
            if r != -95 && r != -38 {
                return m.ret(r);
            }
            let flags = m.call(numbers::fcntl, &[fd.register(), 3]);
            if m.ret(flags) & 0x400 != 0 {
                return m.ret(-95);
            }
            let r = m.point(numbers::pwrite64, &[fd.register(), buffer.addr(), n, at as usize]);
            m.ret(r)
        });
    }
}
