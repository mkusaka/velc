//! Queries of a stream and direct access to its buffer. As in the reference
//! only fgetln locks: the caller serializes the others.
use super::*;

#[unsafe(no_mangle)]
unsafe extern "C" fn __freading(p: *const c_void) -> i32 {
    let f = unsafe { file(p) };
    i32::from(f.has(F_NOWR) || f.reads())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __fwriting(p: *const c_void) -> i32 {
    let f = unsafe { file(p) };
    i32::from(f.has(F_NORD) || f.writes())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadable(p: *const c_void) -> i32 {
    i32::from(!unsafe { file(p) }.has(F_NORD))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __fwritable(p: *const c_void) -> i32 {
    i32::from(!unsafe { file(p) }.has(F_NOWR))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __flbf(p: *const c_void) -> i32 {
    i32::from(unsafe { file(p) }.line_byte.get() >= 0)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __fbufsize(p: *const c_void) -> usize {
    unsafe { file(p) }.capacity()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __fpending(p: *const c_void) -> usize {
    unsafe { file(p) }.pending()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadahead(p: *const c_void) -> usize {
    unsafe { file(p) }.unread()
}
/// The unread bytes in the buffer, valid until the next operation. `size` is
/// left alone if there are none.
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadptr(p: *const c_void, size: *mut usize) -> *const u8 {
    let f = unsafe { file(p) };
    if f.unread() == 0 {
        return ptr::null();
    }
    unsafe { size.write(f.unread()) };
    f.front()
}
/// Skip bytes of the window. More than it has only empty it.
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadptrinc(p: *const c_void, n: usize) {
    unsafe { file(p) }.skip(n);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __fseterr(p: *const c_void) {
    unsafe { file(p) }.raise(F_ERR);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __fpurge(p: *const c_void) -> i32 {
    let f = unsafe { file(p) };
    f.stop_writing();
    f.stop_reading();
    0
}
core::arch::global_asm!(".weak fpurge", ".set fpurge,__fpurge");
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __fsetlocking(_stream: *const u8, _mode: i32) -> (r: i32)
    ensures r == 0,
{
    // As in pinned musl, this compatibility entry does not change locking.
    0
}
}
#[unsafe(no_mangle)]
extern "C" fn _flushlbf() {
    unsafe { fflush(ptr::null()) };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn setlinebuf(p: *const c_void) {
    unsafe { setvbuf(p, ptr::null_mut(), 1, 0) };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn setbuffer(p: *const c_void, buf: *mut u8, size: usize) {
    unsafe { setvbuf(p, buf, if buf.is_null() { 2 } else { 0 }, size) };
}

/// The line is in the buffer, or in storage of the stream if it was not
/// contiguous there. Either is valid until the next operation.
#[unsafe(no_mangle)]
unsafe extern "C" fn fgetln(stream: *const c_void, len: *mut usize) -> *mut u8 {
    let (f, _guard) = unsafe { locked(stream) };
    unsafe { __velc_raw_ungetc(get_byte(f), stream) };
    let start = f.front();
    // SAFETY: the bytes are not used after this.
    let line = crate::lines_math::delimiter_span(unsafe { f.buffer() }.peek(), b'\n');
    if let (n, true) = line {
        f.skip(n);
        unsafe { len.write(n) };
        return start;
    }
    let mut size = 0;
    let n = unsafe { __velc_raw_getdelim(f.line.as_ptr(), &raw mut size, NEWLINE, stream) };
    if n <= 0 {
        return ptr::null_mut();
    }
    unsafe { len.write(n as usize) };
    f.line.get()
}
