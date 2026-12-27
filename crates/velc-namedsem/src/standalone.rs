#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::{CStr, c_char, c_void},
    ptr,
    sync::atomic::{AtomicU64, Ordering},
};
use vstd::prelude::*;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
use caller::{at, at_mut, tail};
#[cfg(target_arch = "x86_64")]
global_asm!(
    ".text
.globl sem_open
.type sem_open,@function
sem_open:
jmp __velc_sem_open
.size sem_open,.-sem_open
.hidden __velc_sem_open"
);
#[cfg(target_arch = "aarch64")]
global_asm!(
    ".text
.globl sem_open
.type sem_open,%function
sem_open:
b __velc_sem_open
.size sem_open,.-sem_open
.hidden __velc_sem_open"
);
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
const C: i32 = 64;
const X: i32 = 128;
#[cfg(target_arch = "x86_64")]
const OPEN: usize = 2 | 2048 | 131072 | 524288;
#[cfg(target_arch = "aarch64")]
const OPEN: usize = 2 | 2048 | 32768 | 524288;
const N: usize = 256;
const SIZE: usize = 32;
verus! {
#[cfg(target_arch = "x86_64")]
const NOFOLLOW: i32 = 131072;
#[cfg(target_arch = "aarch64")]
const NOFOLLOW: i32 = 32768;
fn error(v:usize)->(e:i32)
 ensures e==if usize::MAX as int-4094<=v as int { (usize::MAX as int-v as int+1) as i32 }else{0}
{ if v>=usize::MAX-4094 {(usize::MAX-v+1) as i32}else{0} }
fn shm_flags(f:i32)->(r:i32)
 ensures r==f|2048|NOFOLLOW|524288
{f|2048|NOFOLLOW|524288}
fn shm_result(v:usize)->(r:(i32,i32))
 requires v<=i32::MAX as usize || v>=usize::MAX-4094
 ensures if v<=i32::MAX as usize{r==(v as i32,0i32)}else{r.0==-1 && r.1 as int==usize::MAX as int-v as int+1}
{let e=error(v);if e==0{(v as i32,0)}else{(-1,e)}}
fn flags(f:i32)->(r:(bool,bool))
 ensures r.0==(f&64!=0), r.1==(f&64!=0 && f&128!=0)
{(f&64!=0,f&64!=0 && f&128!=0)}
fn mode_for(m:u32)->(r:u32)
 ensures r==m&438, r<=438
{assert((m&438)<=438) by(bit_vector);m&438}
fn initial(v:u32)->(r:Result<[i32;8],i32>)
 ensures v<=0x7fffffff ==> r.is_ok() && r.unwrap()[0] as int==v as int &&
          forall|i:int| 1<=i<8 ==> #[trigger] r.unwrap()[i]==0,
         v>0x7fffffff ==> r==Err(22i32)
{ if v>0x7fffffff {Err(22)}else{Ok([v as i32,0,0,0,0,0,0,0])} }
fn span(bytes:&[u8])->(r:Result<usize,i32>)
 ensures r.is_ok() ==> r.unwrap()<bytes.len() && 1<=bytes.len()-r.unwrap()<=255 &&
          (forall|i:int| 0<=i<r.unwrap() ==> #[trigger] bytes[i]==47) &&
          (forall|i:int| r.unwrap()<=i<bytes.len() ==> #[trigger] bytes[i]!=47),
         r.is_err() ==> r.unwrap_err()==22 || r.unwrap_err()==36
{
 let mut start=0usize;
 while start<bytes.len() && bytes.get(start).copied()==Some(47)
 invariant start<=bytes.len(),forall|i:int| 0<=i<start ==> #[trigger] bytes[i]==47
 decreases bytes.len()-start
 {start+=1;}
 let mut end=start;
 while end<bytes.len()
 invariant start<=end<=bytes.len(),forall|i:int| 0<=i<start ==> #[trigger] bytes[i]==47,
           forall|i:int| start<=i<end ==> #[trigger] bytes[i]!=47
 decreases bytes.len()-end
 {if bytes.get(end).copied()==Some(47){return Err(22);}end+=1;}
 let len=end-start;
 if len==0 || (len==1 && bytes.get(start).copied()==Some(46)) || (len==2 && bytes.get(start).copied()==Some(46) && bytes.get(start+1).copied()==Some(46)) {Err(22)}
 else if len>255 {Err(36)} else {Ok(start)}
}
/// The path of a semaphore: the directory, its name and zeros.
fn shared(name:&[u8])->(p:[u8;265])
 requires 1<=name.len()<=255
 ensures p@.subrange(0,9)==seq![47u8,100,101,118,47,115,104,109,47],
  p@.subrange(9,9+name.len())==name@, forall|i:int| 9+name.len()<=i<265 ==> #[trigger] p@[i]==0
{
 let mut p=[0u8;265];
 p[0]=47;p[1]=100;p[2]=101;p[3]=118;p[4]=47;p[5]=115;p[6]=104;p[7]=109;p[8]=47;
 assert(p@.subrange(0,9)=~=seq![47u8,100,101,118,47,115,104,109,47]);
 let mut k=0;
 while k<name.len()
 invariant k<=name.len()<=255,
  p@.subrange(0,9)==seq![47u8,100,101,118,47,115,104,109,47],
  forall|i:int| 9<=i<9+k ==> #[trigger] p@[i]==name@[i-9], forall|i:int| 9+k<=i<265 ==> #[trigger] p@[i]==0
 decreases name.len()-k
 {
  let ghost was=p@;
  *at_mut(&mut p,9+k)= *at(name,k);
  assert(p@==was.update(9+k,name@[k as int]));
  assert(p@.subrange(0,9)=~=was.subrange(0,9));
  k+=1;
 }
 assert(p@.subrange(9,9+name.len())=~=name@);
 p
}
fn retry_publish(e:i32,exclusive:bool)->(r:bool)
 ensures r==(e==17 && !exclusive)
{e==17 && !exclusive}
fn retry_existing(e:i32,create:bool)->(r:bool)
 ensures r==(e==2 && create)
{e==2 && create}
fn paired(r:u32)->(out:Option<u32>)
 ensures r>=0x7fffffff ==> out.is_none(), r<0x7fffffff ==> out==Some((r+1) as u32)
{if r>=0x7fffffff {None}else{Some(r+1)}}
fn released(r:u32)->(out:Option<u32>)
 ensures r==0 ==> out.is_none(), r>0 ==> out==Some((r-1) as u32)
{if r==0 {None}else{Some(r-1)}}
}
#[inline]
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let mut out = n;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")out,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(out),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                crate::arch::Word::word(e),
                crate::arch::Word::word(f),
            ) as _;
        }
    }
    out
}
fn errno(e: i32) {
    unsafe { __errno_location().write(e) }
}
fn path(name: *const c_char) -> Result<[u8; 265], i32> {
    let s = unsafe { CStr::from_ptr(name) }.to_bytes();
    let i = span(s)?;
    Ok(shared(tail(s, i)))
}
#[derive(Clone, Copy)]
struct Entry {
    dev: u64,
    ino: u64,
    addr: usize,
    n: u32,
}
const FREE: Entry = Entry {
    dev: 0,
    ino: 0,
    addr: 0,
    n: 0,
};
static mut TABLE: [Entry; N] = [FREE; N];
static LOCK: Lock = Lock::new();
static SERIAL: AtomicU64 = AtomicU64::new(0);
fn table() -> *mut Entry {
    (&raw mut TABLE).cast::<Entry>()
}
fn unlink(p: &[u8]) -> usize {
    raw(87, p.as_ptr() as usize, 0, 0, 0, 0, 0)
}
fn close(fd: usize) {
    let _ = raw(3, fd, 0, 0, 0, 0, 0);
}
/// # Safety
/// `p` is the address of an entry, and nobody uses the semaphore any more.
unsafe fn unmap(p: usize) {
    let _ = raw(11, p, SIZE, 0, 0, 0, 0);
}
fn open(p: &[u8], f: usize, m: usize) -> usize {
    raw(2, p.as_ptr() as usize, f, m, 0, 0, 0)
}
fn mapped(fd: usize) -> Result<Entry, i32> {
    // x86_64 Linux stat words 0,1,6 = st_dev, st_ino, st_size.
    let mut st = [0u64; 18];
    let e = error(raw(5, fd, st.as_mut_ptr() as usize, 0, 0, 0, 0));
    if e != 0 {
        return Err(e);
    }
    // Files created outside the interface need not contain a valid semaphore.
    if (st[6] as i64) < SIZE as i64 {
        return Err(22);
    }
    let a = raw(9, 0, SIZE, 3, 1, fd, 0);
    let e = error(a);
    if e != 0 {
        return Err(e);
    }
    Ok(Entry {
        dev: st[0],
        ino: st[1],
        addr: a,
        n: 1,
    })
}
fn temp_name() -> [u8; 58] {
    let mut p = [0u8; 58];
    p[..23].copy_from_slice(b"/dev/shm/.velc-sem-tmp-");
    let pid = raw(39, 0, 0, 0, 0, 0, 0) as u64;
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    for (k, v) in [pid, serial].into_iter().enumerate() {
        for j in 0..16 {
            p[23 + k * 16 + j] = b"0123456789abcdef"[((v >> (60 - 4 * j)) & 15) as usize];
        }
    }
    p
}
fn publish(p: &[u8], m: u32, v: u32, exclusive: bool) -> Result<Entry, i32> {
    if exclusive && error(raw(21, p.as_ptr() as usize, 0, 0, 0, 0, 0)) == 0 {
        return Err(17);
    }
    let data = initial(v)?;
    loop {
        let tmp = temp_name();
        let fd = open(&tmp, OPEN | (C | X) as usize, mode_for(m) as usize);
        let e = error(fd);
        if e == 17 {
            continue;
        }
        if e != 0 {
            return Err(e);
        }
        let mut bytes = 0usize;
        let result = loop {
            let n = raw(1, fd, data.as_ptr() as usize + bytes, SIZE - bytes, 0, 0, 0);
            let e = error(n);
            if e == 4 {
                continue;
            }
            if e != 0 {
                break Err(e);
            }
            if n == 0 {
                break Err(5);
            }
            bytes += n;
            if bytes == SIZE {
                break mapped(fd);
            }
        };
        close(fd);
        let result = match result {
            Err(e) => Err(e),
            Ok(entry) => {
                let e = error(raw(
                    86,
                    tmp.as_ptr() as usize,
                    p.as_ptr() as usize,
                    0,
                    0,
                    0,
                    0,
                ));
                if e != 0 {
                    // SAFETY: nobody knows the new mapping.
                    unsafe { unmap(entry.addr) };
                    Err(e)
                } else {
                    Ok(entry)
                }
            }
        };
        let _ = unlink(&tmp);
        return result;
    }
}
fn obtain(p: &[u8], f: i32, m: u32, v: u32) -> Result<Entry, i32> {
    let (create, exclusive) = flags(f);
    loop {
        if !exclusive {
            let fd = open(p, OPEN, 0);
            let e = error(fd);
            if e == 0 {
                let r = mapped(fd);
                close(fd);
                return r;
            }
            if !retry_existing(e, create) {
                return Err(e);
            }
        }
        match publish(p, m, v, exclusive) {
            Err(e) if retry_publish(e, exclusive) => continue,
            r => return r,
        }
    }
}
fn run(name: *const c_char, f: i32, m: u32, v: u32) -> Result<usize, i32> {
    let p = path(name)?;
    let _guard = LOCK.guard();
    run_locked(&p, f, m, v)
}
fn run_locked(p: &[u8], f: i32, m: u32, v: u32) -> Result<usize, i32> {
    let t = unsafe { &mut *table().cast::<[Entry; N]>() };
    let mut slot = None;
    let mut total = 0u64;
    for (i, e) in t.iter().enumerate() {
        if e.n == 0 && slot.is_none() {
            slot = Some(i);
        }
        total += u64::from(e.n);
    }
    let i = slot.ok_or(24)?;
    if total >= 0x7fffffff {
        return Err(24);
    }
    let entry = obtain(p, f, m, v)?;
    for e in &mut *t {
        if e.n != 0 && e.dev == entry.dev && e.ino == entry.ino {
            // SAFETY: nobody knows the new mapping; the program gets the old one.
            unsafe { unmap(entry.addr) };
            e.n = paired(e.n).ok_or(24)?;
            return Ok(e.addr);
        }
    }
    // The place is one of this table.
    if let Some(free) = t.get_mut(i) {
        *free = entry;
    }
    Ok(entry.addr)
}
/// # Safety
/// Name is a readable nul-terminated C string. Optional mode/value are consumed only under O_CREAT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_sem_open(
    name: *const c_char,
    f: i32,
    m: u32,
    v: u32,
) -> *mut c_void {
    match run(name, f, m, v) {
        Ok(a) => a as *mut c_void,
        Err(e) => {
            errno(e);
            ptr::null_mut()
        }
    }
}
/// # Safety
/// Name is a readable nul-terminated C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sem_unlink(name: *const c_char) -> i32 {
    match path(name).and_then(|p| {
        let e = error(unlink(&p));
        if e == 0 { Ok(()) } else { Err(e) }
    }) {
        Ok(()) => 0,
        Err(e) => {
            errno(e);
            -1
        }
    }
}
/// # Safety
/// A successfully opened named semaphore with a live process-local reference.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sem_close(p: *mut c_void) -> i32 {
    let _guard = LOCK.guard();
    close_locked(p)
}
fn close_locked(p: *mut c_void) -> i32 {
    for e in unsafe { &mut *table().cast::<[Entry; N]>() } {
        if e.addr == p as usize
            && let Some(n) = released(e.n)
        {
            if n == 0 {
                // SAFETY: the last reference is closed.
                unsafe { unmap(e.addr) };
                *e = FREE;
            } else {
                e.n = n;
            }
            return 0;
        }
    }
    errno(22);
    -1
}

// Keep this private state consistent across normal fork, not the async-signal-safe _Fork path.
#[unsafe(no_mangle)]
pub extern "C" fn __velc_namedsem_fork_gate(before: bool) {
    if before {
        LOCK.close();
    } else {
        // SAFETY: fork calls this in pairs.
        unsafe { LOCK.reopen() };
    }
}
core::arch::global_asm!(".hidden __velc_namedsem_fork_gate");

fn shm_finish(r: Result<usize, i32>) -> i32 {
    let (v, e) = match r {
        Ok(k) => shm_result(k),
        Err(e) => (-1, e),
    };
    if e != 0 {
        errno(e);
    }
    v
}
/// # Safety
/// Name points to a readable C string. The caller owns ensuing descriptor
/// and name lifecycle, and authorizes effects of the requested open flags.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shm_open(name: *const c_char, flags: i32, mode: u32) -> i32 {
    shm_finish(path(name).map(|p| open(&p, shm_flags(flags) as isize as usize, mode as usize)))
}
/// # Safety
/// Name points to a readable C string naming the caller's intended object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shm_unlink(name: *const c_char) -> i32 {
    shm_finish(path(name).map(|p| unlink(&p)))
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[path = "../../velc-lock/src/lib.rs"]
mod sleeping;
use sleeping::Lock;
