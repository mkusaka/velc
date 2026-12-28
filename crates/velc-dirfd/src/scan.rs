//! Owned POSIX directory listings, with separate ownership of every dirent.
use crate::caller::{head, tail};
use crate::checks::Buffer;
#[cfg(verus_keep_ghost)]
use crate::checks::entry;
use crate::directory::{Dirent, closedir, next, opendir};
use crate::errno::Errno;
use crate::io::{errno, raw, ret};
use crate::lifecycle::DirMeta;
use crate::names::{LIMIT, Names};
use core::ffi::{c_char, c_int, c_void};
use vstd::prelude::*;
type Select = unsafe extern "C" fn(*const Dirent) -> c_int;
type Compare = unsafe extern "C" fn(*const *const Dirent, *const *const Dirent) -> c_int;
unsafe extern "C" {
    fn strcoll(a: *const c_char, b: *const c_char) -> c_int;
    fn strverscmp(a: *const c_char, b: *const c_char) -> c_int;
    // Both comparator references have the same native pointer-array ABI.
    fn qsort(a: *mut c_void, n: usize, size: usize, cmp: Compare);
}
verus! {
#[inline(always)]
fn selected(callback: c_int) -> (r: bool)
    ensures r <==> callback != 0,
{ callback != 0 }

/// The function of the C caller that says which entries it wants.
#[verifier::external_body]
struct Choice(Option<Select>);
impl Choice {
    /// Whether it wants the entry at `at`.
    #[verifier::external_body]
    #[inline(always)]
    fn takes(&self, bytes: &Buffer, at: usize, Ghost(n): Ghost<int>) -> bool
        requires entry(bytes.0@, at as int, n),
    {
        // SAFETY: the C caller gave a function that takes an entry, reads what its length and
        // the end of its name allow, and does not keep it.
        self.0.is_none_or(|f| selected(unsafe { f(bytes.0.as_ptr().add(at).cast()) }))
    }
}

/// Copy all entries of the directory. The result is zero or an error. A directory need not
/// have an end.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn collect(meta: &mut DirMeta, bytes: &mut Buffer, choice: &Choice, error: &mut Errno, names: &mut Names) -> i32
    requires old(names).wf(),
    ensures final(names).wf(),
{
    loop
        invariant names.wf(),
    {
        error.set(0);
        let Some((at, n)) = next(meta, bytes) else { return error.get(); };
        if !choice.takes(bytes, at, Ghost(n as int)) { continue; }
        let e = names.push(head(tail(bytes.0.as_slice(), at), n));
        if e != 0 { return e; }
    }
}

#[inline(always)]
fn finish_error(current: c_int, close_rc: c_int, close_errno: c_int) -> (r: c_int)
    ensures
       current != 0 ==> r == current,
       current == 0 && close_rc == 0 ==> r == 0,
       current == 0 && close_rc != 0 ==> r == close_errno,
{ if current == 0 && close_rc != 0 { close_errno } else { current } }

#[inline(always)]
fn get_plan(flags:i32,sz:usize)->(r:Option<usize>)
 ensures match r {None=>flags!=0,Some(n)=>flags==0 && n<=LIMIT && n==if sz<=LIMIT {sz}else{LIMIT}},
 {if flags!=0 {None}else{Some(if sz<=LIMIT{sz}else{LIMIT})}}
}
/// # Safety
/// Each comparator argument addresses a live dirent pointer with a terminated name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn alphasort(a: *const *const Dirent, b: *const *const Dirent) -> c_int {
    unsafe {
        strcoll(
            (&raw const (**a).name).cast(),
            (&raw const (**b).name).cast(),
        )
    }
}
/// # Safety
/// Each comparator argument addresses a live dirent pointer with a terminated name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn versionsort(a: *const *const Dirent, b: *const *const Dirent) -> c_int {
    unsafe {
        strverscmp(
            (&raw const (**a).name).cast(),
            (&raw const (**b).name).cast(),
        )
    }
}
/// # Safety
/// The kernel may write up to min(n,INT_MAX) bytes to a valid output buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_getdents(
    fd: c_int,
    buf: *mut c_void,
    n: usize,
    flags: c_int,
) -> isize {
    let Some(sz) = get_plan(flags, n) else {
        return errno(95);
    };
    ret(raw(217, fd as usize, buf as usize, sz, 0))
}
/// # Safety
/// path and res are live nonoverlapping objects. Selected entries and the
/// pointer array become owned by the caller on success. Selection and sorting
/// callbacks must obey their C contracts and may not mutate directory storage.
/// A selector may inspect the checked record only during the call, must not
/// retain its transient address, and may set errno without causing a read error.
/// A comparator receives two live slots and must use a consistent ordering;
/// it may not mutate/free slots or entries, and its errno changes are visible.
/// Neither callback may unwind or nonlocally exit the scan.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn scandir(
    path: *const c_char,
    res: *mut *mut *mut Dirent,
    sel: Option<Select>,
    cmp: Option<Compare>,
) -> c_int {
    let dir = unsafe { opendir(path) };
    if dir.is_null() {
        return -1;
    }
    let mut error = Errno::for_this_thread();
    let saved = error.get();
    let mut names = Names::new();
    // SAFETY: the new stream, which nobody else has.
    let (meta, bytes) = unsafe { (&mut (*dir).meta, &mut (*dir).bytes) };
    let failure = collect(meta, bytes, &Choice(sel), &mut error, &mut names);
    // SAFETY: the same, for the last time.
    let close = unsafe { closedir(dir) };
    let failure = finish_error(failure, close, error.get());
    if failure != 0 {
        names.discard();
        error.set(failure);
        return -1;
    }
    error.set(saved);
    let count = names.count();
    let names = names.give();
    if let Some(f) = cmp {
        // SAFETY: the array has this many pointers, and the C caller gave the function.
        unsafe { qsort(names.cast(), count, 8, f) };
    }
    // SAFETY: the object of the C caller.
    unsafe { res.write(names.cast()) };
    count as c_int
}
