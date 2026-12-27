//! hooks: stdio crates/velc-stdio/src/standalone.rs
//! What the checks of stdio share: streams over files and functions, and the characters of a locale.
use crate::pbt::*;
use core::ffi::c_void;

pub type Reads = unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> isize;
pub type Writes = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> isize;
#[repr(C)]
pub struct Functions {
    pub read: Option<Reads>,
    pub write: Option<Writes>,
    pub seek: Option<Reads>,
    pub close: Option<Reads>,
}
unsafe extern "C" {
    fn setlocale(which: i32, name: *const u8) -> *const u8;
    fn fdopen(fd: i32, mode: *const u8) -> *mut c_void;
    fn setvbuf(f: *mut c_void, at: *mut u8, mode: i32, n: usize) -> i32;
    fn fflush(f: *mut c_void) -> i32;
    pub fn fopencookie(data: *mut c_void, mode: *const u8, io: Functions) -> *mut c_void;
    pub fn fclose(f: *mut c_void) -> i32;
}

/// The locale of the process is C.UTF-8 or C.
pub unsafe fn locale(utf: bool) {
    unsafe { assert!(!setlocale(6, if utf { c"C.UTF-8" } else { c"C" }.as_ptr().cast()).is_null()) }
}
/// A number of 32 bits, often one next to the end of a range of characters.
pub fn some_char(d: &mut Draw) -> i32 {
    let r = d.raw();
    match r % 4 {
        0 => (r >> 8) as i32 & 0x7f,
        1 => (r >> 8) as i32 % 0x12_0000,
        2 => (r >> 8) as i32,
        _ => d.pick(&[
            0, 0x7f, 0x80, 0xff, 0x7ff, 0x800, 0xd7ff, 0xd800, 0xdf7f, 0xdf80, 0xdfff, 0xe000, 0xffff, 0x1_0000,
            0x10_ffff, 0x11_0000, -1, i32::MIN, i32::MAX,
        ]),
    }
}
/// The bytes of a character: UTF-8, or in the C locale ASCII and 128 units for the other bytes.
pub fn encoded(c: i32, utf: bool) -> Option<([u8; 4], usize)> {
    let low = |shift: i32| 0x80 | (c >> shift & 0x3f) as u8;
    match c {
        0..0x80 => Some(([c as u8, 0, 0, 0], 1)),
        0xdf80..0xe000 if !utf => Some(([c as u8, 0, 0, 0], 1)),
        _ if !utf => None,
        0x80..0x800 => Some(([0xc0 | (c >> 6) as u8, low(0), 0, 0], 2)),
        0x800..0xd800 | 0xe000..0x1_0000 => Some(([0xe0 | (c >> 12) as u8, low(6), low(0), 0], 3)),
        0x1_0000..0x11_0000 => Some(([0xf0 | (c >> 18) as u8, low(12), low(6), low(0)], 4)),
        _ => None,
    }
}
/// A stream that writes to a new file, and another descriptor of the file.
pub unsafe fn writer(mode: i32) -> (*mut c_void, i32) {
    unsafe {
        let fd = file(b"");
        let other = c::fcntl(fd, 1030, 3);
        let f = fdopen(fd, c"w".as_ptr().cast());
        assert!(!f.is_null() && setvbuf(f, core::ptr::null_mut(), mode, 0) == 0);
        (f, other)
    }
}
/// Closes such a stream and tells whether the file has these bytes.
pub unsafe fn wrote(f: *mut c_void, fd: i32, want: &[u8]) -> bool {
    unsafe {
        let mut have = [0; 2000];
        assert!(want.len() < have.len() && fflush(f) == 0 && c::lseek(fd, 0, 0) == 0);
        let n = c::read(fd, have.as_mut_ptr(), have.len());
        fclose(f);
        c::close(fd);
        n == want.len() as isize && have.starts_with(want)
    }
}
/// A stream without a buffer whose writes fail.
pub unsafe fn full() -> *mut c_void {
    unsafe {
        let f = fdopen(c::open(c"/dev/full".as_ptr().cast(), 1), c"w".as_ptr().cast());
        assert!(!f.is_null() && setvbuf(f, core::ptr::null_mut(), 2, 0) == 0);
        f
    }
}
/// A stream that reads these bytes.
pub unsafe fn reader(from: &[u8], mode: i32) -> *mut c_void {
    unsafe {
        let f = fdopen(file(from), c"r".as_ptr().cast());
        assert!(!f.is_null() && setvbuf(f, core::ptr::null_mut(), mode, 0) == 0);
        f
    }
}
/// Characters that the locale has, their bytes, and how many there are of each.
pub fn some_text(d: &mut Draw, utf: bool) -> ([i32; 20], usize, [u8; 80], usize) {
    let (mut wide, mut n, mut all, mut len) = ([0; 20], 0, [0; 80], 0);
    for _ in 0..d.size(0, 20) {
        let c = some_char(d);
        if let Some((bytes, k)) = encoded(c, utf) {
            wide[n] = c;
            n += 1;
            all[len..len + k].copy_from_slice(&bytes[..k]);
            len += k;
        }
    }
    (wide, n, all, len)
}
