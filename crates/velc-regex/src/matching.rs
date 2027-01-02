//! What both matchers share: assertions, tags and the submatch offsets.
use crate::{
    ICASE, NEWLINE, NOTBOL, NOTEOL,
    buffer::Range,
    capture::Span,
    chars::{Cursor, in_class, is_word},
    tnfa::{
        BEGIN_LINE, BEGIN_WORD, CLASS, END_LINE, END_WORD, INSIDE_WORD, NOT_CLASSES, Tnfa,
        Transition, WORD_EDGE,
    },
};
#[cfg(target_arch = "aarch64")]
use core::cell::Cell;

/// The offset of a tag that was not passed.
pub const UNSET: isize = -1;

const NEWLINE_CHAR: u32 = b'\n' as u32;

/// The flags of one search.
#[derive(Clone, Copy)]
pub struct Mode {
    newline: bool,
    fold: bool,
    not_begin: bool,
    not_end: bool,
}

impl Mode {
    pub fn new(cflags: i32, eflags: i32) -> Self {
        Self {
            newline: cflags & NEWLINE != 0,
            fold: cflags & ICASE != 0,
            not_begin: eflags & NOTBOL != 0,
            not_end: eflags & NOTEOL != 0,
        }
    }

    /// Whether the assertions `bits` hold at the cursor.
    #[inline(always)]
    pub fn admits(&self, bits: u32, at: &Cursor) -> bool {
        bits == 0 || self.holds(bits, at)
    }

    fn holds(&self, bits: u32, at: &Cursor) -> bool {
        let has = |bit| bits & bit != 0;
        let edge = || is_word(at.prev) != is_word(at.next);
        let outside = at.pos == 0 || at.next == 0;
        let begin = at.pos <= 0 && !self.not_begin || self.newline && at.prev == NEWLINE_CHAR;
        let end = at.next == 0 && !self.not_end || self.newline && at.next == NEWLINE_CHAR;
        !(has(BEGIN_LINE) && !begin
            || has(END_LINE) && !end
            || has(BEGIN_WORD) && !(is_word(at.next) && edge())
            || has(END_WORD) && !(is_word(at.prev) && edge())
            || has(WORD_EDGE) && !(outside || edge())
            || has(INSIDE_WORD) && (outside || edge()))
    }

    /// Whether `t` can be taken over the character before the cursor.
    #[inline(always)]
    pub fn takes(&self, tnfa: &Tnfa, t: &Transition, at: &Cursor) -> bool {
        crate::bounds::regex_range(at.prev, t.min, t.max)
            && (t.assertions == 0 || self.holds(t.assertions, at) && self.classes(tnfa, t, at.prev))
    }

    fn classes(&self, tnfa: &Tnfa, t: &Transition, c: u32) -> bool {
        (t.assertions & CLASS == 0 || in_class(c, t.class, self.fold))
            && (t.assertions & NOT_CLASSES == 0
                || !t
                    .excluded
                    .of(&tnfa.classes)
                    .iter()
                    .any(|&k| in_class(c, k, self.fold)))
    }
}

#[cfg(target_arch = "aarch64")]
pub type TagRow<'a> = &'a [Cell<isize>];
#[cfg(not(target_arch = "aarch64"))]
pub type TagRow<'a> = &'a mut [isize];

/// Records `pos` for the tags that are kept.
#[cfg_attr(target_arch = "x86_64", inline(always))]
#[cfg_attr(not(target_arch = "x86_64"), inline(never))]
pub fn stamp(row: TagRow<'_>, tags: Range, pool: &[u32], pos: isize) {
    for &tag in tags.of(pool) {
        #[cfg(target_arch = "aarch64")]
        if let Some(offset) = row.get(tag as usize) {
            offset.set(pos);
        }
        #[cfg(not(target_arch = "aarch64"))]
        if let Some(offset) = row.get_mut(tag as usize) {
            *offset = pos;
        }
    }
}

/// Computes the first `spans.len()` submatches from the tags of a match that
/// ends at `end`.
pub fn submatches(tnfa: &Tnfa, tags: &[isize], end: isize, spans: &mut [Span]) {
    let layout = &tnfa.layout;
    let offset = |tag: u32| {
        if tag == layout.end_tag {
            end
        } else {
            tags.get(tag as usize).copied().unwrap_or(UNSET)
        }
    };
    for (i, submatch) in layout.submatches.iter().enumerate() {
        if i >= spans.len() {
            break;
        }
        let mut span = Span {
            so: offset(submatch.start_tag),
            eo: offset(submatch.end_tag),
        };
        if span.so == UNSET || span.eo == UNSET {
            span = crate::capture::ABSENT;
        }
        // A submatch counts only inside the last match of each one around it,
        // which have lower numbers.
        for &parent in submatch.parents.of(&layout.parents) {
            if let Some(around) = spans.get(parent as usize)
                && (span.so < around.so || span.eo > around.eo)
            {
                span = crate::capture::ABSENT;
            }
        }
        if let Some(slot) = spans.get_mut(i) {
            *slot = span;
        }
    }
}
