//! Public `res_*` transport functions and answer parsing.
use super::{
    conf,
    gate::set_errno,
    transport::{Exchange, exchange},
};
use core::{
    arch::asm,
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

const EMSGSIZE: i32 = 90;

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

pub(crate) open spec fn be16(s: Seq<u8>, at: int) -> int { 256 * s[at] + s[at + 1] }

/// Where musl's __dns_parse stops in a name: it scans bytes from 1 to 127
/// instead of following the lengths of labels.
pub(crate) open spec fn name_stop(s: Seq<u8>, at: int) -> int
    decreases s.len() - at,
{
    if at < 0 || at >= s.len() || !(1 <= s[at] <= 127) { at } else { name_stop(s, at + 1) }
}
/// A name ends with a zero byte, or with a reference of two bytes.
pub(crate) open spec fn name_tail(s: Seq<u8>, stop: int) -> int { if s[stop] == 0 { 1 } else { 2 } }

/// The end of the question at `at`. As in the reference, six bytes must follow
/// the scanned ones, also if the name ends with a zero byte.
pub(crate) open spec fn question(s: Seq<u8>, at: int) -> Option<int> {
    let stop = name_stop(s, at);
    if stop + 6 > s.len() { None } else { Some(stop + name_tail(s, stop) + 4) }
}
pub(crate) open spec fn questions(s: Seq<u8>, at: int, n: nat) -> Option<int>
    decreases n,
{
    if n == 0 { Some(at) } else {
        match question(s, at) { None => None, Some(next) => questions(s, next, (n - 1) as nat) }
    }
}
/// The answer at `at`: low byte of its type, position and length of its data.
pub(crate) open spec fn answer(s: Seq<u8>, at: int) -> Option<(int, int, int)> {
    let stop = name_stop(s, at);
    let p = stop + name_tail(s, stop);
    if stop + 12 > s.len() || p + 10 + be16(s, p + 8) > s.len() { None }
    else { Some((s[p + 1] as int, p + 10, be16(s, p + 8))) }
}

/// Skip a name if `need` bytes remain where it stops.
#[allow(clippy::question_mark)]
fn after_name(s: &[u8], start: usize, need: usize) -> (r: Option<usize>)
    requires 2 <= need <= 12,
    ensures ({
        let stop = name_stop(s@, start as int);
        match r {
            Some(p) => start <= stop && stop + need <= s.len() && p == stop + name_tail(s@, stop),
            None => stop + need > s.len(),
        }
    }),
{
    let mut at = start;
    while at < s.len()
        invariant start <= at, 2 <= need <= 12, start < s.len() ==> at <= s.len(),
            name_stop(s@, at as int) == name_stop(s@, start as int),
        decreases s.len() - at,
    {
        let Some(&b) = s.get(at) else { return None; };
        if b == 0 || b > 127 {
            if s.len() - at < need { return None; }
            return Some(at + if b == 0 { 1usize } else { 2usize });
        }
        at += 1;
    }
    None
}

/// Position in the answers of a message.
pub(crate) struct Answers { pub(crate) at: usize, pub(crate) left: u16 }
/// One answer record. Its data lies in the message.
pub(crate) struct Answer { pub(crate) kind: u16, pub(crate) at: usize, pub(crate) len: usize }

impl Answers {
    /// The answers of a message; none if the header or a question is malformed
    /// or the response code is an error.
    pub(crate) fn new(s: &[u8]) -> (r: Self)
        ensures
            s.len() < 12 || s@[3] % 16 != 0 ==> r.left == 0,
            s.len() >= 12 && s@[3] % 16 == 0 ==>
                match questions(s@, 12, be16(s@, 4) as nat) {
                    Some(at) => r.at == at && r.left == be16(s@, 6),
                    None => r.left == 0,
                },
    {
        let none = Answers { at: 0, left: 0 };
        if s.len() < 12 { return none; }
        let (Some(&flags), Some(&q0), Some(&q1), Some(&a0), Some(&a1)) =
            (s.get(3), s.get(4), s.get(5), s.get(6), s.get(7)) else { return none; };
        assert(flags & 15 == flags % 16) by(bit_vector);
        if flags & 15 != 0 { return none; }
        let mut left = q0 as u16 * 256 + q1 as u16;
        let mut at = 12usize;
        while let Some(rest) = count_down(left)
            invariant s.len() >= 12, s@[3] % 16 == 0, at <= s.len(), none.left == 0,
                questions(s@, at as int, left as nat) == questions(s@, 12, be16(s@, 4) as nat),
            ensures left == 0,
            decreases left,
        {
            let Some(p) = after_name(s, at, 6) else {
                return none;
            };
            at = p + 4;
            left = rest;
        }
        Answers { at, left: a0 as u16 * 256 + a1 as u16 }
    }

    /// The next answer. None after the last one, or if this one is malformed.
    #[allow(clippy::question_mark)]
    pub(crate) fn next(&mut self, s: &[u8]) -> (r: Option<Answer>)
        ensures match r {
            Some(a) => old(self).left > 0 && final(self).left == old(self).left - 1
                && answer(s@, old(self).at as int) == Some((a.kind as int, a.at as int, a.len as int))
                && a.at + a.len <= s.len() && final(self).at == a.at + a.len,
            None => old(self).left == 0 || answer(s@, old(self).at as int).is_none(),
        },
    {
        let Some(left) = count_down(self.left) else { return None; };
        let Some(p) = after_name(s, self.at, 12) else { return None; };
        let (Some(&kind), Some(&high), Some(&low)) = (s.get(p + 1), s.get(p + 8), s.get(p + 9))
            else { return None; };
        let len = high as usize * 256 + low as usize;
        let at = p + 10;
        if len > s.len() - at { return None; }
        self.at = at + len;
        self.left = left;
        // The reference looks at the low byte of the type only.
        Some(Answer { kind: kind as u16, at, len })
    }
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

/// A message without bytes is sent as an empty datagram, as by the reference,
/// and its pointer is not used: it may be null. (If a server answers one, the
/// reference reads two bytes there; here no answer fits it.)
///
/// # Safety
/// If `len` is positive, `message` is readable for `len` bytes. If `room` is
/// positive, `answer` is writable for `room` bytes, which need not be
/// initialized and are only changed by an answer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __res_send(
    message: *const u8,
    len: i32,
    answer: *mut u8,
    room: i32,
) -> i32 {
    let query = match usize::try_from(len) {
        // The kernel refuses such a length, so the reference sends nothing.
        Err(_) => {
            set_errno(EMSGSIZE);
            return -1;
        }
        Ok(0) => &[][..],
        // SAFETY: len is positive, so the caller supplies that many bytes.
        Ok(len) => unsafe { slice::from_raw_parts(message, len) },
    };
    // Answers are only parsed safely from a buffer of the minimum DNS size.
    let mut small = [0u8; 512];
    let room = room.max(0) as usize;
    if room >= small.len() {
        // SAFETY: no instructions. For the compiler this may write the buffer,
        // so its bytes have values from here on, whatever they are. A slice
        // asks for that, and a C caller need not have initialized them.
        unsafe { asm!("/* {0} */", in(reg) answer, options(nostack, preserves_flags)) };
        // SAFETY: the caller supplies `room` writable bytes, which have values.
        let answer = unsafe { slice::from_raw_parts_mut(answer, room) };
        return send(query, answer).map_or(-1, |n| n as i32);
    }
    let Some(n) = send(query, &mut small) else {
        return -1;
    };
    // SAFETY: at most `room` bytes are written, and fewer than 512 are read.
    unsafe { ptr::copy_nonoverlapping(small.as_ptr(), answer, n.min(room)) };
    n as i32
}

/// # Safety
/// `name` is a C string; `answer` is writable for `room` bytes. If at least 12
/// bytes were received, this function reads the byte at 3 of `answer`, for the
/// response code 0 also the one at 6, and if that is zero the one at 7. As with
/// the reference, those must be readable and initialized even if `room` is less.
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
