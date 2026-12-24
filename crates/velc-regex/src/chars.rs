//! Characters of patterns and subjects, decoded in the current locale.
use crate::bounds::char_advance;
use core::{ffi::c_char, marker::PhantomData, slice};

unsafe extern "C" {
    fn mbtowc(d: *mut i32, s: *const u8, n: usize) -> i32;
    fn towlower(c: u32) -> u32;
    fn towupper(c: u32) -> u32;
    fn iswlower(c: u32) -> i32;
    fn iswupper(c: u32) -> i32;
    fn iswalnum(c: u32) -> i32;
    fn iswctype(c: u32, class: usize) -> i32;
    fn wctype(name: *const c_char) -> usize;
}

// SAFETY of all wrappers: the functions accept every value.
pub fn lower(c: u32) -> u32 {
    unsafe { towlower(c) }
}
pub fn upper(c: u32) -> u32 {
    unsafe { towupper(c) }
}
pub fn is_lower(c: u32) -> bool {
    unsafe { iswlower(c) != 0 }
}
pub fn is_upper(c: u32) -> bool {
    unsafe { iswupper(c) != 0 }
}
pub fn is_word(c: u32) -> bool {
    c == u32::from(b'_') || unsafe { iswalnum(c) != 0 }
}
/// Class membership; with `fold` either case of `c` may be the member.
pub fn in_class(c: u32, class: usize, fold: bool) -> bool {
    let member = |c| unsafe { iswctype(c, class) != 0 };
    if fold {
        member(lower(c)) || member(upper(c))
    } else {
        member(c)
    }
}

/// CHARCLASS_NAME_MAX of limits.h.
pub const CLASS_NAME_MAX: usize = 14;

/// The class called `name`, or zero.
pub fn class_named(name: &[u8]) -> usize {
    let mut text = [0u8; CLASS_NAME_MAX + 1];
    for (to, from) in text.iter_mut().take(CLASS_NAME_MAX).zip(name) {
        *to = *from;
    }
    // SAFETY: the last byte stays zero.
    unsafe { wctype(text.as_ptr().cast()) }
}

/// Byte `i` of a pattern; its end reads as the terminator.
pub fn byte_at(text: &[u8], i: usize) -> u8 {
    text.get(i).copied().unwrap_or(0)
}

/// The character at `i` and the index after it. The end is a NUL character of
/// no width, and `None` an invalid sequence.
pub fn character(text: &[u8], i: usize) -> Option<(u32, usize)> {
    match text.get(i..) {
        None | Some([]) => Some((0, i)),
        Some([b, ..]) if *b < 128 => Some((u32::from(*b), i + 1)),
        Some(rest) => {
            let mut c = 0;
            // SAFETY: at most `rest.len()` bytes are read.
            let width = unsafe { mbtowc(&mut c, rest.as_ptr(), rest.len()) };
            Some((c as u32, char_advance(i, text.len(), width)?))
        }
    }
}

/// A NUL-terminated string whose length is not known yet. A match often ends
/// early, so the string is only read as far as it is needed.
pub struct Subject<'a> {
    base: *const u8,
    /// The bytes before this index were read and are not NUL.
    known: usize,
    /// The byte at `known` is the terminator.
    ended: bool,
    text: PhantomData<&'a [u8]>,
}

impl<'a> Subject<'a> {
    /// # Safety
    /// `text` is a NUL-terminated string that does not change during `'a`.
    pub unsafe fn new(text: *const c_char) -> Self {
        Self {
            base: text.cast(),
            known: 0,
            ended: false,
            text: PhantomData,
        }
    }

    /// Byte `i`, or zero at and after the terminator.
    #[inline(always)]
    pub fn byte(&mut self, i: usize) -> u8 {
        while self.known <= i && !self.ended {
            // SAFETY: no byte before `known` is the terminator.
            if unsafe { self.base.add(self.known).read() } == 0 {
                self.ended = true;
            } else {
                self.known += 1;
            }
        }
        // SAFETY: the bytes before `known` belong to the string.
        if i < self.known {
            unsafe { self.base.add(i).read() }
        } else {
            0
        }
    }

    /// The character at `i` and its width, which is one for the terminator.
    #[inline(always)]
    fn decode(&mut self, i: usize) -> Option<(u32, usize)> {
        let b = self.byte(i);
        if b < 128 {
            Some((u32::from(b), 1))
        } else {
            self.decode_multibyte(i)
        }
    }

    #[inline(never)]
    fn decode_multibyte(&mut self, i: usize) -> Option<(u32, usize)> {
        let mut end = i;
        while end < i + 4 && self.byte(end) != 0 {
            end += 1;
        }
        let (c, next) = character(self.read().get(..end)?, i)?;
        Some((c, next - i))
    }

    /// The part of the string that was read.
    pub fn read(&self) -> &'a [u8] {
        // SAFETY: the bytes before `known` belong to the string.
        unsafe { slice::from_raw_parts(self.base, self.known) }
    }

    /// Whether `len` bytes at `a` and `b` are equal, as strncmp decides.
    pub fn same(&mut self, a: usize, b: usize, len: usize) -> bool {
        for i in 0..len {
            let x = self.byte(a.saturating_add(i));
            if x != self.byte(b.saturating_add(i)) {
                return false;
            }
            if x == 0 {
                // Equal up to the terminator, unless `a` is outside.
                return a <= self.known;
            }
        }
        true
    }
}

/// The reading position of a matcher: between `prev` and `next`.
#[derive(Clone, Copy)]
pub struct Cursor {
    pub prev: u32,
    pub next: u32,
    /// Offset of `next` as the matcher counts it.
    pub pos: isize,
    /// Offset of the byte after `next`.
    pub after: usize,
    /// Width of the character that was read last.
    pub width: isize,
}

impl Cursor {
    pub const START: Cursor = Cursor {
        prev: 0,
        next: 0,
        pos: -1,
        after: 0,
        width: 1,
    };

    /// Moves over one character. An invalid sequence ends the search.
    #[inline(always)]
    pub fn advance(&mut self, subject: &mut Subject<'_>) -> Result<(), i32> {
        self.prev = self.next;
        self.pos = self.pos.wrapping_add(self.width);
        let (c, width) = subject.decode(self.after).ok_or(crate::NOMATCH)?;
        self.next = c;
        self.width = width as isize;
        self.after += width;
        Ok(())
    }
}
