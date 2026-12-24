#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Native Linux pathname expansion. The spelling and order of the public
//! results follow musl v1.2.6 glob.c (MIT). Descent uses owned heap frames,
//! not a recursive Rust stack. Only fresh matches are sorted on GLOB_APPEND.
use core::{
    ffi::{c_int, c_void},
    ptr,
};
use vstd::prelude::*;
const MAX: usize = 4096;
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
type ErrFn = Option<unsafe extern "C" fn(*const u8, i32) -> i32>;
#[repr(C)]
pub struct Glob {
    n: usize,
    v: *mut *mut u8,
    off: usize,
    pad: i32,
    d: [*mut c_void; 5],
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
#[repr(C)]
struct Entry {
    ino: u64,
    off: i64,
    len: u16,
    kind: u8,
    name: [u8; 256],
}
#[repr(C)]
struct Node {
    next: *mut Node,
}
struct Frame {
    prev: *mut Frame,
    dir: *mut c_void,
    pat: *mut u8,
    tail: *const u8,
    pos: usize,
    old: i32,
}
struct Matches {
    head: *mut Node,
    last: *mut Node,
    count: usize,
}
unsafe extern "C" {
    fn opendir(p: *const u8) -> *mut c_void;
    fn readdir(d: *mut c_void) -> *mut Entry;
    fn closedir(d: *mut c_void) -> i32;
    fn fnmatch(a: *const u8, b: *const u8, flags: i32) -> i32;
    fn stat(p: *const u8, s: *mut c_void) -> i32;
    fn lstat(p: *const u8, s: *mut c_void) -> i32;
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn strlen(p: *const core::ffi::c_char) -> usize;
    fn strcmp(a: *const u8, b: *const u8) -> i32;
    fn strndup(p: *const u8, n: usize) -> *mut u8;
    fn strdup(p: *const u8) -> *mut u8;
    fn getenv(p: *const u8) -> *mut u8;
    fn getuid() -> u32;
    fn getpwuid_r(u: u32, p: *mut Pw, b: *mut u8, z: usize, r: *mut *mut Pw) -> i32;
    fn getpwnam_r(u: *const u8, p: *mut Pw, b: *mut u8, z: usize, r: *mut *mut Pw) -> i32;
    fn __errno_location() -> *mut i32;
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
fn fits(at:usize,len:usize)->(yes:bool) ensures yes==((at as int)+(len as int)<4096),
{at<4096 && len<4096-at}
#[inline(always)]
fn storage(len:usize)->(sz:Option<usize>)
 ensures match sz {Some(n)=>n as int==len as int+10 && n<=isize::MAX,None=>len as int+10>isize::MAX},
{if len>isize::MAX as usize-10{None}else{Some(len+10)}}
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
fn advance(n:usize,amount:usize)->(next:Option<usize>)
 ensures match next{Some(k)=>k as int==n as int+amount as int && k<4096,None=>n as int+amount as int>=4096},
{if fits(n,amount){Some(n+amount)}else{None}}
#[inline(always)]
fn suffix(start:usize,end:usize,has_slash:bool,escape:bool)->(n:usize)
 requires start<=end,
 ensures n<=end && (n!=end <==> has_slash && escape && (end-start)%2==1) && (n!=end ==> n as int+1==end),
{if has_slash && escape && (end-start)%2==1{if end==0{end}else{end-1}}else{end}}
#[inline(always)]
fn descend(rem:bool,kind:u8)->(ok:bool) ensures ok==(!rem || kind==0 || kind==4 || kind==10),
{!rem || kind==0 || kind==4 || kind==10}
#[inline(always)]
fn pushed(n:usize)->(out:Option<usize>)
 ensures match out{Some(r)=>r as int==n as int+1,None=>n==usize::MAX},
{n.checked_add(1)}
#[inline(always)]
fn mark_name(mark:bool,n:usize,last:u8)->(yes:bool) ensures yes==(mark && n>0 && last!=47),
{mark && n!=0 && last!=47}
}
verus! {
#[inline(always)]
fn slot(off:usize,i:usize,n:usize)->(r:Option<usize>)
 ensures match r{Some(k)=>i<n && k as int==off as int+i as int,None=>i>=n || off as int+i as int>usize::MAX},
{if i>=n{None}else{off.checked_add(i)}}
}
unsafe fn append(m: &mut Matches, s: *const u8, n: usize, mark: bool) -> bool {
    unsafe {
        let Some(sz) = storage(n) else { return false };
        let Some(next) = pushed(m.count) else {
            return false;
        };
        let p = malloc(sz).cast::<Node>();
        if p.is_null() {
            return false;
        }
        p.write(Node {
            next: ptr::null_mut(),
        });
        let name = p.add(1).cast::<u8>();
        ptr::copy_nonoverlapping(s, name, n);
        if mark_name(mark, n, if n == 0 { 0 } else { *s.add(n - 1) }) {
            *name.add(n) = b'/';
            *name.add(n + 1) = 0
        } else {
            *name.add(n) = 0
        }
        if m.last.is_null() {
            m.head = p
        } else {
            (*m.last).next = p
        }
        m.last = p;
        m.count = next;
        true
    }
}
unsafe fn discard(mut p: *mut Node) {
    unsafe {
        while !p.is_null() {
            let next = (*p).next;
            free(p.cast());
            p = next
        }
    }
}
unsafe extern "C" fn order(a: *const *const u8, b: *const *const u8) -> i32 {
    unsafe { strcmp(*a, *b) }
}
unsafe fn stop(cb: ErrFn, p: *const u8, e: i32, f: i32) -> bool {
    unsafe { cb.is_some_and(|fun| fun(p, e) != 0) || f & 1 != 0 }
}
unsafe fn done_frame(f: *mut Frame) -> *mut Frame {
    unsafe {
        let prev = (*f).prev;
        closedir((*f).dir);
        free((*f).pat.cast());
        free(f.cast());
        prev
    }
}
// Returns the next pattern token and completed component boundary; a dangling
// escape or path too long is a no-match, not a truncated path.
unsafe fn prefix(
    b: *mut u8,
    mut pos: usize,
    mut p: *const u8,
    mut kind: u8,
    f: i32,
) -> Option<(usize, *const u8, u8)> {
    unsafe {
        if kind == 0 && f & MARK == 0 {
            kind = 8
        }
        if *p != 0 && kind != 4 {
            kind = 0
        }
        while fits(pos, 1) && *p == b'/' {
            *b.add(pos) = b'/';
            pos += 1;
            p = p.add(1)
        }
        let mut q = p;
        let mut next = pos;
        let mut bracket = false;
        let mut overflow = false;
        loop {
            let mut c = *q;
            if c == b'*' || c == b'?' || (bracket && c == b']') {
                break;
            }
            if c == 0 {
                if overflow {
                    return None;
                }
                pos = next;
                p = q;
                break;
            }
            if c == b'[' {
                bracket = true
            } else if c == b'\\' && f & NOESC == 0 {
                if bracket && *q.add(1) == b']' {
                    break;
                }
                q = q.add(1);
                c = *q;
                if c == 0 {
                    return None;
                }
            }
            if c == b'/' {
                if overflow {
                    return None;
                }
                bracket = false;
                p = q.add(1);
            }
            if fits(next, 1) {
                *b.add(next) = c;
                next += 1
            } else if bracket {
                overflow = true
            } else {
                return None;
            }
            if c == b'/' {
                pos = next
            }
            kind = 0;
            q = q.add(1)
        }
        *b.add(pos) = 0;
        Some((pos, p, kind))
    }
}
#[cfg(target_arch = "x86_64")]
const STAT_MODE: usize = 24;
#[cfg(target_arch = "aarch64")]
const STAT_MODE: usize = 16;
unsafe fn walk(b: *mut u8, at: usize, pat: *const u8, f: i32, cb: ErrFn, m: &mut Matches) -> i32 {
    unsafe {
        let mut stack: *mut Frame = ptr::null_mut();
        let mut todo = Some((at, pat, 0u8));
        let ep = __errno_location();
        let code = 'work: loop {
            if let Some((at, start, kind)) = todo.take()
                && let Some((at, p, mut kind)) = prefix(b, at, start, kind, f)
            {
                if *p == 0 {
                    let mut st = [0u64; 18];
                    if f & MARK != 0
                        && (kind == 0 || kind == 10)
                        && stat(b, st.as_mut_ptr().cast()) == 0
                    {
                        let mode = ptr::read_unaligned(
                            st.as_ptr().cast::<u8>().add(STAT_MODE).cast::<u32>(),
                        );
                        kind = if mode & 0xf000 == 0x4000 { 4 } else { 8 }
                    }
                    if kind == 0 && lstat(b, st.as_mut_ptr().cast()) != 0 {
                        let e = *ep;
                        if e != 2 && stop(cb, b, e, f) {
                            break 'work ABORT;
                        }
                    } else if !append(m, b, at, f & MARK != 0 && kind == 4) {
                        break 'work NOSPACE;
                    }
                } else {
                    let dir = opendir(if at == 0 { c".".as_ptr().cast() } else { b });
                    if dir.is_null() {
                        if stop(cb, b, *ep, f) {
                            break 'work ABORT;
                        }
                    } else {
                        let old = *ep;
                        let mut k = 0;
                        while *p.add(k) != 0 && *p.add(k) != b'/' {
                            k += 1
                        }
                        let mut tail = p.add(k);
                        if *tail != 0 && f & NOESC == 0 {
                            let mut start = k;
                            while start > 0 && *p.add(start - 1) == b'\\' {
                                start -= 1
                            }
                            k = suffix(start, k, true, true);
                            tail = p.add(k);
                        }
                        let comp = strndup(p, k);
                        if comp.is_null() {
                            closedir(dir);
                            break 'work NOSPACE;
                        }
                        let frame = malloc(size_of::<Frame>()).cast::<Frame>();
                        if frame.is_null() {
                            free(comp.cast());
                            closedir(dir);
                            break 'work NOSPACE;
                        }
                        frame.write(Frame {
                            prev: stack,
                            dir,
                            pat: comp,
                            tail,
                            pos: at,
                            old,
                        });
                        stack = frame
                    }
                }
            }
            if stack.is_null() {
                break 'work 0;
            }
            let fr = &*stack;
            *ep = 0;
            let de = readdir(fr.dir);
            if de.is_null() {
                let err = *ep;
                let old = fr.old;
                stack = done_frame(stack);
                if err != 0 && stop(cb, b, err, f) {
                    break 'work ABORT;
                }
                *ep = old;
                continue;
            }
            let rem = *fr.tail != 0;
            let kind = (*de).kind;
            if !descend(rem, kind) {
                continue;
            }
            let s = (&raw const (*de).name).cast::<u8>();
            let n = strlen(s.cast());
            let Some(end) = advance(fr.pos, n) else {
                continue;
            };
            let opts = fm(f);
            if fnmatch(fr.pat, s, opts) != 0 {
                continue;
            }
            let dot = *s == b'.' && (n == 1 || n == 2 && *s.add(1) == b'.');
            if f & PERIOD != 0
                && rem
                && dot
                && !keep(f, rem, dot, fnmatch(fr.pat, s, opts | 4) == 0)
            {
                continue;
            }
            ptr::copy_nonoverlapping(s, b.add(fr.pos), n + 1);
            todo = Some((end, fr.tail, kind));
        };
        while !stack.is_null() {
            stack = done_frame(stack)
        }
        code
    }
}
unsafe fn home(p: *mut u8, b: *mut u8) -> Result<(usize, *const u8), i32> {
    unsafe {
        let s = p.add(1);
        let mut e = s;
        while *e != 0 && *e != b'/' {
            e = e.add(1)
        }
        let slash = *e == b'/';
        if slash {
            *e = 0
        }
        let mut h = if *s == 0 {
            getenv(c"HOME".as_ptr().cast())
        } else {
            ptr::null_mut()
        };
        let mut pw = core::mem::MaybeUninit::<Pw>::uninit();
        let mut result = ptr::null_mut();
        let mut scratch = ptr::null_mut();
        if h.is_null() {
            scratch = malloc(MAX).cast::<u8>();
            if scratch.is_null() {
                return Err(NOSPACE);
            }
            let rc = if *s == 0 {
                getpwuid_r(getuid(), pw.as_mut_ptr(), scratch, MAX, &mut result)
            } else {
                getpwnam_r(s, pw.as_mut_ptr(), scratch, MAX, &mut result)
            };
            if rc != 0 || result.is_null() {
                free(scratch.cast());
                return Err(if rc == 12 { NOSPACE } else { NOMATCH });
            }
            h = (*result).home
        }
        let n = strlen(h.cast());
        if n > MAX - 2 {
            free(scratch.cast());
            return Err(NOMATCH);
        }
        ptr::copy_nonoverlapping(h, b, n);
        free(scratch.cast());
        if slash {
            *b.add(n) = b'/';
            *b.add(n + 1) = 0;
            Ok((n + 1, e.add(1)))
        } else {
            *b.add(n) = 0;
            Ok((n, e))
        }
    }
}
/// # Safety
/// The C string, optional callback and initialized APPEND state must satisfy glob(3).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn glob(p: *const u8, flags: c_int, cb: ErrFn, g: *mut Glob) -> c_int {
    unsafe {
        let off = if flags & OFF != 0 { (*g).off } else { 0 };
        if flags & APPEND == 0 {
            (*g).off = off;
            (*g).n = 0;
            (*g).v = ptr::null_mut()
        }
        let mut found = Matches {
            head: ptr::null_mut(),
            last: ptr::null_mut(),
            count: 0,
        };
        let mut res = 0;
        if *p != 0 {
            let copy = strdup(p);
            if copy.is_null() {
                return NOSPACE;
            }
            let mut buf = [0u8; MAX];
            let start = if flags & 0x5000 != 0 && *copy == b'~' {
                home(copy, buf.as_mut_ptr())
            } else {
                Ok((0, copy.cast_const()))
            };
            res = match start {
                Ok((at, s)) => walk(buf.as_mut_ptr(), at, s, flags, cb, &mut found),
                Err(r) => r,
            };
            free(copy.cast());
        }
        if res == NOSPACE {
            discard(found.head);
            return res;
        }
        if found.count == 0 {
            if flags & NOCHECK != 0 {
                if !append(&mut found, p, strlen(p.cast()), false) {
                    return NOSPACE;
                }
            } else if res == 0 {
                return NOMATCH;
            }
        }
        let old = (*g).n;
        let Some((base, new, bytes)) = layout(off, old, found.count) else {
            discard(found.head);
            return NOSPACE;
        };
        let v = if flags & APPEND != 0 {
            realloc((*g).v.cast(), bytes)
        } else {
            malloc(bytes)
        }
        .cast::<*mut u8>();
        if v.is_null() {
            discard(found.head);
            return NOSPACE;
        }
        if flags & APPEND == 0 {
            ptr::write_bytes(v, 0, off)
        }
        let mut idx = base;
        let mut node = found.head;
        while !node.is_null() {
            *v.add(idx) = node.add(1).cast();
            idx += 1;
            node = (*node).next
        }
        *v.add(idx) = ptr::null_mut();
        if flags & NOSORT == 0 && found.count > 1 {
            qsort(v.add(base).cast(), found.count, 8, order)
        }
        (*g).v = v;
        (*g).n = new;
        res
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
            free((*v.add(k)).cast::<Node>().sub(1).cast())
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
