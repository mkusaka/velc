use crate::checks::{self, CwdSize};
use crate::linux::{call, errno, ret};
use core::ffi::{c_char, c_void};
use core::ptr;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn strnlen(path: *const c_char, max: usize) -> usize;
}

fn copy_alloc(out: *mut c_char, path: &[u8]) -> *mut c_char {
    // SAFETY: NULL means libc allocates; otherwise the C API requires writable
    // output for PATH_MAX bytes, separate from input.
    let p = if out.is_null() {
        unsafe { malloc(path.len()).cast::<u8>() }
    } else {
        out.cast()
    };
    if !p.is_null() {
        unsafe { ptr::copy_nonoverlapping(path.as_ptr(), p, path.len()) };
    }
    p.cast()
}

fn cwd_write(buf: *mut u8, size: usize) -> Option<usize> {
    let r = ret(call(79, buf as usize, size, 0));
    if r < 0 {
        return None;
    }
    let n = r as usize;
    if n == 0 || n > size || !checks::cwd_result(n, size, unsafe { buf.read() }) {
        errno(checks::ENOENT);
        None
    } else {
        Some(n)
    }
}

/// # Safety
/// out is null or valid writable memory for n bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn getcwd(out: *mut c_char, n: usize) -> *mut c_char {
    match checks::cwd_size(out.is_null(), n) {
        CwdSize::Invalid => {
            errno(checks::EINVAL);
            ptr::null_mut()
        }
        CwdSize::UseUser => {
            if cwd_write(out.cast(), n).is_some() {
                out
            } else {
                ptr::null_mut()
            }
        }
        CwdSize::Allocate => {
            let mut tmp = [0u8; checks::PATH_MAX];
            let Some(len) = cwd_write(tmp.as_mut_ptr(), tmp.len()) else {
                return ptr::null_mut();
            };
            copy_alloc(ptr::null_mut(), unsafe { part(&tmp, 0, len) })
        }
    }
}

// start <= end <= PATH_MAX, discharged by the measured kernel/path length
// and the verified scan and extent plans at all call sites.
#[inline(always)]
unsafe fn part(buf: &[u8; checks::PATH_MAX], start: usize, end: usize) -> &[u8] {
    unsafe { core::slice::from_raw_parts(buf.as_ptr().add(start), end - start) }
}
/// # Safety
/// `i` is below the length of the buffer.
#[inline(always)]
unsafe fn write_byte(buf: &mut [u8], i: usize, b: u8) {
    unsafe { buf.as_mut_ptr().add(i).write(b) }
}
/// Move bytes inside of a buffer.
/// # Safety
/// Both ranges are inside.
#[inline(always)]
unsafe fn shift(buf: &mut [u8], from: usize, to: usize, n: usize) {
    unsafe {
        let p = buf.as_mut_ptr();
        ptr::copy(p.add(from), p.add(to), n);
    }
}
const ROOM: usize = checks::PATH_MAX + 1;
/// What is left of a path. It ends with the buffer, and what was taken in
/// front of it is room for the next link.
struct Pending {
    buf: [u8; ROOM],
    at: usize,
}
impl Pending {
    fn left(&self) -> &[u8] {
        self.buf.get(self.at..checks::PATH_MAX).unwrap_or_default()
    }
    fn skip_slashes(&mut self) {
        self.at += checks::skip_slashes(self.left(), 0);
    }
}

/// Follow `filename` as musl does: the result grows by one component at a time
/// and stays relative until the end, so nothing above the working directory
/// matters before that. A component that must be a directory is checked by the
/// next lookup below it. Returns the length with the terminator.
fn resolve(filename: *const c_char, out: &mut [u8; checks::PATH_MAX]) -> Result<usize, i32> {
    if filename.is_null() {
        return Err(checks::EINVAL);
    }
    // SAFETY: the caller passes a readable path; at most PATH_MAX - 1 bytes
    // are copied to the end of the buffer, which has a terminator.
    let mut rest = unsafe {
        let n = strnlen(filename, checks::PATH_MAX);
        if n == 0 {
            return Err(checks::ENOENT);
        }
        if n >= checks::PATH_MAX {
            return Err(checks::ENAMETOOLONG);
        }
        let mut rest = Pending {
            buf: [0; ROOM],
            at: checks::PATH_MAX - n,
        };
        ptr::copy_nonoverlapping(filename.cast::<u8>(), rest.buf.as_mut_ptr().add(rest.at), n);
        rest
    };
    let mut len = 0;
    let mut links = 0;
    // Leading ".." components of a relative result.
    let mut above = 0;
    // The result was not a link, and a slash followed it.
    let mut unchecked = false;
    loop {
        let root = checks::leading_root(rest.left());
        if root != 0 {
            unchecked = false;
            above = 0;
            len = root;
            // SAFETY: at most two bytes.
            unsafe { ptr::write_bytes(out.as_mut_ptr(), b'/', root) };
            rest.skip_slashes();
            continue;
        }
        let n = checks::component_end(rest.left(), 0);
        if n == 0 && !unchecked {
            break;
        }
        let start = rest.at;
        rest.at += n;
        let name = rest.buf.get(start..rest.at).unwrap_or_default();
        if name == b"." {
            rest.skip_slashes();
            continue;
        }
        let up = name == b"..";
        // Without a name this is the final slash.
        let mut end = len;
        if len != 0 && out.get(len - 1) != Some(&b'/') {
            end = checks::extent(len, 1).ok_or(checks::ENAMETOOLONG)?;
            // SAFETY: len < end < PATH_MAX.
            unsafe { write_byte(out, len, b'/') };
        }
        let next = checks::extent(end, n).ok_or(checks::ENAMETOOLONG)?;
        // SAFETY: next < PATH_MAX, and the buffers are different objects.
        unsafe {
            let to = out.as_mut_ptr().add(end);
            ptr::copy_nonoverlapping(name.as_ptr(), to, n);
            to.add(n).write(0);
        }
        if up && len <= 3 * above {
            above += 1;
            len = next;
            rest.skip_slashes();
            continue;
        }
        // The parent of a directory needs no lookup.
        if !up || unchecked {
            let r = call(
                89,
                out.as_ptr() as usize,
                rest.buf.as_mut_ptr() as usize,
                rest.at,
            );
            let e = checks::error(r);
            if e == 0 {
                let start = checks::splice(r, rest.at).ok_or(checks::ENAMETOOLONG)?;
                if r == 0 {
                    return Err(checks::ENOENT);
                }
                links = checks::symlink_step(links).ok_or(checks::ELOOP)?;
                let room = rest.at;
                if rest.buf.get(r - 1) == Some(&b'/') {
                    rest.skip_slashes();
                }
                rest.at = start + (rest.at - room);
                // SAFETY: the link had room in front of the rest.
                unsafe { shift(&mut rest.buf, 0, rest.at, r) };
                continue;
            }
            if e != checks::EINVAL {
                return Err(e);
            }
        }
        if up {
            // SAFETY: len <= PATH_MAX.
            let done = unsafe { part(out, 0, len) };
            len = checks::parent_len(done, checks::leading_root(done));
            unchecked = false;
        } else {
            if n != 0 {
                len = next;
            }
            unchecked = !rest.left().is_empty();
        }
        rest.skip_slashes();
    }
    if len != 0 && out.first() == Some(&b'/') {
        // SAFETY: extent kept len below PATH_MAX.
        unsafe { write_byte(out, len, 0) };
        return Ok(len + 1);
    }

    // Join the working directory and the result, and cancel leading "..".
    let cwd = &mut rest.buf;
    let mut base = cwd_write(cwd.as_mut_ptr(), cwd.len()).ok_or(0)? - 1;
    let mut cut = 0;
    for _ in 0..above {
        let done = cwd.get(..base).unwrap_or_default();
        base = checks::parent_len(done, 1);
        cut = (cut + 3).min(len);
    }
    if cut != len && cwd.get(base - 1) != Some(&b'/') {
        // SAFETY: the directory had a terminator in the buffer.
        unsafe { write_byte(cwd, base, b'/') };
        base += 1;
    }
    let total = checks::extent(base, len - cut + 1).ok_or(checks::ENAMETOOLONG)?;
    // SAFETY: base < total < PATH_MAX.
    unsafe {
        shift(out, cut, base, len - cut);
        ptr::copy_nonoverlapping(cwd.as_ptr(), out.as_mut_ptr(), base);
        out.as_mut_ptr().add(total - 1).write(0);
    }
    Ok(total)
}

/// # Safety
/// filename is a readable NUL-terminated C path; out is null or writable for
/// PATH_MAX bytes and does not alias the input. A null output allocates.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn realpath(filename: *const c_char, out: *mut c_char) -> *mut c_char {
    let mut canonical = [0u8; checks::PATH_MAX];
    match resolve(filename, &mut canonical) {
        Ok(n) => copy_alloc(out, unsafe { part(&canonical, 0, n) }),
        Err(e) => {
            if e != 0 {
                errno(e);
            }
            ptr::null_mut()
        }
    }
}
