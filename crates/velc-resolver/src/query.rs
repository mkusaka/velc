//! Public `res_*` transport functions and answer parsing.
use super::{
    conf,
    transport::{Exchange, exchange},
};
use core::{
    ffi::{CStr, c_char},
    ptr, slice,
};
use vstd::prelude::*;

core::arch::global_asm!(
    ".hidden __res_send",
    ".weak res_send",
    ".set res_send, __res_send",
    ".weak res_search",
    ".set res_search, res_query",
);
unsafe extern "C" {
    fn res_mkquery(
        op: i32,
        name: *const c_char,
        class: i32,
        kind: i32,
        data: *const u8,
        len: i32,
        record: *const u8,
        out: *mut u8,
        room: i32,
    ) -> i32;
    fn __h_errno_location() -> *mut i32;
}

verus! {
/// h_errno for an answer: too short, name error, or success without records.
fn classify(len: i32, code: u8, records: u16) -> (r: i32)
    ensures r == if len < 12 { 2i32 } else if code & 15 == 3 { 1i32 }
        else if code & 15 == 0 && records == 0 { 4i32 } else { 0i32 },
{
    if len < 12 { 2 } else if code & 15 == 3 { 1 }
    else if code & 15 == 0 && records == 0 { 4 } else { 0 }
}

/// Remaining records after one, or None at the end.
fn count_down(n: u16) -> (r: Option<u16>)
    ensures r.is_some() == (n > 0), r.is_some() ==> r.unwrap() as int == n as int - 1,
{
    if n > 0 { Some(n - 1) } else { None }
}
}

pub(crate) fn set_h_errno(code: i32) {
    // SAFETY: the runtime owns a slot for every thread.
    unsafe { __h_errno_location().write(code) }
}

/// Build a query. None means that the name cannot be encoded.
///
/// # Safety
/// `name` is a readable C string.
pub(crate) unsafe fn make(
    name: *const c_char,
    class: i32,
    kind: i32,
    out: &mut [u8; 280],
) -> Option<usize> {
    // SAFETY: caller contract and a live output buffer.
    let n = unsafe {
        res_mkquery(
            0,
            name,
            class,
            kind,
            ptr::null(),
            0,
            ptr::null(),
            out.as_mut_ptr(),
            280,
        )
    };
    usize::try_from(n).ok().filter(|n| *n <= 280)
}

/// Send one message. Err means failure; the length can exceed the buffer.
pub(crate) fn send(query: &[u8], answer: &mut [u8]) -> Option<usize> {
    let conf = conf::load().ok()?;
    let mut items = [Exchange {
        query,
        answer,
        len: 0,
    }];
    if !exchange(&mut items, &conf) {
        return None;
    }
    let [item] = items;
    (item.len > 0).then_some(item.len)
}

/// # Safety
/// `message` is readable for `len` bytes; `answer` is writable for `room`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __res_send(
    message: *const u8,
    len: i32,
    answer: *mut u8,
    room: i32,
) -> i32 {
    // Answers are only parsed safely from a buffer of the minimum DNS size.
    let mut small = [0u8; 512];
    let room = room.max(0) as usize;
    // SAFETY: caller contract.
    unsafe {
        let query = match usize::try_from(len) {
            // The pointer of an empty message may be null.
            Ok(0) | Err(_) => &[][..],
            Ok(len) => slice::from_raw_parts(message, len),
        };
        if room >= small.len() {
            // The caller's buffer may be uninitialized; the kernel only
            // writes it, and only received bytes are read afterwards.
            ptr::write_bytes(answer, 0, small.len());
            let answer = slice::from_raw_parts_mut(answer, room);
            return send(query, answer).map_or(-1, |n| n as i32);
        }
        match send(query, &mut small) {
            Some(n) => {
                ptr::copy_nonoverlapping(small.as_ptr(), answer, n.min(room));
                n as i32
            }
            None => -1,
        }
    }
}

/// # Safety
/// `name` is a C string; `answer` is writable for `room` bytes. If an answer
/// arrives, the byte at 3, and for the response code 0 also those at 6 and 7,
/// are read from it, so `room` must be at least 4 or 8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn res_query(
    name: *const c_char,
    class: i32,
    kind: i32,
    answer: *mut u8,
    room: i32,
) -> i32 {
    let mut q = [0u8; 280];
    // SAFETY: caller contract.
    unsafe {
        let Some(n) = make(name, class, kind, &mut q) else {
            return -1;
        };
        let r = __res_send(q.as_ptr(), n as i32, answer, room);
        // Like the reference, read a byte only if the ones before need it:
        // the buffer can be shorter than the answer.
        let at = |i: usize| answer.add(i).read();
        let flags = if r < 12 { 0 } else { at(3) };
        let empty = r >= 12 && flags & 15 == 0 && at(6) == 0 && at(7) == 0;
        let code = classify(r, flags, u16::from(!empty));
        if code != 0 {
            set_h_errno(code);
            return -1;
        }
        r
    }
}

/// # Safety
/// `name` and `domain` are C strings; `answer` is as for `res_query`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn res_querydomain(
    name: *const c_char,
    domain: *const c_char,
    class: i32,
    kind: i32,
    answer: *mut u8,
    room: i32,
) -> i32 {
    let mut full = [0u8; 255];
    // SAFETY: caller contract.
    unsafe {
        let (name, domain) = (
            CStr::from_ptr(name).to_bytes(),
            CStr::from_ptr(domain).to_bytes(),
        );
        if name.len().saturating_add(domain.len()) > 253 {
            return -1;
        }
        for (to, from) in full.iter_mut().zip(name.iter().chain(b".").chain(domain)) {
            *to = *from;
        }
        res_query(full.as_ptr().cast(), class, kind, answer, room)
    }
}

/// Skip an encoded name: labels up to a zero length, a compression pointer or
/// another byte that cannot start a plain label. Like the reference, this
/// scans bytes instead of following label lengths.
fn skip_name(p: &[u8]) -> Option<&[u8]> {
    let at = p.iter().position(|b| !(1..=127).contains(b))?;
    p.get(at + 1 + usize::from(p.get(at) != Some(&0))..)
}

/// Call `each(type, data offset, data)` for every answer record until it
/// returns false or the packet is malformed.
pub(crate) fn records(packet: &[u8], each: &mut dyn FnMut(u16, usize, &[u8]) -> bool) {
    let Some(head) = packet.first_chunk::<12>() else {
        return;
    };
    if head[3] & 15 != 0 {
        return;
    }
    let mut questions = u16::from_be_bytes([head[4], head[5]]);
    let mut answers = u16::from_be_bytes([head[6], head[7]]);
    let mut p = packet.get(12..).unwrap_or_default();
    while let Some(left) = count_down(questions) {
        questions = left;
        let Some(rest) = skip_name(p).and_then(|r| r.get(4..)) else {
            return;
        };
        p = rest;
    }
    while let Some(left) = count_down(answers) {
        answers = left;
        let Some(rest) = skip_name(p) else { return };
        let Some(h) = rest.first_chunk::<10>() else {
            return;
        };
        let len = usize::from(u16::from_be_bytes([h[8], h[9]]));
        let Some(data) = rest.get(10..10 + len) else {
            return;
        };
        let at = data.as_ptr().addr() - packet.as_ptr().addr();
        // The reference looks at the low byte of the type only.
        if !each(u16::from(h[1]), at, data) {
            return;
        }
        p = rest.get(10 + len..).unwrap_or_default();
    }
}
