//! A streaming frontend for the narrow scanf grammar. Only the next byte is
//! looked ahead; on nonseekable streams a mismatch uses actual FILE pushback.
use super::*;
#[path = "file_float.rs"]
mod file_float;
const ENOTSUP: i32 = 95;
const EOVERFLOW: i32 = 75;
unsafe extern "C" {
    fn flockfile(f: *mut c_void);
    fn funlockfile(f: *mut c_void);
    fn fgetc_unlocked(f: *mut c_void) -> i32;
    fn ungetc(c: i32, f: *mut c_void) -> i32;
    fn __velc_wscan_get(stream: *mut c_void) -> i32;
    fn __velc_wscan_unget(c: i32, stream: *mut c_void) -> i32;
    static stdin: *mut c_void;
}
struct Cursor {
    stream: *mut c_void,
    pending: Option<u8>,
    end: bool,
    consumed: usize,
    overflow: bool,
    wide_numeric: bool,
}
impl Cursor {
    unsafe fn locked(stream: *mut c_void) -> Self {
        unsafe { flockfile(stream) };
        Self {
            stream,
            pending: None,
            end: false,
            consumed: 0,
            overflow: false,
            wide_numeric: false,
        }
    }
    #[inline(always)]
    fn peek(&mut self) -> Option<u8> {
        if self.overflow {
            return None;
        }
        if self.pending.is_none() && !self.end {
            let byte = unsafe {
                if self.wide_numeric {
                    __velc_wscan_get(self.stream)
                } else {
                    fgetc_unlocked(self.stream)
                }
            };
            if byte < 0 {
                self.end = true;
            } else {
                self.pending = Some(byte as u8);
            }
        }
        self.pending
    }
    #[inline(always)]
    fn take(&mut self) -> Option<u8> {
        let b = self.peek()?;
        if let Some(next) = next_consumed(self.consumed) {
            self.consumed = next;
        } else {
            self.overflow = true;
            unsafe {
                error(EOVERFLOW);
            }
        }
        self.pending = None;
        Some(b)
    }
    fn skip(&mut self) {
        while self.peek().is_some_and(space) {
            self.take();
        }
    }
    fn field_byte(&mut self, start: usize, width: usize) -> Option<u8> {
        if scan_budget(width, self.consumed - start) {
            self.peek()
        } else {
            None
        }
    }
}
impl wide_bytes::Bytes for Cursor {
    #[inline(always)]
    fn next_byte(&mut self) -> Option<u8> {
        self.peek()
    }

    #[inline(always)]
    fn consume(&mut self) -> bool {
        self.take().is_some() && !self.overflow
    }
}

impl Drop for Cursor {
    #[inline(always)]
    fn drop(&mut self) {
        unsafe {
            // If a byte was obtained, FILE consumed one byte first; its
            // pushback budget can therefore always restore that one byte.
            if let Some(b) = self.pending {
                if self.wide_numeric {
                    __velc_wscan_unget(i32::from(b), self.stream);
                } else {
                    ungetc(i32::from(b), self.stream);
                }
            }
            funlockfile(self.stream);
        }
    }
}
fn integer(c: &mut Cursor, width: usize, mut base: u64) -> Option<u64> {
    let start = c.consumed;
    let neg = c.peek() == Some(b'-');
    if matches!(c.peek(), Some(b'-' | b'+')) {
        c.take();
    }
    let mut seen = false;
    if (base == 0 || base == 16) && c.field_byte(start, width) == Some(b'0') {
        c.take();
        if matches!(c.field_byte(start, width), Some(b'x' | b'X')) {
            c.take();
            if !c.field_byte(start, width).is_some_and(|b| decode(b) < 16) {
                return None;
            }
            base = 16;
        } else {
            seen = true;
            if base == 0 {
                base = 8;
            }
        }
    } else if base == 0 {
        base = 10;
    }
    let (mut value, mut overflow) = (0, false);
    while let Some(b) = c.field_byte(start, width) {
        let d = decode(b);
        if d >= base {
            break;
        }
        c.take();
        seen = true;
        if !overflow {
            (value, overflow) = accum(value, base, d);
        }
    }
    if !seen {
        unsafe {
            error(EINVAL);
        }
        return None;
    }
    if overflow {
        unsafe {
            error(ERANGE);
        }
    } else if neg {
        value = value.wrapping_neg();
    }
    Some(value)
}
unsafe fn run_file(mut c: Cursor, f: &[u8], args: &mut VaList) -> i32 {
    let (mut p, mut count) = (0, 0i32);
    while p < f.len() {
        if c.overflow {
            unsafe {
                error(EOVERFLOW);
            }
            return fail(count, true);
        }
        let b = at(f, p);
        if space(b) {
            p = skip(f, p);
            c.skip();
            continue;
        }
        if b != b'%' || at(f, p + 1) == b'%' {
            let literal = if b == b'%' {
                c.skip();
                p += 1;
                b'%'
            } else {
                b
            };
            match c.peek() {
                Some(b) if b == literal => {
                    c.take();
                    p += 1;
                    continue;
                }
                Some(_) => return count,
                None => return fail(count, true),
            }
        }
        let Some(Spec {
            allocate,
            discard,
            mut width,
            size,
            t,
            fp,
            pos,
            set,
            next,
        }) = conversion(f, p + 1)
        else {
            unsafe {
                error(ENOTSUP);
            }
            return fail(count, true);
        };
        p = next;
        let dst = if discard {
            core::ptr::null_mut()
        } else {
            unsafe { args.take() }
        };
        if t == b'n' {
            if !dst.is_null() {
                unsafe {
                    store(dst, size, c.consumed as u64);
                }
            }
            continue;
        }
        if !matches!(t, b'c' | b'[') {
            c.skip();
        }
        if c.peek().is_none() {
            return fail(count, true);
        }
        if allocate && !dst.is_null() && size != Size::Long {
            match unsafe { allocated_text(&mut c, f, (pos, set), t, width, dst.cast()) } {
                wide_bytes::Outcome::Complete => {}
                wide_bytes::Outcome::Mismatch => return count,
                wide_bytes::Outcome::Input => return fail(count, true),
            }
        } else if fp {
            match file_float::value(&mut c, width, size, !dst.is_null()) {
                file_float::Outcome::Bits(bits) => {
                    if !dst.is_null() {
                        unsafe {
                            write_fp(dst, size, bits);
                        }
                    }
                }
                file_float::Outcome::Mismatch => return count,
                file_float::Outcome::Error => return fail(count, true),
            }
        } else if wide_bytes::text_field(t) && size == Size::Long {
            match wide_bytes::field(&mut c, f, pos, set, t, width, dst.cast(), allocate) {
                wide_bytes::Outcome::Complete => {}
                wide_bytes::Outcome::Mismatch => return count,
                wide_bytes::Outcome::Input => return fail(count, true),
            }
        } else if matches!(t, b'c' | b's' | b'[') {
            if t == b'c' && width == 0 {
                width = 1;
            }
            let start = c.consumed;
            while let Some(b) = c.field_byte(start, width) {
                if t == b's' && space(b) || t == b'[' && !in_set(f, pos, set, b) {
                    break;
                }
                if !dst.is_null() {
                    unsafe { dst.add(c.consumed - start).write(b) };
                }
                c.take();
                if c.overflow {
                    unsafe {
                        error(EOVERFLOW);
                    };
                    return fail(count, true);
                }
            }
            let n = c.consumed - start;
            if n == 0 || t == b'c' && n != width {
                return count;
            }
            if t != b'c' && !dst.is_null() {
                unsafe { dst.add(n).write(0) };
            }
        } else {
            let Some(n) = integer(&mut c, width, radix(t)) else {
                return count;
            };
            if c.overflow {
                return fail(count, true);
            }
            if !dst.is_null() {
                unsafe {
                    if t == b'p' {
                        dst.cast::<*mut c_void>().write(n as usize as *mut c_void);
                    } else {
                        store(dst, size, n);
                    }
                }
            }
        }
        if !discard {
            count = count.saturating_add(1);
        }
    }
    count
}
/// # Safety
/// Readable FILE, valid format, SysV va_list and writable destination fields matching the format.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vfscanf(stream: *mut c_void, f: *const c_char, args: *mut VaList) -> i32 {
    let f = unsafe { CStr::from_ptr(f) }.to_bytes();
    unsafe { run_file(Cursor::locked(stream), f, &mut *args) }
}
/// # Safety
/// Valid format, SysV va_list, and destination memory; stdin is a readable FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vscanf(f: *const c_char, args: *mut VaList) -> i32 {
    unsafe { vfscanf(stdin, f, args) }
}

// Numeric items use exactly the narrow lexer/output assignment after wide
// preflight established a real wide FILE cursor. No C format synthesis or
// output conversion via host libc.
core::arch::global_asm!(".hidden __velc_scan_wide_number");
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_scan_wide_number(
    stream: *mut c_void,
    width: usize,
    t: u8,
    length: u8,
    dst: *mut u8,
    count: *mut usize,
) -> i32 {
    let size = match length {
        0 => Size::Int,
        1 => Size::Byte,
        2 => Size::Short,
        3 | 4 => Size::Long,
        5 => Size::Extended,
        _ => return -1,
    };
    let mut c = unsafe { Cursor::locked(stream) };
    c.wide_numeric = true;
    if c.peek().is_none() {
        return -1;
    }
    if matches!(t | 32, b'a' | b'e' | b'f' | b'g') {
        match file_float::value(&mut c, width, size, !dst.is_null()) {
            file_float::Outcome::Bits(bits) => {
                if !dst.is_null() {
                    unsafe {
                        write_fp(dst, size, bits);
                    }
                }
            }
            file_float::Outcome::Mismatch => return 0,
            file_float::Outcome::Error => return -1,
        }
    } else {
        let Some(n) = integer(&mut c, width, radix(t)) else {
            return 0;
        };
        if c.overflow {
            return -1;
        }
        if !dst.is_null() {
            unsafe {
                if t == b'p' {
                    dst.cast::<*mut c_void>().write(n as usize as *mut c_void);
                } else {
                    store(dst, size, n);
                }
            }
        }
    }
    unsafe {
        count.write(c.consumed);
    }
    1
}
