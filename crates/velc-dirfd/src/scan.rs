//! Owned POSIX directory listings, with separate ownership of every dirent.
use crate::directory::{Dirent, closedir, next, opendir};
use crate::io::{__errno_location, errno, raw, ret};
use core::{
    ffi::{c_char, c_int, c_void},
    ptr,
};
use vstd::prelude::*;
type Select = unsafe extern "C" fn(*const Dirent) -> c_int;
type Compare = unsafe extern "C" fn(*const *const Dirent, *const *const Dirent) -> c_int;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn strcoll(a: *const c_char, b: *const c_char) -> c_int;
    fn strverscmp(a: *const c_char, b: *const c_char) -> c_int;
    // Both comparator references have the same native pointer-array ABI.
    fn qsort(a: *mut c_void, n: usize, size: usize, cmp: Compare);
}
verus! {
const LIMIT:usize=0x7fffffff;

#[inline(always)]
#[allow(clippy::manual_map)] // Match branches expose both arithmetic outcomes to the verifier.
fn grow(count:usize,cap:usize)->(plan:Option<(usize,usize)>)
 requires count<=cap<=LIMIT,
 ensures match plan {Some((new_cap,bytes))=>
   count<new_cap<=LIMIT && (count<cap ==> new_cap==cap && bytes==0)
   && (count==cap ==> new_cap as int==2*cap as int+1 && bytes as int==new_cap as int*8),
   None=>count==cap && (2*cap as int+1>LIMIT || (2*cap as int+1)*8>usize::MAX)},
{if count<cap {Some((cap,0))}else if cap>(LIMIT-1)/2 {None}else{let n=2*cap+1;match n.checked_mul(8) {Some(bytes)=>Some((n,bytes)),None=>None}}}
#[inline(always)]
fn commit(n:usize,_cap:usize)->(next:usize)
 requires n<_cap<=LIMIT, ensures next as int==n as int+1 && next<=_cap,
 {n+1}
#[inline(always)]
fn pop(n:usize)->(r:Option<usize>)
 ensures match r {Some(k)=>k<n && k as int+1==n,None=>n==0},
 {if n>0 {Some(n-1)}else{None}}
struct ScanState {
    count: usize,
    capacity: usize,
}

spec fn valid(state: ScanState) -> bool {
    state.count <= state.capacity <= LIMIT
}

#[inline(always)]
fn empty() -> (s: ScanState)
    ensures valid(s), s.count == 0, s.capacity == 0,
{ ScanState { count: 0, capacity: 0 } }

#[inline(always)]
fn allocation(s: &ScanState) -> (r: Option<(usize, usize)>)
    requires valid(*s),
    ensures match r {
        Some((cap, bytes)) => s.count < cap <= LIMIT
            && (bytes == 0 ==> cap == s.capacity)
            && (bytes != 0 ==> bytes as int == cap as int * 8 && cap > s.capacity),
        None => s.count == s.capacity,
    },
{ grow(s.count, s.capacity) }

#[inline(always)]
fn reserve(s: &mut ScanState, cap: usize)
    requires valid(*old(s)), old(s).count < cap <= LIMIT, old(s).capacity <= cap,
    ensures valid(*final(s)), final(s).count == old(s).count, final(s).capacity == cap,
{ s.capacity = cap; }

#[inline(always)]
fn pending_slot(s: &ScanState) -> (i: usize)
    requires valid(*s), s.count < s.capacity,
    ensures i == s.count, i < s.capacity, i as int * 8 + 8 <= s.capacity as int * 8,
{ s.count }

#[inline(always)]
fn push(s: &mut ScanState)
    requires valid(*old(s)), old(s).count < old(s).capacity,
    ensures valid(*final(s)), final(s).count as int == old(s).count as int + 1,
        final(s).capacity == old(s).capacity,
{ s.count = commit(s.count, s.capacity); }

#[inline(always)]
fn undo(s: &mut ScanState) -> (r: Option<usize>)
    requires valid(*old(s)),
    ensures valid(*final(s)), final(s).capacity == old(s).capacity,
        match r {
            None => final(s).count == old(s).count == 0,
            Some(i) => i == final(s).count && i < old(s).count
                && i as int + 1 == old(s).count,
        },
{
    let r = pop(s.count);
    if let Some(i) = r { s.count = i; }
    r
}

#[inline(always)]
fn success_count(s: &ScanState) -> (r: c_int)
    requires valid(*s),
    ensures r >= 0 && r as usize == s.count,
{ s.count as c_int }

#[inline(always)]
fn selected(callback: c_int) -> (r: bool)
    ensures r <==> callback != 0,
{ callback != 0 }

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
    let ep = unsafe { __errno_location() };
    let saved = unsafe { ep.read() };
    let mut names: *mut *mut Dirent = ptr::null_mut();
    let mut state = empty();
    let failure = loop {
        unsafe { ep.write(0) };
        let Some((entry, len)) = (unsafe { next(dir) }) else {
            break unsafe { ep.read() };
        };
        if let Some(f) = sel
            && !selected(unsafe { f(entry) })
        {
            continue;
        }
        let Some((newcap, bytes)) = allocation(&state) else {
            break 75;
        };
        if bytes != 0 {
            let newptr = unsafe { realloc(names.cast(), bytes) };
            if newptr.is_null() {
                break 12;
            }
            names = newptr.cast();
            reserve(&mut state, newcap);
        }
        // Use the exact length already checked by the kernel-record parser,
        // not a second untrusted load through the callback's C view.
        let dup = unsafe { malloc(len) };
        if dup.is_null() {
            break 12;
        }
        unsafe {
            ptr::copy_nonoverlapping(entry.cast::<u8>(), dup.cast::<u8>(), len);
            names.add(pending_slot(&state)).write(dup.cast())
        };
        push(&mut state);
    };
    let close = unsafe { closedir(dir) };
    let failure = finish_error(failure, close, unsafe { ep.read() });
    if failure != 0 {
        while let Some(last) = undo(&mut state) {
            unsafe { free(names.add(last).read().cast()) };
        }
        unsafe {
            free(names.cast());
            ep.write(failure)
        };
        return -1;
    }
    unsafe { ep.write(saved) };
    let count = success_count(&state);
    if let Some(f) = cmp {
        unsafe { qsort(names.cast(), count as usize, 8, f) };
    }
    unsafe { res.write(names) };
    count
}
