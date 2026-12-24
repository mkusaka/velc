use crate::checks::{self, Span};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_char, c_int, c_void};
use core::ptr;

unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
    fn strlen(p: *const c_char) -> usize;
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn mkdir(path: *const c_char, mode: u32) -> c_int;
}

#[inline(always)]
pub(crate) fn raw_random(buf: *mut u8, n: usize, flags: u32) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") checks::SYS_GETRANDOM=>r,in("rdi") buf,
            in("rsi") n,in("rdx") flags as usize,lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(checks::SYS_GETRANDOM),
                crate::arch::Word::word(buf),
                crate::arch::Word::word(n),
                crate::arch::Word::word(flags as usize),
                0,
                0,
                0,
            ) as _;
        }
    }
    r
}
#[inline(always)]
fn errno(e: c_int) -> c_int {
    unsafe { __errno_location().write(e) };
    -1
}
#[inline(always)]
fn last_errno() -> c_int {
    unsafe { __errno_location().read() }
}

/// # Safety
/// buf is writable for n bytes if the call requests nonzero output.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn getrandom(buf: *mut c_void, n: usize, flags: u32) -> isize {
    // SAFETY: the caller owns the output buffer.
    let r = unsafe {
        __velc_syscall_cp(
            checks::SYS_GETRANDOM,
            buf.expose_provenance(),
            n,
            flags as usize,
            0,
            0,
            0,
        )
    };
    let e = checks::raw_errno(r);
    if e != 0 {
        errno(e) as isize
    } else {
        r as isize
    }
}

#[inline]
unsafe fn fill(buf: *mut u8, n: usize) -> c_int {
    let gathered = unsafe { crate::entropy::gather(buf, n) };
    let _accepted = gathered.done;
    if gathered.errno != 0 {
        return errno(gathered.errno);
    }
    if gathered.interrupted {
        let _ = errno(checks::EINTR);
    }
    0
}

/// # Safety
/// buf is writable for n bytes on a valid-size successful call. A zero
/// length is a no-op and does not dereference buf.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn getentropy(buf: *mut c_void, n: usize) -> c_int {
    unsafe { fill(buf.cast(), n) }
}

#[inline]
unsafe fn slot(template: *mut c_char, suffix: c_int) -> Option<(usize, Span)> {
    if template.is_null() {
        return None;
    }
    let n = unsafe { strlen(template) };
    let span = checks::template_span(n, suffix)?;
    let scratch = unsafe {
        template
            .cast::<u8>()
            .add(span.start)
            .cast::<[u8; checks::WIDTH]>()
            .read()
    };
    if !checks::placeholders(&scratch) {
        return None;
    }
    Some((n, span))
}

#[inline]
unsafe fn overwrite(template: *mut c_char, n: usize, span: &Span, name: &[u8; checks::WIDTH]) {
    // C caller owns a writable NUL-terminated template. The verified span
    // lies strictly inside its non-NUL prefix and precedes the exact suffix.
    let bytes = unsafe { core::slice::from_raw_parts_mut(template.cast::<u8>(), n) };
    checks::replace(bytes, span, name);
}

enum Create {
    File(c_int),
    Dir,
}

fn attempt(template: *const c_char, kind: &Create) -> c_int {
    match *kind {
        Create::File(flags) => unsafe { open(template, flags, checks::FILE_MODE) },
        Create::Dir => unsafe { mkdir(template, checks::DIR_MODE) },
    }
}

unsafe fn temporary(template: *mut c_char, suffix: c_int, kind: Create) -> c_int {
    let Some((n, span)) = (unsafe { slot(template, suffix) }) else {
        return errno(checks::EINVAL);
    };
    let mut attempts = checks::ATTEMPT_MAX;
    loop {
        let mut seed = [0u8; checks::WIDTH];
        if unsafe { fill(seed.as_mut_ptr(), seed.len()) } != 0 {
            unsafe { overwrite(template, n, &span, b"XXXXXX") };
            return -1;
        }
        let name = checks::name_letters(&seed);
        unsafe { overwrite(template, n, &span, &name) };
        let r = attempt(template, &kind);
        if r >= 0 {
            return r;
        }
        let Some(left) = checks::retry(attempts, last_errno()) else {
            unsafe { overwrite(template, n, &span, b"XXXXXX") };
            return -1;
        };
        attempts = left;
    }
}

/// # Safety
/// template is writable, NUL-terminated and large enough for the in-place
/// substitution; suffix is measured in bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __mkostemps(template: *mut c_char, suffix: c_int, flags: c_int) -> c_int {
    let Some(flags) = checks::open_flags(flags) else {
        return errno(checks::EINVAL);
    };
    unsafe { temporary(template, suffix, Create::File(flags)) }
}
/// # Safety
/// template is a writable NUL-terminated string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mkstemp(template: *mut c_char) -> c_int {
    unsafe { __mkostemps(template, 0, 0) }
}
/// # Safety
/// template is a writable NUL-terminated string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mkostemp(template: *mut c_char, flags: c_int) -> c_int {
    unsafe { __mkostemps(template, 0, flags) }
}
/// # Safety
/// template is a writable NUL-terminated string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mkstemps(template: *mut c_char, suffix: c_int) -> c_int {
    unsafe { __mkostemps(template, suffix, 0) }
}
/// # Safety
/// template is a writable NUL-terminated string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mkdtemp(template: *mut c_char) -> *mut c_char {
    if unsafe { temporary(template, 0, Create::Dir) } == 0 {
        template
    } else {
        ptr::null_mut()
    }
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __mkostemps",
    ".weak mkostemps",
    ".set mkostemps,__mkostemps",
);
