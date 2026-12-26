//! POSIX regular expressions with the observable behaviour of musl 1.2.6.
//!
//! The algorithms are those of TRE, which musl uses, ported to Rust:
//! `parse` and `bracket` build a syntax tree (`ast`), `tags` decides which
//! offsets a match must record, `expand` unrolls bounded repeats, `positions`
//! and `tnfa` make the tagged automaton, and `parallel` or, with back
//! references, `backtrack` runs it. `bounds` and `capture` have the verified
//! helpers. TRE is Copyright (c) 2001-2009 Ville Laurikari; its licence is in
//! LICENSE-TRE.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod ast;
mod backtrack;
mod block;
mod bounds;
mod bracket;
mod buffer;
mod capture;
mod chars;
mod expand;
mod matching;
mod parallel;
mod parse;
mod positions;
mod tags;
mod tnfa;
#[path = "../../velc-mb/src/translate.rs"]
mod translate;

use block::{free, malloc};
use bounds::take_result_len;
use buffer::Buf;
use capture::{ABSENT, Span, begin, finish, publish};
use chars::Subject;
use core::{
    ffi::{CStr, c_char},
    ptr,
};
use matching::{Mode, UNSET, submatches};
use tnfa::Tnfa;
use translate::{LC_MESSAGES, translated};

unsafe extern "C" {
    fn __ctype_get_mb_cur_max() -> usize;
}

const NOMATCH: i32 = 1;
const BADPAT: i32 = 2;
const ECOLLATE: i32 = 3;
const ECTYPE: i32 = 4;
const EESCAPE: i32 = 5;
const ESUBREG: i32 = 6;
const EBRACK: i32 = 7;
const EPAREN: i32 = 8;
const EBRACE: i32 = 9;
const BADBR: i32 = 10;
const ERANGE: i32 = 11;
vstd::prelude::verus! {
pub const SPACE: i32 = 12;
}
const BADRPT: i32 = 13;

const EXTENDED: i32 = 1;
const ICASE: i32 = 2;
const NEWLINE: i32 = 4;
const NOSUB: i32 = 8;
const NOTBOL: i32 = 1;
const NOTEOL: i32 = 2;

/// regex_t of regex.h.
#[repr(C)]
pub struct Regex {
    count: usize,
    opaque: *mut Tnfa,
    _pad: [usize; 4],
    _count2: usize,
    _pad2: u8,
}

#[unsafe(no_mangle)]
/// # Safety
/// Writable regex object and readable NUL-terminated pattern.
pub unsafe extern "C" fn regcomp(out: *mut Regex, pattern: *const c_char, flags: i32) -> i32 {
    // SAFETY: the caller's contract. Only the two fields that musl sets are
    // written, and a failed call leaves nothing for regfree.
    unsafe { (*out).opaque = ptr::null_mut() };
    let text = unsafe { CStr::from_ptr(pattern) }.to_bytes();
    let count = |n| unsafe { (*out).count = n };
    let tnfa = match Tnfa::compile(text, flags, count) {
        Ok(tnfa) => tnfa,
        Err(code) => return code,
    };
    let place = unsafe { malloc(size_of::<Tnfa>()) }.cast::<Tnfa>();
    if place.is_null() {
        return SPACE;
    }
    unsafe {
        place.write(tnfa);
        (*out).opaque = place;
    }
    0
}

#[unsafe(no_mangle)]
/// # Safety
/// Live compiled regex, NUL-terminated subject and writable requested matches.
pub unsafe extern "C" fn regexec(
    r: *const Regex,
    s: *const c_char,
    n: usize,
    m: *mut Span,
    eflags: i32,
) -> i32 {
    // SAFETY: the caller's contract; the automaton is only read.
    let tnfa = unsafe { &*(*r).opaque };
    let mut subject = unsafe { Subject::new(s) };
    let n = if tnfa.flags & NOSUB != 0 { 0 } else { n };
    match search(tnfa, &mut subject, n, eflags) {
        Err(code) => code,
        Ok(_) if n == 0 => 0,
        Ok(found) => {
            // Only the parallel matcher always stops between characters.
            let utf = !tnfa.backrefs && unsafe { __ctype_get_mb_cur_max() } > 1;
            if !unsafe { publish(&found.spans, subject.read(), n, m, utf) }.0 {
                return SPACE;
            }
            for &(i, span) in found.reversed.iter() {
                // SAFETY: `i` is below `n`; `publish` has stored an entry there.
                unsafe { m.add(i).write(span) };
            }
            0
        }
    }
}

/// The submatches of a match, all inside the subject. musl can report one that
/// ends before it begins, when the last round of a repetition skipped a part of
/// it. Such a span is kept apart from the ones that are published as checked.
struct Found {
    spans: Buf<Span>,
    reversed: Buf<(usize, Span)>,
}

/// Finds a match and its first `n` submatches.
fn search(tnfa: &Tnfa, subject: &mut Subject<'_>, n: usize, eflags: i32) -> Result<Found, i32> {
    let num_tags = if n > 0 { tnfa.layout.num_tags } else { 0 };
    let mut tags = Buf::filled(num_tags, UNSET)?;
    let mode = Mode::new(tnfa.flags, eflags);
    let run = if tnfa.backrefs {
        backtrack::run
    } else {
        parallel::run
    };
    let end = run(tnfa, subject, &mut tags, mode)?;
    let mut spans = Buf::filled(n.min(tnfa.layout.submatches.len()), ABSENT)?;
    submatches(tnfa, &tags, end, &mut spans);
    let mut reversed = Buf::new();
    for (i, span) in spans.iter_mut().enumerate() {
        if span.so < 0 || span.eo < 0 {
            *span = ABSENT;
            continue;
        }
        // With back references musl can count beyond the end of a multibyte
        // subject (see `backtrack`). A caller would read outside its string,
        // so such an offset becomes the end. Reading the byte at the offset
        // makes the length known if it is outside.
        subject.byte(span.so.max(span.eo) as usize);
        let len = subject.read().len();
        let (so, eo) = (len.min(span.so as usize), len.min(span.eo as usize));
        let checked = begin(so, len).and_then(|open| finish(open, eo, len));
        if checked.is_none() {
            reversed.push((
                i,
                Span {
                    so: so as isize,
                    eo: eo as isize,
                },
            ))?;
        }
        *span = checked.unwrap_or(ABSENT);
    }
    Ok(Found { spans, reversed })
}

#[unsafe(no_mangle)]
/// # Safety
/// Exclusively held regex compiled by this implementation.
pub unsafe extern "C" fn regfree(r: *mut Regex) {
    unsafe {
        let place = ptr::replace(&raw mut (*r).opaque, ptr::null_mut());
        if !place.is_null() {
            place.drop_in_place();
            free(place.cast());
        }
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// Writable output for nonzero capacity.
pub unsafe extern "C" fn regerror(code: i32, _r: *const Regex, b: *mut c_char, n: usize) -> usize {
    let s = match code {
        0 => c"No error",
        NOMATCH => c"No match",
        BADPAT => c"Invalid regexp",
        ECOLLATE => c"Unknown collating element",
        ECTYPE => c"Unknown character class name",
        EESCAPE => c"Trailing backslash",
        ESUBREG => c"Invalid back reference",
        EBRACK => c"Missing ']'",
        EPAREN => c"Missing ')'",
        EBRACE => c"Missing '}'",
        BADBR => c"Invalid contents of {}",
        ERANGE => c"Invalid character range",
        SPACE => c"Out of memory",
        BADRPT => c"Repetition not preceded by valid expression",
        _ => c"Unknown error",
    };
    // SAFETY: null selects the calling thread's locale, and both the message
    // and its translation are permanent C strings.
    let s = unsafe { CStr::from_ptr(translated(s, LC_MESSAGES, ptr::null())) }.to_bytes();
    if n != 0 {
        let len = take_result_len(s.len(), n);
        unsafe {
            ptr::copy_nonoverlapping(s.as_ptr(), b.cast(), len);
            b.add(len).write(0);
        }
    }
    s.len() + 1
}
