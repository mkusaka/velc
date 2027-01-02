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

static mut PROC_NAME: Option<(usize, u32)> = None;
static mut NAME_IMAGE: [u8; 25] = [0; 25];
static mut NAME_BYTES: usize = 0;

unsafe extern "C" fn proc_name(out: *mut c_char, fd: u32) {
    unsafe {
        let previous = PROC_NAME;
        assert!(previous.is_none());
        PROC_NAME = Some((out.addr(), fd));
        assert!(calls::ERRNO == calls::BEFORE);
        let mut image = NAME_IMAGE;
        let len = NAME_BYTES;
        image[len - 1] = 0;
        ptr::copy_nonoverlapping(image.as_ptr(), out.cast(), len);
    }
}

unsafe fn chdir_kernel(
    n: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        if n == numbers::chdir {
            let at = usize::from(kani::any::<u8>() % 25);
            let name = core::ptr::with_exposed_provenance::<u8>(a);
            let (built, _) = PROC_NAME.unwrap();
            kani::assert(
                a == built
                    && name.add(at).read()
                        == if at + 1 < NAME_BYTES {
                            NAME_IMAGE[at]
                        } else {
                            0
                        },
                "fchdir forwards the procfd path unchanged",
            );
        }
        calls::kernel(n, a, b, c, d, e, f)
    }
}

#[cfg(target_arch = "x86_64")]
fn chdir_x86(n: usize, a: usize, b: usize, c: usize) -> usize {
    unsafe { chdir_kernel(n, a, b, c, 0, 0, 0) }
}

// musl src/unistd/fchdir.c. The procfd builder is the shared C boundary.
#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, chdir_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, chdir_x86))]
#[kani::stub(crate::__procfdname, proc_name)]
#[kani::stub(crate::__errno_location, calls::errno)]
fn directory_descriptor() {
    use calls::Argument;
    let (fd, errno): (i32, i32) = kani::any();
    unsafe {
        calls::BEFORE = errno;
        calls::ERRNO = errno;
        NAME_IMAGE = kani::any();
        // /proc/self/fd/, one to ten decimal digits, and a terminator.
        NAME_BYTES = 16 + usize::from(kani::any::<u8>() % 10);
    }
    let result = fchdir(fd);
    let [number, first, ..] = unsafe { calls::CALLS[0] };
    kani::assert(
        number == numbers::fchdir && first == fd.register(),
        "fchdir sends the original descriptor first",
    );
    let proc = unsafe { PROC_NAME };
    calls::same(result as isize, |m| {
        let status = m.call(numbers::fchdir, &[fd.register()]);
        kani::assume(status == 0 || (-4095..0).contains(&status));
        if status != -9 {
            assert!(proc.is_none());
            return m.ret(status);
        }
        let probe = m.call(numbers::fcntl, &[fd.register(), 1]);
        kani::assume(probe >= 0 || (-4095..0).contains(&probe));
        if probe < 0 {
            assert!(proc.is_none());
            return m.ret(status);
        }
        let (name, slot) = proc.unwrap();
        assert!(slot == fd as u32);
        let status = m.call(numbers::chdir, &[name]);
        kani::assume(status == 0 || (-4095..0).contains(&status));
        m.ret(status)
    });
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
