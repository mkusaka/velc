//! Public `res_*` transport functions and answer parsing.
#[cfg(verus_keep_ghost)]
use super::caller::{lendable, pointing};
use super::{
    caller::{self, Room, Text, ended},
    conf,
    kernel::set_error,
    transport::{Exchange, exchange},
};
use core::{ffi::c_char, ptr};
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
const EMSGSIZE: i32 = 90;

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

/// Trusted: the runtime owns a slot for every thread.
#[verifier::external_body]
pub(super) fn set_h_errno(code: i32) {
    // SAFETY: see above.
    unsafe { __h_errno_location().write(code) }
}

/// The `res_mkquery` of the net unit, with the size of the buffer. No contract
/// crosses to that unit.
#[verifier::external_body]
#[inline(always)]
fn encode(name: &Text<'_, u8>, class: i32, kind: i32, out: &mut [u8; 280]) -> i32 {
    // SAFETY: a string that ends, and a live output buffer. The data is not read.
    unsafe {
        res_mkquery(0, name.place().cast(), class, kind, ptr::null(), 0, ptr::null(), out.as_mut_ptr(), 280)
    }
}

/// Build a query. None means that the name cannot be encoded.
fn make_from(name: &Text<'_, u8>, class: i32, kind: i32, out: &mut [u8; 280]) -> (r: Option<usize>)
    ensures r matches Some(n) ==> n <= 280,
{
    let n = encode(name, class, kind, out);
    if 0 <= n && n <= 280 { Some(n as usize) } else { None }
}

/// The same for a name in a buffer.
pub(super) fn make(name: &[u8], class: i32, kind: i32, out: &mut [u8; 280]) -> (r: Option<usize>)
    requires exists|i: int| 0 <= i < name.len() && name@[i] == 0,
    ensures r matches Some(n) ==> n <= 280,
{
    let ghost zero = choose|i: int| 0 <= i < name.len() && name@[i] == 0;
    make_from(&ended(name, Ghost(zero)), class, kind, out)
}

/// Whether a function may report `n` bytes with a buffer of `room`: a longer TCP
/// answer gives its full length.
pub(crate) open spec fn reported(n: int, room: int) -> bool { 4 <= n && (n <= room || n <= 0xffff) }

/// Send one message. None means failure; the length can exceed the buffer.
pub(crate) fn send(query: &[u8], answer: &mut [u8]) -> (r: Option<usize>)
    ensures r matches Some(n) ==> reported(n as int, old(answer).len() as int),
{
    let Ok(conf) = conf::load() else { return None; };
    let mut items = [Exchange { query, answer, len: 0 }];
    if !exchange(&mut items, &conf) { return None; }
    let n = items[0].len;
    if n > 0 { Some(n) } else { None }
}

/// What `__res_send` returns, and what `res_query` asks about the header that came.
struct Reply { len: i32, flags: u8, empty: bool }

/// Looks at the header of an answer of `len` bytes. The buffer has all of it.
#[inline(always)]
fn reply(answer: &[u8], len: i32) -> (r: Reply)
    requires answer.len() >= 8,
    ensures r.len == len, r.flags == answer@[3], r.empty == (answer@[6] == 0 && answer@[7] == 0),
{
    Reply { len, flags: answer[3], empty: answer[6] == 0 && answer[7] == 0 }
}

/// What can be said about the place for an answer.
spec fn takes(answer: *mut u8, room: i32) -> bool { room > 0 ==> lendable(answer, room as int) }

/// # Safety
/// As for `__res_send`, about `answer`.
#[inline(always)]
unsafe fn send_from(query: &[u8], answer: *mut u8, room: i32) -> (r: Reply)
    requires takes(answer, room),
    ensures r.len == -1 || reported(r.len as int, room as int),
{
    let none = Reply { len: -1, flags: 0, empty: true };
    // Answers are only parsed safely from a buffer of the minimum DNS size.
    if room >= 512 {
        // SAFETY: the caller supplies `room` writable bytes.
        let answer = unsafe { caller::filled(answer, room as usize) };
        let Some(n) = send(query, answer) else { return none; };
        // The proof does not carry over that `send` keeps the length.
        return if answer.len() >= 8 { reply(answer, n as i32) } else { none };
    }
    let mut small = [0u8; 512];
    let room = if room < 0 { 0 } else { room as usize };
    let Some(n) = send(query, &mut small) else { return none; };
    if let Some(part) = small.get(..if n < room { n } else { room }) {
        // SAFETY: the caller supplies `room` writable bytes.
        let mut out = unsafe { Room::new(answer, room) };
        out.copy(part);
    }
    // The buffer of the caller can be shorter than the header, so it is not read.
    reply(&small, n as i32)
}

/// # Safety
/// As for `__res_send`.
#[inline(always)]
unsafe fn send_raw(message: *const u8, len: i32, answer: *mut u8, room: i32) -> (r: i32)
    requires len > 0 ==> lendable(message as *mut u8, len as int), takes(answer, room),
    ensures r == -1 || reported(r as int, room as int),
{
    if len < 0 {
        // The kernel refuses such a length, so the reference sends nothing.
        set_error(EMSGSIZE);
        return -1;
    }
    // SAFETY: caller contract.
    unsafe { send_from(caller::bytes(message, len as usize), answer, room) }.len
}

/// Send a query that was built, and look at the answer.
///
/// # Safety
/// As for `res_query`.
unsafe fn ask(q: &[u8; 280], n: Option<usize>, answer: *mut u8, room: i32) -> (r: i32)
    requires n matches Some(n) ==> n <= 280, takes(answer, room),
    ensures r == -1 || r >= 12 && reported(r as int, room as int),
{
    let Some(n) = n else { return -1; };
    let Some(message) = q.get(..n) else { return -1; };
    // SAFETY: the contract of the caller.
    let r = unsafe { send_from(message, answer, room) };
    let code = classify(r.len, r.flags, if r.empty { 0 } else { 1 });
    if code != 0 {
        set_h_errno(code);
        return -1;
    }
    r.len
}

/// Locate the suffix after the inserted dot.
#[inline(always)]
fn join_suffix(left: usize, right: usize, _cap: usize) -> (r: (usize, usize))
    requires left + right + 1 < _cap,
    ensures r.0 == left + 1, r.1 == r.0 + right, r.1 < _cap,
{
    let start = left + 1;
    (start, start + right)
}

/// Copy a slice, preserving the bytes on both sides of its destination.
#[inline(always)]
fn join_copy(to: &mut [u8], first: usize, last: usize, from: &[u8])
    requires first <= last <= old(to).len(), last == first + from.len(),
    ensures final(to)@ == old(to)@.subrange(0, first as int) + from@
        + old(to)@.subrange(last as int, old(to).len() as int),
{
    let Some(window) = to.get_mut(first..last) else { return; };
    window.copy_from_slice(from);
}

/// Store `a`, a dot and `b` in `to`, which has only zero bytes.
pub(super) fn join(to: &mut [u8], a: &[u8], b: &[u8])
    requires a.len() + b.len() + 1 < old(to).len(), forall|i: int| 0 <= i < old(to).len() ==> #[trigger] old(to)@[i] == 0,
    ensures final(to).len() == old(to).len(),
        forall|i: int| 0 <= i < final(to).len() ==> #[trigger] final(to)@[i] == (
            if i < a.len() { a@[i] } else if i == a.len() { 46 }
            else if i <= a.len() + b.len() { b@[i - a.len() - 1] } else { 0 }),
{
    let (start, end) = join_suffix(a.len(), b.len(), to.len());
    join_copy(to, 0, a.len(), a);
    *caller::at_mut(to, a.len()) = 46;
    join_copy(to, start, end, b);
}

/// # Safety
/// As for `res_query`.
#[inline(always)]
unsafe fn query(name: *const u8, class: i32, kind: i32, answer: *mut u8, room: i32) -> i32
    requires pointing(name as *mut u8), takes(answer, room),
{
    let mut q = [0u8; 280];
    // SAFETY: caller contract.
    let n = make_from(&unsafe { Text::bytes(name) }, class, kind, &mut q);
    // SAFETY: caller contract.
    unsafe { ask(&q, n, answer, room) }
}

/// # Safety
/// As for `res_querydomain`.
#[inline(always)]
unsafe fn query_domain(name: *const u8, domain: *const u8, class: i32, kind: i32, answer: *mut u8, room: i32) -> i32
    requires pointing(name as *mut u8), pointing(domain as *mut u8), takes(answer, room),
{
    // SAFETY: two strings of the caller.
    let (name, domain) = unsafe { (caller::measured(name), caller::measured(domain)) };
    if name.len() > 253 || domain.len() > 253 - name.len() { return -1; }
    let mut full = [0u8; 255];
    join(&mut full, name, domain);
    let mut q = [0u8; 280];
    assert(full@[254] == 0);
    let n = make(&full, class, kind, &mut q);
    // SAFETY: caller contract.
    unsafe { ask(&q, n, answer, room) }
}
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
    // SAFETY: the same contract.
    unsafe { send_raw(message, len, answer, room) }
}

/// # Safety
/// `name` is a C string; `answer` is writable for `room` bytes. A shorter buffer
/// than the header is allowed: the result follows from the answer that came. The
/// reference looks at bytes 3, 6 and 7 of `answer` also if they lie behind it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn res_query(
    name: *const c_char,
    class: i32,
    kind: i32,
    answer: *mut u8,
    room: i32,
) -> i32 {
    // SAFETY: the same contract.
    unsafe { query(name.cast(), class, kind, answer, room) }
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
    // SAFETY: the same contract.
    unsafe { query_domain(name.cast(), domain.cast(), class, kind, answer, room) }
}
