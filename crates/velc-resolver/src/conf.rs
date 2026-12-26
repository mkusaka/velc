//! Text sources: address literals, line files and /etc/resolv.conf.
//!
//! Proved for every line: no access outside a buffer, C strings that end in
//! their buffer, and the limits of `Conf`. Trusted are the C functions below.
use super::{
    AF_INET, AF_INET6, AF_UNSPEC, Address, EAI_NODATA, EAI_NONAME, EAI_SYSTEM, gate::errno,
};
use core::ffi::{c_char, c_void};
use vstd::prelude::*;

unsafe extern "C" {
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut c_void;
    fn fclose(f: *mut c_void) -> i32;
    fn fgets(out: *mut c_char, n: i32, f: *mut c_void) -> *mut c_char;
    fn getc(f: *mut c_void) -> i32;
    fn feof(f: *mut c_void) -> i32;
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
pub(crate) fn is_at(s: &[u8], at: usize, what: &[u8]) -> (r: bool)
    ensures r == found(s@, at as int, what@),
{
    if at > s.len() || what.len() > s.len() - at { return false; }
    let mut i = 0usize;
    while i < what.len()
        invariant i <= what.len(), at + what.len() <= s.len(),
            forall|j: int| 0 <= j < i ==> s@[at + j] == #[trigger] what@[j],
        decreases what.len() - i,
    {
        if s[at + i] != what[i] {
            assert(s@[at + i] != what@[i as int]);
            return false;
        }
        i += 1;
    }
    true
}

/// A file that is read by lines.
#[verifier::external_body]
pub(crate) struct Lines(*mut c_void);

/// The files that are read here.
#[derive(Clone, Copy)]
pub(crate) enum Source { Conf, Hosts }

impl Lines {
    /// Ok(None) means that the file does not exist or may not be read.
    #[verifier::external_body]
    pub(crate) fn open(source: Source) -> Result<Option<Self>, ()> {
        let path = match source { Source::Conf => c"/etc/resolv.conf", Source::Hosts => c"/etc/hosts" };
        // SAFETY: both strings are terminated.
        let f = unsafe { fopen(path.as_ptr(), c"rbe".as_ptr()) };
        if !f.is_null() {
            return Ok(Some(Self(f)));
        }
        if matches!(errno(), 2 | 13 | 20) { Ok(None) } else { Err(()) }
    }

    /// Next piece of at most `buf.len() - 1` bytes, up to a newline, with a zero
    /// byte after it. False at the end. What is in the buffer is not believed.
    #[verifier::external_body]
    fn read(&mut self, buf: &mut [u8]) -> bool
        requires 0 < old(buf).len() <= 0x7fff_ffff,
        ensures final(buf).len() == old(buf).len(),
    {
        // SAFETY: the stream is open, and the length is that of the buffer.
        unsafe { !fgets(buf.as_mut_ptr().cast(), buf.len() as i32, self.0).is_null() }
    }

    /// The length of the next line, or of the next piece of a longer one. It ends
    /// before the first zero byte.
    pub(crate) fn next(&mut self, buf: &mut [u8]) -> (r: Option<usize>)
        requires 0 < old(buf).len() <= 0x7fff_ffff,
        ensures final(buf).len() == old(buf).len(), r matches Some(n) ==> n <= final(buf).len(),
    {
        if !self.read(buf) { return None; }
        let mut n = 0usize;
        while n < buf.len() && buf[n] != 0
            invariant n <= buf.len(),
            decreases buf.len() - n,
        {
            n += 1;
        }
        Some(n)
    }

    /// Discard the rest of a line that did not fit.
    #[verifier::external_body]
    fn skip_line(&mut self) {
        // SAFETY: the stream is open.
        while !matches!(unsafe { getc(self.0) }, -1 | 10) {}
    }

    #[verifier::external_body]
    fn ended(&self) -> bool {
        // SAFETY: the stream is open.
        unsafe { feof(self.0) != 0 }
    }
}
impl Drop for Lines {
    #[verifier::external_body]
    #[inline(always)]
    fn drop(&mut self)
        opens_invariants none
        no_unwind
    {
        // SAFETY: opened by `open` and closed once.
        unsafe {
            fclose(self.0);
        }
    }
}

/// A text that ends before the last byte of its buffer.
pub(crate) type Name = [u8; 256];

/// C `inet_aton`.
#[verifier::external_body]
fn ipv4(text: &Name) -> Option<[u8; 4]>
    requires text@[255] == 0,
{
    let mut out = [0u8; 4];
    // SAFETY: the text is terminated and the output has four bytes.
    (unsafe { inet_aton(text.as_ptr().cast(), &raw mut out) } > 0).then_some(out)
}
/// C `inet_pton` for IPv6.
#[verifier::external_body]
fn ipv6(text: &Name) -> Option<[u8; 16]>
    requires text@[255] == 0,
{
    let mut out = [0u8; 16];
    // SAFETY: the text is terminated and the output has sixteen bytes.
    (unsafe { inet_pton(AF_INET6, text.as_ptr().cast(), out.as_mut_ptr().cast()) } > 0).then_some(out)
}
/// C `if_nametoindex` for the text that starts at `at`.
#[verifier::external_body]
fn interface(text: &Name, at: usize) -> u32
    requires at <= 255, text@[255] == 0,
{
    // SAFETY: `at` is at most the position of the last terminator.
    unsafe { if_nametoindex(text.as_ptr().add(at).cast()) }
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
    let mut copy = [0u8; 256];
    if text.len() >= 256 { return Ok(None); }
    let mut percent = text.len();
    let mut i = 0usize;
    while i < text.len()
        invariant i <= text.len() < 256, copy@[255] == 0,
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

/// The number after the first `name`, or `old` without one.
fn option(line: &[u8], from: usize, name: &[u8], limit: u32, old: u32) -> (r: u32)
    requires from <= line.len(), limit <= 60, old <= limit,
    ensures r <= limit,
{
    let mut at = from;
    while at < line.len() && !is_at(line, at, name)
        invariant from <= at <= line.len(),
        decreases line.len() - at,
    {
        at += 1;
    }
    if !is_at(line, at, name) { return old; }
    let start = at + name.len();
    let mut i = start;
    let mut value = 0u32;
    while i < line.len() && 48 <= line[i] && line[i] <= 57
        invariant start <= i <= line.len(), value <= limit <= 60,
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
            c.search[i] = line[start + i];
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
                invariant sane(c),
            {
                let Some(line) = buf.get(..n) else { continue; };
                if (n == 0 || line[n - 1] != 10) && !lines.ended() {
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
