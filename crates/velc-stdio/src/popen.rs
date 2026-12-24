use super::Lock;
use super::{__errno_location, HEAD, REGISTRY, close, fail, fclose, fdopen, file, kernel_fcntl};
use core::{
    ffi::{c_char, c_void},
    mem::MaybeUninit,
    ptr,
    sync::atomic::Ordering,
};
use vstd::prelude::*;
type Strings = *const *const c_char;
type Sigset = [u64; 16];
#[repr(C, align(8))]
struct Actions([MaybeUninit<u8>; 80]);
#[repr(C, align(8))]
struct Attr([MaybeUninit<u8>; 336]);
#[repr(C)]
struct SigAction {
    handler: usize,
    mask: Sigset,
    flags: u32,
    restorer: usize,
}
unsafe extern "C" {
    static __environ: Strings;
    fn pipe2(out: *mut i32, flags: i32) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn posix_spawn(
        pid: *mut i32,
        path: *const c_char,
        actions: *const Actions,
        attr: *const Attr,
        args: Strings,
        env: Strings,
    ) -> i32;
    fn posix_spawn_file_actions_init(a: *mut Actions) -> i32;
    fn posix_spawn_file_actions_destroy(a: *mut Actions) -> i32;
    fn posix_spawn_file_actions_addclose(a: *mut Actions, fd: i32) -> i32;
    fn posix_spawn_file_actions_adddup2(a: *mut Actions, fd: i32, target: i32) -> i32;
    fn posix_spawnattr_init(a: *mut Attr) -> i32;
    fn posix_spawnattr_destroy(a: *mut Attr) -> i32;
    fn posix_spawnattr_setsigmask(a: *mut Attr, mask: *const Sigset) -> i32;
    fn posix_spawnattr_setsigdefault(a: *mut Attr, mask: *const Sigset) -> i32;
    fn posix_spawnattr_setflags(a: *mut Attr, flags: i16) -> i32;
    fn sigaction(sig: i32, new: *const SigAction, old: *mut SigAction) -> i32;
    fn sigprocmask(how: i32, set: *const Sigset, old: *mut Sigset) -> i32;
    fn pthread_testcancel();
    fn __velc_cancel_mode_metadata(request: i32, old: *mut i32) -> i32;
}
/// Runs `f` with the calling thread's cancellation mode replaced by `request`.
fn with_mode<T>(request: i32, f: impl FnOnce() -> T) -> T {
    let mut old = 0;
    // SAFETY: the mode belongs to this thread; a disabled one is left alone.
    unsafe {
        __velc_cancel_mode_metadata(1, &raw mut old);
        __velc_cancel_mode_metadata(if old == 1 { 1 } else { request }, ptr::null_mut());
        let value = f();
        __velc_cancel_mode_metadata(old, ptr::null_mut());
        value
    }
}
verus! {
fn endpoints(reading:bool)->(r:(usize,i32))
 ensures r.0<=1,r.0 as int+r.1==1,r.0==if reading{0usize}else{1usize},
{if reading{(0,1)}else{(1,0)}}
fn mode_flags(bits:u8,byte:u8)->(r:u8)
 ensures r == bits | (if byte==b'e'{1u8}else if byte==b'+'{2u8}else{0u8})
{bits | (if byte==b'e'{1}else if byte==b'+'{2}else{0})}
fn previous_close(fd:i32,child:i32,parent:i32)->(r:bool)
 ensures r==(fd>=0&&fd!=child&&fd!=parent)
{fd>=0&&fd!=child&&fd!=parent}
fn retry_wait(result:i32,errno:i32)->(r:bool)
 ensures r==(result<0&&errno==4)
{result<0&&errno==4}
fn reset_mask(int_ignored:bool,quit_ignored:bool)->(r:u64)
 ensures r==(if int_ignored{0u64}else{2u64})+(if quit_ignored{0u64}else{4u64})
{(if int_ignored{0}else{2})+(if quit_ignored{0}else{4})}
}
fn spawn(cmd: *const c_char, actions: *const Actions, attr: *const Attr) -> Result<i32, i32> {
    let args = [c"sh".as_ptr(), c"-c".as_ptr(), cmd, ptr::null()];
    let mut pid = -1;
    let e = unsafe {
        posix_spawn(
            &mut pid,
            c"/bin/sh".as_ptr(),
            actions,
            attr,
            args.as_ptr(),
            __environ,
        )
    };
    if e == 0 { Ok(pid) } else { Err(e) }
}
fn wait(pid: i32) -> i32 {
    let mut status = 0;
    loop {
        let r = unsafe { waitpid(pid, &mut status, 0) };
        if r >= 0 {
            return status;
        }
        if !retry_wait(r, unsafe { *__errno_location() }) {
            return -1;
        }
    }
}
fn preserve_close(fd: i32) {
    let e = unsafe { *__errno_location() };
    unsafe { close(fd) };
    super::errno(e);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn popen(cmd: *const c_char, mode: *const u8) -> *mut c_void {
    if cmd.is_null() || mode.is_null() {
        return fail(22, ptr::null_mut());
    }
    let first = unsafe { mode.read() };
    if first != b'r' && first != b'w' {
        return fail(22, ptr::null_mut());
    }
    let mut flags = 0;
    let mut p_mode = mode;
    loop {
        p_mode = unsafe { p_mode.add(1) };
        let byte = unsafe { p_mode.read() };
        if byte == 0 {
            break;
        }
        flags = mode_flags(flags, byte);
    }
    let cloexec = flags & 1 != 0;
    // Match musl's implementation: only the initial direction, '+' and
    // 'e' affect the live FILE; unrecognized trailing bytes are ignored.
    let mut normalized = [first, 0, 0];
    if flags & 2 != 0 {
        normalized[1] = b'+';
    }
    let (p, target) = endpoints(first == b'r');
    let mut descriptors = [-1; 2];
    if unsafe { pipe2(descriptors.as_mut_ptr(), 0o2000000) } != 0 {
        return ptr::null_mut();
    }
    let (parent, child) = if p == 0 {
        (descriptors[0], descriptors[1])
    } else {
        (descriptors[1], descriptors[0])
    };
    let _registry = REGISTRY.hold();
    let f = unsafe { fdopen(parent, normalized.as_ptr()) };
    if f.is_null() {
        preserve_close(parent);
        preserve_close(child);
        return f;
    }
    let mut a = MaybeUninit::<Actions>::uninit();
    let a = a.as_mut_ptr();
    let init = unsafe { posix_spawn_file_actions_init(a) };
    let run = (|| {
        if init != 0 {
            return Err(init);
        }
        let mut q = HEAD.load(Ordering::Relaxed);
        while !q.is_null() {
            let previous = unsafe { &*q };
            let fd = previous.descriptor();
            if previous.pipe_pid.load(Ordering::Relaxed) > 0 && previous_close(fd, child, parent) {
                let e = unsafe { posix_spawn_file_actions_addclose(a, fd) };
                if e != 0 {
                    return Err(e);
                }
            }
            q = previous.next.load(Ordering::Relaxed);
        }
        if parent != target {
            let e = unsafe { posix_spawn_file_actions_addclose(a, parent) };
            if e != 0 {
                return Err(e);
            }
        }
        let e = unsafe { posix_spawn_file_actions_adddup2(a, child, target) };
        if e != 0 {
            return Err(e);
        }
        if child != target {
            let e = unsafe { posix_spawn_file_actions_addclose(a, child) };
            if e != 0 {
                return Err(e);
            }
        }
        spawn(cmd, a, ptr::null())
    })();
    if init == 0 {
        unsafe { posix_spawn_file_actions_destroy(a) };
    }
    preserve_close(child);
    match run {
        Ok(pid) => {
            if !cloexec && kernel_fcntl(parent, 2, 0) < 0 {
                let e = unsafe { *__errno_location() };
                unsafe { fclose(f) };
                wait(pid);
                return fail(e, ptr::null_mut());
            }
            if let Some(io) = unsafe { file(f) } {
                io.pipe_pid.store(pid, Ordering::Relaxed);
            }
            f
        }
        Err(e) => {
            unsafe { fclose(f) };
            fail(e, ptr::null_mut())
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pclose(f: *mut c_void) -> i32 {
    let registry = REGISTRY.hold();
    let Some(io) = (unsafe { file(f) }) else {
        return fail(22, -1);
    };
    let pid = io.pipe_pid.load(Ordering::Relaxed);
    if pid <= 0 {
        return fail(22, -1);
    }
    unsafe { fclose(f) };
    drop(registry);
    // Unlike system, this wait is not a cancellation point.
    with_mode(1, || wait(pid))
}
pub(super) static SYSTEM: Lock = Lock::new();
#[unsafe(no_mangle)]
pub unsafe extern "C" fn system(cmd: *const c_char) -> i32 {
    unsafe { pthread_testcancel() };
    if cmd.is_null() {
        return 1;
    }
    // While masked, a request ends the wait with ECANCELED, so the signal
    // dispositions and the lock are restored before the thread goes away.
    let status = with_mode(2, || run(cmd));
    if status == -1 && unsafe { *__errno_location() } == 125 {
        unsafe { pthread_testcancel() };
    }
    status
}
fn run(cmd: *const c_char) -> i32 {
    let _serial = SYSTEM.hold();
    let ignore = SigAction {
        handler: 1,
        mask: [0; 16],
        flags: 0,
        restorer: 0,
    };
    let mut i = MaybeUninit::<SigAction>::uninit();
    let mut q = MaybeUninit::<SigAction>::uninit();
    if unsafe { sigaction(2, &ignore, i.as_mut_ptr()) } < 0 {
        return -1;
    }
    if unsafe { sigaction(3, &ignore, q.as_mut_ptr()) } < 0 {
        let e = unsafe { *__errno_location() };
        unsafe { sigaction(2, i.as_ptr(), ptr::null_mut()) };
        return fail(e, -1);
    }
    let oldint = unsafe { i.assume_init() };
    let oldquit = unsafe { q.assume_init() };
    let mut old = [0; 16];
    let mut block = [0; 16];
    block[0] = 1 << 16;
    let blocked = unsafe { sigprocmask(0, &block, &mut old) } == 0;
    let result = (|| {
        if !blocked {
            return Err(unsafe { *__errno_location() });
        }
        let mut reset = [0; 16];
        reset[0] = reset_mask(oldint.handler == 1, oldquit.handler == 1);
        let mut a = MaybeUninit::<Attr>::uninit();
        let a = a.as_mut_ptr();
        let e = unsafe { posix_spawnattr_init(a) };
        if e != 0 {
            return Err(e);
        }
        let res = (|| {
            let e = unsafe { posix_spawnattr_setsigmask(a, &old) };
            if e != 0 {
                return Err(e);
            }
            let e = unsafe { posix_spawnattr_setsigdefault(a, &reset) };
            if e != 0 {
                return Err(e);
            }
            let e = unsafe { posix_spawnattr_setflags(a, 12) };
            if e != 0 {
                return Err(e);
            }
            let pid = spawn(cmd, ptr::null(), a)?;
            let status = wait(pid);
            if status < 0 {
                Err(unsafe { *__errno_location() })
            } else {
                Ok(status)
            }
        })();
        unsafe { posix_spawnattr_destroy(a) };
        res
    })();
    unsafe {
        sigaction(2, &oldint, ptr::null_mut());
        sigaction(3, &oldquit, ptr::null_mut());
        if blocked {
            sigprocmask(2, &old, ptr::null_mut());
        }
    }
    result.unwrap_or_else(|e| fail(e, -1))
}
