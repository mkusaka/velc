#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
};
use vstd::prelude::*;
const MAX: usize = 4096;
const POSIX: bool = cfg!(velc_posix_ftw);
const D: i32 = 2;
const DNR: i32 = 3;
const DP: i32 = 6;
#[cfg(target_arch = "x86_64")]
const DIRECTORY: i32 = 65536;
#[cfg(target_arch = "aarch64")]
const DIRECTORY: i32 = 0x4000;
#[cfg(target_arch = "x86_64")]
#[repr(C)]
#[derive(Clone, Copy)]
struct Stat {
    dev: u64,
    ino: u64,
    nlink: u64,
    mode: u32,
    uid: u32,
    gid: u32,
    pad: u32,
    remain: [u64; 13],
}
#[cfg(target_arch = "aarch64")]
#[repr(C)]
#[derive(Clone, Copy)]
struct Stat {
    dev: u64,
    ino: u64,
    mode: u32,
    nlink: u32,
    uid: u32,
    gid: u32,
    pad: u64,
    remain: [u64; 11],
}
#[cfg(target_arch = "aarch64")]
const _: () = assert!(
    size_of::<Stat>() == 128 && align_of::<Stat>() == 8 && core::mem::offset_of!(Stat, mode) == 16
);
#[cfg(target_arch = "x86_64")]
const _: () = assert!(
    size_of::<Stat>() == 144 && align_of::<Stat>() == 8 && core::mem::offset_of!(Stat, mode) == 24
);
#[repr(C)]
pub struct Ftw {
    base: i32,
    level: i32,
}
#[repr(C)]
struct Dirent {
    ino: u64,
    off: i64,
    len: u16,
    kind: u8,
    name: [u8; 256],
}
const _: () = assert!(core::mem::offset_of!(Dirent, name) == 19);
type Plain = unsafe extern "C" fn(*const c_char, *const c_void, i32) -> i32;
type Extended = unsafe extern "C" fn(*const c_char, *const c_void, i32, *mut Ftw) -> i32;
enum Callback {
    Plain(Plain),
    Extended(Extended),
}
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
    fn stat(p: *const u8, s: *mut Stat) -> i32;
    fn lstat(p: *const u8, s: *mut Stat) -> i32;
    fn dirfd(d: *mut c_void) -> i32;
    fn fstat(fd: i32, s: *mut Stat) -> i32;
    fn opendir(p: *const u8) -> *mut c_void;
    fn readdir(d: *mut c_void) -> *mut Dirent;
    fn closedir(d: *mut c_void) -> i32;
    fn telldir(d: *mut c_void) -> i64;
    fn seekdir(d: *mut c_void, n: i64);
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn open(p: *const c_char, f: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn chdir(p: *const u8) -> i32;
    fn fchdir(fd: i32) -> i32;
}
verus! {
#[derive(Clone,Copy)]
struct Flags {phys:bool,mount:bool,cwd:bool,depth:bool}
fn options(f:i32)->(r:Flags)
 ensures r.phys==(f&1!=0),r.mount==(f&2!=0),r.cwd==(f&4!=0),r.depth==(f&8!=0)
{Flags{phys:f&1!=0,mount:f&2!=0,cwd:f&4!=0,depth:f&8!=0}}
fn route(mode:u32,phys:bool,depth:bool)->(k:i32)
 ensures k==if mode&0xf000==0x4000{if depth{6i32}else{2i32}}
       else if mode&0xf000==0xa000{if phys{5i32}else{7i32}}else{1i32}
{if mode&0xf000==0x4000{if depth{6}else{2}}else if mode&0xf000==0xa000{if phys{5}else{7}}else{1}}
fn classify_error(e:i32,phys:bool,link:bool)->(r:Option<i32>)
 ensures r==if !phys && e==2 && link{Some(7i32)}else if e==13{Some(4i32)}else{None}
{if !phys && e==2 && link{Some(7)}else if e==13{Some(4)}else{None}}
fn identity(dev:u64,ino:u64,seen_dev:u64,seen_ino:u64)->(yes:bool)
 ensures yes==(dev==seen_dev && ino==seen_ino)
{dev==seen_dev && ino==seen_ino}
fn inspect_child(depth:bool,kind:i32,cycle:bool,budget:i32,posix:bool)->(r:(bool,bool))
 ensures r.0==!depth, r.1==((kind==2 || kind==6) && !cycle && (posix || budget>0))
{(!depth,(kind==2 || kind==6) && !cycle && (posix || budget>0))}
fn child_budget(n:i32)->(b:i32)
 ensures b>=0, n>0 ==> b as int+1==n as int, n<=0 ==> b==0
{if n>0{n-1}else{0}}

fn in_mount(flag:bool,parent:bool,kind:i32,dev:u64,root:u64)->(r:bool)
 ensures r==(!flag || !parent || kind==4 || dev==root)
{!flag || !parent || kind==4 || dev==root}
fn layout(len:usize,slash:bool,child:usize)->(r:Option<(usize,usize,usize)>)
 requires len<=4096
 ensures match r{
  Some((sep,at,end))=>child>0 && child<4096-len && sep<=len && sep<4096 && at==sep+1 && end==at+child && end<=4096 &&
                    sep as int==len as int-(if len>0 && slash{1int}else{0int}),
  None=>child==0 || child>=4096-len}
{if child==0 || child>=4096-len{None}else{
 let sep=if len>0 && slash{len-1}else{len};Some((sep,sep+1,sep+1+child))
}}
#[allow(clippy::manual_range_contains)]
fn next_level(level:i32)->(r:Option<i32>)
 ensures match r{Some(n)=>0<=level<4096 && n as int==level as int+1,None=>level<0 || level>=4096}
{if level<0 || level>=4096{None}else{Some(level+1)}}
fn terminal_error(posix:bool,e:i32)->(r:bool)
 ensures r==(posix && e!=0)
{posix && e!=0}
fn visit_after(depth:bool,cycle:bool)->(r:bool)
 ensures r==(depth && !cycle)
{depth && !cycle}
}
struct Frame {
    up: *mut Frame,
    metadata: Stat,
    len: usize,
    base: usize,
    level: i32,
    budget: i32,
    typ: i32,
    entered: bool,
    cookie: Option<i64>,
    stream: *mut c_void,
    pending: i32,
}
#[inline]
fn err() -> i32 {
    unsafe { __errno_location().read() }
}
#[inline]
fn seterr(e: i32) {
    unsafe {
        __errno_location().write(e);
    }
}
fn stat_init() -> Stat {
    Stat {
        dev: 0,
        ino: 0,
        nlink: 0,
        mode: 0,
        uid: 0,
        gid: 0,
        pad: 0,
        #[cfg(target_arch = "x86_64")]
        remain: [0; 13],
        #[cfg(target_arch = "aarch64")]
        remain: [0; 11],
    }
}
fn root_base(b: &[u8]) -> usize {
    let mut i = b.len();
    while i > 0 && b.get(i - 1) == Some(&b'/') {
        i -= 1;
    }
    while i > 0 && b.get(i - 1) != Some(&b'/') {
        i -= 1;
    }
    i
}
fn metadata(p: *const u8, opt: Flags) -> Result<(Stat, i32), i32> {
    let mut m = stat_init();
    let r = unsafe {
        if opt.phys {
            lstat(p, &raw mut m)
        } else {
            stat(p, &raw mut m)
        }
    };
    if r == 0 {
        return Ok((m, route(m.mode, opt.phys, opt.depth)));
    }
    let e = err();
    let link = !opt.phys && e == 2 && unsafe { lstat(p, &raw mut m) } == 0;
    let e = if !opt.phys && e == 2 && !link {
        err()
    } else {
        e
    };
    match classify_error(e, opt.phys, link) {
        Some(t) => Ok((m, t)),
        None => Err(e),
    }
}
fn call(cb: &Callback, path: *mut u8, f: &Frame, saved: i32) -> Result<i32, i32> {
    // Callback receives the original input-relative spelling. With FTW_CHDIR
    // its immediate parent directory is selected only for its duration.
    if saved >= 0 && f.base == 0 && unsafe { path.read() } == b'/' {
        if unsafe { chdir(c"/".as_ptr().cast()) } != 0 {
            return Err(err());
        }
    } else if saved >= 0 && f.base > 0 {
        let off = if f.base == 1 { 1 } else { f.base - 1 };
        let pos = unsafe { path.add(off) };
        let old = unsafe { pos.read() };
        let r = unsafe {
            pos.write(0);
            let r = chdir(path);
            pos.write(old);
            r
        };
        if r != 0 {
            return Err(err());
        }
    }
    let mut data = Ftw {
        base: f.base as i32,
        level: f.level,
    };
    let m = (&raw const f.metadata).cast::<c_void>();
    let r = unsafe {
        match cb {
            Callback::Plain(fun) => fun(path.cast(), m, f.typ),
            Callback::Extended(fun) => fun(path.cast(), m, f.typ, &raw mut data),
        }
    };
    let e = err();
    if saved >= 0 && unsafe { fchdir(saved) } != 0 {
        return Err(err());
    }
    seterr(e);
    Ok(r)
}
fn release_dir(d: *mut c_void) {
    unsafe {
        closedir(d);
    }
}
fn is_dot(b: &[u8]) -> bool {
    b == b"." || b == b".."
}
fn next(d: *mut c_void, path: *mut u8, f: &mut Frame) -> Result<Option<(usize, usize)>, i32> {
    if POSIX {
        let mut seen = stat_init();
        if unsafe { fstat(dirfd(d), &raw mut seen) } != 0 {
            return Err(err());
        }
        if !identity(f.metadata.dev, f.metadata.ino, seen.dev, seen.ino) {
            return Err(116);
        }
        if let Some(c) = f.cookie {
            seterr(0);
            unsafe { seekdir(d, c) };
            let e = err();
            if e != 0 {
                return Err(e);
            }
        }
    }
    loop {
        if POSIX {
            seterr(0);
        }
        let de = unsafe { readdir(d) };
        if de.is_null() {
            let e = err();
            return if terminal_error(POSIX, e) {
                Err(e)
            } else {
                Ok(None)
            };
        }
        let name = unsafe { CStr::from_ptr((&raw const (*de).name).cast()) }.to_bytes();
        if is_dot(name) {
            continue;
        }
        let slash = f.len > 0 && unsafe { path.add(f.len - 1).read() } == b'/';
        let (sep, base, len) = layout(f.len, slash, name.len()).ok_or(36)?;
        if POSIX {
            seterr(0);
            let offset = unsafe { telldir(d) };
            if offset < 0 {
                return Err(if err() == 0 { 5 } else { err() });
            }
            f.cookie = Some(offset);
        }
        unsafe {
            path.add(sep).write(b'/');
            ptr::copy_nonoverlapping(name.as_ptr(), path.add(base), name.len());
            path.add(len).write(0);
        }
        return Ok(Some((base, len)));
    }
}
fn frame(
    up: *mut Frame,
    len: usize,
    base: usize,
    level: i32,
    budget: i32,
) -> Result<*mut Frame, i32> {
    let p = unsafe { malloc(size_of::<Frame>()) }.cast::<Frame>();
    if p.is_null() {
        return Err(12);
    }
    unsafe {
        p.write(Frame {
            up,
            metadata: stat_init(),
            len,
            base,
            level,
            budget,
            typ: 0,
            entered: false,
            cookie: None,
            stream: ptr::null_mut(),
            pending: 0,
        });
    }
    Ok(p)
}
// Strict profile retains parent directory handles like the pinned reference.
// Alternate restores directory cookies from one live handle. Both use heap frames.
fn iterate(
    path: *mut u8,
    cb: &Callback,
    opt: Flags,
    saved: i32,
    current: &mut *mut Frame,
) -> Result<i32, i32> {
    let mut root = 0u64;
    while !current.is_null() {
        let f = unsafe { &mut **current };
        if !f.entered {
            let (m, k) = metadata(path, opt)?;
            f.metadata = m;
            f.typ = k;
            f.entered = true;
            if f.up.is_null() {
                root = m.dev;
            }
            if !in_mount(opt.mount, !f.up.is_null(), k, m.dev, root) {
                pop(path, current);
                continue;
            }
            let mut p = f.up;
            let mut cycle = false;
            while !p.is_null() {
                let a = unsafe { &*p };
                if identity(m.dev, m.ino, a.metadata.dev, a.metadata.ino) {
                    cycle = true;
                    break;
                }
                p = a.up;
            }
            if k == D || k == DP {
                let d = unsafe { opendir(path) };
                if d.is_null() {
                    if err() == 13 {
                        f.typ = DNR;
                    } else {
                        f.pending = err();
                    }
                } else if !POSIX && f.budget > 0 && !cycle {
                    f.stream = d;
                } else {
                    release_dir(d);
                }
            }
            let (pre, recurse) = inspect_child(opt.depth, f.typ, cycle, f.budget, POSIX);
            if pre {
                let r = call(cb, path, f, saved)?;
                if r != 0 {
                    return Ok(r);
                }
            }
            if !recurse {
                if visit_after(opt.depth, cycle) {
                    let r = call(cb, path, f, saved)?;
                    if r != 0 {
                        return Ok(r);
                    }
                }
                pop(path, current);
                continue;
            }
        }
        if f.pending != 0 {
            return Err(f.pending);
        }
        let d = if POSIX {
            unsafe { opendir(path) }
        } else {
            f.stream
        };
        if d.is_null() {
            return Err(err());
        }
        let child = next(d, path, f);
        if POSIX {
            release_dir(d);
        }
        if let Some((base, len)) = child? {
            let level = next_level(f.level).ok_or(36)?;
            *current = frame(*current, len, base, level, child_budget(f.budget))?;
        } else {
            if opt.depth {
                let r = call(cb, path, f, saved)?;
                if r != 0 {
                    return Ok(r);
                }
            }
            pop(path, current);
        }
    }
    Ok(0)
}
fn pop(path: *mut u8, p: &mut *mut Frame) {
    unsafe {
        let prev = (**p).up;
        let d = (**p).stream;
        if !d.is_null() {
            release_dir(d);
        }
        free((*p).cast());
        *p = prev;
        if !prev.is_null() {
            path.add((*prev).len).write(0);
        }
    }
}
fn walk(raw: *const c_char, cb: Callback, n: i32, flags: i32) -> Result<i32, i32> {
    if n <= 0 {
        return Ok(0);
    }
    let input = unsafe { CStr::from_ptr(raw) }.to_bytes();
    if input.len() > MAX {
        return Err(36);
    }
    let mut p = [0u8; MAX + 1];
    let q = p.as_mut_ptr();
    unsafe {
        ptr::copy_nonoverlapping(input.as_ptr(), q, input.len());
    }
    let opt = options(flags);
    let saved = if POSIX && opt.cwd {
        let f = unsafe { open(c".".as_ptr().cast(), 524288 | DIRECTORY | 0x200000) };
        if f < 0 {
            return Err(err());
        }
        f
    } else {
        -1
    };
    let result = match frame(ptr::null_mut(), input.len(), root_base(input), 0, n) {
        Ok(mut fr) => {
            let out = iterate(q, &cb, opt, saved, &mut fr);
            while !fr.is_null() {
                pop(q, &mut fr);
            }
            out
        }
        Err(e) => Err(e),
    };
    let e = err();
    if saved >= 0 {
        unsafe {
            close(saved);
        }
    }
    seterr(e);
    result
}
fn finish(run: impl FnOnce() -> Result<i32, i32>) -> i32 {
    // The walk holds descriptors, so it is no cancellation point. The callback
    // runs with cancellation disabled too.
    let mut state = 0;
    // SAFETY: a live local word.
    unsafe { pthread_setcancelstate(1, &raw mut state) };
    let r = run();
    // SAFETY: the state that the call above returned.
    unsafe { pthread_setcancelstate(state, ptr::null_mut()) };
    match r {
        Ok(v) => v,
        Err(e) => {
            seterr(e);
            -1
        }
    }
}
/// # Safety
/// The path is a readable C string and the callback obeys its C ABI and
/// does not unwind. It must not retain or mutate the supplied pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ftw(p: *const c_char, f: Plain, n: i32) -> i32 {
    // FTW_PHYS: links are reported and not followed.
    finish(|| walk(p, Callback::Plain(f), n, 1))
}
/// # Safety
/// The path is a readable C string, callback obeys C ABI and does not unwind
/// or mutate/retain callback pointers. Caller serializes process cwd effects
/// of FTW_CHDIR against all other cwd-dependent threads/calls.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nftw(p: *const c_char, f: Extended, n: i32, flags: i32) -> i32 {
    finish(|| walk(p, Callback::Extended(f), n, flags))
}
