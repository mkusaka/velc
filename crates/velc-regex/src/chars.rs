//! Characters of patterns and subjects, decoded in the current locale.
use crate::bounds::char_advance;
use core::{ffi::c_char, slice};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{PointsTo, PtrData, ptr_mut_from_data};
use vstd::{prelude::*, raw_ptr::ptr_ref};

// SAFETY: velc defines these with the same types. The safe ones accept every
// value.
unsafe extern "C" {
    fn mbtowc(d: *mut i32, s: *const u8, n: usize) -> i32;
    safe fn towlower(c: u32) -> u32;
    safe fn towupper(c: u32) -> u32;
    safe fn iswlower(c: u32) -> i32;
    safe fn iswupper(c: u32) -> i32;
    safe fn iswalnum(c: u32) -> i32;
    safe fn iswctype(c: u32, class: usize) -> i32;
    fn wctype(name: *const c_char) -> usize;
}

pub fn lower(c: u32) -> u32 {
    towlower(c)
}
pub fn upper(c: u32) -> u32 {
    towupper(c)
}
pub fn is_lower(c: u32) -> bool {
    iswlower(c) != 0
}
pub fn is_upper(c: u32) -> bool {
    iswupper(c) != 0
}
pub fn is_word(c: u32) -> bool {
    c == u32::from(b'_') || iswalnum(c) != 0
}
/// Class membership; with `fold` either case of `c` may be the member.
pub fn in_class(c: u32, class: usize, fold: bool) -> bool {
    let member = |c| iswctype(c, class) != 0;
    if fold {
        member(lower(c)) || member(upper(c))
    } else {
        member(c)
    }
}

verus! {
/// CHARCLASS_NAME_MAX of limits.h.
pub const CLASS_NAME_MAX: usize = 14;

/// The class called `name`, or zero.
pub fn class_named(name: &[u8]) -> usize {
    let mut text = [0u8; CLASS_NAME_MAX + 1];
    let mut i = 0;
    while i < CLASS_NAME_MAX && i < name.len()
        invariant text[CLASS_NAME_MAX as int] == 0,
        decreases CLASS_NAME_MAX - i,
    {
        text[i] = name[i];
        i += 1;
    }
    // SAFETY: the last byte stayed zero.
    unsafe { class_of(&text) }
}

/// C `wctype`, which accepts every string.
#[verifier::external_body]
#[inline(always)]
unsafe fn class_of(text: &[u8; CLASS_NAME_MAX + 1]) -> usize
    requires exists|i: int| 0 <= i <= CLASS_NAME_MAX && text[i] == 0,
{
    // SAFETY: a string that ends in the array.
    unsafe { wctype(text.as_ptr().cast()) }
}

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

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Text;

verus! {

/// The right to read the bytes of a C string.
#[cfg(verus_keep_ghost)]
pub tracked struct Text {
    pub tracked bytes: Map<int, PointsTo<u8>>,
}

/// `i` bytes after `p`.
pub open spec fn there(p: *const u8, i: int) -> *mut u8 {
    ptr_mut_from_data(PtrData { addr: (p@.addr + i) as usize, ..(p as *mut u8)@ })
}

#[cfg(verus_keep_ghost)]
impl Text {
    pub open spec fn at(self, i: int) -> u8 {
        self.bytes[i].value()
    }

    /// The string at `p` has `n` bytes that are not zero, and then a zero byte.
    pub open spec fn string(self, p: *const u8, n: int) -> bool {
        &&& 0 <= n && p@.addr + n <= usize::MAX
        &&& forall|i: int| #![trigger self.bytes.dom().contains(i)] #![trigger self.bytes[i]] 0 <= i <= n ==> {
            &&& self.bytes.dom().contains(i)
            &&& self.bytes[i].ptr() == there(p, i)
            &&& self.bytes[i].is_init()
            &&& (self.at(i) == 0 <==> i == n)
        }
    }
}

/// A NUL-terminated string whose length is not known yet. A match often ends
/// early, so the string is only read as far as it is needed.
#[allow(dead_code)] // The ghost fields.
pub struct Subject<'a> {
    base: *const u8,
    /// The bytes before this index were read and are not NUL.
    known: usize,
    /// The byte at `known` is the terminator.
    ended: bool,
    n: Ghost<int>,
    text: Tracked<&'a Text>,
}

impl<'a> Subject<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.text@.string(self.base, self.n@)
        &&& self.known <= self.n@
        &&& self.ended ==> self.known == self.n@
    }

    /// The string without its terminator.
    pub closed spec fn whole(self) -> Seq<u8> {
        Seq::new(self.n@ as nat, |i: int| self.text@.at(i))
    }

    pub closed spec fn known(self) -> int {
        self.known as int
    }

    /// # Safety
    /// `text` is a NUL-terminated string that does not change during `'a`.
    #[inline(always)]
    pub unsafe fn new(text: *const c_char) -> Self
        requires text@.addr != 0,
    {
        let (base, n, text) = unsafe { string(text) };
        Self { base, known: 0, ended: false, n, text }
    }

    /// Byte `i`, or zero at and after the terminator.
    #[inline(always)]
    pub fn byte(&mut self, i: usize) -> (r: u8)
        ensures
            final(self).whole() == old(self).whole(),
            r == if i < old(self).whole().len() { old(self).whole()[i as int] } else { 0 },
            i < old(self).whole().len() ==> i < final(self).known(),
            i >= old(self).whole().len() ==> final(self).known() == old(self).whole().len(),
    {
        proof { use_type_invariant(&*self); }
        if i == self.known && !self.ended {
            let next = self.load(i);
            if next == 0 {
                self.ended = true;
            } else {
                self.known += 1;
            }
            return next;
        }
        while self.known <= i && !self.ended
            invariant
                self.valid(), self.whole() == old(self).whole(),
                old(self).known <= self.known, self.known <= i || self.known == old(self).known || self.known == i + 1,
            decreases self.n@ - self.known + if self.ended { 0int } else { 1int },
        {
            let next = self.load(self.known);
            if self.known == i && next != 0 {
                self.known += 1;
                return next;
            }
            if next == 0 {
                self.ended = true;
            } else {
                self.known += 1;
            }
        }
        if i < self.known { self.load(i) } else { 0 }
    }

    /// Reads byte `i`, which may be the terminator.
    #[inline(always)]
    fn load(&self, i: usize) -> (r: u8)
        requires self.valid(), i <= self.n@,
        ensures r == self.text@.at(i as int),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        let at = self.base.with_addr(self.base.addr() + i);
        assert(self.text@.bytes.dom().contains(i as int));
        *ptr_ref(at, Tracked(self.text.borrow().bytes.tracked_borrow(i as int)))
    }

    /// How many bytes were read.
    #[inline(always)]
    pub fn len(&self) -> (r: usize)
        ensures r == self.known(), r <= self.whole().len(),
    {
        proof { use_type_invariant(self); }
        self.known
    }

    /// What `slice::from_raw_parts` asks for in `read`: `known` bytes with a
    /// value, one after the other, at an address that is not null.
    proof fn is_a_slice(tracked &self)
        ensures
            self.base@.addr != 0, self.base@.addr + self.known <= usize::MAX,
            forall|i: int| 0 <= i < self.known ==> {
                let byte = #[trigger] self.text@.bytes[i];
                &&& self.text@.bytes.dom().contains(i) && byte.ptr() == there(self.base, i)
                &&& byte.is_init() && byte.value() == self.whole()[i]
            },
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        use_type_invariant(self);
        assert(self.text@.bytes.dom().contains(0));
        self.text.borrow().bytes.tracked_borrow(0).is_nonnull();
    }
}

/// The subject of a C caller, and its length.
///
/// # Safety
/// As for `Subject::new`.
#[verifier::external_body]
#[inline(always)]
unsafe fn string<'a>(p: *const c_char) -> (r: (*const u8, Ghost<int>, Tracked<&'a Text>))
    requires p@.addr != 0,
    ensures r.0@.addr == p@.addr, r.2@.string(r.0, r.1@),
{
    (p.cast(), Ghost::assume_new(), Tracked::assume_new())
}

}

impl<'a> Subject<'a> {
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
        // SAFETY: `is_a_slice` proves that the bytes are there and have a value.
        // No object is larger than `isize::MAX`, and nobody changes the string.
        unsafe { slice::from_raw_parts(self.base, self.known) }
    }

    /// Whether `len` bytes at `a` and `b` are equal, as strncmp decides, but not if
    /// that takes the terminator for one of them: musl goes on behind the subject then,
    /// maybe for ever. A group that ends before it begins gives a length below zero,
    /// for which strncmp compares all that is left.
    pub fn same(&mut self, a: usize, b: usize, len: usize) -> bool {
        if len > isize::MAX as usize {
            return a == b && a <= self.known;
        }
        for i in 0..len {
            let x = self.byte(a.saturating_add(i));
            if x == 0 || x != self.byte(b.saturating_add(i)) {
                return false;
            }
        }
        true
    }
}

/// The reading position of a matcher: between `prev` and `next`.
#[derive(Clone, Copy, PartialEq)]
pub struct Cursor {
    pub prev: u32,
    pub next: u32,
    /// Offset of `next`.
    pub pos: isize,
    /// Offset of the byte after `next`.
    pub after: usize,
}

impl Cursor {
    pub const START: Cursor = Cursor {
        prev: 0,
        next: 0,
        pos: 0,
        after: 0,
    };

    /// Moves over one character. An invalid sequence ends the search.
    #[inline(always)]
    pub fn advance(&mut self, subject: &mut Subject<'_>) -> Result<(), i32> {
        self.prev = self.next;
        self.pos = self.after as isize;
        let (c, width) = subject.decode(self.after).ok_or(crate::NOMATCH)?;
        self.next = c;
        self.after += width;
        Ok(())
    }
}
