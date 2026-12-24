use crate::checks::{self, CwdSize};
use crate::linux::{call, errno, raw, ret};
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
#[inline(always)]
unsafe fn write_byte(buf: &mut [u8; checks::PATH_MAX], i: usize, b: u8) {
    unsafe { buf.as_mut_ptr().add(i).write(b) }
}

fn resolve(filename: *const c_char, out: &mut [u8; checks::PATH_MAX]) -> Result<usize, i32> {
    if filename.is_null() {
        return Err(checks::EINVAL);
    }
    let n = unsafe { strnlen(filename, checks::PATH_MAX) };
    if n == 0 {
        return Err(checks::ENOENT);
    }
    if n >= checks::PATH_MAX {
        return Err(checks::ENAMETOOLONG);
    }
    let mut pending = [0u8; checks::PATH_MAX];
    let mut target = [0u8; checks::PATH_MAX];
    unsafe { ptr::copy_nonoverlapping(filename.cast::<u8>(), pending.as_mut_ptr(), n) };
    let mut pending_len = n;
    let mut root = checks::leading_root(unsafe { part(&pending, 0, n) });
    let mut position = 0;
    let mut len;
    if root != 0 {
        len = root;
        unsafe { ptr::write_bytes(out.as_mut_ptr(), b'/', len) };
    } else {
        // Once cwd is canonical and reachable, all later operations use
        // absolute paths. An unreachable cwd is deliberately not recovered.
        let Some(sz) = cwd_write(out.as_mut_ptr(), out.len()) else {
            return Err(0);
        };
        len = sz - 1;
        root = checks::leading_root(unsafe { part(out, 0, len) });
    }
    let mut links = 0;
    loop {
        position = checks::skip_slashes(unsafe { part(&pending, 0, pending_len) }, position);
        if position == pending_len {
            break;
        }
        let end = checks::component_end(unsafe { part(&pending, 0, pending_len) }, position);
        let comp = unsafe { part(&pending, position, end) };
        let need_dir = end < pending_len;
        if comp == b"." {
            position = end;
            continue;
        }
        if comp == b".." {
            len = checks::parent_len(unsafe { part(out, 0, len) }, root);
            position = end;
            continue;
        }
        let parent = len;
        if unsafe { out.as_ptr().add(len - 1).read() } != b'/' {
            let Some(next) = checks::extent(len, 1) else {
                return Err(checks::ENAMETOOLONG);
            };
            unsafe { write_byte(out, len, b'/') };
            len = next;
        }
        let Some(next) = checks::extent(len, comp.len()) else {
            return Err(checks::ENAMETOOLONG);
        };
        unsafe { ptr::copy_nonoverlapping(comp.as_ptr(), out.as_mut_ptr().add(len), comp.len()) };
        unsafe { write_byte(out, next, 0) };
        let r = call(
            89,
            out.as_ptr() as usize,
            target.as_mut_ptr() as usize,
            target.len(),
        );
        let e = checks::error(r);
        if e == checks::EINVAL {
            len = next;
            position = end;
            if need_dir {
                // An intermediate/trailing component must name a directory.
                let fd = raw(
                    257,
                    (-100isize) as usize,
                    out.as_ptr() as usize,
                    0x290000,
                    0,
                    0,
                    0,
                );
                let e = checks::error(fd);
                if e != 0 {
                    return Err(e);
                }
                let _ = call(3, fd, 0, 0);
            }
            continue;
        }
        if e != 0 {
            return Err(e);
        }
        let Some(step) = checks::symlink_step(links) else {
            return Err(checks::ELOOP);
        };
        links = step;
        if r == 0 {
            return Err(checks::ENOENT);
        }
        if r >= checks::PATH_MAX {
            return Err(checks::ENAMETOOLONG);
        }
        let mut rest = end;
        if unsafe { target.as_ptr().add(r - 1).read() } == b'/' {
            rest = checks::skip_slashes(unsafe { part(&pending, 0, pending_len) }, rest);
        }
        let Some(splice) = checks::splice(r, pending_len, rest) else {
            return Err(checks::ENAMETOOLONG);
        };
        let base = pending.as_mut_ptr();
        unsafe {
            ptr::copy(base.add(rest), base.add(r), splice.suffix);
            ptr::copy_nonoverlapping(target.as_ptr(), base, r);
        }
        pending_len = splice.end;
        let absolute = checks::leading_root(unsafe { part(&pending, 0, pending_len) });
        if absolute != 0 {
            root = absolute;
            len = root;
            unsafe { ptr::write_bytes(out.as_mut_ptr(), b'/', root) };
        } else {
            len = parent;
        }
        position = 0;
    }
    unsafe { write_byte(out, len, 0) };
    Ok(len + 1)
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
