//! Native musl 1.2.6 wire profile. /dev/log and optional console are used
//! only by the normal production call; tests interpose all transport.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::{c_char, c_int, c_long, c_void},
    mem::MaybeUninit,
    ptr,
    sync::atomic::{AtomicU32, Ordering::*},
};
use vstd::prelude::*;

const CAPACITY: usize = 1024;
const PID: i32 = 1;
const CONS: i32 = 2;
const NDELAY: i32 = 8;
const PERROR: i32 = 32;
#[repr(C)]
struct UnixLog {
    family: u16,
    path: [u8; 10],
}
static ADDRESS: UnixLog = UnixLog {
    family: 1,
    path: *b"/dev/log\0\0",
};
const _: () = assert!(size_of::<UnixLog>() == 12);
#[repr(C)]
struct Tm {
    fields: [i32; 9],
    offset: c_long,
    zone: *const c_char,
}
const _: () = assert!(size_of::<Tm>() == 56);
struct State {
    ident: [u8; 32],
    opt: i32,
    facility: i32,
    mask: i32,
    fd: i32,
}
static mut STATE: State = State {
    ident: [0; 32],
    opt: 0,
    facility: 8,
    mask: 255,
    fd: -1,
};
static LOCK: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn __velc_cancel_mode_metadata(request: i32, old: *mut i32) -> i32;
    fn socket(domain: i32, ty: i32, protocol: i32) -> i32;
    fn connect(fd: i32, address: *const UnixLog, len: u32) -> i32;
    fn send(fd: i32, data: *const u8, amount: usize, flags: i32) -> isize;
    fn close(fd: i32) -> i32;
    fn open(name: *const c_char, flags: i32, ...) -> i32;
    fn time(out: *mut c_long) -> c_long;
    fn gmtime_r(t: *const c_long, out: *mut Tm) -> *mut Tm;
    fn __asctime_r(t: *const Tm, out: *mut c_char) -> *mut c_char;
    fn getpid() -> i32;
    fn strnlen(name: *const c_char, limit: usize) -> usize;
    fn snprintf(out: *mut c_char, len: usize, format: *const c_char, ...) -> i32;
    fn vsnprintf(out: *mut c_char, len: usize, format: *const c_char, args: *const c_void) -> i32;
    fn dprintf(fd: i32, format: *const c_char, ...) -> i32;
}
global_asm!(
    ".hidden __velc_vsyslog",
    ".weak vsyslog",
    ".set vsyslog,__velc_vsyslog",
    ".hidden __velc_syslog_fork_gate",
);

verus! {
fn accept(priority:i32,mask:i32)->(r:bool)
    ensures r == (priority>=0 && priority<=1023 && (mask & (1i32 << ((priority & 7) as u32))) != 0)
{
    assert((priority & 7i32) <= 7i32) by(bit_vector);
    assert((priority & 7i32) >= 0i32) by(bit_vector);
    (0..=1023).contains(&priority) && mask & (1i32<<((priority & 7) as u32))!=0
}
fn priority_word(priority:i32,facility:i32)->(r:i32)
    ensures r==if priority&0x3f8==0 {priority|facility}else{priority}
{ if priority&0x3f8==0 {priority|facility}else{priority} }
fn next_mask(mask:i32, request:i32)->(r:i32)
    ensures r==if request==0 {mask}else{request}
{ if request==0{mask}else{request} }
fn header_window(l:i32,h:i32)->(r:Option<(usize,usize)>)
    ensures match r {
        Some(t)=>0<l<1024 && 0<=h<=l && t.0 as int==l && t.1 as int==h,
        None=>l<=0 || l>=1024 || h<0 || h>l,
    }
{ if l<=0||l>=1024||h<0||h>l {None}else{Some((l as usize,h as usize))} }
fn body_end(header:usize, body:i32)->(r:Option<usize>)
    requires 0<header<1024,
    ensures match r {
        Some(n)=>body>=0 && header<=n<1024 &&
            n as int==if (header as int+body as int)<1024 {header as int+body as int}else{1023},
        None=>body<0,
    }
{
    if body<0 {None}
    else if body as usize>=1024-header {Some(1023)}
    else {Some(header+body as usize)}
}
fn lost_connection(e:i32)->(r:bool)
    ensures r==(e==111||e==104||e==107||e==32)
{matches!(e,111|104|107|32)}
fn stderr_window(prefix:usize,end:usize,append:bool)->(r:(usize,usize))
    requires 0<end<1024, prefix<=end,
    ensures r.0 as int==end as int+if append{1int}else{0int}, r.0<=1024,
            r.1 as int==r.0 as int-prefix as int, r.1<=1024,
{
    let n=end+if append{1}else{0}; (n,n-prefix)
}
}

fn futex(op: usize, e: u32) {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")202usize=>_,in("rdi")LOCK.as_ptr(),
             in("rsi")op,in("rdx")e,in("r10")0usize,in("r8")0usize,in("r9")0usize,
             lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            let _ = crate::arch::syscall(
                crate::arch::Word::word(202usize),
                crate::arch::Word::word(LOCK.as_ptr()),
                crate::arch::Word::word(op),
                crate::arch::Word::word(e),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(0usize),
            );
        }
    }
}
fn lock() {
    if LOCK.compare_exchange(0, 1, Acquire, Relaxed).is_ok() {
        return;
    }
    while LOCK.swap(2, Acquire) != 0 {
        futex(128, 2);
    }
}
fn unlock() {
    if LOCK.swap(0, Release) == 2 {
        futex(129, 1);
    }
}

// Normal fork only, before the allocator locks (the formatter can allocate);
// after fork, unlock in both address spaces. No user code under this gate.
#[unsafe(no_mangle)]
extern "C" fn __velc_syslog_fork_gate(before: bool) {
    if before { lock() } else { unlock() }
}

fn locked<T>(f: impl FnOnce(&mut State) -> T) -> T {
    lock();
    let state = &raw mut STATE;
    let result = f(unsafe { &mut *state });
    unlock();
    result
}
fn uncancelled(f: impl FnOnce(&mut State)) {
    let mut old = 0;
    if unsafe { __velc_cancel_mode_metadata(1, &raw mut old) } != 0 {
        return;
    }
    locked(f);
    unsafe {
        __velc_cancel_mode_metadata(old, ptr::null_mut());
    }
}
fn connected(fd: i32) -> bool {
    unsafe { connect(fd, &raw const ADDRESS, size_of::<UnixLog>() as u32) == 0 }
}
fn open_socket(state: &mut State) {
    state.fd = unsafe { socket(1, 2 | 0x80000, 0) };
    if state.fd >= 0 {
        connected(state.fd);
    }
}
#[unsafe(no_mangle)]
extern "C" fn setlogmask(mask: i32) -> i32 {
    locked(|s| {
        let old = s.mask;
        s.mask = next_mask(old, mask);
        old
    })
}
#[unsafe(no_mangle)]
extern "C" fn closelog() {
    uncancelled(|s| {
        unsafe {
            close(s.fd);
        }
        s.fd = -1;
    });
}
/// # Safety
/// An optional ident is readable through its NUL or the first 31 bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn openlog(ident: *const c_char, opt: i32, facility: i32) {
    uncancelled(|s| {
        let n = if ident.is_null() {
            0
        } else {
            unsafe { strnlen(ident, 31) }
        };
        let Some(dest) = s.ident.get_mut(..=n) else {
            return;
        };
        if n != 0 {
            unsafe { ptr::copy_nonoverlapping(ident.cast(), dest.as_mut_ptr(), n) }
        }
        if let Some(last) = dest.last_mut() {
            *last = 0;
        }
        s.opt = opt;
        s.facility = facility;
        if opt & NDELAY != 0 && s.fd < 0 {
            open_socket(s);
        }
    });
}

fn render(s: &mut State, priority: i32, format: *const c_char, args: *const c_void) {
    if !accept(priority, s.mask) {
        return;
    }
    let errno = unsafe { __errno_location() };
    let saved = unsafe { errno.read() };
    if s.fd < 0 {
        open_socket(s);
    }
    let priority = priority_word(priority, s.facility);
    let now = unsafe { time(ptr::null_mut()) };
    let mut broken = MaybeUninit::<Tm>::uninit();
    let mut text = [0u8; 26];
    // SAFETY: both functions write to live local storage of their size.
    let result = unsafe { gmtime_r(&raw const now, broken.as_mut_ptr()) };
    if result.is_null() || unsafe { __asctime_r(result, text.as_mut_ptr().cast()) }.is_null() {
        return;
    }
    // "Thu Jan  1 00:00:00 1970": the month, day and time in the names of C,
    // whatever the locale is.
    let [_, _, _, _, stamp @ ..] = &mut text;
    stamp[15] = 0;
    let pid = if s.opt & PID != 0 {
        unsafe { getpid() }
    } else {
        0
    };
    let mut buf = [0u8; CAPACITY];
    let mut hlen = 0;
    let l = unsafe {
        snprintf(
            buf.as_mut_ptr().cast(),
            buf.len(),
            c"<%d>%s %n%s%s%.0d%s: ".as_ptr(),
            priority,
            stamp.as_ptr(),
            &raw mut hlen,
            s.ident.as_ptr(),
            if pid == 0 {
                c"".as_ptr()
            } else {
                c"[".as_ptr()
            },
            pid,
            if pid == 0 {
                c"".as_ptr()
            } else {
                c"]".as_ptr()
            },
        )
    };
    let Some((header, prefix)) = header_window(l, hlen) else {
        return;
    };
    let Some(body) = buf.get_mut(header..) else {
        return;
    };
    unsafe {
        errno.write(saved);
    }
    let l2 = unsafe { vsnprintf(body.as_mut_ptr().cast(), body.len(), format, args) };
    let Some(end) = body_end(header, l2) else {
        return;
    };
    let Some(previous) = buf.get(end - 1) else {
        return;
    };
    let append = *previous != b'\n';
    if append {
        let Some(slot) = buf.get_mut(end) else {
            return;
        };
        *slot = b'\n';
    }
    let (total, len) = stderr_window(prefix, end, append);
    let Some(payload) = buf.get(..total) else {
        return;
    };
    let send_message = || unsafe { send(s.fd, payload.as_ptr(), payload.len(), 0) >= 0 };
    let Some(message) = payload.get(prefix..) else {
        return;
    };
    let fallback = || unsafe { dprintf(2, c"%.*s".as_ptr(), len as c_int, message.as_ptr()) };
    if !send_message()
        && (!lost_connection(unsafe { errno.read() }) || !connected(s.fd) || !send_message())
        && s.opt & CONS != 0
    {
        let fd = unsafe { open(c"/dev/console".as_ptr(), 1 | 0x100 | 0x80000) };
        if fd >= 0 {
            unsafe {
                dprintf(fd, c"%.*s".as_ptr(), len as c_int, message.as_ptr());
                close(fd);
            }
        }
    }
    if s.opt & PERROR != 0 {
        fallback();
    }
}

/// # Safety
/// The format and its transitive arguments satisfy the SysV printf ABI.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_vsyslog(priority: i32, format: *const c_char, args: *const c_void) {
    uncancelled(|s| render(s, priority, format, args));
}
