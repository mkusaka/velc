//! Text sources: address literals, line files and /etc/resolv.conf.
//!
//! Proved for every line: no access outside a buffer, C strings that end in
//! their buffer, and the limits of `Conf`. Trusted are the C functions below.
use super::{
    AF_INET, AF_INET6, AF_UNSPEC, Address, EAI_NODATA, EAI_NONAME, EAI_SYSTEM,
    caller::{self, at, ended, tail},
    kernel::{self, BLOCK, Source},
};
use core::ffi::{c_char, c_void};
use vstd::prelude::*;

unsafe extern "C" {
    fn inet_aton(s: *const c_char, out: *mut [u8; 4]) -> i32;
    fn inet_pton(family: i32, s: *const c_char, out: *mut c_void) -> i32;
    fn if_nametoindex(name: *const c_char) -> u32;
}

verus! {
/// Value of a resolv.conf option, saturated and then limited.
fn option_digit(value: u32, digit: u8, limit: u32) -> (r: u32)
    requires digit < 10, limit <= 60, value <= limit,
    ensures
        r <= limit,
        value as int * 10 + digit as int <= limit as int ==>
            r as int == value as int * 10 + digit as int,
{
    let v = value * 10 + digit as u32;
    if v > limit { limit } else { v }
}

fn scope_digit(value: u64, digit: u8) -> (r: Option<u64>)
    requires digit < 10, value <= 0xffff_ffff,
    ensures
        r.is_some() == (value as int * 10 + digit as int <= 0xffff_ffff),
        r.is_some() ==> r.unwrap() as int == value as int * 10 + digit as int,
{
    let v = value * 10 + digit as u64;
    if v > 0xffff_ffff { None } else { Some(v) }
}

pub(crate) open spec fn spaced(b: u8) -> bool { b == 32 || 9 <= b <= 13 }
pub(crate) fn space(b: u8) -> (r: bool)
    ensures r == spaced(b),
{
    b == 32 || 9 <= b && b <= 13
}

/// The first position from `from` on whose byte is a space, or is none. The end
/// if there is no such byte.
pub(crate) fn seek(s: &[u8], from: usize, spaces: bool) -> (r: usize)
    requires from <= s.len(),
    ensures from <= r <= s.len(), r < s.len() ==> spaced(s@[r as int]) == spaces,
        forall|i: int| from <= i < r ==> spaced(#[trigger] s@[i]) != spaces,
{
    let mut i = from;
    while i < s.len() && space(s[i]) != spaces
        invariant from <= i <= s.len(), forall|j: int| from <= j < i ==> spaced(#[trigger] s@[j]) != spaces,
        decreases s.len() - i,
    {
        i += 1;
    }
    i
}

/// Start and end of the first run of bytes that are no spaces.
pub(crate) fn token(s: &[u8], from: usize) -> (r: (usize, usize))
    requires from <= s.len(),
    ensures from <= r.0 <= r.1 <= s.len(),
        forall|i: int| r.0 <= i < r.1 ==> !spaced(#[trigger] s@[i]),
{
    let start = seek(s, from, false);
    (start, seek(s, start, true))
}

/// `what` is at `at`.
pub(crate) open spec fn found(s: Seq<u8>, at: int, what: Seq<u8>) -> bool {
    0 <= at && at + what.len() <= s.len() && forall|i: int| 0 <= i < what.len() ==> s[at + i] == #[trigger] what[i]
}
pub(crate) fn is_at(s: &[u8], from: usize, what: &[u8]) -> (r: bool)
    ensures r == found(s@, from as int, what@),
{
    if from > s.len() || what.len() > s.len() - from { return false; }
    let mut i = 0usize;
    while i < what.len()
        invariant i <= what.len(), from + what.len() <= s.len(),
            forall|j: int| 0 <= j < i ==> s@[from + j] == #[trigger] what@[j],
        decreases what.len() - i,
    {
        if *at(s, from + i) != what[i] {
            assert(s@[from + i] != what@[i as int]);
            return false;
        }
        i += 1;
    }
    true
}

/// A text file that is read without memory from the allocator, so a host is
/// also found when there is none.
pub(crate) struct Lines {
    fd: i32,
    ended: bool,
    at: usize,
    filled: usize,
    block: [u8; BLOCK],
}
/// The bytes from `at` to `filled` were read and not taken yet.
pub(crate) closed spec fn whole(l: Lines) -> bool {
    l.at <= l.filled <= BLOCK
}

impl Lines {
    /// Ok(None) means that the file does not exist or may not be read.
    pub(crate) fn open(source: Source) -> (r: Result<Option<Self>, ()>)
        ensures r matches Ok(Some(l)) ==> whole(l),
    {
        let fd = kernel::open(source);
        if fd >= 0 {
            return Ok(Some(Lines { fd, ended: false, at: 0, filled: 0, block: [0; BLOCK] }));
        }
        let e = kernel::last_error();
        // ENOENT, EACCES and ENOTDIR.
        if e == 2 || e == 13 || e == 20 { Ok(None) } else { Err(()) }
    }

    /// The next byte, or nothing at the end or after an error. The end stays.
    #[inline(always)]
    fn byte(&mut self) -> (r: Option<u8>)
        requires whole(*old(self)),
        ensures whole(*final(self)), old(self).ended ==> final(self).ended,
            r matches Some(b) ==> final(self).at > 0 && b == final(self).block@[final(self).at - 1],
    {
        if self.at == self.filled {
            if self.ended { return None; }
            let n = kernel::read(self.fd, &mut self.block);
            self.at = 0;
            // The number is not believed.
            self.filled = if 0 < n && n <= BLOCK as isize { n as usize } else { 0 };
            self.ended = n == 0;
            if self.filled == 0 { return None; }
        }
        let b = *at(&self.block, self.at);
        self.at = self.at + 1;
        Some(b)
    }

    /// The length of the next piece, of at most `buf.len() - 1` bytes and up to a
    /// newline. The text of a line ends at a zero byte. None at the end, and also
    /// for a part of a line in front of an error.
    #[inline(never)]
    pub(crate) fn next(&mut self, buf: &mut [u8]) -> (r: Option<usize>)
        requires whole(*old(self)), 0 < old(buf).len(),
        ensures whole(*final(self)), final(buf).len() == old(buf).len(),
            r matches Some(n) ==> n < final(buf).len()
                && forall|i: int| 0 <= i < n ==> #[trigger] final(buf)@[i] != 0,
    {
        let size = buf.len();
        // A zero ends the text, but not the part of the line we must consume.
        let mut end = size;
        let mut used = 0usize;
        while used < size - 1
            invariant used < size == buf.len(), size == old(buf).len(), whole(*self),
                end == size || end < used && buf@[end as int] == 0,
                forall|i: int| 0 <= i < used && i < end ==> #[trigger] buf@[i] != 0,
            decreases size - used,
        {
            let Some(b) = self.byte() else {
                if used == 0 || !self.ended { return None; }
                break;
            };
            if b == 0 && end == size { end = used; }
            buf[used] = b;
            used += 1;
            if b == 10 { break; }
        }
        Some(if end < used { end } else { used })
    }

    /// Discard the rest of a line that did not fit. That the file ends is not proved.
    #[verifier::exec_allows_no_decreases_clause]
    fn skip_line(&mut self)
        requires whole(*old(self)),
        ensures whole(*final(self)),
    {
        while let Some(b) = self.byte()
            invariant whole(*self),
        {
            if b == 10 { break; }
        }
    }
}
impl Drop for Lines {
    /// `open` opened the file, and it is closed once.
    #[inline(always)]
    fn drop(&mut self)
        opens_invariants none
        no_unwind
    {
        kernel::close_file(self.fd);
    }
}

/// A text that ends before the last byte of its buffer.
pub(crate) type Name = [u8; 256];
/// The same for a literal, which can be a whole line of a file.
type Text = [u8; 512];

/// C `inet_aton`.
#[verifier::external_body]
#[inline(always)]
fn read_ipv4(text: &caller::Text<'_, u8>, out: &mut [u8; 4]) -> i32 {
    // SAFETY: a string that ends, and an output of four bytes.
    unsafe { inet_aton(text.place().cast(), out) }
}
fn ipv4(text: &Text) -> Option<[u8; 4]>
    requires text@[511] == 0,
{
    let mut out = [0u8; 4];
    if read_ipv4(&ended(text, Ghost(511)), &mut out) > 0 { Some(out) } else { None }
}
/// C `inet_pton` for IPv6.
#[verifier::external_body]
#[inline(always)]
fn read_ipv6(text: &caller::Text<'_, u8>, out: &mut [u8; 16]) -> i32 {
    // SAFETY: a string that ends, and an output of sixteen bytes.
    unsafe { inet_pton(AF_INET6, text.place().cast(), out.as_mut_ptr().cast()) }
}
fn ipv6(text: &Text) -> Option<[u8; 16]>
    requires text@[511] == 0,
{
    let mut out = [0u8; 16];
    if read_ipv6(&ended(text, Ghost(511)), &mut out) > 0 { Some(out) } else { None }
}
/// C `if_nametoindex`.
#[verifier::external_body]
#[inline(always)]
fn index_of(name: &caller::Text<'_, u8>) -> u32 {
    // SAFETY: a string that ends.
    unsafe { if_nametoindex(name.place().cast()) }
}
/// The index of the interface whose name starts at `at`.
fn interface(text: &Text, at: usize) -> u32
    requires at <= 511, text@[511] == 0,
{
    index_of(&ended(tail(text, at), Ghost(511 - at)))
}

/// The number of a scope: decimal digits only.
fn scope_number(s: &[u8], from: usize) -> (r: Option<Option<u32>>)
    requires from <= s.len(),
{
    if from == s.len() { return None; }
    let mut i = from;
    while i < s.len()
        invariant from <= i <= s.len(), forall|j: int| from <= j < i ==> 48 <= #[trigger] s@[j] <= 57,
        decreases s.len() - i,
    {
        if s[i] < 48 || s[i] > 57 { return None; }
        i += 1;
    }
    let mut value = 0u64;
    i = from;
    while i < s.len()
        invariant from <= i <= s.len(), value <= 0xffff_ffff,
            forall|j: int| from <= j < s.len() ==> 48 <= #[trigger] s@[j] <= 57,
        decreases s.len() - i,
    {
        match scope_digit(value, s[i] - 48) { Some(v) => { value = v; } None => { return Some(None); } }
        i += 1;
    }
    Some(Some(value as u32))
}

/// Parse an address literal. Ok(None) means that `text` is not a literal.
pub(crate) fn literal(text: &[u8], family: i32) -> (r: Result<Option<Address>, i32>)
    ensures
        r matches Ok(Some(a)) ==> a.family == AF_INET || a.family == AF_INET6,
        r matches Ok(Some(a)) ==> family == AF_INET || family == AF_INET6 ==> a.family == family,
{
    let mut copy = [0u8; 512];
    if text.len() >= 512 { return Ok(None); }
    let mut percent = text.len();
    let mut i = 0usize;
    while i < text.len()
        invariant i <= text.len() < 512, copy@[511] == 0,
            percent < i || percent == text.len(),
        decreases text.len() - i,
    {
        copy[i] = text[i];
        if text[i] == 37 && percent == text.len() { percent = i; }
        i += 1;
    }
    if let Some(v4) = ipv4(&copy) {
        return if family == AF_INET6 { Err(EAI_NODATA) } else { Ok(Some(Address::new(AF_INET, &v4))) };
    }
    if percent < 64 && percent < text.len() { copy[percent] = 0; }
    let Some(v6) = ipv6(&copy) else { return Ok(None); };
    if family == AF_INET { return Err(EAI_NODATA); }
    let mut a = Address::new(AF_INET6, &v6);
    if percent < text.len() {
        match scope_number(text, percent + 1) {
            Some(Some(n)) => { a.scope = n; }
            Some(None) => { return Err(EAI_NONAME); }
            None => {
                // Interface names are meaningful for link-local scopes only.
                if !link_local(&a.bytes) { return Err(EAI_NONAME); }
                a.scope = interface(&copy, percent + 1);
                if a.scope == 0 { return Err(EAI_NONAME); }
            }
        }
    }
    Ok(Some(a))
}

/// Unicast or multicast link-local.
fn link_local(a: &[u8; 16]) -> bool {
    a[0] == 0xfe && a[1] & 0xc0 == 0x80 || a[0] == 0xff && a[1] & 15 == 2
}

/// The settings of resolv.conf.
pub(crate) struct Conf {
    pub(crate) servers: [Address; 3],
    pub(crate) count: usize,
    pub(crate) attempts: u32,
    pub(crate) dots: u32,
    pub(crate) timeout: u32,
    pub(crate) search: Name,
}
pub(crate) open spec fn sane(c: Conf) -> bool {
    c.count <= 3 && c.attempts <= 10 && c.dots <= 15 && c.timeout <= 60 && c.search@[255] == 0
}

/// Reject a different initial byte before comparing a whole option name.
fn option_at(line: &[u8], pos: usize, name: &[u8]) -> (r: bool)
    requires pos < line.len(),
    ensures r == found(line@, pos as int, name@),
{
    if !name.is_empty() && *at(line, pos) != name[0] {
        assert(line@[pos as int] != name@[0]);
        return false;
    }
    is_at(line, pos, name)
}

/// The number after the first `name`, or `old` without one.
#[inline(never)]
fn option(line: &[u8], from: usize, name: &[u8], limit: u32, old: u32) -> (r: u32)
    requires from <= line.len(), limit <= 60, old <= limit,
    ensures r <= limit,
        r != old ==> exists|i: int| from <= i && found(line@, i, name@)
            && i + name.len() < line.len() && 48 <= line@[i + name.len()] <= 57
            && forall|j: int| from <= j < i ==> !found(line@, j, name@),
{
    // A match needs at least one digit after the name.
    if name.len() >= line.len() - from { return old; }
    let last = line.len() - name.len() - 1;
    let mut at = from;
    while at < last && !option_at(line, at, name)
        invariant from <= at <= last, last + name.len() + 1 == line.len(),
            forall|j: int| from <= j < at ==> !found(line@, j, name@),
        decreases last - at,
    {
        at += 1;
    }
    if !is_at(line, at, name) { return old; }
    let start = at + name.len();
    let mut i = start;
    let mut value = 0u32;
    while i < line.len() && 48 <= line[i] && line[i] <= 57
        invariant start <= i <= line.len(), value <= limit <= 60,
            i > start ==> 48 <= line@[start as int] <= 57,
        decreases line.len() - i,
    {
        value = option_digit(value, line[i] - 48, limit);
        i += 1;
    }
    if i > start { value } else { old }
}

/// Whether the line starts with this word and a space.
fn keyword(line: &[u8], word: &[u8]) -> (r: bool)
    ensures r ==> word.len() < line.len(),
{
    is_at(line, 0, word) && word.len() < line.len() && space(line[word.len()])
}

/// Follow one line of resolv.conf.
fn configure(c: &mut Conf, line: &[u8])
    requires sane(*old(c)),
    ensures sane(*final(c)),
{
    if keyword(line, b"options") {
        c.dots = option(line, 7, b"ndots:", 15, c.dots);
        c.attempts = option(line, 7, b"attempts:", 10, c.attempts);
        c.timeout = option(line, 7, b"timeout:", 60, c.timeout);
    } else if keyword(line, b"nameserver") {
        if c.count < 3 {
            let (start, end) = token(line, 10);
            if let Some(word) = line.get(start..end) {
                if let Ok(Some(a)) = literal(word, AF_UNSPEC) {
                    c.servers[c.count] = a;
                    c.count = c.count + 1;
                }
            }
        }
    } else if keyword(line, b"domain") || keyword(line, b"search") {
        // The last such line wins.
        c.search = [0; 256];
        let start = seek(line, 6, false);
        let mut i = 0usize;
        while i < 255 && i < line.len() - start
            invariant sane(*c), start <= line.len(),
            decreases 255 - i,
        {
            c.search[i] = *at(line, start + i);
            i += 1;
        }
    }
}

/// Read resolv.conf. That a file ends is not proved.
#[verifier::exec_allows_no_decreases_clause]
pub(crate) fn load() -> (r: Result<Conf, i32>)
    ensures r matches Ok(c) ==> sane(c) && c.count > 0,
{
    let mut c = Conf {
        servers: [Address::empty(); 3],
        count: 0,
        attempts: 2,
        dots: 1,
        timeout: 5,
        search: [0; 256],
    };
    let mut buf = [0u8; 256];
    match Lines::open(Source::Conf) {
        Err(()) => { return Err(EAI_SYSTEM); }
        Ok(None) => {}
        Ok(Some(mut lines)) => {
            while let Some(n) = lines.next(&mut buf)
                invariant sane(c), whole(lines),
            {
                let Some(line) = buf.get(..n) else { continue; };
                if (n == 0 || line[n - 1] != 10) && !lines.ended {
                    // Ignore a truncated line rather than misread it.
                    lines.skip_line();
                    continue;
                }
                configure(&mut c, line);
            }
        }
    }
    if c.count == 0 {
        c.servers[0] = Address::new(AF_INET, &[127, 0, 0, 1]);
        c.count = 1;
    }
    Ok(c)
}
}
