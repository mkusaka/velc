//! `getcwd` and `realpath`. Every use of memory is proven to stay in its buffer, and
//! `resolve` to end.
#![allow(clippy::unnecessary_cast)] // `c_char` has a sign on x86-64 only.
#[cfg(verus_keep_ghost)]
use crate::caller::layouts;
use crate::caller::{Room, extent};
use crate::checks::{self, CwdSize, PATH_MAX};
use crate::errno::set_errno;
use crate::heap::malloc;
#[cfg(verus_keep_ghost)]
use crate::heap::{Own, Place};
use crate::linux::call;
use core::ffi::c_char;
use core::ptr;
use vstd::prelude::*;
use vstd::raw_ptr::PointsToRaw;

unsafe extern "C" {
    fn strnlen(path: *const c_char, max: usize) -> usize;
}

verus! {

const ROOM: usize = 4097;

/// The bytes `start` to `end`.
#[verifier::external_body]
#[inline(always)]
fn part<const N: usize>(buf: &[u8; N], start: usize, end: usize) -> (r: &[u8])
    requires start <= end <= N,
    ensures r@ == buf@.subrange(start as int, end as int),
{
    // SAFETY: the precondition.
    unsafe { core::slice::from_raw_parts(buf.as_ptr().add(start), end - start) }
}

#[verifier::external_body]
#[inline(always)]
fn put<const N: usize>(buf: &mut [u8; N], i: usize, b: u8)
    requires i < N,
    ensures final(buf)@ == old(buf)@.update(i as int, b),
{
    // SAFETY: the precondition.
    unsafe { buf.as_mut_ptr().add(i).write(b) }
}

/// Copies bytes into a buffer.
#[verifier::external_body]
#[inline(always)]
fn place<const N: usize>(buf: &mut [u8; N], at: usize, from: &[u8])
    requires at + from.len() <= N,
    ensures forall|i: int| 0 <= i < N ==> #[trigger] final(buf)@[i]
        == if at <= i < at + from.len() { from@[i - at] } else { old(buf)@[i] },
{
    // SAFETY: the precondition; a shared slice is no part of `buf`.
    unsafe { ptr::copy_nonoverlapping(from.as_ptr(), buf.as_mut_ptr().add(at), from.len()) }
}

/// Moves `n` bytes inside of a buffer.
#[verifier::external_body]
#[inline(always)]
fn shift<const N: usize>(buf: &mut [u8; N], from: usize, to: usize, n: usize)
    requires from + n <= N, to + n <= N,
    ensures forall|i: int| 0 <= i < N ==> #[trigger] final(buf)@[i]
        == if to <= i < to + n { old(buf)@[i - to + from] } else { old(buf)@[i] },
{
    let p = buf.as_mut_ptr();
    // SAFETY: the precondition.
    unsafe { ptr::copy(p.add(from), p.add(to), n) }
}

/// The path of a C caller, or its first `PATH_MAX` bytes.
///
/// # Safety
/// `filename` is a string, and nobody changes it during `'a`.
#[verifier::external_body]
#[inline(always)]
unsafe fn named<'a>(filename: *const c_char) -> (r: &'a [u8])
    requires filename@.addr != 0,
    ensures r.len() <= PATH_MAX,
{
    // SAFETY: as many bytes were read before the end of the string.
    unsafe { core::slice::from_raw_parts(filename.cast(), strnlen(filename, PATH_MAX)) }
}

/// getcwd(2). The answer is an error or the length with the terminator.
#[verifier::external_body]
#[inline(always)]
fn ask_directory(room: &mut Room<'_, u8>) -> (r: usize)
    ensures
        final(room).start() == old(room).start(), final(room).all().len() == old(room).all().len(),
        forall|i: int| 0 <= i < r <= old(room).all().len() ==> (#[trigger] final(room).all()[i]).is_init(),
{
    call(79, room.spot(0).expose_provenance(), room.len(), 0)
}

/// readlink(2) for the path in `path`. The answer is an error or the length.
#[verifier::external_body]
#[inline(always)]
fn read_link(path: &[u8; PATH_MAX], Ghost(end): Ghost<int>, to: &mut [u8; ROOM], room: usize) -> (r: usize)
    requires 0 <= end < PATH_MAX, path@[end] == 0, room <= ROOM,
    ensures r <= room || r >= checks::ERR_START, forall|i: int| room <= i < ROOM ==> final(to)@[i] == old(to)@[i],
{
    call(89, path.as_ptr().expose_provenance(), to.as_mut_ptr().expose_provenance(), room)
}

/// Fills a new block.
#[verifier::external_body]
#[inline(always)]
fn fill(at: *mut u8, from: &[u8], Tracked(bytes): Tracked<&mut PointsToRaw>)
    requires at@.addr != 0, at@.addr + from.len() <= usize::MAX, old(bytes).provenance() == at@.provenance,
        old(bytes).is_range(at@.addr as int, from.len() as int),
{
    // SAFETY: the precondition.
    unsafe { ptr::copy_nonoverlapping(from.as_ptr(), at, from.len()) }
}

/// A block of the allocator with these bytes, or null. It belongs to the C caller.
fn saved(path: &[u8]) -> *mut c_char {
    let tracked mut place = Place { own: None };
    let at = malloc(path.len(), Tracked(&mut place));
    if at.addr() != 0 {
        let tracked Own { mut bytes, rest } = place.own.tracked_unwrap();
        fill(at, path, Tracked(&mut bytes));
    }
    at as *mut c_char
}

/// The working directory. Returns the length with the terminator, or sets `errno`.
fn directory(room: &mut Room<'_, u8>) -> (r: Option<usize>)
    ensures r matches Some(n) ==> 1 < n <= old(room).all().len(),
{
    let size = room.len();
    let n = ask_directory(room);
    let e = checks::error(n);
    if e != 0 {
        set_errno(e);
        return None;
    }
    if n == 0 || n > size || !checks::cwd_result(n, size, room.get(0)) {
        set_errno(checks::ENOENT);
        return None;
    }
    Some(n)
}

/// # Safety
/// out is null or valid writable memory for n bytes.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getcwd(out: *mut c_char, n: usize) -> *mut c_char
    requires out@.addr != 0 && n <= isize::MAX / 8 ==> out@.addr + n <= usize::MAX,
        out@.addr != 0 && n > isize::MAX / 8 ==> out@.addr + isize::MAX / 8 <= usize::MAX,
{
    proof { layouts(); }
    match checks::cwd_size(out.addr() == 0, n) {
        CwdSize::Invalid => {
            set_errno(checks::EINVAL);
            ptr::null_mut()
        }
        CwdSize::UseUser => {
            let mut room = unsafe { Room::new(out as *mut u8, extent(n)) };
            if directory(&mut room).is_some() { out } else { ptr::null_mut() }
        }
        CwdSize::Allocate => {
            let mut tmp = [0u8; PATH_MAX];
            let mut room = Room::over(&mut tmp);
            match directory(&mut room) {
                Some(len) => saved(part(&tmp, 0, len)),
                None => ptr::null_mut(),
            }
        }
    }
}

/// What is left of a path. It ends with the buffer, and what was taken in
/// front of it is room for the next link.
struct Pending {
    buf: [u8; ROOM],
    at: usize,
}

impl Pending {
    #[inline(always)]
    fn left(&self) -> (r: &[u8])
        requires self.at <= PATH_MAX,
        ensures r@ == self.buf@.subrange(self.at as int, PATH_MAX as int),
    {
        part(&self.buf, self.at, PATH_MAX)
    }

    #[inline(always)]
    fn skip_slashes(&mut self)
        requires old(self).at <= PATH_MAX,
        ensures final(self).buf == old(self).buf, old(self).at <= final(self).at <= PATH_MAX,
            old(self).at < PATH_MAX && old(self).buf@[old(self).at as int] == b'/' ==> old(self).at < final(self).at,
    {
        self.at += checks::skip_slashes(self.left(), 0);
    }
}

/// Follow `filename` as musl does: the result grows by one component at a time
/// and stays relative until the end, so nothing above the working directory
/// matters before that. A component that must be a directory is checked by the
/// next lookup below it. Returns the length with the terminator, or 0 as the
/// error if `errno` has it already.
fn resolve(filename: &[u8], out: &mut [u8; PATH_MAX]) -> (r: Result<usize, i32>)
    requires filename.len() <= PATH_MAX,
    ensures r matches Ok(n) ==> 0 < n <= PATH_MAX && final(out)@[n - 1] == 0,
        filename.len() == 0 ==> r == Err::<usize, i32>(checks::ENOENT),
        filename.len() == PATH_MAX ==> r == Err::<usize, i32>(checks::ENAMETOOLONG),
{
    let n = filename.len();
    if n == 0 {
        return Err(checks::ENOENT);
    }
    if n >= PATH_MAX {
        return Err(checks::ENAMETOOLONG);
    }
    let mut rest = Pending { buf: [0; ROOM], at: PATH_MAX - n };
    place(&mut rest.buf, PATH_MAX - n, filename);
    let mut len = 0usize;
    let mut links = 0usize;
    // Leading ".." components of a relative result.
    let mut above = 0usize;
    // The result was not a link, and a slash followed it.
    let mut unchecked = false;
    loop
        invariant_except_break
            links < checks::LOOP_MAX,
        invariant
            0 < filename.len() < PATH_MAX, len < PATH_MAX, rest.at <= PATH_MAX,
            // Each of them took two bytes, and each link gave back less than a buffer.
            2 * above <= rest.at + links * PATH_MAX, links < checks::LOOP_MAX,
        decreases checks::LOOP_MAX - links, PATH_MAX - rest.at, (if unchecked { 1int } else { 0 }),
    {
        let left = rest.left();
        let root = checks::leading_root(left);
        if root != 0 {
            unchecked = false;
            above = 0;
            len = root;
            put(out, 0, b'/');
            if root == 2 {
                put(out, 1, b'/');
            }
            rest.skip_slashes();
            continue;
        }
        let n = checks::component_end(left, 0);
        if n == 0 && !unchecked {
            break;
        }
        let start = rest.at;
        rest.at = start + n;
        let name = part(&rest.buf, start, start + n);
        if n == 1 && name[0] == b'.' {
            rest.skip_slashes();
            continue;
        }
        let up = n == 2 && name[0] == b'.' && name[1] == b'.';
        // Without a name this is the final slash.
        let mut end = len;
        if len != 0 && part(out, 0, len)[len - 1] != b'/' {
            end = match checks::extent(len, 1) {
                Some(end) => end,
                None => return Err(checks::ENAMETOOLONG),
            };
            put(out, len, b'/');
        }
        let next = match checks::extent(end, n) {
            Some(next) => next,
            None => return Err(checks::ENAMETOOLONG),
        };
        place(out, end, name);
        put(out, next, 0);
        if up && len <= 3 * above {
            above += 1;
            len = next;
            rest.skip_slashes();
            continue;
        }
        // The parent of a directory needs no lookup.
        if !up || unchecked {
            let room = rest.at;
            let r = read_link(out, Ghost(next as int), &mut rest.buf, room);
            let e = checks::error(r);
            if e == 0 {
                let start = match checks::splice(r, room) {
                    Some(start) => start,
                    None => return Err(checks::ENAMETOOLONG),
                };
                if r == 0 {
                    return Err(checks::ENOENT);
                }
                links = match checks::symlink_step(links) {
                    Some(links) => links,
                    None => return Err(checks::ELOOP),
                };
                if part(&rest.buf, 0, r)[r - 1] == b'/' {
                    rest.skip_slashes();
                }
                rest.at = start + (rest.at - room);
                // The link had room in front of the rest.
                shift(&mut rest.buf, 0, rest.at, r);
                continue;
            }
            if e != checks::EINVAL {
                return Err(e);
            }
        }
        if up {
            let done = part(out, 0, len);
            len = checks::parent_len(done, checks::leading_root(done));
            unchecked = false;
        } else {
            if n != 0 {
                len = next;
            }
            unchecked = rest.at != PATH_MAX;
        }
        rest.skip_slashes();
    }
    if len != 0 && part(out, 0, len)[0] == b'/' {
        put(out, len, 0);
        return Ok(len + 1);
    }

    // Join the working directory and the result, and cancel leading "..".
    let mut cwd = rest.buf;
    let mut room = Room::over(&mut cwd);
    let mut base = match directory(&mut room) {
        Some(n) => n - 1,
        None => return Err(0),
    };
    let mut cut = 0usize;
    while above != 0
        invariant 1 <= base < ROOM, cut <= len < PATH_MAX,
        decreases above,
    {
        base = checks::parent_len(part(&cwd, 0, base), 1);
        cut = if len - cut < 3 { len } else { cut + 3 };
        above -= 1;
    }
    if cut != len && part(&cwd, base - 1, base)[0] != b'/' {
        // The directory had a terminator in the buffer.
        put(&mut cwd, base, b'/');
        base += 1;
    }
    let total = match checks::extent(base, len - cut + 1) {
        Some(total) => total,
        None => return Err(checks::ENAMETOOLONG),
    };
    shift(out, cut, base, len - cut);
    place(out, 0, part(&cwd, 0, base));
    put(out, total - 1, 0);
    Ok(total)
}

/// # Safety
/// filename is a readable NUL-terminated C path; out is null or writable for
/// PATH_MAX bytes and does not alias the input. A null output allocates.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn realpath(filename: *const c_char, out: *mut c_char) -> *mut c_char
    requires out@.addr != 0 ==> out@.addr + 4096 <= usize::MAX,
{
    proof { layouts(); }
    if filename.addr() == 0 {
        set_errno(checks::EINVAL);
        return ptr::null_mut();
    }
    let mut canonical = [0u8; PATH_MAX];
    match resolve(unsafe { named(filename) }, &mut canonical) {
        Ok(n) => {
            let path = part(&canonical, 0, n);
            if out.addr() == 0 {
                return saved(path);
            }
            let mut room = unsafe { Room::new(out as *mut u8, n) };
            room.copy(path);
            out
        }
        Err(e) => {
            if e != 0 {
                set_errno(e);
            }
            ptr::null_mut()
        }
    }
}

}
