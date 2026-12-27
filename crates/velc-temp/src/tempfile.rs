#[cfg(verus_keep_ghost)]
use crate::checks::Span;
use crate::{caller::Room, checks};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
use vstd::prelude::*;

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

/// # Safety
/// `buf` is writable for `n` bytes.
#[inline(always)]
pub(crate) unsafe fn raw_random(buf: *mut u8, n: usize, flags: u32) -> usize {
    let r;
    // SAFETY: the kernel writes to these bytes only.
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

verus! {

#[verifier::external_body]
#[inline(always)]
fn errno(e: c_int) -> (r: c_int)
    ensures r == -1,
{
    // SAFETY: errno of this thread.
    unsafe { __errno_location().write(e) };
    -1
}

/// errno of this thread. Nothing is claimed about its value.
#[verifier::external_body]
#[inline(always)]
fn last_errno() -> c_int {
    // SAFETY: errno of this thread.
    unsafe { __errno_location().read() }
}

/// Fills the room with random bytes, or returns -1 and sets errno.
#[inline]
fn fill(mut room: Room<'_, u8>) -> (r: c_int)
    requires room.all().len() <= checks::ENTROPY_CAP,
    ensures r == 0 || r == -1,
{
    let gathered = crate::entropy::gather(&mut room);
    if gathered.errno != 0 {
        return errno(gathered.errno);
    }
    if gathered.interrupted {
        let _ = errno(checks::EINTR);
    }
    0
}

/// The last byte is a zero, so it is a string for C.
pub open spec fn text(t: Seq<u8>) -> bool {
    t.len() > 0 && t.last() == 0
}

/// The string of a C caller with the zero at its end.
///
/// # Safety
/// `at` is a string that may be written, and nobody else uses it during `'a`.
#[verifier::external_body]
#[inline(always)]
unsafe fn writable<'a>(at: *mut c_char) -> (r: &'a mut [u8])
    requires at@.addr != 0,
    ensures text(r@),
{
    // SAFETY: the contract.
    unsafe { core::slice::from_raw_parts_mut(at.cast(), strlen(at) + 1) }
}

/// What a call makes, with flags of open for a file.
pub enum Create {
    File(c_int),
    Dir,
}

/// Makes the file or directory with this name. The result may be anything.
#[verifier::external_body]
#[inline(always)]
fn attempt(name: &[u8], kind: &Create) -> c_int
    requires text(name@),
{
    let name = name.as_ptr().cast();
    // SAFETY: the name is a string.
    match *kind {
        Create::File(flags) => unsafe { open(name, flags, checks::FILE_MODE) },
        Create::Dir => unsafe { mkdir(name, checks::DIR_MODE) },
    }
}

/// These are the same bytes except in the span.
pub open spec fn around(a: Seq<u8>, b: Seq<u8>, span: Span) -> bool {
    a.len() == b.len() && forall|i: int| 0 <= i < a.len() && !(span.start <= i < span.end) ==> #[trigger] a[i] == b[i]
}

/// Puts names into the template until one is new. After a failure the template is as it was.
fn temporary(template: &mut [u8], suffix: c_int, kind: Create) -> (r: c_int)
    requires text(old(template)@),
    ensures
        text(final(template)@),
        r < 0 ==> final(template)@ == old(template)@,
        r >= 0 ==> exists|span: Span| #![trigger checks::marked(old(template)@, span)] {
            &&& checks::marked(old(template)@, span) && around(final(template)@, old(template)@, span)
            &&& span.start + checks::WIDTH == span.end && span.end + suffix + 1 == old(template)@.len()
        },
{
    let ghost before = template@;
    let span = match checks::template_span(template.len() - 1, suffix) {
        Some(span) if checks::placeholders(template, &span) => span,
        _ => return errno(checks::EINVAL),
    };
    let mut attempts = checks::ATTEMPT_MAX;
    loop
        invariant
            text(template@), text(before), around(template@, before, span), checks::marked(before, span),
            before == old(template)@,
            span.start + checks::WIDTH == span.end, suffix >= 0, span.end + suffix + 1 == before.len(),
            1 <= attempts <= checks::ATTEMPT_MAX,
        decreases attempts,
    {
        let mut seed = [0u8; checks::WIDTH];
        if fill(Room::over(&mut seed)) == 0 {
            let name = checks::name_letters(&seed);
            checks::replace(template, &span, &name);
            let r = attempt(template, &kind);
            if r >= 0 {
                return r;
            }
            if let Some(left) = checks::retry(attempts, last_errno()) {
                attempts = left;
                continue;
            }
        }
        checks::replace(template, &span, &checks::MARKS);
        assert(template@ =~= before);
        return -1;
    }
}

}

/// # Safety
/// template is null or a writable string that nobody else uses during the call.
#[inline]
unsafe fn create(template: *mut c_char, suffix: c_int, kind: Create) -> c_int {
    if template.is_null() {
        return errno(checks::EINVAL);
    }
    // SAFETY: the contract.
    temporary(unsafe { writable(template) }, suffix, kind)
}

/// # Safety
/// buf is writable for n bytes on a valid-size successful call. A zero
/// length is a no-op and does not dereference buf.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn getentropy(buf: *mut c_void, n: usize) -> c_int {
    if !checks::allow_entropy(n) {
        return errno(checks::EIO);
    }
    // SAFETY: the contract.
    fill(unsafe { Room::new(buf.cast(), n) })
}

/// # Safety
/// template is writable, NUL-terminated and large enough for the in-place
/// substitution; suffix is measured in bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __mkostemps(template: *mut c_char, suffix: c_int, flags: c_int) -> c_int {
    let Some(flags) = checks::open_flags(flags) else {
        return errno(checks::EINVAL);
    };
    unsafe { create(template, suffix, Create::File(flags)) }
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
    if unsafe { create(template, 0, Create::Dir) } == 0 {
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
