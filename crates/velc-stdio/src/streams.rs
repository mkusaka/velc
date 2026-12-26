//! Streams with the state machine of musl. The cursors into the buffer are
//! null while a stream does not read or does not write, and every kind of
//! stream supplies its own transfer functions, which see and change the same
//! cursors. The buffer itself is in `buffer`, whose code is proved.
use super::buffer::{Buffer, Received, given, wanted};
use super::buffer_math::{UNGET, buffer_plan, byte_orientation, choose_orientation};
use super::lines_math::{
    delimiter_span, fresh_equal, line_admits, line_growth, line_window, whole_lines,
};
use super::output_bounds::{O_APPEND, RD, WR, cstr_len, io_count, mode_scan, read_line};
use super::seek_math::{logical_position, relative, reopen_status, seek_origin, tell_origin};
use super::stream_lock::{Guard, Lock, alone};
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
use core::cell::{Cell, UnsafeCell};
use core::ffi::{c_int, c_void};
use core::mem::MaybeUninit;
use core::ptr;
use core::sync::atomic::{AtomicPtr, Ordering};
use vstd::prelude::Ghost;

const EBUSY: i64 = 16;
const EINVAL: i32 = 22;
const ENOMEM: i32 = 12;
const EBADF: i32 = 9;
const EOVERFLOW: i32 = 75;

unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(path: *const core::ffi::c_char, flags: i32, ...) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: i32) -> i32;
    fn lseek(fd: i32, offset: i64, whence: i32) -> i64;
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

const F_PERM: u32 = 1;
const F_NORD: u32 = 4;
const F_NOWR: u32 = 8;
const F_EOF: u32 = 16;
const F_ERR: u32 = 32;
/// setvbuf was called, so stdout keeps its line mode.
const F_SVB: u32 = 64;
const F_APP: u32 = 128;
const BUFSIZ: usize = 1024;
const NEWLINE: i32 = b'\n' as i32;

/// How a kind of stream moves bytes. `write` sends the pending output before
/// its own bytes and returns how many of the latter it took.
pub(super) struct Backend {
    read: fn(&File, *mut u8, usize) -> usize,
    write: fn(&File, *const u8, usize) -> usize,
    seek: fn(&File, i64, i32) -> i64,
    close: fn(&File) -> i32,
}
const PLAIN: Backend = Backend {
    read: fd_read,
    write: fd_write,
    seek: |f, off, whence| unsafe { lseek(f.fd.get(), off, whence) },
    close: |f| unsafe { close(f.fd.get()) },
};
// The public streams start with these, and rustc exports what the first value of
// an exported static refers to. They get names that can be hidden.
#[unsafe(export_name = "__velc_stream_descriptor")]
static DESCRIPTOR: Backend = PLAIN;
/// Standard output until its first write, which looks for a terminal.
#[unsafe(export_name = "__velc_stream_first_write")]
static FIRST_WRITE: Backend = Backend {
    write: probing_write,
    ..PLAIN
};

#[repr(C)]
pub(super) struct File {
    lock: Lock,
    flags: Cell<u32>,
    fd: Cell<i32>,
    pipe_pid: Cell<i32>,
    /// Negative for a byte stream, positive for a wide one.
    mode: Cell<i32>,
    /// Encoding of a wide stream, fixed by the first fwide.
    encoding: Cell<Encoding>,
    /// The byte that writes the buffer, or -1.
    line_byte: Cell<i32>,
    buffer: UnsafeCell<Buffer>,
    backend: Cell<&'static Backend>,
    /// State of the backend.
    cookie: Cell<*mut c_void>,
    next: Cell<*mut File>,
    /// The last line of fgetln that was not contiguous in the buffer.
    line: Cell<*mut u8>,
}
// Ordinary access holds the reentrant lock of the stream. The caller must
// serialize unlocked operations and all lifetime changes, as C requires.
unsafe impl Sync for File {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Undecided,
    Bytes,
    Utf8,
}

struct Bytes<const N: usize>(UnsafeCell<[u8; N]>);
// Accessed only under the lock of the stream that owns it.
unsafe impl<const N: usize> Sync for Bytes<N> {}
impl<const N: usize> Bytes<N> {
    const fn buffer(&self) -> *mut u8 {
        self.0.get().cast::<u8>().wrapping_add(UNGET)
    }
}
#[unsafe(export_name = "__velc_stdin_buffer")]
static STDIN_BYTES: Bytes<{ BUFSIZ + UNGET }> = Bytes(UnsafeCell::new([0; BUFSIZ + UNGET]));
#[unsafe(export_name = "__velc_stdout_buffer")]
static STDOUT_BYTES: Bytes<{ BUFSIZ + UNGET }> = Bytes(UnsafeCell::new([0; BUFSIZ + UNGET]));
#[unsafe(export_name = "__velc_stderr_buffer")]
static STDERR_BYTES: Bytes<UNGET> = Bytes(UnsafeCell::new([0; UNGET]));

#[unsafe(export_name = "__velc_stdin_data")]
static INPUT: File = {
    // SAFETY: only this stream uses its array.
    let buffer = unsafe { Buffer::new(STDIN_BYTES.buffer(), BUFSIZ) };
    let mut f = File::new(0, F_PERM | F_NOWR, &DESCRIPTOR, buffer);
    // Visible in __flbf, and when freopen makes the stream writable.
    f.line_byte = Cell::new(0);
    f
};
#[unsafe(export_name = "__velc_stdout_data")]
pub(super) static OUTPUT: File = {
    // SAFETY: only this stream uses its array.
    let buffer = unsafe { Buffer::new(STDOUT_BYTES.buffer(), BUFSIZ) };
    let mut f = File::new(1, F_PERM | F_NORD, &FIRST_WRITE, buffer);
    f.line_byte = Cell::new(NEWLINE);
    f
};
#[unsafe(export_name = "__velc_stderr_data")]
static ERROR: File = {
    // SAFETY: only this stream uses its array.
    let buffer = unsafe { Buffer::new(STDERR_BYTES.buffer(), 0) };
    File::new(2, F_PERM | F_NORD, &DESCRIPTOR, buffer)
};
#[unsafe(no_mangle)]
static stdin: &File = &INPUT;
#[unsafe(no_mangle)]
static stdout: &File = &OUTPUT;
#[unsafe(no_mangle)]
static stderr: &File = &ERROR;

impl File {
    const fn new(fd: i32, flags: u32, backend: &'static Backend, buffer: Buffer) -> Self {
        Self {
            lock: Lock::new(),
            flags: Cell::new(flags),
            fd: Cell::new(fd),
            pipe_pid: Cell::new(0),
            mode: Cell::new(0),
            encoding: Cell::new(Encoding::Undecided),
            line_byte: Cell::new(-1),
            buffer: UnsafeCell::new(buffer),
            backend: Cell::new(backend),
            cookie: Cell::new(ptr::null_mut()),
            next: Cell::new(ptr::null_mut()),
            line: Cell::new(ptr::null_mut()),
        }
    }
    /// Run with a stream over a descriptor that exists only for this call.
    pub(super) fn borrowed<T>(fd: i32, run: impl FnOnce(&Self) -> T) -> T {
        let mut reserve = [MaybeUninit::<u8>::uninit(); UNGET];
        let end = reserve.as_mut_ptr().wrapping_add(UNGET).cast();
        // SAFETY: the array lives as long as the stream.
        let buffer = unsafe { Buffer::new(end, 0) };
        run(&Self::new(fd, 0, &DESCRIPTOR, buffer))
    }
    /// The buffer of the stream.
    ///
    /// # Safety
    /// The result, and what is borrowed from it, is not used any more when
    /// anything else uses the buffer of this stream. That includes a function
    /// of the program that runs meanwhile.
    #[allow(clippy::mut_from_ref)]
    #[inline(always)]
    unsafe fn buffer(&self) -> &mut Buffer {
        // SAFETY: the lock of the stream or the C caller serializes access.
        unsafe { &mut *self.buffer.get() }
    }
    fn has(&self, flag: u32) -> bool {
        self.flags.get() & flag != 0
    }
    fn raise(&self, flag: u32) {
        self.flags.set(self.flags.get() | flag);
    }
    fn clear(&self, flag: u32) {
        self.flags.set(self.flags.get() & !flag);
    }
    pub(super) fn failed(&self) -> bool {
        self.has(F_ERR)
    }
    pub(super) fn writes(&self) -> bool {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.writing()
    }
    #[inline(always)]
    fn reads(&self) -> bool {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.reading()
    }
    #[inline(always)]
    fn unread(&self) -> usize {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.unread()
    }
    #[inline(always)]
    fn pending(&self) -> usize {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.pending()
    }
    #[inline(always)]
    fn room(&self) -> usize {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.room()
    }
    #[inline(always)]
    fn capacity(&self) -> usize {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.capacity()
    }
    #[inline(always)]
    fn front(&self) -> *mut u8 {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.front()
    }
    #[inline(always)]
    fn next_byte(&self) -> Option<u8> {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.next()
    }
    #[inline(always)]
    fn put(&self, c: u8) -> bool {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.put(c)
    }
    #[inline(always)]
    fn skip(&self, n: usize) {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.skip(n);
    }
    #[inline(always)]
    fn start_reading(&self) {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.start_reading()
    }
    #[inline(always)]
    fn start_writing(&self) {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.start_writing()
    }
    #[inline(always)]
    fn stop_reading(&self) {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.stop_reading()
    }
    #[inline(always)]
    fn stop_writing(&self) {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.stop_writing()
    }
    #[inline(always)]
    fn unbuffered(&self) {
        // SAFETY: the reference is gone at the return.
        unsafe { self.buffer() }.unbuffered()
    }
    /// Move at most `n` unread bytes to `dst`.
    ///
    /// # Safety
    /// `dst` has room for `n` bytes, which are not in the buffer.
    unsafe fn take(&self, dst: *mut u8, n: usize) -> usize {
        // SAFETY: the caller's promise. The reference is gone at the return.
        unsafe { self.buffer().take(dst, n, wanted(dst, n)) }.0
    }
    /// Add `n` bytes to the pending ones if there is room for all of them.
    ///
    /// # Safety
    /// They are readable, have a value and are not in the buffer.
    #[inline(always)]
    unsafe fn append(&self, p: *const u8, n: usize) -> bool {
        // SAFETY: the caller's promise. The reference is gone at the return.
        unsafe { self.buffer().append(p, n, given(p, n)) }
    }
    /// Keep what a read says about the file.
    fn note(&self, state: Received) {
        match state {
            Received::Some => {}
            Received::End => self.raise(F_EOF),
            Received::Failure => self.raise(F_ERR),
        }
    }
    fn write(&self, p: *const u8, n: usize) -> usize {
        (self.backend.get().write)(self, p, n)
    }
    fn write_pending(&self) {
        self.write(ptr::null(), 0);
    }
    fn seek(&self, off: i64, whence: i32) -> i64 {
        (self.backend.get().seek)(self, off, whence)
    }
    /// Give the bytes that were read ahead back to the file.
    fn return_unread(&self) {
        let n = self.unread();
        if n != 0 {
            self.seek(-(n as i64), 1);
        }
    }
    /// For backends that take one block at a time: send the pending output
    /// alone. False if it was not taken completely.
    fn send_pending(&self) -> bool {
        // SAFETY: the reference is gone after this.
        let (p, n) = unsafe { self.buffer() }.hand_over();
        n == 0 || self.write(p, n) >= n
    }
}
unsafe fn bytes<'a>(p: *const u8, n: usize) -> &'a [u8] {
    if n == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(p, n) }
    }
}
// Safety: p is a live velc FILE, including the standard ones.
unsafe fn file<'a>(p: *const c_void) -> &'a File {
    unsafe { &*p.cast::<File>() }
}
pub(super) unsafe fn locked<'a>(p: *const c_void) -> (&'a File, Guard<'a>) {
    let f = unsafe { file(p) };
    (f, f.lock.hold())
}
/// Call the unlocked function with the stream locked. Without threads this is
/// only the call, and nothing is saved for the other case.
macro_rules! with_lock {
    ($stream:ident, $raw:ident($($arg:ident: $type:ty),* $(,)?) -> $result:ty) => {{
        #[inline(never)]
        unsafe extern "C" fn shared($($arg: $type),*) -> $result {
            let _locked = unsafe { locked($stream) };
            unsafe { $raw($($arg),*) }
        }
        if alone() {
            unsafe { $raw($($arg),*) }
        } else {
            unsafe { shared($($arg),*) }
        }
    }};
}

/// Start reading. False if the stream cannot give more bytes.
fn to_read(f: &File) -> bool {
    f.mode.set(byte_orientation(f.mode.get()));
    if f.pending() != 0 {
        f.write_pending();
    }
    if f.has(F_NORD) {
        f.stop_writing();
        f.raise(F_ERR);
        return false;
    }
    f.start_reading();
    !f.has(F_EOF)
}
/// Start writing. False if the stream does not write.
fn to_write(f: &File) -> bool {
    f.mode.set(byte_orientation(f.mode.get()));
    if f.has(F_NOWR) {
        f.raise(F_ERR);
        return false;
    }
    f.start_writing();
    true
}
/// Read past the end of the window, which must be empty.
#[inline(never)]
fn underflow(f: &File) -> i32 {
    let mut c = 0;
    if to_read(f) && (f.backend.get().read)(f, &raw mut c, 1) == 1 {
        i32::from(c)
    } else {
        -1
    }
}
#[inline(never)]
fn overflow(f: &File, c: u8) -> i32 {
    if !f.writes() && !to_write(f) {
        return -1;
    }
    if i32::from(c) != f.line_byte.get() && f.put(c) {
        return i32::from(c);
    }
    if f.write(&raw const c, 1) == 1 {
        i32::from(c)
    } else {
        -1
    }
}
#[inline(always)]
fn get_byte(f: &File) -> i32 {
    match f.next_byte() {
        Some(c) => i32::from(c),
        None => underflow(f),
    }
}
#[inline(always)]
fn put_byte(f: &File, c: u8) -> i32 {
    // `put` tests the room again, which the compiler drops.
    if f.room() == 0 || i32::from(c) == f.line_byte.get() || !f.put(c) {
        return overflow(f, c);
    }
    i32::from(c)
}
/// Put bytes back in front of the read window: all of them or none.
fn push_back(f: &File, text: &[u8]) -> bool {
    // SAFETY: the reference is gone after this.
    let pushed = unsafe { f.buffer() }.push_back(text);
    if pushed {
        f.clear(F_EOF);
    }
    pushed
}
/// Write `n` bytes. Returns how many of them were taken.
#[inline(always)]
pub(super) fn output(f: &File, p: *const u8, n: usize) -> usize {
    // Without a buffer, as before the first write, there is no room.
    // SAFETY: the bytes of the C caller, which are not in the buffer.
    if n != 0 && f.line_byte.get() < 0 && unsafe { f.append(p, n) } {
        return n;
    }
    output_any(f, p, n)
}
#[inline(never)]
fn output_any(f: &File, mut p: *const u8, mut n: usize) -> usize {
    if !f.writes() && !to_write(f) {
        return 0;
    }
    if n > f.room() {
        return f.write(p, n);
    }
    let mut lines = 0;
    if f.line_byte.get() >= 0 {
        lines = whole_lines(unsafe { bytes(p, n) });
        if lines != 0 {
            let sent = f.write(p, lines);
            if sent < lines {
                return sent;
            }
            p = p.wrapping_add(lines);
            n -= lines;
        }
    }
    // SAFETY: as in `output`.
    if unsafe { f.append(p, n) } {
        lines + n
    } else {
        // setvbuf may have replaced the buffer by a smaller one.
        lines + f.write(p, n)
    }
}
fn flush(f: &File) -> c_int {
    if f.pending() != 0 {
        f.write_pending();
        if !f.writes() {
            return -1;
        }
    }
    f.return_unread();
    f.stop_writing();
    f.stop_reading();
    0
}

#[unsafe(export_name = "__velc_stream_read")]
fn fd_read(f: &File, dst: *mut u8, n: usize) -> usize {
    // SAFETY: `dst` has room for `n` bytes, and `n` is not zero. The reference
    // is gone after this.
    let (state, got, ..) = unsafe { f.buffer().receive(f.fd.get(), dst, n, wanted(dst, n)) };
    f.note(state);
    got
}
#[unsafe(export_name = "__velc_stream_write")]
fn fd_write(f: &File, p: *const u8, n: usize) -> usize {
    // SAFETY: the bytes of the C caller. The reference is gone after this.
    match unsafe { f.buffer().send(f.fd.get(), p, n, given(p, n)) }.0 {
        Ok(()) => n,
        Err(sent) => {
            f.raise(F_ERR);
            sent
        }
    }
}
#[unsafe(export_name = "__velc_stream_probe")]
fn probing_write(f: &File, p: *const u8, n: usize) -> usize {
    f.backend.set(&DESCRIPTOR);
    if !f.has(F_SVB) && !terminal(f.fd.get()) {
        f.line_byte.set(-1);
    }
    fd_write(f, p, n)
}

/// A system call by its x86_64 number, without touching errno.
fn kernel(number: i64, fd: i32, second: i64, third: i64) -> i64 {
    let ret: i64;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("syscall",inlateout("rax") number=>ret,
            in("rdi") i64::from(fd),in("rsi") second,in("rdx") third,
            lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            use crate::arch::Word;
            ret = crate::arch::syscall(
                Word::word(number),
                Word::word(i64::from(fd)),
                Word::word(second),
                Word::word(third),
                0,
                0,
                0,
            ) as _;
        }
    }
    ret
}
fn fcntl(fd: i32, command: i64, argument: i32) -> i64 {
    kernel(72, fd, command, i64::from(argument))
}
const F_SETFD: i64 = 2;
const F_GETFL: i64 = 3;
const F_SETFL: i64 = 4;
const O_CLOEXEC: i32 = 0o2000000;
fn terminal(fd: i32) -> bool {
    let mut size = [0u16; 4];
    kernel(16, fd, 0x5413, size.as_mut_ptr().expose_provenance() as i64) == 0
}

static REGISTRY: Lock = Lock::new();
static HEAD: AtomicPtr<File> = AtomicPtr::new(ptr::null_mut());
/// The open streams other than the standard ones. The caller holds REGISTRY.
fn streams<'a>() -> impl Iterator<Item = &'a File> {
    let mut at = HEAD.load(Ordering::Relaxed);
    core::iter::from_fn(move || {
        let f = unsafe { at.as_ref() }?;
        at = f.next.get();
        Some(f)
    })
}
fn link(p: *mut File) -> *mut c_void {
    let _guard = REGISTRY.hold();
    unsafe { (*p).next.set(HEAD.load(Ordering::Relaxed)) };
    HEAD.store(p, Ordering::Relaxed);
    p.cast()
}
fn unlink(f: &File) {
    let _guard = REGISTRY.hold();
    let next = f.next.get();
    if ptr::eq(HEAD.load(Ordering::Relaxed), f) {
        HEAD.store(next, Ordering::Relaxed);
    } else if let Some(before) = streams().find(|q| ptr::eq(q.next.get(), f)) {
        before.next.set(next);
    }
}

// Called directly by the normal exit path, after user/fini callbacks. Every
// lock stays taken, so no other thread adds output that would be lost.
core::arch::global_asm!(
    ".hidden __velc_stdio_exit, __velc_stdin_buffer, __velc_stdout_buffer, __velc_stderr_buffer",
    ".hidden __velc_stream_descriptor, __velc_stream_first_write",
    ".hidden __velc_stream_read, __velc_stream_write, __velc_stream_probe",
);
#[unsafe(no_mangle)]
extern "C" fn __velc_stdio_exit() {
    REGISTRY.manual();
    for f in streams().chain([&INPUT, &OUTPUT, &ERROR]) {
        f.lock.manual();
        if f.pending() != 0 {
            f.write_pending();
        }
        f.return_unread();
    }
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

/// Formatted output to a stream without a buffer uses a temporary one, so one
/// call is one write as long as the text is short. Returns the result of `run`,
/// or -1 if output failed.
pub(super) fn formatted(f: &File, run: impl FnOnce() -> i32) -> i32 {
    let mut own = MaybeUninit::<[u8; UNGET + 80]>::uninit();
    let earlier = f.flags.get() & F_ERR;
    f.clear(F_ERR);
    let saved = (f.capacity() == 0).then(|| {
        let start = own.as_mut_ptr().cast::<u8>().wrapping_add(UNGET);
        // SAFETY: `own` is there until the end, when the old buffer is back.
        unsafe { core::mem::replace(f.buffer(), Buffer::new(start, 80)) }
    });
    let writes = f.writes() || to_write(f);
    let mut r = if writes { run() } else { -1 };
    if let Some(buffer) = saved {
        f.write_pending();
        if !f.writes() {
            r = -1;
        }
        // SAFETY: the reference is gone after this.
        unsafe { *f.buffer() = buffer };
        f.stop_writing();
        if writes {
            f.stop_reading();
        }
    }
    if f.failed() {
        r = -1;
    }
    f.raise(earlier);
    r
}

unsafe extern "C" fn __velc_raw_ungetc(c: i32, stream: *const c_void) -> i32 {
    if c == -1 {
        return -1;
    }
    let f = unsafe { file(stream) };
    if !f.reads() {
        to_read(f);
    }
    if push_back(f, &[c as u8]) {
        i32::from(c as u8)
    } else {
        -1
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ungetc(c: i32, stream: *const c_void) -> i32 {
    let _locked = unsafe { locked(stream) };
    unsafe { __velc_raw_ungetc(c, stream) }
}
// The scanners read bytes below the orientation.
core::arch::global_asm!(".hidden __velc_wscan_start, __velc_wscan_get, __velc_wscan_unget");
/// Prepare to read. Zero if the stream cannot, but not at its end.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_wscan_start(p: *const c_void) -> i32 {
    let f = unsafe { file(p) };
    if !f.reads() {
        to_read(f);
    }
    i32::from(f.reads())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_wscan_get(p: *const c_void) -> i32 {
    get_byte(unsafe { file(p) })
}
/// Return the byte that was read last. Unlike ungetc this keeps the status.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_wscan_unget(c: i32, p: *const c_void) {
    // SAFETY: the reference is gone after this.
    unsafe { file(p).buffer() }.push_back(&[c as u8]);
}

unsafe extern "C" fn __velc_raw_getdelim(
    line: *mut *mut u8,
    cap: *mut usize,
    delim: i32,
    stream: *const c_void,
) -> isize {
    let f = unsafe { file(stream) };
    let refuse = |e| {
        f.mode.set(byte_orientation(f.mode.get()));
        f.raise(F_ERR);
        fail(e, -1)
    };
    if line.is_null() || cap.is_null() {
        return refuse(EINVAL);
    }
    let (mut p, mut room) = unsafe { (*line, *cap) };
    if p.is_null() {
        room = 0;
        unsafe { *cap = 0 };
    }
    let mut i = 0;
    loop {
        // SAFETY: the bytes are not used after this.
        let (k, found) = delimiter_span(unsafe { f.buffer() }.peek(), delim as u8);
        let Some((min, wanted)) = line_growth(i, k, room, found) else {
            return refuse(ENOMEM);
        };
        if min != 0 {
            let mut size = wanted;
            let mut grown = unsafe { realloc(p.cast(), size) };
            if grown.is_null() {
                size = min;
                grown = unsafe { realloc(p.cast(), size) };
            }
            if grown.is_null() {
                // As much as fits leaves the buffer. There, i <= room <= i + k.
                unsafe { f.take(p.wrapping_add(i), room - i) };
                return refuse(ENOMEM);
            }
            p = grown.cast();
            room = size;
            unsafe {
                *line = p;
                *cap = room;
            }
        }
        unsafe { f.take(p.add(i), k) };
        i += k;
        if found {
            break;
        }
        let c = get_byte(f);
        if c < 0 {
            if i == 0 || !f.has(F_EOF) {
                return -1;
            }
            break;
        }
        if !line_admits(i, room) {
            // The next round makes room for it.
            push_back(f, &[c as u8]);
        } else {
            unsafe { p.add(i).write(c as u8) };
            i += 1;
            if fresh_equal(c as u8, delim) {
                break;
            }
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
    with_lock!(
        stream,
        __velc_raw_getdelim(
            line: *mut *mut u8,
            cap: *mut usize,
            delim: i32,
            stream: *const c_void,
        ) -> isize
    )
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getline(
    line: *mut *mut u8,
    cap: *mut usize,
    stream: *const c_void,
) -> isize {
    unsafe { getdelim(line, cap, NEWLINE, stream) }
}
core::arch::global_asm!(".weak __getdelim", ".set __getdelim, getdelim");

/// Whole items in the first `done` of `n = size * count` bytes.
#[inline(always)]
fn items(done: usize, n: usize, size: usize, count: usize) -> usize {
    // Out of line, or the compiler computes the count with the division too.
    if done == n && n != 0 {
        count
    } else {
        partial(done, size)
    }
}
#[cold]
#[inline(never)]
fn partial(done: usize, size: usize) -> usize {
    done.checked_div(size).unwrap_or(0)
}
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
    items(output(unsafe { file(stream) }, p.cast(), n), n, size, count)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fwrite(
    p: *const c_void,
    size: usize,
    count: usize,
    stream: *const c_void,
) -> usize {
    with_lock!(
        stream,
        __velc_raw_fwrite(
            p: *const c_void,
            size: usize,
            count: usize,
            stream: *const c_void,
        ) -> usize
    )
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
    let f = unsafe { file(stream) };
    f.mode.set(byte_orientation(f.mode.get()));
    let p = p.cast::<u8>();
    let mut used = unsafe { f.take(p, n) };
    while used < n {
        if !to_read(f) {
            break;
        }
        let got = (f.backend.get().read)(f, p.wrapping_add(used), n - used);
        if got == 0 {
            break;
        }
        used += got;
    }
    items(used, n, size, count)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fread(
    p: *mut c_void,
    size: usize,
    count: usize,
    stream: *const c_void,
) -> usize {
    with_lock!(
        stream,
        __velc_raw_fread(p: *mut c_void, size: usize, count: usize, stream: *const c_void) -> usize
    )
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_ferror(stream: *const c_void) -> c_int {
    c_int::from(unsafe { file(stream) }.failed())
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferror(stream: *const c_void) -> c_int {
    let _locked = unsafe { locked(stream) };
    unsafe { __velc_raw_ferror(stream) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_feof(stream: *const c_void) -> c_int {
    c_int::from(unsafe { file(stream) }.has(F_EOF))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn feof(stream: *const c_void) -> c_int {
    let _locked = unsafe { locked(stream) };
    unsafe { __velc_raw_feof(stream) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_clearerr(stream: *const c_void) {
    unsafe { file(stream) }.clear(F_EOF | F_ERR);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn clearerr(stream: *const c_void) {
    let _locked = unsafe { locked(stream) };
    unsafe { __velc_raw_clearerr(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fflush(stream: *const c_void) -> c_int {
    if !stream.is_null() {
        return flush(unsafe { file(stream) });
    }
    let mut r = 0;
    for f in [&OUTPUT, &ERROR] {
        let _guard = f.lock.hold();
        r |= flush(f);
    }
    let _registry = REGISTRY.hold();
    for f in streams() {
        let _guard = f.lock.hold();
        if f.pending() != 0 {
            r |= flush(f);
        }
    }
    r
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fflush(stream: *const c_void) -> c_int {
    let _locked = (!stream.is_null()).then(|| unsafe { locked(stream) });
    unsafe { __velc_raw_fflush(stream) }
}

/// The caller's buffer must have the size it gives. As in the reference, the
/// call is not refused later, allocates nothing, and does not lock.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setvbuf(
    stream: *const c_void,
    buf: *mut u8,
    mode: c_int,
    size: usize,
) -> c_int {
    let f = unsafe { file(stream) };
    f.line_byte.set(-1);
    let Some((replace, size, line)) = buffer_plan(mode, !buf.is_null(), size, f.capacity()) else {
        return -1;
    };
    if replace {
        // SAFETY: the C caller gives its array, with the reserve at the start.
        unsafe { f.buffer().replace(buf.wrapping_add(UNGET), size) };
    } else if size == 0 {
        f.unbuffered();
    }
    if line {
        f.line_byte.set(NEWLINE);
    }
    f.raise(F_SVB);
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setbuf(stream: *const c_void, buf: *mut u8) {
    unsafe { setvbuf(stream, buf, if buf.is_null() { 2 } else { 0 }, BUFSIZ) };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fileno(stream: *const c_void) -> c_int {
    let fd = unsafe { file(stream) }.fd.get();
    if fd < 0 { fail(EBADF, -1) } else { fd }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fileno(stream: *const c_void) -> c_int {
    let _locked = unsafe { locked(stream) };
    unsafe { __velc_raw_fileno(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fputs(s: *const u8, stream: *const c_void) -> c_int {
    let n = unsafe { cstr_len(s, usize::MAX, Ghost::assume_new()) };
    if output(unsafe { file(stream) }, s, n) == n {
        0
    } else {
        -1
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputs(s: *const u8, stream: *const c_void) -> c_int {
    with_lock!(
        stream,
        __velc_raw_fputs(s: *const u8, stream: *const c_void) -> c_int
    )
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn puts(s: *const u8) -> c_int {
    let f = &OUTPUT;
    let _guard = f.lock.hold();
    if unsafe { __velc_raw_fputs(s, ptr::from_ref(f).cast()) } < 0 || put_byte(f, b'\n') < 0 {
        -1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fputc(c: c_int, stream: *const c_void) -> c_int {
    put_byte(unsafe { file(stream) }, c as u8)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputc(c: c_int, stream: *const c_void) -> c_int {
    with_lock!(
        stream,
        __velc_raw_fputc(c: c_int, stream: *const c_void) -> c_int
    )
}
#[unsafe(no_mangle)]
extern "C" fn __velc_raw_putchar(c: c_int) -> c_int {
    put_byte(&OUTPUT, c as u8)
}
#[unsafe(no_mangle)]
pub extern "C" fn putchar(c: c_int) -> c_int {
    unsafe { fputc(c, ptr::from_ref(&OUTPUT).cast()) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_putc(c: c_int, stream: *const c_void) -> c_int {
    unsafe { __velc_raw_fputc(c, stream) }
}
// A section of its own: the compiler would merge it with fputc, and a program
// could no longer replace one without the other.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.putc")]
pub unsafe extern "C" fn putc(c: c_int, stream: *const c_void) -> c_int {
    unsafe { fputc(c, stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fgetc(stream: *const c_void) -> c_int {
    get_byte(unsafe { file(stream) })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetc(stream: *const c_void) -> c_int {
    with_lock!(stream, __velc_raw_fgetc(stream: *const c_void) -> c_int)
}
#[unsafe(no_mangle)]
extern "C" fn __velc_raw_getchar() -> c_int {
    get_byte(&INPUT)
}
#[unsafe(no_mangle)]
pub extern "C" fn getchar() -> c_int {
    unsafe { fgetc(ptr::from_ref(&INPUT).cast()) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_getc(stream: *const c_void) -> c_int {
    unsafe { __velc_raw_fgetc(stream) }
}
// Apart from fgetc for the same reason as putc.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.getc")]
pub unsafe extern "C" fn getc(stream: *const c_void) -> c_int {
    unsafe { fgetc(stream) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_raw_fgets(dst: *mut u8, cap: c_int, stream: *const c_void) -> *mut u8 {
    if cap <= 1 {
        let f = unsafe { file(stream) };
        f.mode.set(byte_orientation(f.mode.get()));
        if cap < 1 {
            return ptr::null_mut();
        }
        unsafe { dst.write(0) };
        return dst;
    }
    if unsafe { read_line(dst, cap as usize, stream.cast()) }.is_some() {
        dst
    } else {
        ptr::null_mut()
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgets(dst: *mut u8, cap: c_int, stream: *const c_void) -> *mut u8 {
    with_lock!(
        stream,
        __velc_raw_fgets(dst: *mut u8, cap: c_int, stream: *const c_void) -> *mut u8
    )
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
    // SAFETY: the window is not used when `take` changes it.
    let window = unsafe { f.buffer() }.peek();
    let n = line_window(0, window.len(), i, cap);
    let (n, found) = delimiter_span(window.get(..n).unwrap_or_default(), b'\n');
    (unsafe { f.take(dst.add(i), n) }, found)
}
pub(super) fn read_char_and_eof(f: &File) -> (i32, bool) {
    let c = get_byte(f);
    (c, c < 0 && f.has(F_EOF))
}

/// A stream, the state of its backend and its buffer in one allocation.
#[repr(C)]
struct Block<T> {
    file: File,
    state: T,
    bytes: [MaybeUninit<u8>; BUFSIZ + UNGET],
}
/// Allocate a stream with `extra` more bytes behind it. Null without memory.
fn create<T>(
    fd: i32,
    flags: u32,
    backend: &'static Backend,
    state: T,
    extra: usize,
) -> *mut Block<T> {
    let Some(size) = size_of::<Block<T>>().checked_add(extra) else {
        return fail(ENOMEM, ptr::null_mut());
    };
    let p = unsafe { malloc(size) }.cast::<Block<T>>();
    if !p.is_null() {
        unsafe {
            let buf = (&raw mut (*p).bytes).cast::<u8>().add(UNGET);
            (&raw mut (*p).state).write(state);
            let buffer = Buffer::new(buf, BUFSIZ);
            (&raw mut (*p).file).write(File::new(fd, flags, backend, buffer));
            (*p).file.cookie.set((&raw mut (*p).state).cast());
        }
    }
    p
}
/// Flags of a stream that may do what `access` says.
fn permissions(access: u8) -> u32 {
    (if access & RD == 0 { F_NORD } else { 0 }) | (if access & WR == 0 { F_NOWR } else { 0 })
}

#[unsafe(export_name = "__fdopen")]
pub unsafe extern "C" fn fdopen(fd: i32, mode: *const u8) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(mode, Ghost::assume_new()) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    let flags = permissions(m.access) | if m.append { F_APP } else { 0 };
    let p = create(fd, flags, &DESCRIPTOR, (), 0);
    if p.is_null() {
        return ptr::null_mut();
    }
    if m.cloexec {
        fcntl(fd, F_SETFD, 1);
    }
    if m.append {
        let old = fcntl(fd, F_GETFL, 0) as i32;
        if old & O_APPEND == 0 {
            fcntl(fd, F_SETFL, old | O_APPEND);
        }
    }
    if m.access & WR != 0 && terminal(fd) {
        unsafe { (*p).file.line_byte.set(NEWLINE) };
    }
    link(p.cast())
}
// The musl archive exposes a public weak alias and a hidden strong body.
core::arch::global_asm!(".hidden __fdopen", ".weak fdopen", ".set fdopen, __fdopen");

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fopen(path: *const u8, mode: *const u8) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(mode, Ghost::assume_new()) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    let fd = unsafe { open(path.cast(), m.flags, 0o666i32) };
    if fd < 0 {
        return ptr::null_mut();
    }
    let f = unsafe { fdopen(fd, mode) };
    if f.is_null() {
        kernel(3, fd, 0, 0);
    }
    f
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fclose(p: *mut c_void) -> c_int {
    let f = unsafe { file(p) };
    let result = {
        let flushed = {
            let _guard = f.lock.hold();
            flush(f)
        };
        // popen must not close a descriptor in its child that is already in
        // use for something else. The write above can wait for another thread,
        // which may need the registry.
        let pipe = (f.pipe_pid.get() != 0).then(|| REGISTRY.hold());
        let _guard = f.lock.hold();
        let result = flushed | (f.backend.get().close)(f);
        if pipe.is_some() {
            f.pipe_pid.set(0);
        }
        result
    };
    if !f.has(F_PERM) {
        // After this no traversal of the open streams can meet the stream.
        unlink(f);
        unsafe {
            free(f.line.get().cast());
            free(p);
        }
    }
    result
}

#[unsafe(no_mangle)]
#[inline(never)]
unsafe extern "C" fn __fseeko_unlocked(stream: *const c_void, off: i64, whence: i32) -> i32 {
    if !seek_origin(whence) {
        return fail(EINVAL, -1);
    }
    let f = unsafe { file(stream) };
    let Some(off) = relative(off, if whence == 1 { f.unread() as u64 } else { 0 }) else {
        return fail(EINVAL, -1);
    };
    if f.pending() != 0 {
        f.write_pending();
        if !f.writes() {
            return -1;
        }
    }
    f.stop_writing();
    if f.seek(off, whence) < 0 {
        return -1;
    }
    f.stop_reading();
    f.clear(F_EOF);
    0
}
#[unsafe(no_mangle)]
#[inline(never)]
unsafe extern "C" fn __fseeko(stream: *const c_void, off: i64, whence: i32) -> i32 {
    let _locked = unsafe { locked(stream) };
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
    let f = unsafe { file(stream) };
    let at = f.seek(0, tell_origin(f.pending(), f.has(F_APP)));
    if at < 0 {
        return at;
    }
    logical_position(at, f.unread() as u64, f.pending() as u64)
        .unwrap_or_else(|| fail(EOVERFLOW, -1))
}
#[unsafe(no_mangle)]
#[inline(never)]
unsafe extern "C" fn __ftello(stream: *const c_void) -> i64 {
    let _locked = unsafe { locked(stream) };
    unsafe { __ftello_unlocked(stream) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ftell(stream: *const c_void) -> core::ffi::c_long {
    // Both types are i64 in the supported LP64 ABI.
    unsafe { __ftello(stream) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rewind(stream: *const c_void) {
    let (f, _guard) = unsafe { locked(stream) };
    unsafe { __fseeko_unlocked(stream, 0, 0) };
    f.clear(F_ERR);
}
core::arch::global_asm!(
    ".hidden __fseeko, __ftello, __fseeko_unlocked, __ftello_unlocked",
    ".weak fseeko",
    ".set fseeko, __fseeko",
    ".weak ftello",
    ".set ftello, __ftello",
);

unsafe fn reopen(f: &File, path: *const u8, mode: *const u8) -> bool {
    let flags = unsafe { __fmodeflags(mode) };
    flush(f);
    if path.is_null() {
        if flags & O_CLOEXEC != 0 {
            fcntl(f.fd.get(), F_SETFD, 1);
        }
        let r = fcntl(f.fd.get(), F_SETFL, reopen_status(flags));
        if r < 0 {
            return fail(-r as i32, false);
        }
    } else {
        // The new stream lends its descriptor and its permissions.
        let p = unsafe { fopen(path, mode) };
        if p.is_null() {
            return false;
        }
        let other = unsafe { file(p) };
        if other.fd.get() == f.fd.get() {
            other.fd.set(-1);
        } else {
            let r = loop {
                let cloexec = i64::from(flags & O_CLOEXEC);
                let r = kernel(292, other.fd.get(), i64::from(f.fd.get()), cloexec);
                if r != -EBUSY {
                    break r;
                }
            };
            if r < 0 {
                errno(-r as i32);
                unsafe { fclose(p) };
                return false;
            }
        }
        f.flags.set(f.flags.get() & F_PERM | other.flags.get());
        f.backend.set(other.backend.get());
        unsafe { fclose(p) };
    }
    f.mode.set(0);
    f.encoding.set(Encoding::Undecided);
    true
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freopen(
    path: *const u8,
    mode: *const u8,
    stream: *mut c_void,
) -> *mut c_void {
    let ok = {
        let (f, _guard) = unsafe { locked(stream) };
        unsafe { reopen(f, path, mode) }
    };
    if ok {
        return stream;
    }
    unsafe { fclose(stream) };
    ptr::null_mut()
}

// The position is the first 8 of the 16 bytes of fpos_t.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetpos(stream: *const c_void, pos: *mut i64) -> i32 {
    let at = unsafe { __ftello(stream) };
    if at < 0 {
        return -1;
    }
    unsafe { pos.write(at) };
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fsetpos(stream: *const c_void, pos: *const i64) -> i32 {
    unsafe { __fseeko(stream, pos.read(), 0) }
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

#[unsafe(no_mangle)]
pub unsafe extern "C" fn flockfile(p: *const c_void) {
    unsafe { file(p) }.lock.manual();
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ftrylockfile(p: *const c_void) -> i32 {
    c_int::from(unsafe { file(p) }.lock.try_manual()) - 1
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn funlockfile(p: *const c_void) {
    unsafe { file(p) }.lock.release();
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
    if unsafe { fread((&raw mut value).cast(), size_of::<c_int>(), 1, stream) } != 0 {
        value
    } else {
        -1
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn putw(value: c_int, stream: *const c_void) -> c_int {
    unsafe { fwrite((&raw const value).cast(), size_of::<c_int>(), 1, stream) as c_int - 1 }
}

core::arch::global_asm!(".protected __uflow, __overflow");
#[unsafe(no_mangle)]
unsafe extern "C" fn __uflow(stream: *const c_void) -> c_int {
    underflow(unsafe { file(stream) })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __overflow(stream: *const c_void, c: c_int) -> c_int {
    overflow(unsafe { file(stream) }, c as u8)
}

/// # Safety
/// The caller must supply a readable NUL-terminated C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __fmodeflags(mode: *const u8) -> i32 {
    unsafe { super::output_bounds::raw_mode_flags(mode, Ghost::assume_new()) }.flags
}
