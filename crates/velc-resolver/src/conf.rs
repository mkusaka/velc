//! Text sources: address literals, line files and /etc/resolv.conf.
use super::{
    AF_INET, AF_INET6, AF_UNSPEC, Address, EAI_NODATA, EAI_NONAME, EAI_SYSTEM, gate::errno,
};
use core::ffi::{CStr, c_char, c_void};
use vstd::prelude::*;

unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: i32, buf: *mut c_void, n: usize) -> isize;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: i32) -> i32;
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
}

pub(crate) fn space(b: u8) -> bool {
    matches!(b, b' ' | 9..=13)
}
/// First run of non-space bytes, and the rest starting at its end.
pub(crate) fn token(s: &[u8]) -> (&[u8], &[u8]) {
    let start = s.iter().position(|b| !space(*b)).unwrap_or(s.len());
    let s = s.get(start..).unwrap_or_default();
    let end = s.iter().position(|b| space(*b)).unwrap_or(s.len());
    (
        s.get(..end).unwrap_or_default(),
        s.get(end..).unwrap_or_default(),
    )
}
pub(crate) fn find(s: &[u8], what: &[u8]) -> Option<usize> {
    s.windows(what.len().max(1)).position(|w| w == what)
}

const CLOEXEC: i32 = 0o2000000;

/// A text file that is read without memory from the allocator, so a host is
/// also found when there is none.
pub(crate) struct Lines {
    fd: i32,
    ended: bool,
    at: usize,
    filled: usize,
    block: [u8; 1024],
}
impl Lines {
    /// Ok(None) means that the file does not exist or may not be read.
    pub(crate) fn open(path: &CStr) -> Result<Option<Self>, ()> {
        // SAFETY: the path is terminated.
        let fd = unsafe { open(path.as_ptr(), CLOEXEC) };
        if fd >= 0 {
            return Ok(Some(Self {
                fd,
                ended: false,
                at: 0,
                filled: 0,
                block: [0; 1024],
            }));
        }
        if matches!(errno(), 2 | 13 | 20) {
            Ok(None)
        } else {
            Err(())
        }
    }
    /// The next byte, or nothing at the end or after an error.
    #[inline(always)]
    fn byte(&mut self) -> Option<u8> {
        if self.at == self.filled {
            if self.ended {
                return None;
            }
            // SAFETY: the block takes as many bytes as the call says.
            let n = unsafe { read(self.fd, self.block.as_mut_ptr().cast(), self.block.len()) };
            self.at = 0;
            self.filled = usize::try_from(n).unwrap_or(0);
            self.ended = n == 0;
        }
        let b = *self.block.get(..self.filled)?.get(self.at)?;
        self.at += 1;
        Some(b)
    }
    /// Next piece of at most `buf.len() - 1` bytes, up to a newline. The text
    /// of a line ends at a nul byte.
    pub(crate) fn next<'a>(&mut self, buf: &'a mut [u8]) -> Option<&'a mut [u8]> {
        let mut used = 0;
        while used + 1 < buf.len() {
            let Some(b) = self.byte() else {
                if used == 0 || !self.ended {
                    return None;
                }
                break;
            };
            *buf.get_mut(used)? = b;
            used += 1;
            if b == b'\n' {
                break;
            }
        }
        let line = buf.get_mut(..used)?;
        let n = line.iter().position(|b| *b == 0).unwrap_or(line.len());
        line.get_mut(..n)
    }
    /// Discard the rest of a line that did not fit.
    fn skip_line(&mut self) {
        while !matches!(self.byte(), None | Some(b'\n')) {}
    }
    fn ended(&self) -> bool {
        self.ended
    }
}
impl Drop for Lines {
    #[inline(always)]
    fn drop(&mut self) {
        // SAFETY: opened by `open` and closed once.
        unsafe {
            close(self.fd);
        }
    }
}

/// Parse an address literal. Ok(None) means that `text` is not a literal.
pub(crate) fn literal(text: &[u8], family: i32) -> Result<Option<Address>, i32> {
    let mut copy = [0u8; 256];
    let Some(space) = copy.get_mut(..text.len()).filter(|_| text.len() < 256) else {
        return Ok(None);
    };
    space.copy_from_slice(text);
    let mut v4 = [0u8; 4];
    // SAFETY: the copy is terminated and the output has four bytes.
    if unsafe { inet_aton(copy.as_ptr().cast(), &raw mut v4) } > 0 {
        return if family == AF_INET6 {
            Err(EAI_NODATA)
        } else {
            Ok(Some(Address::new(AF_INET, &v4)))
        };
    }
    let percent = text.iter().position(|b| *b == b'%');
    if let Some(b) = percent.filter(|p| *p < 64).and_then(|p| copy.get_mut(p)) {
        *b = 0;
    }
    let mut a = Address {
        family: AF_INET6,
        ..Address::EMPTY
    };
    // SAFETY: as above, with sixteen output bytes.
    if unsafe { inet_pton(AF_INET6, copy.as_ptr().cast(), a.bytes.as_mut_ptr().cast()) } <= 0 {
        return Ok(None);
    }
    if family == AF_INET {
        return Err(EAI_NODATA);
    }
    if let Some(scope) = percent.and_then(|p| text.get(p + 1..)) {
        let digits = !scope.is_empty() && scope.iter().all(u8::is_ascii_digit);
        if digits {
            for d in scope {
                a.scope = scope_digit(u64::from(a.scope), d - b'0').ok_or(EAI_NONAME)? as u32;
            }
        } else {
            // Interface names are meaningful for link-local scopes only.
            if !link_local(&a.bytes) {
                return Err(EAI_NONAME);
            }
            let at = percent.unwrap_or(0) + 1;
            // SAFETY: `at` is at most the position of the terminator.
            a.scope = unsafe { if_nametoindex(copy.as_ptr().add(at).cast()) };
            if a.scope == 0 {
                return Err(EAI_NONAME);
            }
        }
    }
    Ok(Some(a))
}

/// Unicast or multicast link-local.
pub(crate) fn link_local(a: &[u8; 16]) -> bool {
    a[0] == 0xfe && a[1] & 0xc0 == 0x80 || a[0] == 0xff && a[1] & 15 == 2
}

pub(crate) struct Conf {
    pub(crate) servers: [Address; 3],
    pub(crate) count: usize,
    pub(crate) attempts: u32,
    pub(crate) dots: u32,
    pub(crate) timeout: u32,
    pub(crate) search: [u8; 256],
}

fn option(line: &[u8], name: &[u8], limit: u32) -> Option<u32> {
    let at = find(line, name)? + name.len();
    let digits = line.get(at..)?;
    let mut value = 0;
    let mut any = false;
    for d in digits.iter().take_while(|d| d.is_ascii_digit()) {
        value = option_digit(value, d - b'0', limit);
        any = true;
    }
    any.then_some(value)
}

pub(crate) fn load() -> Result<Conf, i32> {
    let mut c = Conf {
        servers: [Address::EMPTY; 3],
        count: 0,
        attempts: 2,
        dots: 1,
        timeout: 5,
        search: [0; 256],
    };
    let mut buf = [0u8; 256];
    if let Some(mut lines) = Lines::open(c"/etc/resolv.conf").map_err(|()| EAI_SYSTEM)? {
        while let Some(line) = lines.next(&mut buf) {
            if !line.contains_newline() && !lines.ended() {
                // Ignore a truncated line rather than misread it.
                lines.skip_line();
                continue;
            }
            let keyword = |word: &[u8]| {
                line.strip_prefix(word)
                    .filter(|r| r.first().is_some_and(|b| space(*b)))
            };
            if let Some(rest) = keyword(b"options") {
                if let Some(v) = option(rest, b"ndots:", 15) {
                    c.dots = v;
                }
                if let Some(v) = option(rest, b"attempts:", 10) {
                    c.attempts = v;
                }
                if let Some(v) = option(rest, b"timeout:", 60) {
                    c.timeout = v;
                }
            } else if let Some(rest) = keyword(b"nameserver") {
                if let Some(slot) = c.servers.get_mut(c.count)
                    && let Ok(Some(a)) = literal(token(rest).0, AF_UNSPEC)
                {
                    *slot = a;
                    c.count += 1;
                }
            } else if let Some(rest) = keyword(b"domain").or_else(|| keyword(b"search")) {
                // The last such line wins.
                c.search = [0; 256];
                let start = rest.iter().position(|b| !space(*b)).unwrap_or(rest.len());
                for (to, from) in c.search.iter_mut().zip(rest.iter().skip(start)) {
                    *to = *from;
                }
            }
        }
    }
    if c.count == 0 {
        c.servers[0] = Address::new(AF_INET, &[127, 0, 0, 1]);
        c.count = 1;
    }
    Ok(c)
}

trait Newline {
    fn contains_newline(&self) -> bool;
}
impl Newline for [u8] {
    #[inline(always)]
    fn contains_newline(&self) -> bool {
        self.last() == Some(&b'\n')
    }
}
