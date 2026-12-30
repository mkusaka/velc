#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Native Linux pathname expansion. The spelling and order of the public
//! results follow musl v1.2.6 glob.c (MIT). Descent uses owned heap frames,
//! not a recursive Rust stack. Only fresh matches are sorted on GLOB_APPEND.
use core::{
    ffi::{c_int, c_void},
    ptr,
};
use velc_base::caller;
use velc_base::errno;
use velc_base::heap;
use vstd::prelude::*;
mod lists;
mod path;
mod system;
mod tree;
use caller::{Room, Text};
use lists::{Matches, append_match, discard_matches};
use path::{MAX, Path};
use system::{ErrFn, Handler, Report};
verus! {
const MARK: i32 = 2;
const NOSORT: i32 = 4;
const OFF: i32 = 8;
const NOCHECK: i32 = 16;
const APPEND: i32 = 32;
const NOESC: i32 = 64;
const PERIOD: i32 = 128;
const NOSPACE: i32 = 1;
const ABORT: i32 = 2;
const NOMATCH: i32 = 3;
}
#[repr(C)]
pub struct Glob {
    n: usize,
    v: *mut *mut u8,
    off: usize,
    rest: core::mem::MaybeUninit<[*mut c_void; 6]>,
}
const _: () = assert!(size_of::<Glob>() == 72 && core::mem::offset_of!(Glob, off) == 16);
#[repr(C)]
struct Pw {
    a: *mut u8,
    b: *mut u8,
    id: u32,
    group: u32,
    c: *mut u8,
    home: *mut u8,
    shell: *mut u8,
}
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn strcmp(a: *const u8, b: *const u8) -> i32;
    fn getenv(p: *const u8) -> *mut u8;
    safe fn getuid() -> u32;
    fn getpwuid_r(u: u32, p: *mut Pw, b: *mut u8, z: usize, r: *mut *mut Pw) -> i32;
    fn getpwnam_r(u: *const u8, p: *mut Pw, b: *mut u8, z: usize, r: *mut *mut Pw) -> i32;
    fn qsort(
        v: *mut c_void,
        n: usize,
        width: usize,
        cmp: unsafe extern "C" fn(*const *const u8, *const *const u8) -> i32,
    );
}
verus! {
#[inline(always)]
fn layout(off:usize,old:usize,new:usize)->(p:Option<(usize,usize,usize)>)
 ensures match p{Some((i,n,b))=>i as int==off as int+old as int && n as int==old as int+new as int && b as int==(off as int+n as int+1)*8 && b<=isize::MAX,
 None=>(off as int+old as int+new as int+1)*8>isize::MAX},
{let a=isize::MAX as usize/8;if off>=a || old>=a-off || new>=a-off-old {None}else{Some((off+old,old+new,(off+old+new+1)*8))}}
#[inline(always)]
fn fm(flags:i32)->(out:i32) ensures 0<=out<=6,
 out== (if flags & 64!=0 {2int}else{0int})+(if flags & 128==0{4int}else{0int}),
{(if flags &64!=0{2}else{0})+(if flags&128==0{4}else{0})}
#[inline(always)]
fn keep(flags:i32,tail:bool,dot:bool,explicit:bool)->(r:bool)
 ensures r==(!(flags&128!=0 && tail && dot) || explicit),
{flags&128==0 || !tail || !dot || explicit}
}
verus! {
#[inline(always)]
fn descend(rem:bool,kind:u8)->(ok:bool) ensures ok==(!rem || kind==0 || kind==4 || kind==10),
{!rem || kind==0 || kind==4 || kind==10}
}
verus! {
/// The first `n` slots become null; the remaining slots keep their values.
#[inline(always)]
fn clear(slots:&mut Room<'_,*mut u8>,n:usize)
    requires n<=old(slots).all().len(),
    ensures final(slots).all().len()==old(slots).all().len(),
        forall|j:int| 0<=j<final(slots).all().len() ==> #[trigger] final(slots).all()[j]
            == if j<n { vstd::raw_ptr::MemContents::Init(ptr::null_mut::<u8>()) } else { old(slots).all()[j] },
{
    let mut i=0;
    while i<n
        invariant i<=n<=slots.all().len(),slots.all().len()==old(slots).all().len(),
            forall|j:int| 0<=j<slots.all().len() ==> #[trigger] slots.all()[j]
                == if j<i { vstd::raw_ptr::MemContents::Init(ptr::null_mut::<u8>()) } else { old(slots).all()[j] },
        decreases n-i,
    {
        slots.set(i,ptr::null_mut());
        i+=1;
    }
}
#[inline(always)]
fn slot(off:usize,i:usize,n:usize)->(r:Option<usize>)
 ensures match r{Some(k)=>i<n && k as int==off as int+i as int,None=>i>=n || off as int+i as int>usize::MAX},
{if i>=n{None}else{off.checked_add(i)}}
}
unsafe extern "C" fn order(a: *const *const u8, b: *const *const u8) -> i32 {
    // SAFETY: the array has strings.
    unsafe { strcmp(*a, *b) }
}
/// Replace `~` or `~user` at the start of the pattern. Returns the length of the path and the
/// rest of the pattern.
#[inline(never)]
fn home(pattern: &[u8], path: &mut Path) -> Result<(usize, usize), i32> {
    let end = path::user_end(pattern);
    let mut found: *const u8 = ptr::null();
    let mut pw = core::mem::MaybeUninit::<Pw>::uninit();
    let mut scratch = [const { core::mem::MaybeUninit::<u8>::uninit() }; MAX];
    let mut result = ptr::null_mut();
    if end == 1 {
        // SAFETY: the name is a string.
        found = unsafe { getenv(c"HOME".as_ptr().cast()) };
    }
    if found.is_null() {
        let (record, bytes) = (pw.as_mut_ptr(), scratch.as_mut_ptr().cast());
        let rc = if end == 1 {
            // SAFETY: the objects are writable, and the buffer has MAX bytes.
            unsafe { getpwuid_r(getuid(), record, bytes, MAX, &mut result) }
        } else {
            // No user has a name that is longer than a path.
            path.write(0, caller::head(caller::tail(pattern, 1), end - 1), false)
                .ok_or(NOMATCH)?;
            // SAFETY: the same, and the path is a string.
            unsafe { getpwnam_r(path.start(), record, bytes, MAX, &mut result) }
        };
        if rc != 0 || result.is_null() {
            return Err(if rc == 12 { NOSPACE } else { NOMATCH });
        }
        // SAFETY: a record that was found is initialized.
        found = unsafe { (*result).home };
    }
    // SAFETY: a string of the environment or of the record, which stays during the call.
    let text = unsafe { Text::bytes(found) }.slice();
    if text.len() > MAX - 2 {
        return Err(NOMATCH);
    }
    let slash = end < pattern.len();
    let at = path.write(0, text, slash).ok_or(NOMATCH)?;
    Ok((at, if slash { end + 1 } else { end }))
}
/// The names in slots of a new array, or none without memory.
///
/// # Safety
/// The array of the record is one of glob, if its names are to be kept.
#[inline(always)]
unsafe fn result(g: &mut Glob, off: usize, append: bool, sort: bool, found: Matches) -> bool {
    let count = found.count();
    let Some((base, new, bytes)) = layout(off, g.n, count) else {
        discard_matches(found);
        return false;
    };
    let v = if append {
        // SAFETY: null, or the array of the call before.
        unsafe { realloc(g.v.cast(), bytes) }
    } else {
        // SAFETY: `malloc` takes every size.
        unsafe { malloc(bytes) }
    }
    .cast::<*mut u8>();
    if v.is_null() {
        discard_matches(found);
        return false;
    }
    // SAFETY: the array was just allocated with `bytes` bytes.
    let mut slots = unsafe { Room::new(v, bytes / 8) };
    if !append {
        clear(&mut slots, off);
    }
    found.publish(&mut slots, base);
    slots.set(base + count, ptr::null_mut());
    if sort && count > 1 {
        // SAFETY: these slots have strings.
        unsafe { qsort(slots.spot(base).cast(), count, 8, order) }
    }
    g.v = v;
    g.n = new;
    true
}
/// # Safety
/// The C string, optional callback and initialized APPEND state must satisfy glob(3).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn glob(
    p: *const u8,
    flags: c_int,
    cb: Option<ErrFn>,
    g: *mut Glob,
) -> c_int {
    let append = flags & APPEND != 0;
    // SAFETY: the C caller gives a record that nobody else uses. The offset has a value with
    // GLOB_DOOFFS, and all members have one with GLOB_APPEND or after these stores.
    let (g, off) = unsafe {
        let off = if flags & OFF != 0 { (*g).off } else { 0 };
        if !append {
            (&raw mut (*g).off).write(off);
            (&raw mut (*g).n).write(0);
            (&raw mut (*g).v).write(ptr::null_mut());
        }
        (&mut *g, off)
    };
    // SAFETY: the C caller gives a string.
    let pattern = unsafe { Text::bytes(p) }.slice();
    let mut found = Matches::new();
    let mut res = 0;
    if !pattern.is_empty() {
        let mut path = Path::new();
        let start = if flags & 0x5000 != 0 && pattern[0] == b'~' {
            home(pattern, &mut path)
        } else {
            Ok((0, 0))
        };
        let report = Report {
            call: cb.map(Handler),
            always: flags & 1 != 0,
        };
        res = match start {
            Ok((at, from)) => tree::walk(&mut path, at, pattern, from, flags, &report, &mut found),
            Err(r) => r,
        };
    }
    if res == NOSPACE {
        discard_matches(found);
        return res;
    }
    if found.count() == 0 {
        if flags & NOCHECK != 0 {
            if !append_match(&mut found, pattern, false) {
                return NOSPACE;
            }
        } else if res == 0 {
            return NOMATCH;
        }
    }
    // SAFETY: with GLOB_APPEND the record is one of glob.
    if unsafe { result(g, off, append, flags & NOSORT == 0, found) } {
        res
    } else {
        NOSPACE
    }
}
/// # Safety
/// g comes from this implementation of glob and has not been externally modified.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn globfree(g: *mut Glob) {
    unsafe {
        let n = (*g).n;
        let v = (*g).v;
        for i in 0..n {
            let Some(k) = slot((*g).off, i, n) else {
                break;
            };
            free((*v.add(k)).sub(lists::NODE).cast())
        }
        free(v.cast());
        (*g).n = 0;
        (*g).v = ptr::null_mut()
    }
}

#[repr(C)]
pub struct WordResult {
    count: usize,
    words: *mut *mut u8,
    offset: usize,
}
const _: () =
    assert!(size_of::<WordResult>() == 24 && core::mem::offset_of!(WordResult, offset) == 16);

verus! {
#[inline(always)]
fn wordfree_end(offset: usize, count: usize) -> (r: Option<usize>)
    ensures r.is_some() <==> offset as int + count as int <= usize::MAX,
        r.is_some() ==> r.unwrap() as int == offset as int + count as int,
{
    offset.checked_add(count)
}

#[inline(always)]
fn wordfree_step(cursor: usize, end: usize) -> (r: Option<(usize, usize)>)
    ensures r.is_some() <==> cursor < end,
        r.is_some() ==> r.unwrap().0 == cursor &&
            r.unwrap().0 < end && r.unwrap().1 == cursor + 1 &&
            r.unwrap().1 <= end && end - r.unwrap().1 < end - cursor,
{
    if cursor < end { Some((cursor, cursor + 1)) } else { None }
}

#[inline(always)]
fn wordfree_reset(null_vector: bool, count: usize) -> (r: (bool, usize))
    ensures r.0 == !null_vector, r.1 == if null_vector { count } else { 0usize },
{
    if null_vector { (false, count) } else { (true, 0) }
}

// Trusted C allocation boundary: one load from the specified slot and one
// native free. The ghost output names the index supplied to that operation;
// it does not claim a verified allocator or pointer-provenance model.
#[verifier::external_body]
#[inline(always)]
unsafe fn wordfree_release_slot(
    words: *mut *mut u8, index: usize, first: usize, end: usize,
) -> (issued: Ghost<usize>)
    requires first <= index < end,
    ensures issued@ == index,
{
    let _ = (first, end);
    unsafe { free((*words.add(index)).cast()) };
    Ghost(index)
}

#[inline(always)]
unsafe fn wordfree_range(words: *mut *mut u8, first: usize, end: usize)
    -> (trace: Ghost<Seq<usize>>)
    requires first <= end,
    ensures trace@.len() == end - first,
        forall |i:int| 0 <= i < trace@.len() ==> #[trigger] trace@[i] == first + i,
{
    let mut cursor = first;
    let ghost mut issued = Seq::<usize>::empty();
    loop
        invariant
            first <= cursor <= end,
            issued.len() == cursor - first,
            forall |i:int| 0 <= i < issued.len() ==> #[trigger] issued[i] == first + i,
        decreases end - cursor,
    {
        let Some((index, next)) = wordfree_step(cursor, end) else {
            assert(cursor == end);
            return Ghost(issued);
        };
        let Ghost(called) = unsafe { wordfree_release_slot(words, index, first, end) };
        proof {
            let prior = issued;
            issued = issued.push(called);
            assert forall |i:int| 0 <= i < issued.len() implies #[trigger] issued[i] == first + i by {
                if i < prior.len() {
                    assert(issued[i] == prior[i]);
                } else {
                    assert(i == prior.len());
                    assert(issued[i] == called);
                }
            };
        }
        cursor = next;
    }
}
}

/// # Safety
/// The record must be writable; a non-null vector owns the allocation with
/// `offset + count` valid slots and its words own distinct freeable pointers
/// (or null). The caller must exclude mutation while ownership is released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wordfree(record: *mut WordResult) {
    unsafe {
        let words = (*record).words;
        let count = (*record).count;
        let (release, next_count) = wordfree_reset(words.is_null(), count);
        if !release {
            return;
        }
        let first = (*record).offset;
        let Some(end) = wordfree_end(first, count) else {
            return;
        };
        let _ = wordfree_range(words, first, end);
        free(words.cast());
        (*record).words = ptr::null_mut();
        (*record).count = next_count;
    }
}
