#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::{Room, head};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::{c_char, c_void},
    mem::MaybeUninit,
};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
mod ulimit;
#[repr(C)]
struct Stat {
    dev: u64,
    ino: u64,
    tail: [MaybeUninit<u64>; 16],
}
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn wait4(pid: i32, status: *mut i32, options: i32, usage: *mut c_void) -> i32;
    fn isatty(fd: i32) -> i32;
    fn stat(name: *const c_char, out: *mut Stat) -> i32;
    fn fstat(fd: i32, out: *mut Stat) -> i32;
    fn readlink(p: *const c_char, out: *mut c_char, n: usize) -> isize;
}
verus! {
const PROC_PREFIX:[u8;14]=*b"/proc/self/fd/";
fn error(raw:usize)->(e:i32)
 ensures if raw>=usize::MAX-4094 {1<=e<=4095 && raw as int+e as int==usize::MAX as int+1}else{e==0}
{if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32}else{0}}
fn priority(v:i32)->(p:i32)
 requires 1<=v<=40
 ensures p as int==20-v as int, -20<=p<=19
{20-v}
fn path_result(n:usize,cap:usize)->(e:i32)
 ensures e==if n>=cap {34i32}else{0i32}
{if n>=cap {34}else{0}}
fn same(a:u64,b:u64,c:u64,d:u64)->(e:i32)
 ensures e==if a==c && b==d {0i32}else{19i32}
{if a==c && b==d {0}else{19}}
spec fn power(place:int)->int {
    if place==0 {1} else if place==1 {10} else if place==2 {100}
    else if place==3 {1000} else if place==4 {10000} else if place==5 {100000}
    else if place==6 {1000000} else if place==7 {10000000}
    else if place==8 {100000000} else if place==9 {1000000000} else {10000000000}
}
fn width(v:u32)->(n:usize)
    ensures 1<=n<=10,
        (v as int) < power(n as int),
        n>1 ==> power(n as int-1)<=v as int,
{
    if v>=1_000_000_000 {10} else if v>=100_000_000 {9} else if v>=10_000_000 {8}
    else if v>=1_000_000 {7} else if v>=100_000 {6} else if v>=10_000 {5}
    else if v>=1_000 {4} else if v>=100 {3} else if v>=10 {2} else {1}
}
fn ascii_at(v:u32,p:usize)->(r:u8)
    requires p<10,
    ensures 48<=r<=57,r as int==48+v as int/power(p as int)%10,
{
    let q=match p {
        0=>v,1=>v/10,2=>v/100,3=>v/1_000,4=>v/10_000,5=>v/100_000,
        6=>v/1_000_000,7=>v/10_000_000,8=>v/100_000_000,_=>v/1_000_000_000,
    };
    48+(q%10) as u8
}
fn proc_path(v:u32)->(r:([u8;25],usize))
    ensures 15<=r.1<=24,r.0@[r.1 as int]==0,
        (v as int) < power(r.1 as int-14),
        r.1>15 ==> power(r.1 as int-15)<=v as int,
        forall|j:int| 0<=j<14 ==> #[trigger] r.0@[j]==PROC_PREFIX@[j],
        forall|j:int| 14<=j<r.1 ==> #[trigger] r.0@[j] as int==48+v as int/power(r.1 as int-j-1)%10,
{
    let prefix=PROC_PREFIX;
    let mut out=[0u8;25];
    let mut j=0usize;
    while j<14
        invariant j<=14, prefix==PROC_PREFIX,
            forall|p:int| 0<=p<j ==> #[trigger] out@[p]==PROC_PREFIX@[p],
        decreases 14-j
    {
        out[j]=prefix[j];
        j+=1;
    }
    let n=width(v);
    let end=14+n;
    let mut i=14usize;
    while i<end
        invariant 14<=i<=end<=24, 15<=end, end==14+n,
            forall|j:int| 0<=j<14 ==> #[trigger] out@[j]==PROC_PREFIX@[j],
            forall|j:int| 14<=j<i ==> #[trigger] out@[j] as int==48+v as int/power(end as int-j-1)%10,
        decreases end-i
    {
        out[i]=ascii_at(v,end-i-1);
        i+=1;
    }
    out[end]=0;
    (out,end)
}

/// Element `n` is the zero that ends the first `n` bytes.
spec fn string_in(room:Seq<MemContents<u8>>,n:int)->bool {
    0<=n<room.len() && room[n]==MemContents::Init(0u8) && forall|i:int|0<=i<n ==> (#[trigger] room[i]).is_init()
}
#[verifier::external_body]
fn errno()->i32 {
    // SAFETY: the runtime owns an errno slot for every thread.
    unsafe {__errno_location().read()}
}
#[verifier::external_body]
fn terminal(fd:i32)->bool {
    // SAFETY: no memory.
    unsafe {isatty(fd)!=0}
}
/// The target of a link, without a zero. Negative for an error.
#[verifier::external_body]
fn target(path:&[u8;25],Ghost(end):Ghost<int>,out:&mut Room<'_,u8>)->(r:isize)
    requires 0<=end<25,path@[end]==0,
    ensures final(out).all().len()==old(out).all().len(),r<=old(out).all().len(),
        forall|i:int|0<=i<r ==> (#[trigger] final(out).all()[i]).is_init(),
{
    // SAFETY: the path ends in its array, and the kernel writes only into the room.
    unsafe {readlink(path.as_ptr().cast(),out.spot(0).cast(),out.len())}
}
/// The device and the inode of a path, and of a descriptor.
#[verifier::external_body]
fn places(path:&Room<'_,u8>,Ghost(n):Ghost<int>,fd:i32)->Option<(u64,u64,u64,u64)>
    requires string_in(path.all(),n),
{
    let mut a=MaybeUninit::<Stat>::uninit();
    let mut b=MaybeUninit::<Stat>::uninit();
    // SAFETY: a path that ends in its room, and live buffers of the size of the
    // structure; both calls succeeded before they are read.
    unsafe {
        if stat(path.spot(0).cast(),a.as_mut_ptr())!=0 || fstat(fd,b.as_mut_ptr())!=0 {return None;}
        let (a,b)=(a.assume_init_ref(),b.assume_init_ref());
        Some((a.dev,a.ino,b.dev,b.ino))
    }
}
/// The path of the terminal, with a zero at its end. The result is an errno.
fn name_terminal(fd:i32,mut out:Room<'_,u8>)->i32 {
    if !terminal(fd) {return errno();}
    let (path,_end)=proc_path(fd as u32);
    let n=target(&path,Ghost(_end as int),&mut out);
    if n<0 {return errno();}
    let n=n as usize;
    let code=path_result(n,out.len());
    if code!=0 {return code;}
    out.set(n,0);
    match places(&out,Ghost(n as int),fd) {
        Some((a,b,c,d))=>same(a,b,c,d),
        None=>errno(),
    }
}
}
core::arch::global_asm!(".hidden __procfdname");
/// # Safety
/// The caller must own writable storage through the NUL, at most 25 bytes.
/// No bytes after the NUL are changed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __procfdname(out: *mut c_char, fd: u32) {
    let (name, end) = proc_path(fd);
    // SAFETY: the contract.
    let mut out = unsafe { Room::new(out.cast(), end + 1) };
    out.copy(head(&name, end + 1));
}
fn raw(n: usize, a: usize, b: usize, c: usize) -> usize {
    let out;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")n=>out,in("rdi")a,in("rsi")b,in("rdx")c,
 lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                0,
                0,
                0,
            ) as _;
        }
    }
    out
}
fn fail(e: i32) -> i32 {
    unsafe { __errno_location().write(e) };
    -1
}
fn ret(r: usize) -> i32 {
    let e = error(r);
    if e != 0 { fail(e) } else { r as i32 }
}
#[unsafe(no_mangle)]
pub extern "C" fn flock(fd: i32, op: i32) -> i32 {
    ret(raw(73, fd as usize, op as usize, 0))
}
#[unsafe(no_mangle)]
pub extern "C" fn getpriority(which: i32, who: u32) -> i32 {
    let r = ret(raw(140, which as usize, who as usize, 0));
    if r < 0 { r } else { priority(r) }
}
#[unsafe(no_mangle)]
pub extern "C" fn setpriority(which: i32, who: u32, prio: i32) -> i32 {
    ret(raw(141, which as usize, who as usize, prio as usize))
}
#[unsafe(no_mangle)]
/// # Safety
/// Optional pointers address writable native status and rusage objects.
pub unsafe extern "C" fn wait3(status: *mut i32, options: i32, usage: *mut c_void) -> i32 {
    unsafe { wait4(-1, status, options, usage) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Buffer denotes writable storage for cap bytes, never concurrently accessed.
pub unsafe extern "C" fn ttyname_r(fd: i32, out: *mut c_char, cap: usize) -> i32 {
    // No array is larger than `isize::MAX`. Of any size the kernel sees the low 32 bits only.
    let cap = if cap > isize::MAX as usize {
        cap as u32 as usize | 1 << 32
    } else {
        cap
    };
    // SAFETY: the contract.
    name_terminal(fd, unsafe { Room::new(out.cast(), cap) })
}

// The saved return PC stays in a syscall-preserved register while the kernel
// suspends the calling thread. The child may only exec or _exit per vfork.
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".text",
    ".global vfork",
    ".type vfork,@function",
    "vfork:",
    "pop rdx",
    "mov eax,58",
    "syscall",
    "push rdx",
    "cmp rax,-4095",
    "jae 1f",
    "ret",
    "1:",
    "mov rdi,rax",
    "jmp __velc_vfork_error",
    ".size vfork, .-vfork",
    ".hidden __velc_vfork_error",
);
// The return address stays in x30 throughout; the child never touches the
// parent's frame. 0x4111 is CLONE_VM | CLONE_VFORK | SIGCHLD.
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    ".text",
    ".global vfork",
    ".type vfork,%function",
    "vfork:",
    "mov x0, #0x4111",
    "mov x1, #0",
    "mov x8, #220",
    "svc 0",
    "cmn x0, #4095",
    "b.hs __velc_vfork_error",
    "ret",
    ".size vfork, .-vfork",
    ".hidden __velc_vfork_error",
);
#[unsafe(no_mangle)]
pub extern "C" fn __velc_vfork_error(r: usize) -> i32 {
    ret(r)
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[path = "../../velc-caller/src/lib.rs"]
mod caller;

#[cfg(kani)]
#[path = "../../../verification/bounded/procfd.rs"]
mod bounded;
