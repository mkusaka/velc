//! Binary32/64/80 floating input items on a nonseekable FILE. Numerical
//! conversion lives in velc-strtod; this module owns only streaming lexing.
use super::*;
use core::{ptr, slice};
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}
const ENOMEM: i32 = 12;
const INLINE: usize = 128;
struct Token {
    inline: [u8; INLINE],
    heap: *mut u8,
    used: usize,
    cap: usize,
}
impl Token {
    fn new() -> Self {
        Self {
            inline: [0; INLINE],
            heap: ptr::null_mut(),
            used: 0,
            cap: INLINE,
        }
    }
    fn push(&mut self, b: u8) -> Result<(), i32> {
        let Some(cap) = float_reserve(self.used, self.cap) else {
            return Err(EOVERFLOW);
        };
        debug_assert!(cap <= STREAM_TOKEN_MAX);
        if cap != self.cap {
            let p = unsafe {
                if self.heap.is_null() {
                    malloc(cap)
                } else {
                    realloc(self.heap.cast(), cap)
                }
            }
            .cast::<u8>();
            if p.is_null() {
                return Err(ENOMEM);
            }
            if self.heap.is_null() {
                unsafe { ptr::copy_nonoverlapping(self.inline.as_ptr(), p, self.used) };
            }
            self.heap = p;
            self.cap = cap;
        }
        let mut p = self.heap;
        if p.is_null() {
            p = self.inline.as_mut_ptr();
        }
        unsafe {
            p.add(self.used).write(b);
        }
        self.used = float_advance(self.used, self.cap);
        Ok(())
    }
    fn bytes(&self) -> &[u8] {
        if self.heap.is_null() {
            self.inline.get(..self.used).unwrap_or_default()
        } else {
            unsafe { slice::from_raw_parts(self.heap, self.used) }
        }
    }
}
impl Drop for Token {
    #[inline(always)]
    fn drop(&mut self) {
        if !self.heap.is_null() {
            unsafe {
                free(self.heap.cast());
            }
        }
    }
}
struct Item<'a> {
    c: &'a mut Cursor,
    start: usize,
    width: usize,
    token: Token,
}
impl Item<'_> {
    fn next(&mut self) -> Option<u8> {
        self.c.field_byte(self.start, self.width)
    }
    fn consume(&mut self, b: u8) -> Result<(), i32> {
        self.token.push(b)?;
        self.c.take();
        if self.c.overflow {
            return Err(EOVERFLOW);
        }
        Ok(())
    }
    fn accept(&mut self, pred: impl FnOnce(u8) -> bool) -> Result<bool, i32> {
        let Some(b) = self.next().filter(|b| pred(*b)) else {
            return Ok(false);
        };
        self.consume(b)?;
        Ok(true)
    }
    fn keyword(&mut self, want: &[u8]) -> Result<bool, i32> {
        for &b in want {
            if !self.accept(|c| float_fold(c) == b)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn lex(&mut self) -> Result<(), i32> {
        self.accept(|c| matches!(c, b'+' | b'-'))?;
        match self.next().map(float_fold) {
            Some(b'i') => {
                self.keyword(b"infinity")?;
                return Ok(());
            }
            Some(b'n') => {
                if self.keyword(b"nan")? && self.accept(|c| c == b'(')? {
                    while self.accept(float_payload)? {}
                    self.accept(|c| c == b')')?;
                }
                return Ok(());
            }
            _ => {}
        }
        let leading_zero = self.accept(|c| c == b'0')?;
        let hex = leading_zero && self.accept(|c| float_fold(c) == b'x')?;
        let mut got = leading_zero && !hex;
        let mut dot = false;
        while let Some(b) = self.next() {
            match float_mantissa(hex, dot, b) {
                1 => dot = true,
                2 => got = true,
                _ => break,
            }
            self.consume(b)?;
        }
        if got && self.accept(|c| float_exponent(hex, c))? {
            self.accept(|c| matches!(c, b'+' | b'-'))?;
            while self.accept(|c| c.is_ascii_digit())? {}
        }
        Ok(())
    }
}
pub(super) enum Outcome {
    Bits(FloatValue),
    Mismatch,
    Error,
}
pub(super) fn value(c: &mut Cursor, width: usize, size: Size, assignment: bool) -> Outcome {
    let start = c.consumed;
    let mut item = Item {
        c,
        start,
        width,
        token: Token::new(),
    };
    if let Err(e) = item.lex() {
        unsafe { error(e) };
        return Outcome::Error;
    }
    let s = item.token.bytes();
    if s.is_empty() {
        unsafe {
            error(EINVAL);
        }
        return Outcome::Mismatch;
    }
    let (bits, used) = read_fp(s, size, assignment);
    if float_full_result(s.len(), used) {
        Outcome::Bits(bits)
    } else {
        Outcome::Mismatch
    }
}
