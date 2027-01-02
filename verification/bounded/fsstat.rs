//! `statfs` and `fstatfs` clear the object, call the kernel once and give its
//! answer, as musl 1.2.6 does, for all arguments and answers.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

// x86-64 uses musl's generic bits/statfs.h (120 bytes), not bits/stat.h.
#[cfg(target_arch = "x86_64")]
fn kernel_x86(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { kernel(n, a, b, c, d, 0, 0) }
}

/// The kernel may fill the object, which has to be clear before.
unsafe fn kernel(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        let words: *mut u64 = (&raw mut OBJECT).cast();
        let at: usize = kani::any();
        kani::assume(at < 15);
        assert!(words.add(at).read() == 0 && words.addr() == b);
        words.cast::<[u64; 15]>().write(WRITTEN);
        calls::kernel(n, a, b, c, d, e, f)
    }
}
static mut OBJECT: [u64; 16] = [0; 16];
static mut WRITTEN: [u64; 15] = [0; 15];

unsafe fn vfs_kernel(
    n: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        let p = core::ptr::with_exposed_provenance_mut::<[u64; 15]>(b);
        let at = usize::from(kani::any::<u8>() % 15);
        assert!(p.cast::<u64>().add(at).read() == 0);
        let raw = calls::kernel(n, a, b, c, d, e, f);
        if raw == 0 {
            p.write(WRITTEN);
        }
        raw
    }
}

#[cfg(target_arch = "x86_64")]
fn vfs_x86(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { vfs_kernel(n, a, b, c, d, 0, 0) }
}

// musl src/stat/statvfs.c, on the LP64 layout from include/sys/stat{fs,vfs}.h.
#[kani::proof]
#[kani::unwind(17)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, vfs_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, vfs_x86))]
#[kani::stub(crate::__errno_location, calls::errno)]
fn filesystem_view() {
    use calls::Argument;
    use core::mem::MaybeUninit;
    let (by_fd, fd, before, initialized): (bool, i32, i32, bool) = kani::any();
    let path: *const c_char = Argument::free();
    let input: [u64; 15] = kani::any();
    let old: [u64; 16] = kani::any();
    let mut canaries = old;
    let mut empty = [MaybeUninit::<u64>::uninit(); 16];
    empty[0].write(old[0]);
    empty[15].write(old[15]);
    let room = if initialized {
        canaries.as_mut_ptr()
    } else {
        empty.as_mut_ptr().cast()
    };
    unsafe {
        WRITTEN = input;
        calls::ERRNO = before;
    }
    let out = unsafe { room.add(1) }.cast::<Vfs>();
    let result = unsafe {
        if by_fd {
            fstatvfs(fd, out)
        } else {
            statvfs(path, out)
        }
    };
    let scratch = unsafe { calls::CALLS[0][2] };
    assert!(scratch != 0 && scratch != out.addr());
    let (number, first) = if by_fd {
        (numbers::fstatfs, fd.register())
    } else {
        (numbers::statfs, path.addr())
    };
    let status = calls::one_call("status", number, &[first, scratch], before) as i32;
    let [
        kind,
        bsize,
        blocks,
        free,
        avail,
        files,
        ffree,
        id,
        name,
        frsize,
        flags,
        _,
        _,
        _,
        _,
    ] = input;
    let want = [
        bsize,
        if frsize == 0 { bsize } else { frsize },
        blocks,
        free,
        avail,
        files,
        ffree,
        ffree,
        id as i32 as i64 as u64,
        flags,
        name,
        kind as u32 as u64,
        0,
        0,
    ];
    let at = usize::from(kani::any::<u8>() & 15);
    let output_word = (1..15).contains(&at);
    let preserved = if status == 0 && output_word {
        unsafe { room.add(at).read() == want[at - 1] }
    } else if !output_word || initialized {
        unsafe { room.add(at).read() == old[at] }
    } else {
        // On failure the uninitialized destination must never be read.
        true
    };
    kani::assert(
        result == status && preserved,
        "statvfs converts every native result word and preserves the caller frame",
    );
}

#[kani::proof]
#[kani::unwind(17)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, kernel_x86))]
#[kani::stub(crate::__errno_location, calls::errno)]
fn native() {
    use calls::Argument;
    let (path, fd, before): (*const c_char, i32, i32) =
        (Argument::free(), kani::any(), kani::any());
    let after = unsafe {
        OBJECT = kani::any();
        WRITTEN = kani::any();
        calls::ERRNO = before;
        OBJECT[15]
    };
    let out = &raw mut OBJECT;
    let (result, number, first) = if kani::any() {
        (
            unsafe { stat_native(path, out.cast()) },
            numbers::statfs,
            path.register(),
        )
    } else {
        (
            unsafe { fstat_native(fd, out.cast()) },
            numbers::fstatfs,
            fd.register(),
        )
    };
    assert!(result == calls::one_call("call", number, &[first, out.addr()], before) as i32);
    let at: usize = kani::any();
    kani::assume(at < 15);
    assert!(unsafe { OBJECT[at] == WRITTEN[at] && OBJECT[15] == after });
}
