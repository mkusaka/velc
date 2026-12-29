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
mod bounds;
mod bracket;
mod buffer;
mod capture;
mod chars;
mod expand;
mod matching;
mod object;
mod parallel;
mod parse;
mod positions;
mod room;
mod tags;
mod tnfa;
use velc_base::translate;
velc_base::untranslated!();

use buffer::Buf;
use capture::{ABSENT, Span, begin, finish, publish};
use chars::Subject;
use core::{
    ffi::{CStr, c_char},
    ptr,
};
use matching::{Mode, UNSET, submatches};
use object::{Blank, Owned};
use tnfa::Tnfa;
use translate::{LC_MESSAGES, translated};
use velc_base::block::{self, SPACE};

// SAFETY: velc defines it with this type.
unsafe extern "C" {
    safe fn __ctype_get_mb_cur_max() -> usize;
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
const BADRPT: i32 = 13;

const EXTENDED: i32 = 1;
const ICASE: i32 = 2;
const NEWLINE: i32 = 4;
const NOSUB: i32 = 8;
const NOTBOL: i32 = 1;
const NOTEOL: i32 = 2;

/// regex_t of regex.h.
pub type Regex = object::Regex<Compiled>;

pub struct Compiled {
    real: Tnfa,
    relaxed: Option<Tnfa>,
}

#[unsafe(no_mangle)]
/// # Safety
/// Writable regex object and readable NUL-terminated pattern.
pub unsafe extern "C" fn regcomp(out: *mut Regex, pattern: *const c_char, flags: i32) -> i32 {
    // SAFETY: the caller's contract.
    let mut out = unsafe { Blank::new(out) };
    let text = unsafe { CStr::from_ptr(pattern) }.to_bytes();
    match Tnfa::compile(text, flags & 0xffff, false, |n| out.count(n)) {
        Ok(real) => {
            let relaxed = if real.backrefs && flags & 0x10000 == 0 {
                Tnfa::compile(text, flags & 0xffff, true, |_| {}).ok()
            } else {
                None
            };
            out.fill(Compiled { real, relaxed }).0
        }
        Err(code) => code,
    }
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
    let Compiled { real: tnfa, relaxed } = unsafe { object::value(r) };
    let mut subject = unsafe { Subject::new(s) };
    let n = if tnfa.flags & NOSUB != 0 { 0 } else { n };
    match search(tnfa, relaxed.as_ref(), &mut subject, n, eflags) {
        Err(code) => code,
        Ok(_) if n == 0 => 0,
        Ok(found) => {
            let utf = __ctype_get_mb_cur_max() > 1;
            let out = unsafe { publish(&found.spans, subject.read(), n, m, utf) };
            let Some(mut out) = out else {
                return SPACE;
            };
            for &(i, span) in found.reversed.iter() {
                out.set(i, span);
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
fn search(
    tnfa: &Tnfa,
    relaxed: Option<&Tnfa>,
    subject: &mut Subject<'_>,
    n: usize,
    eflags: i32,
) -> Result<Found, i32> {
    let num_tags = if n > 0 { tnfa.layout.num_tags } else { 0 };
    let mut tags = Buf::filled(num_tags, UNSET)?;
    let mode = Mode::new(tnfa.flags, eflags);
    let end = if tnfa.backrefs {
        backtrack::run(tnfa, relaxed, eflags >> 4, subject, &mut tags, mode)?
    } else {
        parallel::run(tnfa, subject, &mut tags, mode)?
    };
    let mut spans = Buf::filled(n.min(tnfa.layout.submatches.len()), ABSENT)?;
    submatches(tnfa, &tags, end, &mut spans);
    let mut reversed = Buf::new();
    for (i, span) in spans.iter_mut().enumerate() {
        if span.so < 0 || span.eo < 0 {
            *span = ABSENT;
            continue;
        }
        // No matcher counts beyond the end of the subject. That is not proved, and
        // a caller would read outside its string, so such an offset would become
        // the end. Reading the byte at the offset makes the length known then.
        subject.byte(span.so.max(span.eo) as usize);
        let len = subject.len();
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
    // SAFETY: the caller's contract.
    if let Some(tnfa) = unsafe { Owned::take(r) }.0 {
        // SAFETY: `Owned::is_a_value` proves what this needs. Only the block is
        // used after it, not the value.
        unsafe { tnfa.at().drop_in_place() };
        tnfa.free();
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
    // SAFETY: the caller's contract.
    unsafe { room::cut(s, b.cast(), n) };
    s.len() + 1
}
