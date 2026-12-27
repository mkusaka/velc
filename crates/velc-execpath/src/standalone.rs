#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::{Room, at, head, measured, tail};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::c_char,
    mem::{MaybeUninit, size_of},
};
use errno::{errno, set_errno};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;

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
 requires limit<=4096, name<=255
 ensures
   out.is_none()==(segment>=limit),
   out.is_some() ==> (
     out.unwrap().0 as int == segment as int + if segment == 0 {0int} else {1int}
     && out.unwrap().1 as int == out.unwrap().0 as int + name as int + 1
     && segment<out.unwrap().1<=limit+256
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
        set_errno(e);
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

verus! {
/// The first `n` bytes are a string.
spec fn string_in(room:Seq<MemContents<u8>>,n:int)->bool {
    0<n<=room.len() && room[n-1]==MemContents::Init(0u8) && forall|i:int|0<=i<n ==> (#[trigger] room[i]).is_init()
}
/// `execve` returns only if it fails.
///
/// # Safety
/// The arrays are vectors for `execve`.
#[verifier::external_body]
#[inline(always)]
unsafe fn start(room:&Room<'_,u8>,Ghost(n):Ghost<int>,argv:Strings,env:Strings)
    requires string_in(room.all(),n),
{
    // SAFETY: the precondition, and the contract.
    unsafe { execve(room.spot(0).cast(),argv,env); }
}
/// The result is errno, for `start` returned.
///
/// # Safety
/// As for `start`.
unsafe fn attempt(room:&Room<'_,u8>,Ghost(n):Ghost<int>,argv:Strings,env:Strings)->i32
    requires string_in(room.all(),n),
{
    // SAFETY: the contract.
    unsafe {start(room,Ghost(n),argv,env)};
    errno()
}
/// How many bytes are before the next `c`.
fn before(s:&[u8],from:usize,c:u8)->(r:usize)
    requires from<=s.len(),
    ensures from+r<=s.len(),
{
    let mut i=from;
    while i<s.len()
        invariant from<=i<=s.len(),
        decreases s.len()-i
    {
        if *at(s,i)==c {return i-from;}
        i+=1;
    }
    i-from
}
/// Tries the name in each directory of `path`. The result is the last errno.
///
/// # Safety
/// As for `attempt`.
unsafe fn walk(mut room:Room<'_,u8>,path:&[u8],name:&[u8],limit:usize,argv:Strings,env:Strings)->i32
    requires limit<=4096,name.len()<=255,room.all().len()>=limit+256,
{
    let mut seen=false;
    let mut errno=2;
    let mut from=0;
    loop
        invariant from<=path.len(),limit<=4096,name.len()<=255,room.all().len()>=limit+256,
        decreases path.len()-from
    {
        let part=before(path,from,b':');
        if let Some((offset,end))=candidate(part,limit,name.len()) {
            room.copy(head(tail(path,from),part));
            room.set(part,b'/');
            room.copy_at(offset,name);
            room.set(end-1,0);
            errno=unsafe {attempt(&room,Ghost(end as int),argv,env)};
            let (next,evidence)=step(errno,seen);
            if !next {return errno;}
            seen=evidence;
        }
        from+=part;
        if from==path.len() {return last_errno(errno,seen);}
        from+=1;
    }
}
}

/// # Safety
/// Filename and vectors are valid C strings/arrays; live process environment
/// is not modified concurrently or from an asynchronous signal handler.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __execvpe(file: *const c_char, argv: Strings, env: Strings) -> i32 {
    // SAFETY: the contract; the runtime owns an errno slot for every thread.
    unsafe {
        let name = measured(file.cast());
        if before(name, 0, b'/') < name.len() {
            set_errno(2);
            return execve(file, argv, env);
        }
        let error = if name.is_empty() {
            2
        } else if !file_name_length(name.len()) {
            36
        } else {
            let mut path = getenv(c"PATH".as_ptr());
            if path.is_null() {
                path = c"/usr/local/bin:/bin:/usr/bin".as_ptr();
            }
            let path = measured(path.cast());
            let limit = prefix_budget(path.len().min(4095));
            // Most search paths are short. They need little stack, like in musl.
            if limit <= SHORT - 256 {
                search::<SHORT>(path, name, limit, argv, env)
            } else {
                search::<4352>(path, name, limit, argv, env)
            }
        };
        set_errno(error);
    }
    -1
}
const SHORT: usize = 640;
/// Tries the entries of `path`. `N` is at least `limit + 256`.
///
/// # Safety
/// As for `attempt`.
#[inline(never)]
unsafe fn search<const N: usize>(
    path: &[u8],
    name: &[u8],
    limit: usize,
    argv: Strings,
    env: Strings,
) -> i32 {
    let mut buffer = MaybeUninit::<[u8; N]>::uninit();
    // SAFETY: the room is a live local array, and the contract.
    unsafe {
        let room = Room::new(buffer.as_mut_ptr().cast(), N);
        walk(room, path, name, limit, argv, env)
    }
}

/// # Safety
/// Filename and vectors are valid C strings/arrays; environment is stable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn execvp(file: *const c_char, argv: Strings) -> i32 {
    unsafe { __execvpe(file, argv, __environ) }
}

#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
mod variadic;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/execpath.rs"]
mod bounded;
