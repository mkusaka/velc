#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::c_char,
    mem::{MaybeUninit, size_of},
    ptr,
};
use vstd::prelude::*;

type Strings = *const *const c_char;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rlimit {
    cur: u64,
    max: u64,
}
#[repr(C)]
pub struct Rusage {
    slots: [i64; 34],
}
const _: () = assert!(size_of::<Rlimit>() == 16 && size_of::<Rusage>() == 272);

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    static mut __environ: Strings;
    fn getenv(name: *const c_char) -> *const c_char;
    fn execve(file: *const c_char, argv: Strings, env: Strings) -> i32;
}
global_asm!(
    ".hidden __execvpe",
    ".weak execvpe",
    ".set execvpe, __execvpe"
);

verus! {
fn linux_errno(raw:usize)->(e:i32)
 ensures if raw>=usize::MAX-4094 {1<=e<=4095 && raw as int+e as int==usize::MAX as int+1} else {e==0}
{if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32} else {0}}

fn legacy(raw:usize)->(b:bool)
 ensures b==(raw as int+38==usize::MAX as int+1)
{ raw==usize::MAX-37 }

fn file_name_length(n:usize)->(ok:bool)
 ensures ok==(n<=255)
{n<=255}

fn prefix_budget(n:usize)->(limit:usize)
 requires n<=4095
 ensures 1<=limit<=4096, limit as int==n as int+1
{n+1}

// For empty entries the filename starts at index zero and overwrites '/'.
fn candidate(segment:usize,limit:usize,name:usize)->(out:Option<(usize,usize)>)
 requires 1<=limit<=4096, name<=255
 ensures
   out.is_none()==(segment>=limit),
   out.is_some() ==> (
     out.unwrap().0 as int == segment as int + if segment == 0 {0int} else {1int}
     && out.unwrap().1 as int == out.unwrap().0 as int + name as int + 1
     && segment<4352 && out.unwrap().1<=4352
   )
{
 if segment>=limit {None} else {
     let offset=if segment==0 {0} else {segment+1};
     Some((offset,offset+name+1))
 }
}

// Return whether to continue and the accumulated EACCES evidence.
fn step(errno:i32,seen:bool)->(out:(bool,bool))
 ensures out.0==(errno==2 || errno==13 || errno==20), out.1==(seen || errno==13)
{(errno==2 || errno==13 || errno==20, seen || errno==13)}

fn last_errno(errno:i32,seen:bool)->(e:i32)
 ensures e==if seen {13} else {errno}
{if seen {13}else{errno}}
}

fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let out;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") n=>out,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                0,
                0,
            ) as _;
        }
    }
    out
}
fn ret(raw: usize) -> i32 {
    let e = linux_errno(raw);
    if e == 0 {
        raw as i32
    } else {
        unsafe { __errno_location().write(e) };
        -1
    }
}

/// # Safety
/// Non-null limit operands denote native readable or writable limit objects as appropriate.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prlimit(
    pid: i32,
    resource: i32,
    new: *const Rlimit,
    old: *mut Rlimit,
) -> i32 {
    ret(raw(
        302,
        pid as usize,
        resource as usize,
        new as usize,
        old as usize,
    ))
}

/// # Safety
/// The output is a writable native limit object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getrlimit(resource: i32, old: *mut Rlimit) -> i32 {
    let result = raw(302, 0, resource as usize, 0, old as usize);
    let r = ret(result);
    if !legacy(result) {
        return r;
    }
    let mut temp = MaybeUninit::<Rlimit>::uninit();
    let r = ret(raw(97, resource as usize, temp.as_mut_ptr() as usize, 0, 0));
    if r == 0 {
        unsafe { old.write(temp.assume_init()) };
    }
    r
}

/// # Safety
/// The input is a readable native limit object. Single-thread process contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setrlimit(resource: i32, new: *const Rlimit) -> i32 {
    let result = raw(302, 0, resource as usize, new as usize, 0);
    if legacy(result) {
        ret(raw(160, resource as usize, new as usize, 0, 0))
    } else {
        ret(result)
    }
}

/// # Safety
/// The output is a writable native resource usage object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getrusage(who: i32, usage: *mut Rusage) -> i32 {
    ret(raw(98, who as usize, usage as usize, 0, 0))
}

// The caller grants a readable NUL-terminated C object; walking and
// pointer subtraction are within that allocation. No safe reference aliases it.
unsafe fn delimiter(mut pos: *const u8, colon: bool, limit: usize) -> usize {
    let mut n = 0;
    while n < limit {
        let c = unsafe { pos.read() };
        if c == 0 || (colon && c == b':') {
            break;
        }
        pos = unsafe { pos.add(1) };
        n += 1;
    }
    n
}

/// # Safety
/// Filename and vectors are valid C strings/arrays; live process environment
/// is not modified concurrently or from an asynchronous signal handler.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __execvpe(file: *const c_char, argv: Strings, env: Strings) -> i32 {
    let mut path = unsafe { getenv(c"PATH".as_ptr()) }.cast::<u8>();
    let errno = unsafe { __errno_location() };
    unsafe { errno.write(2) };
    if unsafe { file.read() } == 0 {
        return -1;
    }
    let bytes = file.cast::<u8>();
    let mut pos = bytes;
    loop {
        let c = unsafe { pos.read() };
        if c == b'/' {
            return unsafe { execve(file, argv, env) };
        }
        if c == 0 {
            break;
        }
        pos = unsafe { pos.add(1) };
    }
    if path.is_null() {
        path = c"/usr/local/bin:/bin:/usr/bin".as_ptr().cast();
    }
    let name = unsafe { delimiter(bytes, false, 256) };
    if !file_name_length(name) {
        unsafe { errno.write(36) };
        return -1;
    }
    let limit = prefix_budget(unsafe { delimiter(path, false, 4095) });
    // Most search paths are short. They need little stack, like in musl.
    if limit <= SHORT - 256 {
        unsafe { search::<SHORT>(path, bytes, name, limit, argv, env) }
    } else {
        unsafe { search::<4352>(path, bytes, name, limit, argv, env) }
    }
}
const SHORT: usize = 640;
/// Try the entries of `path`. `N` is at least `limit + 256`.
#[inline(never)]
unsafe fn search<const N: usize>(
    mut path: *const u8,
    bytes: *const u8,
    name: usize,
    limit: usize,
    argv: Strings,
    env: Strings,
) -> i32 {
    let errno = unsafe { __errno_location() };
    let mut seen = false;
    let mut buffer = MaybeUninit::<[u8; N]>::uninit();
    let dest = buffer.as_mut_ptr().cast::<u8>();
    loop {
        let part = unsafe { delimiter(path, true, isize::MAX as usize) };
        if let Some((offset, end)) = candidate(part, limit, name) {
            unsafe {
                ptr::copy_nonoverlapping(path, dest, part);
                dest.add(part).write(b'/');
                ptr::copy_nonoverlapping(bytes, dest.add(offset), end - offset);
                execve(dest.cast(), argv, env);
                let (next, new_seen) = step(errno.read(), seen);
                if !next {
                    return -1;
                }
                seen = new_seen;
            }
        }
        let sep = unsafe { path.add(part) };
        if unsafe { sep.read() } == 0 {
            break;
        }
        path = unsafe { sep.add(1) };
    }
    unsafe { errno.write(last_errno(errno.read(), seen)) };
    -1
}

/// # Safety
/// Filename and vectors are valid C strings/arrays; environment is stable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn execvp(file: *const c_char, argv: Strings) -> i32 {
    unsafe { __execvpe(file, argv, __environ) }
}

mod variadic;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/execpath.rs"]
mod bounded;
