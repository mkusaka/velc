use super::buffer_math::{
    append_amount, buffer_append, default_extent, default_read_split, external_capacity,
    failed_tail, next_cached, retain_pending, wide_buffer_plan, write_batch, write_batch_progress,
};
use super::io_verified::{
    EVENT_WRITE_ZERO, accepts_fd, cleanup_plan, close_plan, close_route, transfer, update_status,
};
use super::lines_math::{
    clear_projection, counter_position, delimiter_span, flush_status, line_room, line_window,
    popped, project, pushed,
};
use super::output_bounds::{O_APPEND, RD, WR, cstr_len, io_count, mode_scan, read_line};
use super::readbuf_math::{pull, read_bypass, unread_total};
use super::seek_math::{ignore_reopen_input_error, reopen_status, restore_position, save_position};
use super::seek_math::{logical_position, move_descriptor, seek_origin, tell_origin};
use super::stream_lock::{Guard, Lock};
#[path = "cookie.rs"]
mod cookie;
#[path = "err.rs"]
mod err;
#[path = "memstream.rs"]
mod memstream;
#[path = "stdio_ext.rs"]
mod stdio_ext;
pub(crate) use memstream::with_scan_source;
#[path = "perror.rs"]
mod perror;
#[path = "popen.rs"]
mod popen;
#[path = "wide_streams.rs"]
pub(super) mod wide_streams;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::cell::UnsafeCell;
use core::ffi::{c_int, c_void};
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering};
use vstd::prelude::Ghost;

const EINVAL: i32 = 22;
const ENOMEM: i32 = 12;
const EBADF: i32 = 9;
const EOVERFLOW: i32 = 75;
const EIO: i32 = 5;

unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(path: *const core::ffi::c_char, flags: i32, ...) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: i32) -> i32;
    fn lseek(fd: i32, offset: i64, whence: i32) -> i64;
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: i32, buf: *mut c_void, len: usize) -> isize;
    pub(super) fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    pub(super) fn free(p: *mut c_void);
    pub(super) fn __errno_location() -> *mut i32;
}

pub(super) fn errno(e: i32) {
    unsafe { *__errno_location() = e }
}
pub(super) fn fail<T>(e: i32, val: T) -> T {
    errno(e);
    val
}

#[repr(C)]
pub(super) struct File {
    fd: AtomicI32,
    orientation: core::sync::atomic::AtomicI8,
    memory: AtomicPtr<memstream::Memory>,
    pipe_pid: AtomicI32,
    lock: Lock,
    access: core::sync::atomic::AtomicU8,
    owned: bool,
    error: AtomicBool,
    eof: AtomicBool,
    started: AtomicBool,
    buffer: UnsafeCell<Buffer>,
    next: AtomicPtr<File>,
    pushback: UnsafeCell<([u8; 8], usize)>,
    line_storage: UnsafeCell<(*mut u8, usize)>,
}
// Ordinary access holds the reentrant FILE lock. The caller must serialize
// unlocked operations and all lifetime changes, and avoid signal reentry.
unsafe impl Sync for File {}
struct Buffer {
    base: *mut u8,
    data: *mut u8,
    cap: usize,
    used: usize,
    read_at: usize,
    read_end: usize,
    direction: u8,
    line: bool,
    stdout_probe: bool,
    default_read: bool,
    owned: bool,
}
impl Buffer {
    const fn default_buffer(data: *mut u8, line: bool, stdout_probe: bool) -> Self {
        Self {
            base: data,
            data: data.wrapping_add(UNGET),
            cap: DEFAULT_BUFSIZ,
            line,
            stdout_probe,
            default_read: true,
            ..Self::empty()
        }
    }
    const fn empty() -> Self {
        Self {
            base: ptr::null_mut(),
            data: ptr::null_mut(),
            cap: 0,
            used: 0,
            read_at: 0,
            read_end: 0,
            direction: 0,
            line: false,
            stdout_probe: false,
            default_read: false,
            owned: false,
        }
    }
}
static REGISTRY: Lock = Lock::new();
static HEAD: AtomicPtr<File> = AtomicPtr::new(ptr::null_mut());
const DEFAULT_BUFSIZ: usize = 1024;
const UNGET: usize = 8;
struct DefaultBytes(UnsafeCell<[u8; DEFAULT_BUFSIZ + UNGET]>);
// Native read/write happens only under the associated static FILE lock.
unsafe impl Sync for DefaultBytes {}
#[unsafe(export_name = "__velc_stdin_buffer")]
static STDIN_BYTES: DefaultBytes = DefaultBytes(UnsafeCell::new([0; DEFAULT_BUFSIZ + UNGET]));
#[unsafe(export_name = "__velc_stdout_buffer")]
static STDOUT_BYTES: DefaultBytes = DefaultBytes(UnsafeCell::new([0; DEFAULT_BUFSIZ + UNGET]));

// Called directly by the normal exit path, after user/fini callbacks.
// No waiting callback is registered and quick_exit/_Exit never flush here.
core::arch::global_asm!(".hidden __velc_stdio_exit, __velc_stdin_buffer, __velc_stdout_buffer");
#[unsafe(no_mangle)]
extern "C" fn __velc_stdio_exit() {
    let _registry = REGISTRY.hold();
    let finish = |f: &File| {
        let _guard = f.lock.hold();
        let _ = drain_output_boundary(f);
        let _ = rewind_input(f);
    };
    let mut q = HEAD.load(Ordering::Relaxed);
    while !q.is_null() {
        let f = unsafe { &*q };
        finish(f);
        q = f.next.load(Ordering::Relaxed);
    }
    finish(&INPUT);
    finish(&OUTPUT);
    finish(&ERROR);
}
/// Close the stream registry for fork (-1), then open it in the parent (0) or
/// child (1). A stream locked by another thread stays locked in the child, as
/// its contents may be half written.
#[unsafe(no_mangle)]
extern "C" fn __velc_stdio_fork_gate(phase: i32) {
    if phase < 0 {
        REGISTRY.manual();
    } else if phase == 0 {
        REGISTRY.release();
    } else {
        REGISTRY.reset();
        // system() holds its lock until the command ends, so fork cannot wait
        // for it.
        popen::SYSTEM.reset();
    }
}
core::arch::global_asm!(".hidden __velc_stdio_fork_gate");
fn link(p: *mut File) {
    let _guard = REGISTRY.hold();
    unsafe {
        (*p).next
            .store(HEAD.load(Ordering::Relaxed), Ordering::Relaxed)
    };
    HEAD.store(p, Ordering::Relaxed);
}
fn unlink(p: *mut File) {
    let _guard = REGISTRY.hold();
    let mut at = &HEAD;
    loop {
        let q = at.load(Ordering::Relaxed);
        if q.is_null() {
            return;
        }
        let next = unsafe { &(*q).next };
        if p == q {
            at.store(next.load(Ordering::Relaxed), Ordering::Relaxed);
            return;
        }
        at = next;
    }
}
fn drain(f: &File, b: &mut Buffer) -> bool {
    if b.used == 0 {
        return true;
    }
    if !f.has_memory() {
        output_batch(f, b, ptr::null(), 0);
        return b.used == 0;
    }
    let sent = execute(f, b.data, b.used, true);
    compact_pending(b, sent, f.fixed_memory());
    b.used == 0
}
fn compact_pending(b: &mut Buffer, sent: usize, discard: bool) {
    let (left, from) = retain_pending(b.used, sent, discard);
    if let Some(from) = from {
        // Existing Buffer/transport invariants: b.used lies in the live
        // initialized allocation, and the transport cannot credit more than
        // b.used. The verified plan selects exactly the unshipped suffix.
        unsafe { ptr::copy(b.data.add(from), b.data, left) };
    }
    b.used = left;
}
fn drain_output(f: &File) -> bool {
    unsafe { drain(f, &mut *f.buffer.get()) }
}
// Explicit flush/close and normal exit are cookie write boundaries. Raw
// drains (seeks and buffering) must not call the terminal callback.
fn drain_output_boundary(f: &File) -> bool {
    let pending = unsafe { (*f.buffer.get()).used };
    let drained = drain_output(f);
    if cookie::exit_write_tail(pending, drained)
        && let Some(callbacks) = file_cookie(f)
        && !callbacks.terminal_write_tail()
    {
        f.error.store(true, Ordering::Relaxed);
        return false;
    }
    drained
}
fn file_cookie(f: &File) -> Option<cookie::Cookie> {
    unsafe { f.memory.load(Ordering::Relaxed).as_ref() }.and_then(|m| m.cookie)
}
fn seek_backend(f: &File, off: i64, whence: i32) -> i64 {
    if let Some(c) = file_cookie(f) {
        return c.seek(off, whence);
    }
    let memory = f.memory.load(Ordering::Relaxed);
    if let Some(m) = unsafe { memory.as_mut() } {
        m.seek(off, whence)
    } else {
        unsafe { lseek(f.descriptor(), off, whence) }
    }
}
fn rewind_input(f: &File) -> bool {
    let b = unsafe { &mut *f.buffer.get() };
    let push = unsafe { &mut (*f.pushback.get()).1 };
    let Some(total) = unread_total((b.read_end - b.read_at) as u64, *push as u64) else {
        return fail(EOVERFLOW, false);
    };
    if total != 0 && seek_backend(f, -total, 1) < 0 {
        return false;
    }
    *push = 0;
    b.read_at = 0;
    b.read_end = 0;
    true
}
fn flush(f: &File) -> bool {
    if !drain_output_boundary(f) {
        return false;
    }
    if rewind_input(f) {
        unsafe { (*f.buffer.get()).direction = 0 };
        return true;
    }
    if file_cookie(f).is_some() {
        let b = unsafe { &mut *f.buffer.get() };
        b.read_at = 0;
        b.read_end = 0;
        b.direction = 0;
        unsafe {
            (*f.pushback.get()).1 = 0;
        }
        return true;
    }
    false
}

impl File {
    pub(super) const fn new(fd: i32, access: u8, owned: bool) -> Self {
        Self::with_buffer(fd, access, owned, Buffer::empty())
    }
    const fn with_buffer(fd: i32, access: u8, owned: bool, buffer: Buffer) -> Self {
        Self {
            fd: AtomicI32::new(fd),
            orientation: core::sync::atomic::AtomicI8::new(0),
            memory: AtomicPtr::new(ptr::null_mut()),
            pipe_pid: AtomicI32::new(0),
            lock: Lock::new(),
            access: core::sync::atomic::AtomicU8::new(access),
            owned,
            error: AtomicBool::new(false),
            eof: AtomicBool::new(false),
            started: AtomicBool::new(false),
            buffer: UnsafeCell::new(buffer),
            next: AtomicPtr::new(ptr::null_mut()),
            pushback: UnsafeCell::new(([0; 8], 0)),
            line_storage: UnsafeCell::new((ptr::null_mut(), 0)),
        }
    }
    fn fixed_memory(&self) -> bool {
        let p = self.memory.load(Ordering::Relaxed);
        unsafe { p.as_ref() }.is_some_and(memstream::Memory::fixed)
    }
    fn has_memory(&self) -> bool {
        !self.memory.load(Ordering::Relaxed).is_null()
    }
    fn descriptor(&self) -> i32 {
        self.fd.load(Ordering::Relaxed)
    }
    fn byte_orientation(&self) -> bool {
        self.orient(-1) < 0
    }
    fn accepts(&self, needed: u8) -> bool {
        if !self.byte_orientation() {
            return fail(EINVAL, false);
        }
        self.accepts_access(needed)
    }
    fn accepts_access(&self, needed: u8) -> bool {
        if accepts_fd(
            if self.has_memory() {
                0
            } else {
                self.descriptor()
            },
            self.access.load(Ordering::Relaxed),
            needed,
        ) {
            return true;
        }
        self.error.store(true, Ordering::Relaxed);
        errno(EBADF);
        false
    }
}

#[unsafe(export_name = "__velc_stdin_data")]
static INPUT: File = File::with_buffer(
    0,
    RD,
    false,
    Buffer::default_buffer(STDIN_BYTES.0.get().cast(), false, false),
);
#[unsafe(export_name = "__velc_stdout_data")]
pub(super) static OUTPUT: File = File::with_buffer(
    1,
    WR,
    false,
    Buffer::default_buffer(STDOUT_BYTES.0.get().cast(), true, true),
);
#[unsafe(export_name = "__velc_stderr_data")]
static ERROR: File = File::new(2, WR, false);
#[unsafe(no_mangle)]
static stdin: &File = &INPUT;
#[unsafe(no_mangle)]
static stdout: &File = &OUTPUT;
#[unsafe(no_mangle)]
static stderr: &File = &ERROR;

// Safety: p is either NULL or a live velc FILE (including standard handles).
unsafe fn file<'a>(p: *const c_void) -> Option<&'a File> {
    unsafe { p.cast::<File>().as_ref() }
}
pub(super) unsafe fn writable<'a>(p: *const c_void) -> Option<&'a File> {
    let f = unsafe { file(p) }.or_else(|| fail(EBADF, None))?;
    f.accepts(WR).then_some(f)
}

// An interrupted call is an error of the stream, as in the reference.
pub(super) unsafe fn sys_transfer(fd: i32, p: *mut u8, n: usize, writing: bool) -> isize {
    if writing {
        // The reference writes every stream through writev.
        let one = InputVector { data: p, len: n };
        unsafe { writev(fd, &raw const one, 1) }
    } else {
        unsafe { read(fd, p.cast(), n) }
    }
}
fn transfer_backend(f: &File, p: *mut u8, n: usize, writing: bool) -> isize {
    if let Some(c) = file_cookie(f) {
        return c.transfer(p, n, writing);
    }
    if let Some(m) = unsafe { f.memory.load(Ordering::Relaxed).as_mut() } {
        m.transfer(p, n, writing, f.access.load(Ordering::Relaxed))
    } else {
        unsafe { sys_transfer(f.descriptor(), p, n, writing) }
    }
}
fn execute(f: &File, p: *mut u8, n: usize, writing: bool) -> usize {
    if f.has_memory() {
        if n == 0 || !writing && f.eof.load(Ordering::Relaxed) {
            return 0;
        }
        let r = transfer_backend(f, p, n, writing);
        let cookie = file_cookie(f).is_some();
        if r < 0 || writing && !cookie && (r as usize) < n && !f.fixed_memory() {
            f.error.store(true, Ordering::Relaxed);
        } else if !writing && (r == 0 || !cookie && (r as usize) < n) {
            f.eof.store(true, Ordering::Relaxed);
        }
        return r.max(0) as usize;
    }
    // Whether the descriptor is usable is the kernel's answer.
    let fd = f.descriptor();
    let eof = f.eof.load(Ordering::Relaxed);
    let r = unsafe { transfer(fd, p, n, writing, eof) };
    if r.event == EVENT_WRITE_ZERO {
        errno(EIO)
    }
    let (new_eof, new_error) = update_status(eof, f.error.load(Ordering::Relaxed), r.event);
    f.eof.store(new_eof, Ordering::Relaxed);
    f.error.store(new_error, Ordering::Relaxed);
    r.done
}
pub(super) fn output(f: &File, p: *const u8, n: usize) -> usize {
    if f.orientation.load(Ordering::Relaxed) > 0 && (n == 0 || !wide_streams::wide_access(f, WR)) {
        return 0;
    }
    f.started.store(true, Ordering::Relaxed);
    if !rewind_input(f) {
        f.error.store(true, Ordering::Relaxed);
        return 0;
    }
    let b = unsafe { &mut *f.buffer.get() };
    b.direction = WR;
    if n == 0 {
        return 0;
    }
    if b.cap == 0 {
        return execute(f, p.cast_mut(), n, true);
    }
    let room = append_amount(b.used, b.cap, n);
    if room < n {
        // Use the ordered two-vector transaction only on a native
        // descriptor, not for stream backends with their own callbacks.
        if !f.has_memory() && write_batch(b.used, n) {
            return output_batch(f, b, p, n);
        }
        if !drain(f, b) {
            return 0;
        }
        resolve_stdout(f, b);
        return execute(f, p.cast_mut(), n, true);
    }
    if b.line {
        let mut through = n;
        while through != 0 && unsafe { p.add(through - 1).read() } != b'\n' {
            through -= 1;
        }
        if through != 0 {
            let old = b.used;
            if !f.has_memory() {
                // The buffer and the new lines leave in one transaction.
                let sent = if old == 0 {
                    resolve_stdout(f, b);
                    execute(f, p.cast_mut(), through, true)
                } else {
                    output_batch(f, b, p, through)
                };
                if sent != through {
                    return sent;
                }
                unsafe { ptr::copy(p.add(through), b.data, n - through) };
                b.used = n - through;
                return n;
            }
            let Some(end) = buffer_append(old, b.cap, through) else {
                return fail(EOVERFLOW, 0);
            };
            unsafe {
                ptr::copy(p, b.data.add(old), through);
            }
            b.used = end;
            if !drain(f, b) {
                let (old_left, new_sent) = failed_tail(old, through, b.used);
                b.used = old_left;
                return new_sent;
            }
            let tail = n - through;
            unsafe {
                ptr::copy(p.add(through), b.data, tail);
            }
            b.used = tail;
            return n;
        }
    }
    let Some(end) = buffer_append(b.used, b.cap, n) else {
        return fail(EOVERFLOW, 0);
    };
    unsafe {
        ptr::copy(p, b.data.add(b.used), n);
    }
    b.used = end;
    n
}

#[repr(C)]
struct InputVector {
    data: *mut u8,
    len: usize,
}
unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_readv_plain")]
    fn readv(fd: i32, vec: *const InputVector, n: i32) -> isize;
    #[cfg_attr(not(test), link_name = "__velc_writev_plain")]
    fn writev(fd: i32, vec: *const InputVector, n: i32) -> isize;
}
/// Formatted output to a stream without a buffer uses a temporary one, so one
/// call is one write as long as the text is short. Returns the result of `run`
/// and whether all output succeeded.
pub(super) fn formatted<T>(f: &File, run: impl FnOnce() -> T) -> (T, bool) {
    let b = f.buffer.get();
    if unsafe { (*b).cap } != 0 {
        return (run(), true);
    }
    let mut own = core::mem::MaybeUninit::<[u8; 80]>::uninit();
    let earlier = f.error.swap(false, Ordering::Relaxed);
    // SAFETY: the caller holds the stream lock. The temporary buffer outlives
    // its use, and only initialized bytes below `used` are read.
    unsafe {
        let saved = (*b).data;
        (*b).data = own.as_mut_ptr().cast();
        (*b).cap = 80;
        (*b).used = 0;
        let r = run();
        // A failed write drops the rest, but the final write still happens.
        if f.error.load(Ordering::Relaxed) {
            (*b).used = 0;
        }
        let ended = finish_format(f, &mut *b);
        (*b).data = saved;
        (*b).cap = 0;
        (*b).used = 0;
        let good = ended && !f.error.load(Ordering::Relaxed);
        if earlier {
            f.error.store(true, Ordering::Relaxed);
        }
        (r, good)
    }
}
/// The write that ends formatted output is issued even for an empty text, and
/// so detects a descriptor that cannot be written.
fn finish_format(f: &File, b: &mut Buffer) -> bool {
    let good = if b.used != 0 {
        drain(f, b)
    } else {
        f.has_memory() || unsafe { sys_transfer(f.descriptor(), ptr::null_mut(), 0, true) } >= 0
    };
    let good = good && file_cookie(f).is_none_or(cookie::Cookie::terminal_write_tail);
    if !good {
        f.error.store(true, Ordering::Relaxed);
    }
    good
}
/// Write what the buffer holds and then `n` bytes of the caller, together.
fn output_batch(f: &File, b: &mut Buffer, p: *const u8, n: usize) -> usize {
    resolve_stdout(f, b);
    let old = b.used;
    let (mut sent, mut shipped) = (0, 0);
    // A write that reaches the caller's bytes has finished the buffer.
    while sent < old {
        let vec = [
            InputVector {
                data: unsafe { b.data.add(sent) },
                len: old - sent,
            },
            InputVector {
                data: unsafe { p.add(shipped).cast_mut() },
                len: n - shipped,
            },
        ];
        let got = unsafe { writev(f.descriptor(), vec.as_ptr(), 2) };
        if got < 0 {
            f.error.store(true, Ordering::Relaxed);
            break;
        }
        let Some((prefix, body)) = write_batch_progress(old, n, sent, shipped, got as usize) else {
            f.error.store(true, Ordering::Relaxed);
            errno(EIO);
            break;
        };
        sent = prefix;
        shipped = body;
    }
    // Retain the unshipped portion of bytes previously accepted into FILE;
    // any unsent part of this call's caller-owned body is reported as short.
    compact_pending(b, sent, false);
    if b.used != 0 {
        return shipped;
    }
    if shipped < n {
        shipped += execute(f, unsafe { p.add(shipped).cast_mut() }, n - shipped, true);
    }
    shipped
}
fn fill_cookie(f: &File, b: &mut Buffer, dst: *mut u8, n: usize, c: cookie::Cookie) -> usize {
    let front = n - 1;
    if front != 0 {
        let r = execute(f, dst, front, false);
        if r != front {
            return r;
        }
    }
    let cached = c.transfer(b.data, b.cap, false);
    if cached <= 0 {
        if cached == 0 {
            f.eof.store(true, Ordering::Relaxed);
        } else {
            f.error.store(true, Ordering::Relaxed);
        }
        return front;
    }
    b.read_at = 1;
    b.read_end = cached as usize;
    unsafe {
        dst.add(front).write(b.data.read());
    }
    n
}
fn fill_default(f: &File, b: &mut Buffer, dst: *mut u8, n: usize) -> usize {
    debug_assert!(n != 0 && b.cap != 0);
    if let Some(c) = file_cookie(f) {
        return fill_cookie(f, b, dst, n, c);
    }
    let got = if n == 1 {
        transfer_backend(f, b.data, b.cap, false)
    } else {
        let vec = [
            InputVector {
                data: dst,
                len: n - 1,
            },
            InputVector {
                data: b.data,
                len: b.cap,
            },
        ];
        unsafe { readv(f.descriptor(), vec.as_ptr(), 2) }
    };
    if got < 0 {
        f.error.store(true, Ordering::Relaxed);
        return 0;
    }
    if got == 0 {
        f.eof.store(true, Ordering::Relaxed);
        return 0;
    }
    let Some((direct, cached)) = default_read_split(n, b.cap, got as usize) else {
        f.error.store(true, Ordering::Relaxed);
        return fail(EIO, 0);
    };
    if cached != 0 {
        unsafe {
            dst.add(n - 1).write(b.data.read());
        }
        b.read_at = 1;
        b.read_end = cached;
    }
    direct
}
fn input(f: &File, p: *mut u8, n: usize) -> usize {
    f.started.store(true, Ordering::Relaxed);
    let (b, count) = unsafe { &mut *f.pushback.get() };
    let mut used = 0;
    while used < n {
        let Some(i) = popped(*count) else { break };
        *count = i;
        let Some(value) = b.get(UNGET - 1 - i) else {
            break;
        };
        unsafe { p.add(used).write(*value) };
        used += 1;
    }
    if used == n {
        return used;
    }
    if !drain_output(f) {
        return used;
    }
    let b = unsafe { &mut *f.buffer.get() };
    b.direction = RD;
    while used < n {
        let (take, next) = pull(b.read_at, b.read_end, n - used);
        if take != 0 {
            unsafe { ptr::copy(b.data.add(b.read_at), p.add(used), take) };
            b.read_at = next;
            used += take;
            if used == n {
                break;
            }
        }
        if f.eof.load(Ordering::Relaxed) {
            break;
        }
        if b.default_read {
            let step = fill_default(f, b, unsafe { p.add(used) }, n - used);
            if step == 0 {
                break;
            }
            used += step;
            continue;
        }
        if b.cap == 0 && file_cookie(f).is_some() {
            let got = execute(f, unsafe { p.add(used) }, n - used, false);
            if got == 0 {
                break;
            }
            used += got;
            continue;
        }
        if read_bypass(b.cap, n - used) {
            return used + execute(f, unsafe { p.add(used) }, n - used, false);
        }
        let nread = transfer_backend(f, b.data, b.cap, false);
        if nread < 0 {
            f.error.store(true, Ordering::Relaxed);
            break;
        }
        if nread == 0 {
            f.eof.store(true, Ordering::Relaxed);
            break;
        }
        // Linux read cannot report positive bytes beyond the supplied window.
        if nread as usize > b.cap {
            f.error.store(true, Ordering::Relaxed);
            return fail(EIO, used);
        }
        b.read_at = 0;
        b.read_end = nread as usize;
    }
    used
}

unsafe extern "C" fn __velc_raw_ungetc(c: i32, stream: *const c_void) -> i32 {
    if c == -1 {
        return -1;
    }
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, -1);
    };
    if !f.accepts(RD) {
        return -1;
    }
    push_scan_byte(f, c)
}

fn begin_pushback(f: &File) -> bool {
    if !drain_output(f) {
        return false;
    }
    unsafe { (*f.buffer.get()).direction = RD };
    true
}

fn push_scan_byte(f: &File, c: i32) -> i32 {
    if !begin_pushback(f) {
        return -1;
    }
    let (b, count) = unsafe { &mut *f.pushback.get() };
    let Some(next) = pushed(*count) else {
        return -1;
    };
    let Some(place) = b.get_mut(UNGET - next) else {
        return -1;
    };
    *place = c as u8;
    *count = next;
    f.started.store(true, Ordering::Relaxed);
    f.eof.store(false, Ordering::Relaxed);
    i32::from(c as u8)
}
// The wide numeric adapter holds the same FILE lock and deliberately reads
// ASCII numeric items as octets, without flipping or bypassing FILE's
// user-visible orientation. The raw helpers are not exported from the DSO.
core::arch::global_asm!(".hidden __velc_wscan_get, __velc_wscan_unget");
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_wscan_get(p: *const c_void) -> i32 {
    let Some(f) = (unsafe { file(p) }) else {
        return fail(EBADF, -1);
    };
    if wide_streams::wide_access(f, RD) {
        one_input(f)
    } else {
        -1
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_wscan_unget(c: i32, p: *const c_void) -> i32 {
    let Some(f) = (unsafe { file(p) }) else {
        return fail(EBADF, -1);
    };
    if c >= 0 && wide_streams::wide_access(f, RD) {
        push_scan_byte(f, c)
    } else {
        -1
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ungetc(c: i32, stream: *const c_void) -> i32 {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_ungetc(c, stream) }
}

unsafe extern "C" fn __velc_raw_getdelim(
    line: *mut *mut u8,
    cap: *mut usize,
    delim: i32,
    stream: *const c_void,
) -> isize {
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, -1);
    };
    if line.is_null() || cap.is_null() {
        f.error.store(true, Ordering::Relaxed);
        return fail(EINVAL, -1);
    }
    if !f.accepts(RD) {
        return -1;
    }
    #[cfg(velc_getdelim_musl126)]
    if (128..=255).contains(&delim) {
        return unsafe { stdio_ext::getdelim_legacy(f, line, cap, delim as u8) };
    }
    let (mut p, mut room) = unsafe { (*line, *cap) };
    if p.is_null() {
        room = 0;
        unsafe { *cap = 0 };
    }
    let mut i = 0;
    loop {
        let Some((min, wanted)) = line_room(i, room) else {
            f.error.store(true, Ordering::Relaxed);
            return fail(EOVERFLOW, -1);
        };
        if room < min || room > isize::MAX as usize {
            let mut q = unsafe { realloc(p.cast(), wanted) }.cast::<u8>();
            let mut new_size = wanted;
            if q.is_null() && wanted != min {
                q = unsafe { realloc(p.cast(), min) }.cast::<u8>();
                new_size = min;
            }
            if q.is_null() {
                f.error.store(true, Ordering::Relaxed);
                return -1;
            }
            p = q;
            room = new_size;
            unsafe {
                *line = p;
                *cap = room;
            }
        }
        // The same locked cache-fast conditions as one_input. Restrict the
        // scan to bytes we can commit without another realloc, preserving the
        // exact old allocation/consumption ordering at the next boundary.
        let b = unsafe { &mut *f.buffer.get() };
        if b.used == 0 && unsafe { (*f.pushback.get()).1 == 0 } {
            let span = line_window(b.read_at, b.read_end, b.cap, i, room);
            if span != 0 {
                let src = unsafe { b.data.add(b.read_at) };
                let (take, found) = delimiter_span(
                    unsafe { core::slice::from_raw_parts(src, span) },
                    delim as u8,
                );
                unsafe { ptr::copy_nonoverlapping(src, p.add(i), take) };
                b.read_at += take;
                i += take;
                if found {
                    break;
                }
                continue;
            }
        }
        let c = one_input(f);
        if c < 0 {
            if i == 0 || !f.eof.load(Ordering::Relaxed) {
                return -1;
            }
            break;
        }
        unsafe { p.add(i).write(c as u8) };
        i += 1;
        if c as u8 == delim as u8 {
            break;
        }
    }
    unsafe { p.add(i).write(0) };
    i as isize
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getdelim(
    line: *mut *mut u8,
    cap: *mut usize,
    delim: i32,
    stream: *const c_void,
) -> isize {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_getdelim(line, cap, delim, stream) }
}

unsafe extern "C" fn __velc_raw_getline(
    line: *mut *mut u8,
    cap: *mut usize,
    stream: *const c_void,
) -> isize {
    unsafe { getdelim(line, cap, i32::from(b'\n'), stream) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getline(
    line: *mut *mut u8,
    cap: *mut usize,
    stream: *const c_void,
) -> isize {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_getline(line, cap, stream) }
}

core::arch::global_asm!(".weak __getdelim", ".set __getdelim, getdelim");

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fwrite(
    p: *const c_void,
    size: usize,
    count: usize,
    stream: *const c_void,
) -> usize {
    let Some(n) = io_count(size, count) else {
        return fail(EOVERFLOW, 0);
    };
    let Some(f) = (unsafe { writable(stream) }) else {
        return 0;
    };
    let written = output(f, p.cast(), n);
    if n == 0 { 0 } else { written / size }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fwrite(
    p: *const c_void,
    size: usize,
    count: usize,
    stream: *const c_void,
) -> usize {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fwrite(p, size, count, stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fread(
    p: *mut c_void,
    size: usize,
    count: usize,
    stream: *const c_void,
) -> usize {
    let Some(n) = io_count(size, count) else {
        return fail(EOVERFLOW, 0);
    };
    if n == 0 {
        if let Some(f) = unsafe { file(stream) } {
            f.byte_orientation();
        }
        return 0;
    }
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, 0);
    };
    if !f.accepts(RD) {
        return 0;
    }
    input(f, p.cast(), n) / size
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fread(
    p: *mut c_void,
    size: usize,
    count: usize,
    stream: *const c_void,
) -> usize {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fread(p, size, count, stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_ferror(stream: *const c_void) -> c_int {
    (unsafe { file(stream) }).map_or(0, |f| project(f.error.load(Ordering::Relaxed)))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferror(stream: *const c_void) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_ferror(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_feof(stream: *const c_void) -> c_int {
    (unsafe { file(stream) }).map_or(0, |f| project(f.eof.load(Ordering::Relaxed)))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn feof(stream: *const c_void) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_feof(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_clearerr(stream: *const c_void) {
    if let Some(f) = unsafe { file(stream) } {
        let (eof, error) = clear_projection();
        f.error.store(error, Ordering::Relaxed);
        f.eof.store(eof, Ordering::Relaxed);
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn clearerr(stream: *const c_void) {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_clearerr(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fflush(stream: *const c_void) -> c_int {
    if !stream.is_null() {
        let Some(f) = (unsafe { file(stream) }) else {
            return fail(EBADF, -1);
        };

        return if f.descriptor() < 0 && !f.has_memory() {
            fail(EBADF, -1)
        } else if flush(f) {
            0
        } else {
            -1
        };
    }
    let _global = REGISTRY.hold();
    let mut ok = {
        let _guard = OUTPUT.lock.hold();
        flush(&OUTPUT)
    };
    ok &= {
        let _guard = ERROR.lock.hold();
        flush(&ERROR)
    };
    let mut q = HEAD.load(Ordering::Relaxed);
    while !q.is_null() {
        let f = unsafe { &*q };
        ok &= {
            let _guard = f.lock.hold();
            if unsafe { (*f.buffer.get()).used } != 0 {
                flush(f)
            } else {
                true
            }
        };
        q = f.next.load(Ordering::Relaxed);
    }
    flush_status(ok)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fflush(stream: *const c_void) -> c_int {
    let _guard = if stream.is_null() {
        None
    } else {
        unsafe { stream_guard(stream) }
    };
    unsafe { __velc_raw_fflush(stream) }
}

unsafe extern "C" fn __velc_raw_setvbuf(
    stream: *const c_void,
    buf: *mut u8,
    mode: c_int,
    size: usize,
) -> c_int {
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EINVAL, -1);
    };
    if f.descriptor() < 0 && !f.has_memory()
        || f.started.load(Ordering::Relaxed)
        || !(0..=2).contains(&mode)
        || size > isize::MAX as usize
    {
        return fail(EINVAL, -1);
    }
    if unsafe { f.memory.load(Ordering::Relaxed).as_ref() }
        .is_some_and(memstream::Memory::is_wide_output)
    {
        // For a wide-memory FILE, pinned setvbuf does not allocate a byte
        // buffer on NULL and ignores insufficiently sized caller storage.
        let state = unsafe { &mut *f.buffer.get() };
        let (replace, cap, line) = wide_buffer_plan(mode, !buf.is_null(), size, state.cap);
        if replace {
            let mut new = Buffer::empty();
            if cap != 0 {
                new.base = buf;
                new.data = unsafe { buf.add(UNGET) };
                new.cap = cap;
            }
            let old = core::mem::replace(state, new);
            if old.owned {
                unsafe { free(old.base.cast()) };
            }
        }
        state.line = line;
        state.stdout_probe = false;
        return 0;
    }
    let mut new = Buffer::empty();
    if mode != 2 {
        let owned = buf.is_null();
        let cap = if owned {
            if size == 0 { 1024 } else { size }
        } else {
            external_capacity(size)
        };
        if cap == 0 {
            return fail(EINVAL, -1);
        }
        let base = if owned {
            let Some(bytes) = cap.checked_add(UNGET).filter(|&n| n <= isize::MAX as usize) else {
                return fail(ENOMEM, -1);
            };
            unsafe { malloc(bytes).cast::<u8>() }
        } else {
            buf
        };
        if base.is_null() {
            return -1;
        }
        let data = unsafe { base.add(UNGET) };
        new = Buffer {
            base,
            data,
            cap,
            used: 0,
            read_at: 0,
            read_end: 0,
            direction: 0,
            line: mode == 1,
            stdout_probe: false,
            default_read: file_cookie(f).is_some(),
            owned,
        };
    }
    let old = unsafe { ptr::replace(f.buffer.get(), new) };
    if old.owned {
        unsafe { free(old.base.cast()) }
    }
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setvbuf(
    stream: *const c_void,
    buf: *mut u8,
    mode: c_int,
    size: usize,
) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_setvbuf(stream, buf, mode, size) }
}

unsafe extern "C" fn __velc_raw_setbuf(stream: *const c_void, buf: *mut u8) {
    unsafe { setvbuf(stream, buf, if buf.is_null() { 2 } else { 0 }, 1024) };
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setbuf(stream: *const c_void, buf: *mut u8) {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_setbuf(stream, buf) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fileno(stream: *const c_void) -> c_int {
    let fd = unsafe { file(stream) }.map_or(-1, |f| f.descriptor());
    if fd < 0 { fail(EBADF, -1) } else { fd }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fileno(stream: *const c_void) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fileno(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fputs(s: *const u8, stream: *const c_void) -> c_int {
    let Some(f) = (unsafe { writable(stream) }) else {
        return -1;
    };
    let n = unsafe { cstr_len(s, usize::MAX, Ghost::assume_new()) };
    if output(f, s, n) == n { 0 } else { -1 }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputs(s: *const u8, stream: *const c_void) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fputs(s, stream) }
}

unsafe extern "C" fn __velc_raw_puts(s: *const u8) -> c_int {
    if unsafe { fputs(s, ptr::from_ref(&OUTPUT).cast()) } == 0
        && output(&OUTPUT, b"\n".as_ptr(), 1) == 1
    {
        0
    } else {
        -1
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn puts(s: *const u8) -> c_int {
    let _guard = unsafe { stream_guard(ptr::from_ref(&OUTPUT).cast()) };
    unsafe { __velc_raw_puts(s) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fputc(c: c_int, stream: *const c_void) -> c_int {
    let Some(f) = (unsafe { writable(stream) }) else {
        return -1;
    };
    let b = c as u8;
    let cache = unsafe { &mut *f.buffer.get() };
    if (!cache.line || b != b'\n')
        && cache.read_at == cache.read_end
        && unsafe { (*f.pushback.get()).1 == 0 }
        && let Some(end) = buffer_append(cache.used, cache.cap, 1)
    {
        unsafe {
            cache.data.add(cache.used).write(b);
        }
        cache.used = end;
        cache.direction = WR;
        f.started.store(true, Ordering::Relaxed);
        return i32::from(b);
    }
    if output(f, &b, 1) == 1 {
        c_int::from(b)
    } else {
        -1
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputc(c: c_int, stream: *const c_void) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fputc(c, stream) }
}

#[unsafe(no_mangle)]
extern "C" fn __velc_raw_putchar(c: c_int) -> c_int {
    unsafe { __velc_raw_fputc(c, ptr::from_ref(&OUTPUT).cast()) }
}
#[unsafe(no_mangle)]
pub extern "C" fn putchar(c: c_int) -> c_int {
    let _guard = unsafe { stream_guard(ptr::from_ref(&OUTPUT).cast()) };
    __velc_raw_putchar(c)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_putc(c: c_int, stream: *const c_void) -> c_int {
    unsafe { __velc_raw_fputc(c, stream) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn putc(c: c_int, stream: *const c_void) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_putc(c, stream) }
}

fn one_input(f: &File) -> i32 {
    let b = unsafe { &mut *f.buffer.get() };
    if b.used == 0
        && unsafe { (*f.pushback.get()).1 == 0 }
        && let Some(next) = next_cached(b.read_at, b.read_end, b.cap)
    {
        let ch = unsafe { b.data.add(b.read_at).read() };
        b.read_at = next;
        return i32::from(ch);
    }
    let mut b = 0;
    if input(f, &mut b, 1) == 1 {
        c_int::from(b)
    } else {
        -1
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fgetc(stream: *const c_void) -> c_int {
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, -1);
    };
    if f.accepts(RD) { one_input(f) } else { -1 }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetc(stream: *const c_void) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fgetc(stream) }
}

#[unsafe(no_mangle)]
extern "C" fn __velc_raw_getchar() -> c_int {
    unsafe { __velc_raw_fgetc(ptr::from_ref(&INPUT).cast()) }
}
#[unsafe(no_mangle)]
pub extern "C" fn getchar() -> c_int {
    let _guard = unsafe { stream_guard(ptr::from_ref(&INPUT).cast()) };
    __velc_raw_getchar()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_getc(stream: *const c_void) -> c_int {
    unsafe { __velc_raw_fgetc(stream) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getc(stream: *const c_void) -> c_int {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_getc(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fgets(dst: *mut u8, cap: c_int, stream: *const c_void) -> *mut u8 {
    if cap <= 1
        && let Some(f) = unsafe { file(stream) }
        && !f.byte_orientation()
    {
        return fail(EINVAL, ptr::null_mut());
    }
    if cap < 1 {
        return ptr::null_mut();
    }
    if cap == 1 {
        unsafe { dst.write(0) };
        return dst;
    }
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, ptr::null_mut());
    };
    if !f.accepts(RD) {
        return ptr::null_mut();
    }
    if unsafe { read_line(dst, cap as usize, ptr::from_ref(f).cast()) }.is_some() {
        dst
    } else {
        ptr::null_mut()
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgets(dst: *mut u8, cap: c_int, stream: *const c_void) -> *mut u8 {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fgets(dst, cap, stream) }
}

/// # Safety
/// Caller exclusively owns a valid destination of cap bytes and the FILE
/// access, and i is the next unused destination byte.
#[inline(always)]
pub(super) unsafe fn read_cached_line(
    f: &File,
    dst: *mut u8,
    i: usize,
    cap: usize,
) -> (usize, bool) {
    let b = unsafe { &mut *f.buffer.get() };
    if b.used != 0 || unsafe { (*f.pushback.get()).1 != 0 } {
        return (0, false);
    }
    let span = line_window(b.read_at, b.read_end, b.cap, i, cap);
    if span == 0 {
        return (0, false);
    }
    let src = unsafe { b.data.add(b.read_at) };
    let (take, found) = delimiter_span(unsafe { core::slice::from_raw_parts(src, span) }, b'\n');
    unsafe { ptr::copy_nonoverlapping(src, dst.add(i), take) };
    b.read_at += take;
    (take, found)
}

pub(super) fn read_char_and_eof(f: &File) -> (i32, bool) {
    let b = one_input(f);
    (b, b < 0 && f.eof.load(Ordering::Relaxed))
}

fn kernel_fcntl(fd: i32, cmd: i32, arg: i32) -> i32 {
    let ret: i64;
    // Linux x86-64 fcntl, limited to integer commands in fdopen.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") 72i64=>ret,
            in("rdi") i64::from(fd),in("rsi") i64::from(cmd),in("rdx") i64::from(arg),
            lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            ret = crate::arch::syscall(
                crate::arch::Word::word(72i64),
                crate::arch::Word::word(i64::from(fd)),
                crate::arch::Word::word(i64::from(cmd)),
                crate::arch::Word::word(i64::from(arg)),
                0,
                0,
                0,
            ) as _;
        }
    }
    if ret < 0 {
        fail((-ret) as i32, -1)
    } else {
        ret as i32
    }
}

fn terminal(fd: i32) -> bool {
    let mut winsize = [0u16; 4];
    let result: i64;
    // Linux x86-64 TIOCGWINSZ; unlike public ioctl this leaves errno alone.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") 16i64=>result,
        in("rdi") i64::from(fd),in("rsi") 0x5413i64,in("rdx") winsize.as_mut_ptr(),
        lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            result = crate::arch::syscall(
                crate::arch::Word::word(16i64),
                crate::arch::Word::word(i64::from(fd)),
                crate::arch::Word::word(0x5413i64),
                crate::arch::Word::word(winsize.as_mut_ptr()),
                0,
                0,
                0,
            ) as _;
        }
    }
    result == 0
}
fn resolve_stdout(f: &File, b: &mut Buffer) {
    if b.stdout_probe {
        b.line = terminal(f.descriptor());
        b.stdout_probe = false;
    }
}

fn allocate(fd: i32, access: u8) -> *mut c_void {
    let size = core::mem::size_of::<File>();
    let Some((tail, allocation)) = default_extent(size, fd) else {
        return fail(ENOMEM, ptr::null_mut());
    };
    let p = unsafe { malloc(allocation) }.cast::<File>();
    if !p.is_null() {
        let buffer = if tail == 0 {
            Buffer::empty()
        } else {
            let data = unsafe { p.cast::<u8>().add(size) };
            Buffer::default_buffer(data, access & WR != 0 && terminal(fd), false)
        };
        unsafe {
            p.write(File::with_buffer(fd, access, true, buffer));
        }
    }
    p.cast()
}

#[unsafe(export_name = "__fdopen")]
pub unsafe extern "C" fn fdopen(fd: i32, mode: *const u8) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(mode, Ghost::assume_new()) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    if fd < 0 {
        return fail(EBADF, ptr::null_mut());
    }
    let f = allocate(fd, m.access);
    if f.is_null() {
        return f;
    }
    let res = if m.append {
        let flags = kernel_fcntl(fd, 3, 0);
        if flags < 0 {
            -1
        } else if flags & O_APPEND != 0 {
            0
        } else {
            kernel_fcntl(fd, 4, flags | O_APPEND)
        }
    } else {
        0
    };
    if res < 0 || (m.cloexec && kernel_fcntl(fd, 2, 1) < 0) {
        let e = unsafe { *__errno_location() };
        let (_, release) = cleanup_plan(false, true, false);
        if release {
            unsafe { free(f) };
        }
        return fail(e, ptr::null_mut());
    }
    link(f.cast());
    f
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fopen(path: *const u8, mode: *const u8) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(mode, Ghost::assume_new()) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    let fd = unsafe { open(path.cast(), m.flags, 0o666i32) };
    if fd < 0 {
        return ptr::null_mut();
    }
    let f = allocate(fd, m.access);
    let (release_fd, _) = cleanup_plan(true, !f.is_null(), true);
    if release_fd {
        let e = unsafe { *__errno_location() };
        unsafe { close(fd) };
        errno(e);
    } else {
        link(f.cast());
    }
    f
}

// The caller made this FILE unreachable by process-wide traversal or, for
// permanent streams, holds its lock. This helper performs no FILE free.
unsafe fn close_resources(f: &File) -> c_int {
    let cookie = file_cookie(f);
    let flushed = drain_output_boundary(f);
    let _ = rewind_input(f);
    let close_code = cookie.map_or(if flushed { 0 } else { -1 }, |c| c.close(flushed));
    // fgetln spill storage belongs to FILE, not to the borrowed caller.
    let (line, _) = unsafe { ptr::replace(f.line_storage.get(), (ptr::null_mut(), 0)) };
    if !line.is_null() {
        let e = unsafe { *__errno_location() };
        unsafe {
            free(line.cast());
        }
        errno(e);
    }
    let mem = f.memory.swap(ptr::null_mut(), Ordering::Relaxed);
    if !mem.is_null() {
        let e = unsafe { *__errno_location() };
        let buffer = unsafe { ptr::replace(f.buffer.get(), Buffer::empty()) };
        if buffer.owned {
            unsafe { free(buffer.base.cast()) };
        }
        unsafe {
            memstream::Memory::destroy(mem, false);
        }
        errno(e);
        return close_code;
    }
    let fd = f.fd.swap(-1, Ordering::Relaxed);
    let Some((fd, _)) = close_plan(fd, f.owned) else {
        return fail(EBADF, -1);
    };
    let result = unsafe { close(fd) };
    let e = unsafe { *__errno_location() };
    let buffer = unsafe { ptr::replace(f.buffer.get(), Buffer::empty()) };
    if buffer.owned {
        unsafe { free(buffer.base.cast()) }
    }
    errno(e);
    if flushed { result } else { -1 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fclose(p: *mut c_void) -> c_int {
    let Some(f) = (unsafe { file(p) }) else {
        return fail(EBADF, -1);
    };
    // Preserve popen's previous descriptor-inheritance synchronization.
    // pclose already holds this lock until the descriptor is closed.
    let (owned, pipe, file_lock) = close_route(f.owned, f.pipe_pid.load(Ordering::Relaxed) > 0);
    let _pipe_registry = pipe.then(|| REGISTRY.hold());
    if owned {
        // This waits for a current registry traversal, and once detached no
        // later fflush(NULL) can observe the FILE or its borrowed buffer.
        unlink(p.cast());
    }
    let result = {
        let _file = file_lock.then(|| f.lock.hold());
        unsafe { close_resources(f) }
    };
    if owned {
        // The guard borrowing the embedded lock was dropped above.
        let e = unsafe { *__errno_location() };
        unsafe { free(p) };
        errno(e);
    }
    result
}

// The musl x86-64 archive exposes a public weak alias and hidden strong body.
core::arch::global_asm!(".hidden __fdopen", ".weak fdopen", ".set fdopen, __fdopen");

#[unsafe(no_mangle)]
#[inline(never)]
unsafe extern "C" fn __fseeko_unlocked(stream: *const c_void, off: i64, whence: i32) -> i32 {
    if !seek_origin(whence) {
        return fail(EINVAL, -1);
    }
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, -1);
    };
    if !drain_output(f) {
        return -1;
    }
    let b = unsafe { &mut *f.buffer.get() };
    if b.direction == WR {
        b.direction = 0;
    }
    let push = unsafe { &mut (*f.pushback.get()).1 };
    let Some(total) = unread_total((b.read_end - b.read_at) as u64, *push as u64) else {
        return fail(EOVERFLOW, -1);
    };
    let Some(off) = counter_position(off, if whence == 1 { total as usize } else { 0 }) else {
        return fail(EOVERFLOW, -1);
    };
    if seek_backend(f, off, whence) < 0 {
        return -1;
    }
    *push = 0;
    b.read_at = 0;
    b.read_end = 0;
    b.direction = 0;
    f.eof.store(false, Ordering::Relaxed);
    0
}
#[unsafe(no_mangle)]
#[inline(never)]
unsafe extern "C" fn __fseeko(stream: *const c_void, off: i64, whence: i32) -> i32 {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __fseeko_unlocked(stream, off, whence) }
}

// musl provides a distinct long entry point even when off_t is long.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fseek(stream: *const c_void, off: core::ffi::c_long, whence: i32) -> i32 {
    unsafe { __fseeko(stream, off, whence) }
}

#[unsafe(no_mangle)]
#[inline(never)]
unsafe extern "C" fn __ftello_unlocked(stream: *const c_void) -> i64 {
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, -1);
    };
    let fd = f.descriptor();
    let b = unsafe { &*f.buffer.get() };
    let pending = b.used;
    let Some(total) = unread_total(
        (b.read_end - b.read_at) as u64,
        unsafe { (*f.pushback.get()).1 } as u64,
    ) else {
        return fail(EOVERFLOW, -1);
    };
    let flags = if pending == 0 || f.has_memory() {
        0
    } else {
        kernel_fcntl(fd, 3, 0)
    };
    if flags < 0 {
        return -1;
    }
    let mem = f.memory.load(Ordering::Relaxed);
    let offset = if let Some(c) = file_cookie(f) {
        c.seek(0, 1)
    } else if let Some(m) = unsafe { mem.as_ref() } {
        m.tell()
    } else {
        unsafe { lseek(fd, 0, tell_origin(pending, flags & O_APPEND != 0)) }
    };
    if offset < 0 {
        return -1;
    }
    logical_position(offset, pending as u64)
        .and_then(|p| counter_position(p, total as usize))
        .unwrap_or_else(|| fail(EOVERFLOW, -1))
}
#[unsafe(no_mangle)]
#[inline(never)]
unsafe extern "C" fn __ftello(stream: *const c_void) -> i64 {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __ftello_unlocked(stream) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ftell(stream: *const c_void) -> core::ffi::c_long {
    // Both types are i64 in the supported LP64 ABI, so the locked operation's
    // result needs no narrowing or additional error translation.
    unsafe { __ftello(stream) }
}

unsafe extern "C" fn __velc_raw_rewind(stream: *const c_void) {
    unsafe {
        fseek(stream, 0, 0);
        clearerr(stream);
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rewind(stream: *const c_void) {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_rewind(stream) }
}

core::arch::global_asm!(
    ".hidden __fseeko, __ftello, __fseeko_unlocked, __ftello_unlocked",
    ".weak fseeko",
    ".set fseeko, __fseeko",
    ".weak ftello",
    ".set ftello, __ftello",
);

fn duplicate_reopen(from: i32, to: i32, cloexec: bool) -> i32 {
    let ret: i64;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") 292i64=>ret,
            in("rdi") i64::from(from), in("rsi") i64::from(to),
            in("rdx") if cloexec{0o2000000i64}else{0i64},
            lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            ret = crate::arch::syscall(
                crate::arch::Word::word(292i64),
                crate::arch::Word::word(i64::from(from)),
                crate::arch::Word::word(i64::from(to)),
                crate::arch::Word::word(if cloexec { 0o2000000i64 } else { 0i64 }),
                0,
                0,
                0,
            ) as _;
        }
    }
    if ret < 0 {
        fail((-ret) as i32, -1)
    } else {
        ret as i32
    }
}

unsafe fn reopen_failure(p: *mut c_void) -> *mut c_void {
    let error = unsafe { *__errno_location() };
    unsafe { fclose(p) };
    fail(error, ptr::null_mut())
}

unsafe fn reopen_locked(f: &File, path: *const u8, mode: *const u8) -> bool {
    let named = !path.is_null();
    let Some(m) = (unsafe { mode_scan(mode, Ghost::assume_new()) }) else {
        return fail(EINVAL, false);
    };
    // Preserve the existing fail-closed policy for an unsuccessful output
    // flush. An input buffer that cannot be rewound on a pipe is discarded
    // for NULL-name reset and for named replacement on an ordinary FD.
    if !drain_output(f) {
        return false;
    }
    if !rewind_input(f) {
        let fd_backed = named && !f.has_memory() && f.descriptor() >= 0;
        if !ignore_reopen_input_error(named, fd_backed, unsafe { *__errno_location() }) {
            return false;
        }
        let b = unsafe { &mut *f.buffer.get() };
        b.read_at = 0;
        b.read_end = 0;
        unsafe { (*f.pushback.get()).1 = 0 };
    }
    let fd = f.descriptor();
    if fd < 0 {
        return fail(EBADF, false);
    }
    if !named {
        // F_SETFL changes mutable status flags only. On Linux it does not
        // change descriptor access or truncate the already-open inode.
        if (m.cloexec && kernel_fcntl(fd, 2, 1) < 0)
            || kernel_fcntl(fd, 4, reopen_status(m.flags)) < 0
        {
            return false;
        }
    } else {
        let next = unsafe { open(path.cast(), m.flags, 0o666i32) };
        if next < 0 {
            return false;
        }
        if move_descriptor(fd, next) {
            if duplicate_reopen(next, fd, m.cloexec) < 0 {
                let e = unsafe { *__errno_location() };
                unsafe { close(next) };
                return fail(e, false);
            }
            unsafe { close(next) };
        }
        // A named replacement resets access and EOF/error, and changes
        // stdout to the already configured regular writer.
        unsafe { (*f.buffer.get()).stdout_probe = false };
        f.access.store(m.access, Ordering::Relaxed);
        f.eof.store(false, Ordering::Relaxed);
        f.error.store(false, Ordering::Relaxed);
    }
    unsafe { (*f.buffer.get()).direction = 0 };
    f.orientation.store(0, Ordering::Relaxed);
    f.started.store(false, Ordering::Relaxed);
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn freopen(
    path: *const u8,
    mode: *const u8,
    stream: *mut c_void,
) -> *mut c_void {
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, ptr::null_mut());
    };
    let ok = {
        let _guard = f.lock.hold();
        unsafe { reopen_locked(f, path, mode) }
    };
    if ok {
        stream
    } else {
        // Do not retain a FILE lock guard through fclose; its allocation
        // can be freed, including for a descriptorless memory/cookie FILE.
        unsafe { reopen_failure(stream) }
    }
}

// On Linux x86-64 musl, fpos_t has a 16-byte object representation;
// byte offsets 0..8 hold the logical signed 64-bit position. The second
// word is not written. Only live fpos_t storage/bytes are passed across FFI.
unsafe extern "C" fn __velc_raw_fgetpos(stream: *const c_void, pos: *mut i64) -> i32 {
    let Some(saved) = save_position(unsafe { ftell(stream) }) else {
        return -1;
    };
    unsafe { pos.write(saved) };
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetpos(stream: *const c_void, pos: *mut i64) -> i32 {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fgetpos(stream, pos) }
}

unsafe extern "C" fn __velc_raw_fsetpos(stream: *const c_void, pos: *const i64) -> i32 {
    let (offset, origin) = restore_position(unsafe { pos.read() });
    unsafe { fseek(stream, offset, origin) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fsetpos(stream: *const c_void, pos: *const i64) -> i32 {
    let _guard = unsafe { stream_guard(stream) };
    unsafe { __velc_raw_fsetpos(stream, pos) }
}

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_clearerr",
    ".weak clearerr_unlocked",
    ".set clearerr_unlocked, __velc_raw_clearerr"
);

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_feof",
    ".weak feof_unlocked",
    ".set feof_unlocked, __velc_raw_feof"
);

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_ferror",
    ".weak ferror_unlocked",
    ".set ferror_unlocked, __velc_raw_ferror"
);

core::arch::global_asm!(
    ".hidden __velc_raw_fgetc",
    ".weak fgetc_unlocked",
    ".set fgetc_unlocked, __velc_raw_fgetc"
);

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_fgets",
    ".weak fgets_unlocked",
    ".set fgets_unlocked, __velc_raw_fgets"
);

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_fileno",
    ".weak fileno_unlocked",
    ".set fileno_unlocked, __velc_raw_fileno"
);

core::arch::global_asm!(
    ".hidden __velc_raw_fputc",
    ".weak fputc_unlocked",
    ".set fputc_unlocked, __velc_raw_fputc"
);

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_fputs",
    ".weak fputs_unlocked",
    ".set fputs_unlocked, __velc_raw_fputs"
);

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_fread",
    ".weak fread_unlocked",
    ".set fread_unlocked, __velc_raw_fread"
);

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_fwrite",
    ".weak fwrite_unlocked",
    ".set fwrite_unlocked, __velc_raw_fwrite"
);

core::arch::global_asm!(
    ".hidden __velc_raw_getc",
    ".globl getc_unlocked",
    ".set getc_unlocked, __velc_raw_fgetc"
);

core::arch::global_asm!(
    ".hidden __velc_raw_getchar",
    ".globl getchar_unlocked",
    ".set getchar_unlocked, __velc_raw_getchar"
);

core::arch::global_asm!(
    ".hidden __velc_raw_putc",
    ".globl putc_unlocked",
    ".set putc_unlocked, __velc_raw_fputc"
);

core::arch::global_asm!(
    ".hidden __velc_raw_putchar",
    ".globl putchar_unlocked",
    ".set putchar_unlocked, __velc_raw_putchar"
);

#[cfg(not(velc_stdio_aliases_musl126))]
core::arch::global_asm!(
    ".hidden __velc_raw_fflush",
    ".weak fflush_unlocked",
    ".set fflush_unlocked, __velc_raw_fflush"
);

// Optional musl 1.2.6 co-address profile for exactly nine non-character
// functions. Each unlocked spelling points at the actual locked public
// implementation in this mode. Character-level unlocked aliases below
// keep their native raw targets in both modes.
#[cfg(velc_stdio_aliases_musl126)]
core::arch::global_asm!(
    ".hidden __velc_raw_clearerr, __velc_raw_feof, __velc_raw_ferror, __velc_raw_fgets, __velc_raw_fileno, __velc_raw_fputs, __velc_raw_fread, __velc_raw_fwrite, __velc_raw_fflush",
    ".weak clearerr_unlocked",
    ".set clearerr_unlocked, clearerr",
    ".weak feof_unlocked",
    ".set feof_unlocked, feof",
    ".weak ferror_unlocked",
    ".set ferror_unlocked, ferror",
    ".weak fgets_unlocked",
    ".set fgets_unlocked, fgets",
    ".weak fileno_unlocked",
    ".set fileno_unlocked, fileno",
    ".weak fputs_unlocked",
    ".set fputs_unlocked, fputs",
    ".weak fread_unlocked",
    ".set fread_unlocked, fread",
    ".weak fwrite_unlocked",
    ".set fwrite_unlocked, fwrite",
    ".weak fflush_unlocked",
    ".set fflush_unlocked, fflush",
);

pub(super) unsafe fn stream_guard<'a>(p: *const c_void) -> Option<Guard<'a>> {
    unsafe { file(p) }.map(|f| f.lock.hold())
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flockfile(p: *const c_void) {
    if let Some(f) = unsafe { file(p) } {
        f.lock.manual();
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ftrylockfile(p: *const c_void) -> i32 {
    if unsafe { file(p) }.is_some_and(|f| f.lock.try_manual()) {
        0
    } else {
        1
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn funlockfile(p: *const c_void) {
    if let Some(f) = unsafe { file(p) } {
        f.lock.release();
    }
}

core::arch::global_asm!(
    ".weak _IO_getc, _IO_putc, _IO_getc_unlocked, _IO_putc_unlocked, _IO_feof_unlocked, _IO_ferror_unlocked",
    ".set _IO_getc,getc",
    ".set _IO_putc,putc",
    ".set _IO_getc_unlocked,__velc_raw_fgetc",
    ".set _IO_putc_unlocked,__velc_raw_fputc",
    ".set _IO_feof_unlocked,feof",
    ".set _IO_ferror_unlocked,ferror",
);

#[unsafe(no_mangle)]
unsafe extern "C" fn getw(stream: *const c_void) -> c_int {
    let mut value: c_int = 0;
    let count = unsafe {
        fread(
            ptr::from_mut(&mut value).cast(),
            core::mem::size_of::<c_int>(),
            1,
            stream,
        )
    };
    super::io_verified::word_input(count, value)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn putw(value: c_int, stream: *const c_void) -> c_int {
    let count = unsafe {
        fwrite(
            ptr::from_ref(&value).cast(),
            core::mem::size_of::<c_int>(),
            1,
            stream,
        )
    };
    super::io_verified::word_output(count)
}

core::arch::global_asm!(".protected __uflow, __overflow");

// Native legacy calls are unlocked. __uflow requires an exhausted input
// window; neither entry interprets a foreign FILE object layout.
#[unsafe(no_mangle)]
unsafe extern "C" fn __uflow(stream: *const c_void) -> c_int {
    unsafe { __velc_raw_getc(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __overflow(stream: *const c_void, c: c_int) -> c_int {
    unsafe { __velc_raw_putc(c, stream) }
}

// Static-only musl compatibility helper. Public stream opens retain mode_scan.
/// # Safety
/// The caller must supply a readable NUL-terminated C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __fmodeflags(mode: *const u8) -> i32 {
    unsafe { super::output_bounds::raw_mode_flags(mode, Ghost::assume_new()) }.flags
}
