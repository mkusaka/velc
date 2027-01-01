#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::prelude::*;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
verus! {
#[derive(Clone,Copy)]
enum Op{Copy,Send,Advice,Alloc,Read,Sync,Splice,Tee,Vmsplice}
fn number(op:Op)->(n:u64)
 ensures n==match op{Op::Copy=>326u64,Op::Send=>40u64,Op::Advice=>221u64,Op::Alloc=>285u64,Op::Read=>187u64,Op::Sync=>277u64,Op::Splice=>275u64,Op::Tee=>276u64,Op::Vmsplice=>278u64}
{match op{Op::Copy=>326,Op::Send=>40,Op::Advice=>221,Op::Alloc=>285,Op::Read=>187,Op::Sync=>277,Op::Splice=>275,Op::Tee=>276,Op::Vmsplice=>278}}
fn off_word(n:i64)->(r:u64)
 ensures r as int==if n>=0{n as int}else{u64::MAX as int+n as int+1}
{if n>=0{n as u64}else{u64::MAX-((-1i64-n) as u64)}}
fn fd_word(fd:i32)->(r:u64)
 ensures r as int==if fd>=0{fd as int}else{u64::MAX as int+fd as int+1}
{off_word(fd as i64)}
fn copy_args(a:i32,b:u64,c:i32,d:u64,n:u64,f:u32)->(r:[u64;6])
 ensures r[0] as int==if a>=0{a as int}else{a as int+u64::MAX as int+1},
 r[1]==b,r[2] as int==if c>=0{c as int}else{c as int+u64::MAX as int+1},
 r[3]==d,r[4]==n,r[5]==f as u64
{[fd_word(a),b,fd_word(c),d,n,f as u64]}
fn send_args(o:i32,i:i32,pos:u64,n:u64)->(r:[u64;6])
 ensures r[0] as int==if o>=0{o as int}else{o as int+u64::MAX as int+1},
 r[1] as int==if i>=0{i as int}else{i as int+u64::MAX as int+1},r[2]==pos,r[3]==n,r[4]==0,r[5]==0
{[fd_word(o),fd_word(i),pos,n,0,0]}
fn adv_args(fd:i32,b:i64,n:i64,f:i32)->(r:[u64;6])
 ensures r[0] as int==if fd>=0{fd as int}else{fd as int+u64::MAX as int+1},
 r[1] as int==if b>=0{b as int}else{b as int+u64::MAX as int+1},
 r[2] as int==if n>=0{n as int}else{n as int+u64::MAX as int+1},
 r[3] as int==if f>=0{f as int}else{f as int+u64::MAX as int+1},r[4]==0,r[5]==0
{[fd_word(fd),off_word(b),off_word(n),fd_word(f),0,0]}
fn alloc_args(fd:i32,f:i32,b:i64,n:i64)->(r:[u64;6])
 ensures r[0] as int==if fd>=0{fd as int}else{fd as int+u64::MAX as int+1},
 r[1] as int==if f>=0{f as int}else{f as int+u64::MAX as int+1},
 r[2] as int==if b>=0{b as int}else{b as int+u64::MAX as int+1},
 r[3] as int==if n>=0{n as int}else{n as int+u64::MAX as int+1},r[4]==0,r[5]==0
{[fd_word(fd),fd_word(f),off_word(b),off_word(n),0,0]}
fn read_args(fd:i32,b:i64,n:u64)->(r:[u64;6])
 ensures r[0] as int==if fd>=0{fd as int}else{fd as int+u64::MAX as int+1},
 r[1] as int==if b>=0{b as int}else{b as int+u64::MAX as int+1},r[2]==n,r[3]==0,r[4]==0,r[5]==0
{[fd_word(fd),off_word(b),n,0,0,0]}
fn sync_args(fd:i32,b:i64,n:i64,f:u32)->(r:[u64;6])
 ensures r[0] as int==if fd>=0{fd as int}else{fd as int+u64::MAX as int+1},
 r[1] as int==if b>=0{b as int}else{b as int+u64::MAX as int+1},
 r[2] as int==if n>=0{n as int}else{n as int+u64::MAX as int+1},r[3]==f as u64,r[4]==0,r[5]==0
{[fd_word(fd),off_word(b),off_word(n),f as u64,0,0]}
fn splice_args(i:i32,ip:u64,o:i32,op:u64,n:u64,f:u32)->(r:[u64;6])
 ensures r[0] as int==if i>=0{i as int}else{i as int+u64::MAX as int+1},
 r[1]==ip,r[2] as int==if o>=0{o as int}else{o as int+u64::MAX as int+1},
 r[3]==op,r[4]==n,r[5]==f as u64
{[fd_word(i),ip,fd_word(o),op,n,f as u64]}
fn tee_args(i:i32,o:i32,n:u64,f:u32)->(r:[u64;6])
 ensures r[0] as int==if i>=0{i as int}else{i as int+u64::MAX as int+1},
 r[1] as int==if o>=0{o as int}else{o as int+u64::MAX as int+1},
 r[2]==n,r[3]==f as u64,r[4]==0,r[5]==0
{[fd_word(i),fd_word(o),n,f as u64,0,0]}
fn vmsplice_args(fd:i32,iov:u64,n:u64,f:u32)->(r:[u64;6])
 ensures r[0] as int==if fd>=0{fd as int}else{fd as int+u64::MAX as int+1},
 r[1]==iov,r[2]==n,r[3]==f as u64,r[4]==0,r[5]==0
{[fd_word(fd),iov,n,f as u64,0,0]}
fn native_error(w:u64)->(e:i32)
 ensures e==if u64::MAX as int-4094<=w as int{(u64::MAX as int-w as int+1) as i32}else{0i32}
{if w>=u64::MAX-4094{(u64::MAX-w+1) as i32}else{0}}
fn policy(w:u64,posix:bool)->(r:(i64,i32))
 requires w<=i64::MAX as u64 || w>=u64::MAX-4094
 ensures
 if w<=i64::MAX as u64{r==(w as i64,0i32)}
 else if posix{r.0 as int==u64::MAX as int-w as int+1 && r.1==0}
 else{r.0==-1 && r.1 as int==u64::MAX as int-w as int+1}
{
 let e=native_error(w);
 if e==0{(w as i64,0)}else if posix{(e as i64,0)}else{(-1,e)}
}
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn native_call(mut r: u64, p0: u64, p1: u64, p2: u64, p3: u64, p4: u64, p5: u64) -> u64 {
    unsafe {
        asm!("syscall",inlateout("rax")r,in("rdi")p0,in("rsi")p1,in("rdx")p2,in("r10")p3,
 in("r8")p4,in("r9")p5,lateout("rcx")_,lateout("r11")_,options(nostack));
    }
    r
}

#[inline]
fn call(op: Op, a: [u64; 6], posix: bool) -> i64 {
    let [p0, p1, p2, p3, p4, p5] = a;
    let mut r = number(op);
    unsafe {
        #[cfg(target_arch = "x86_64")]
        {
            r = native_call(r, p0, p1, p2, p3, p4, p5);
        }
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(r),
                crate::arch::Word::word(p0),
                crate::arch::Word::word(p1),
                crate::arch::Word::word(p2),
                crate::arch::Word::word(p3),
                crate::arch::Word::word(p4),
                crate::arch::Word::word(p5),
            ) as _;
        }
    }
    let (v, e) = policy(r, posix);
    if e != 0 {
        unsafe {
            __errno_location().write(e);
        }
    }
    v
}
/// # Safety
/// Optional offsets are valid read/write native off_t objects. The kernel
/// performs the transfer; the module does not read either pointer itself.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn copy_file_range(
    i: i32,
    ip: *mut i64,
    o: i32,
    op: *mut i64,
    n: usize,
    flags: u32,
) -> isize {
    call(
        Op::Copy,
        copy_args(
            i,
            ip as usize as u64,
            o,
            op as usize as u64,
            n as u64,
            flags,
        ),
        false,
    ) as isize
}
/// # Safety
/// Any non-null offset points to a read/write native off_t object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sendfile(o: i32, i: i32, pos: *mut i64, n: usize) -> isize {
    call(
        Op::Send,
        send_args(o, i, pos as usize as u64, n as u64),
        false,
    ) as isize
}
#[unsafe(no_mangle)]
pub extern "C" fn posix_fadvise(fd: i32, b: i64, n: i64, advice: i32) -> i32 {
    call(Op::Advice, adv_args(fd, b, n, advice), true) as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn posix_fallocate(fd: i32, b: i64, n: i64) -> i32 {
    call(Op::Alloc, alloc_args(fd, 0, b, n), true) as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn fallocate(fd: i32, mode: i32, b: i64, n: i64) -> i32 {
    call(Op::Alloc, alloc_args(fd, mode, b, n), false) as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn readahead(fd: i32, pos: i64, n: usize) -> isize {
    call(Op::Read, read_args(fd, pos, n as u64), false) as isize
}
#[unsafe(no_mangle)]
pub extern "C" fn sync_file_range(fd: i32, pos: i64, len: i64, flags: u32) -> i32 {
    call(Op::Sync, sync_args(fd, pos, len, flags), false) as i32
}

#[repr(C)]
pub struct IoVec {
    base: *mut core::ffi::c_void,
    len: usize,
}

/// # Safety
/// Optional offsets must be readable/writable native off_t objects. Caller
/// owns the descriptor effects and any backing byte ranges the kernel uses.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn splice(
    i: i32,
    ip: *mut i64,
    o: i32,
    op: *mut i64,
    n: usize,
    flags: u32,
) -> isize {
    call(
        Op::Splice,
        splice_args(i, ip as u64, o, op as u64, n as u64, flags),
        false,
    ) as isize
}

#[unsafe(no_mangle)]
pub extern "C" fn tee(i: i32, o: i32, n: usize, flags: u32) -> isize {
    call(Op::Tee, tee_args(i, o, n as u64, flags), false) as isize
}

/// # Safety
/// iov is a readable array of n native iovec values. The pointed ranges are
/// readable/writable as required by the direction. In the memory-to-pipe
/// direction the caller must retain stable backing bytes while any kernel
/// references remain, including copies to other pipes; SPLICE_F_GIFT also
/// requires compliant alignment and never modifying donated pages again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vmsplice(fd: i32, iov: *const IoVec, n: usize, flags: u32) -> isize {
    call(
        Op::Vmsplice,
        vmsplice_args(fd, iov as u64, n as u64, flags),
        false,
    ) as isize
}

#[cfg(kani)]
#[path = "../../../verification/bounded/filexfer.rs"]
mod bounded;
