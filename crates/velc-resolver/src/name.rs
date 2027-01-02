//! Name to address lookup and address ordering.
use super::{
    AF_INET, AF_INET6, AF_UNSPEC, Address, EAI_AGAIN, EAI_FAIL, EAI_NODATA, EAI_NONAME, EAI_SYSTEM,
    MAX_ADDRESSES,
    caller::{self, Room},
    conf::{self, Conf, Lines, is_at, seek, space, token},
    kernel::{self, Source},
    query::{Answers, join, make},
    transport::{Exchange, encode, exchange},
};
#[cfg(verus_keep_ghost)]
use super::{
    caller::{layouts, lendable},
    conf::{found, sane, spaced, whole},
};
use core::{ffi::c_char, ptr};
use vstd::prelude::*;

core::arch::global_asm!(".hidden __velc_lookup_name");
unsafe extern "C" {
    fn mbstowcs(to: *mut u32, from: *const c_char, n: usize) -> usize;
    fn dn_expand(
        base: *const u8,
        end: *const u8,
        from: *const u8,
        to: *mut c_char,
        room: i32,
    ) -> i32;
}

verus! {
const PASSIVE: i32 = 1;
const NUMERICHOST: i32 = 4;
const V4MAPPED: i32 = 8;
const ALL: i32 = 16;

const RR_A: u16 = 1;
const RR_CNAME: u16 = 5;
const RR_AAAA: u16 = 28;

type Canon = conf::Name;
type List = [Address; MAX_ADDRESSES];

/// Sort key of one destination, larger first: usable, same scope, same label,
/// precedence, small scope, long common prefix and original order.
fn sort_key(usable: bool, scope: bool, label: bool, precedence: u8, reach: u8,
    prefix: u8, position: usize) -> (r: i32)
    requires precedence <= 50, reach <= 15, prefix <= 128, position < 48,
    ensures r > 0,
        r as int == (if usable { 0x4000_0000int } else { 0 })
            + (if scope { 0x2000_0000int } else { 0 })
            + (if label { 0x1000_0000int } else { 0 })
            + precedence as int * 0x10_0000 + (15 - reach as int) * 0x1_0000
            + prefix as int * 0x100 + 48 - position as int,
{
    let a: i32 = if usable { 0x4000_0000 } else { 0 };
    let b: i32 = if scope { 0x2000_0000 } else { 0 };
    let c: i32 = if label { 0x1000_0000 } else { 0 };
    a + b + c + precedence as i32 * 0x10_0000 + (15 - reach) as i32 * 0x1_0000
        + prefix as i32 * 0x100 + (48 - position) as i32
}

/// Lookup status of a response: None continues with its records.
fn response_status(len: usize, code: u8) -> (r: Option<i32>)
    ensures
        len < 4 || code & 15 == 2 ==> r == Some(-3i32),
        len >= 4 && code & 15 == 3 ==> r == Some(0i32),
        len >= 4 && code & 15 == 0 ==> r.is_none(),
        len >= 4 && code & 15 != 0 && code & 15 != 2 && code & 15 != 3 ==> r == Some(-4i32),
{
    let c = code & 15;
    if len < 4 || c == 2 { Some(EAI_AGAIN) }
    else if c == 3 { Some(0) }
    else if c != 0 { Some(EAI_FAIL) }
    else { None }
}

/// Characters of a text in the current locale, or the largest number if it has
/// an invalid sequence. Trusted because it calls C: mbstowcs reads up to the
/// zero byte, which the contract proves to be there, and a null output makes
/// it only count. Tested by tests/aarch64/dns/answers.c and gaps/resolver.c.
#[verifier::external_body]
fn characters(text: &Canon) -> usize
    requires text@[255] == 0,
{
    // SAFETY: the array ends with a zero byte; nothing is written.
    unsafe { mbstowcs(ptr::null_mut(), text.as_ptr().cast(), 0) }
}

/// Expand a compressed name inside `packet` into `to`. Trusted because it calls
/// C: the dn_expand of the net unit, whose code is verified there for every
/// message and position. This contract proves that the position is one of the
/// message, and the type that the output has 256 bytes. If the result is false,
/// a part of the name can be in `to`. Tested by tests/aarch64/dns/answers.c.
#[verifier::external_body]
fn expand(packet: &[u8], at: usize, to: &mut Canon) -> bool
    requires at <= packet.len(),
{
    let range = packet.as_ptr_range();
    // SAFETY: the start lies inside the packet or at its end; the output has
    // 256 bytes, and being borrowed for writing it is not in the packet.
    unsafe {
        dn_expand(range.start, range.end, range.start.add(at), to.as_mut_ptr().cast(), 256) > 0
    }
}

fn host_byte(b: u8) -> (r: bool)
    ensures r == (b >= 0x80 || b == 46 || b == 45 || 48 <= b <= 57 || 65 <= b <= 90 || 97 <= b <= 122),
{
    b >= 0x80 || matches!(b, b'.' | b'-' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z')
}

/// Whether text can be published as a host name. Bytes above 127 are allowed
/// if the whole name is valid in the current locale.
fn valid_host(name: &[u8]) -> (r: bool)
    ensures r ==> 0 < name.len() < 255,
{
    let mut copy = [0u8; 256];
    if name.is_empty() || name.len() >= 255 { return false; }
    let mut fine = true;
    let mut i = 0usize;
    while i < name.len()
        invariant i <= name.len() < 255, copy@[255] == 0,
        decreases name.len() - i,
    {
        let Some(&b) = name.get(i) else { return false; };
        copy[i] = b;
        fine = fine && host_byte(b);
        i += 1;
    }
    characters(&copy) != usize::MAX && fine
}

/// The bytes before the first zero byte.
fn text(buf: &[u8]) -> (r: &[u8])
    ensures r.len() <= buf.len(), r@ == buf@.subrange(0, r.len() as int),
        forall|i: int| 0 <= i < r.len() ==> #[trigger] r@[i] != 0,
        r.len() == buf.len() || buf@[r.len() as int] == 0,
{
    let mut n = 0usize;
    while n < buf.len()
        invariant n <= buf.len(), forall|i: int| 0 <= i < n ==> #[trigger] buf@[i] != 0,
        ensures n <= buf.len(), n == buf.len() || buf@[n as int] == 0,
            forall|i: int| 0 <= i < n ==> #[trigger] buf@[i] != 0,
        decreases buf.len() - n,
    {
        match buf.get(n) { Some(&b) => if b == 0 { break; }, None => break }
        n += 1;
    }
    match buf.get(..n) { Some(r) => r, None => buf }
}

/// Store at most 255 bytes and a zero byte. The rest of `to` stays.
fn set_text(to: &mut Canon, from: &[u8])
    ensures ({
        let n = if from.len() < 255 { from.len() as int } else { 255 };
        final(to)@[n] == 0 && (forall|i: int| 0 <= i < n ==> #[trigger] final(to)@[i] == from@[i])
            && forall|i: int| n < i < 256 ==> #[trigger] final(to)@[i] == old(to)@[i]
    }),
{
    let mut i = 0usize;
    while i < 255
        invariant i <= 255, i <= from.len(), forall|j: int| 0 <= j < i ==> #[trigger] to@[j] == from@[j],
            forall|j: int| i <= j < 256 ==> #[trigger] to@[j] == old(to)@[j],
        ensures i <= 255, i == 255 || i == from.len(), i <= from.len(),
            forall|j: int| 0 <= j < i ==> #[trigger] to@[j] == from@[j],
            forall|j: int| i <= j < 256 ==> #[trigger] to@[j] == old(to)@[j],
        decreases 255 - i,
    {
        let Some(&b) = from.get(i) else { break; };
        to[i] = b;
        i += 1;
    }
    to[i] = 0;
}

/// Store the addresses of type `kind` in an answer behind the first `count` of
/// the list, and the last valid alias in `canon`. Any message is allowed. An
/// address of the wrong size ends the message, as in the reference.
fn collect(packet: &[u8], kind: u16, list: &mut List, count: usize, canon: &mut Canon) -> (r: usize)
    ensures count <= r, r == count || r <= MAX_ADDRESSES,
        old(canon)@[255] == 0 ==> final(canon)@[255] == 0,
        forall|i: int| 0 <= i < count && i < MAX_ADDRESSES ==> #[trigger] final(list)@[i] == old(list)@[i],
{
    let mut count = count;
    let ghost start = count;
    let ghost before = list@;
    let mut answers = Answers::new(packet);
    while let Some(a) = answers.next(packet)
        invariant old(canon)@[255] == 0 ==> canon@[255] == 0, start <= count, count == start || count <= MAX_ADDRESSES,
            forall|i: int| 0 <= i < start && i < MAX_ADDRESSES ==> #[trigger] list@[i] == before[i],
        decreases answers.left,
    {
        if a.kind == RR_CNAME {
            let mut target = [0u8; 256];
            if expand(packet, a.at, &mut target) {
                let alias = text(&target);
                if valid_host(alias) { set_text(canon, alias); }
            }
            continue;
        }
        if count >= MAX_ADDRESSES || a.kind != kind { continue; }
        let (family, size) = if kind == RR_A { (AF_INET, 4usize) } else { (AF_INET6, 16usize) };
        if a.len != size { break; }
        let Some(data) = packet.get(a.at..a.at + a.len) else { break; };
        list[count] = Address::new(family, data);
        count += 1;
    }
    count
}

/// The name of the last record of type PTR, or an empty text if it is damaged.
/// Without such a record `out` stays.
pub(crate) fn last_pointer(packet: &[u8], out: &mut Canon) {
    let mut answers = Answers::new(packet);
    while let Some(a) = answers.next(packet)
        decreases answers.left,
    {
        if a.kind == RR_PTR && !expand(packet, a.at, out) { out[0] = 0; }
    }
}
pub const RR_PTR: u16 = 12;

/// The addresses that were found: the first `count` of the list.
struct Found<'a> {
    list: &'a mut List,
    count: usize,
}
spec fn fits(f: Found) -> bool {
    f.count <= MAX_ADDRESSES
}
impl<'a> Found<'a> {
    fn push(&mut self, a: Address)
        requires fits(*old(self)),
        ensures fits(*final(self)), final(self).count >= old(self).count,
            old(self).count < MAX_ADDRESSES ==> final(self).count == old(self).count + 1
                && final(self).list@ == old(self).list@.update(old(self).count as int, a),
    {
        if self.count < MAX_ADDRESSES {
            self.list[self.count] = a;
            self.count = self.count + 1;
        }
    }
}

fn from_null(out: &mut Found, family: i32, flags: i32)
    requires fits(*old(out)),
    ensures fits(*final(out)),
{
    let passive = flags & PASSIVE != 0;
    if family != AF_INET6 {
        let mut a = Address::empty();
        a.family = AF_INET;
        if !passive { a.bytes[0] = 127; a.bytes[3] = 1; }
        out.push(a);
    }
    if family != AF_INET {
        let mut a = Address::empty();
        a.family = AF_INET6;
        if !passive { a.bytes[15] = 1; }
        out.push(a);
    }
}

/// Does `line` contain `name` as a word after its first byte?
fn mentions(line: &[u8], name: &[u8]) -> (r: bool)
    ensures r == exists|at: int| 0 < at && at + name.len() < line.len() && #[trigger] found(line@, at, name@)
        && spaced(line@[at - 1]) && spaced(line@[at + name.len()]),
{
    let mut at = 1usize;
    while at < line.len() && name.len() < line.len() - at
        invariant 0 < at, at <= line.len() || at == 1,
            forall|k: int| 0 < k < at && k + name.len() < line.len() && #[trigger] found(line@, k, name@)
                ==> !(spaced(line@[k - 1]) && spaced(line@[k + name.len()])),
        decreases line.len() - at,
    {
        if is_at(line, at, name) && space(*caller::at(line, at - 1)) && space(*caller::at(line, at + name.len())) {
            return true;
        }
        at += 1;
    }
    false
}

/// The length of a line of an address file without its comment, which begins
/// with a newline from now on.
pub(crate) fn uncommented(line: &mut [u8], n: usize) -> (r: usize)
    requires n <= old(line).len(),
    ensures r <= n, final(line).len() == old(line).len(),
{
    let mut i = 0usize;
    while i < n && *caller::at(line, i) != 35
        invariant i <= n <= line.len(),
        decreases n - i,
    {
        i += 1;
    }
    if i == n { return n; }
    *caller::at_mut(line, i) = 10;
    i + 1
}

/// Search /etc/hosts. That the file ends is not proved. Not inlined, as `from_dns`.
#[inline(never)]
#[verifier::exec_allows_no_decreases_clause]
fn from_hosts(out: &mut Found, canon: &mut Canon, name: &[u8], family: i32) -> (r: Result<(), i32>)
    requires fits(*old(out)), old(canon)@[255] == 0,
    ensures fits(*final(out)), final(canon)@[255] == 0,
{
    let mut lines = match Lines::open(Source::Hosts) {
        Ok(Some(lines)) => lines,
        Ok(None) => { return Ok(()); }
        Err(()) => { return Err(EAI_SYSTEM); }
    };
    let mut buf = [0u8; 512];
    let mut wrong_family = false;
    let mut named = false;
    while out.count < MAX_ADDRESSES
        invariant fits(*out), canon@[255] == 0, whole(lines),
    {
        let Some(n) = lines.next(&mut buf) else { break; };
        let n = uncommented(&mut buf, n);
        let Some(line) = buf.get(..n) else { break; };
        if !mentions(line, name) { continue; }
        let end = seek(line, 0, true);
        let Some(number) = line.get(..end) else { break; };
        match conf::literal(number, family) {
            Ok(Some(a)) => { out.push(a); }
            Ok(None) => { continue; }
            Err(_) => { wrong_family = true; }
        }
        if !named && end < line.len() {
            // The first name of the first matching line is canonical.
            let (from, to) = token(line, end + 1);
            if let Some(first) = line.get(from..to) {
                if valid_host(first) {
                    named = true;
                    set_text(canon, first);
                }
            }
        }
    }
    if out.count == 0 && wrong_family { Err(EAI_NODATA) } else { Ok(()) }
}

/// Build the query for one type of address.
fn prepare(name: &Canon, kind: u16, q: &mut [u8; 280]) -> (r: Option<usize>)
    requires name@[255] == 0,
    ensures r matches Some(n) ==> n <= 280,
{
    let n = make(name, 1, kind as i32, q);
    // No authenticated data flag.
    q[3] = 0;
    n
}

/// What became of the answers: None if their records are to be read.
fn outcome(items: &[Exchange]) -> (r: Option<Result<(), i32>>) {
    let mut i = 0usize;
    while i < items.len()
        invariant i <= items.len(),
        decreases items.len() - i,
    {
        let code = match items[i].answer.get(3) { Some(&c) => c, None => 0 };
        match response_status(items[i].len, code) {
            None => {}
            Some(0) => { return Some(Ok(())); }
            Some(e) => { return Some(Err(e)); }
        }
        i += 1;
    }
    None
}

/// Store the addresses of one answer.
fn read_answer(out: &mut Found, canon: &mut Canon, item: &Exchange, kind: u16)
    requires fits(*old(out)), old(canon)@[255] == 0,
    ensures fits(*final(out)), final(canon)@[255] == 0,
{
    let n = if item.len < item.answer.len() { item.len } else { item.answer.len() };
    if let Some(packet) = item.answer.get(..n) {
        out.count = collect(packet, kind, out.list, out.count, canon);
    }
}

/// Query both families as needed. Ok with no result means a name error. Not inlined, so
/// that the stack has its buffers once, and not together with those of the hosts file.
#[inline(never)]
fn from_dns(out: &mut Found, canon: &mut Canon, name: &Canon, family: i32, conf: &Conf) -> (r: Result<(), i32>)
    requires fits(*old(out)), old(canon)@[255] == 0, name@[255] == 0,
    ensures fits(*final(out)), final(canon)@[255] == 0,
{
    // Not as pairs, of which the stack would have a second copy.
    let mut q4 = [0u8; 280];
    let mut q6 = [0u8; 280];
    let mut a4 = [0u8; 4800];
    let mut a6 = [0u8; 4800];
    let (four, six) = (family != AF_INET6, family != AF_INET);
    let (mut n4, mut n6) = (0usize, 0usize);
    if four {
        let Some(n) = prepare(name, RR_A, &mut q4) else { return Ok(()); };
        n4 = n;
    }
    if six {
        let Some(n) = prepare(name, RR_AAAA, &mut q6) else { return Ok(()); };
        n6 = n;
        // Distinct identifiers.
        if four && q6[0] == q4[0] { q6[0] = q6[0].wrapping_add(1); }
    }
    let (Some(q4), Some(q6)) = (q4.get(..n4), q6.get(..n6)) else { return Ok(()); };
    let mut items = [Exchange { query: q4, answer: &mut a4, len: 0 }, Exchange { query: q6, answer: &mut a6, len: 0 }];
    let (from, to) = (if four { 0usize } else { 1 }, if six { 2usize } else { 1 });
    let Some(used) = items.get_mut(from..to) else { return Ok(()); };
    if !exchange(used, conf) { return Err(EAI_SYSTEM); }
    if let Some(r) = outcome(used) { return r; }
    // IPv6 records first, then IPv4.
    if six { read_answer(out, canon, &items[1], RR_AAAA); }
    if four { read_answer(out, canon, &items[0], RR_A); }
    if out.count == 0 { Err(EAI_NODATA) } else { Ok(()) }
}

fn count_dots(name: &[u8]) -> (r: usize)
    ensures r <= name.len(),
{
    let mut n = 0usize;
    let mut i = 0usize;
    while i < name.len()
        invariant n <= i <= name.len(),
        decreases name.len() - i,
    {
        if name[i] == 46 { n += 1; }
        i += 1;
    }
    n
}

fn from_dns_search(out: &mut Found, canon: &mut Canon, name: &[u8], family: i32) -> (r: Result<(), i32>)
    requires fits(*old(out)), old(canon)@[255] == 0, 0 < name.len() < 255,
    ensures fits(*final(out)), final(canon)@[255] == 0,
{
    let conf = match conf::load() { Ok(c) => c, Err(_) => { return Err(-1); } };
    let absolute = *caller::at(name, name.len() - 1) == 46;
    let Some(base) = name.get(..if absolute { name.len() - 1 } else { name.len() }) else { return Err(EAI_NONAME); };
    if base.is_empty() || base[base.len() - 1] == 46 { return Err(EAI_NONAME); }
    if count_dots(name) < conf.dots as usize && !absolute {
        let search = text(&conf.search);
        let mut at = 0usize;
        loop
            invariant fits(*out), canon@[255] == 0, at <= search.len(), base.len() < 255, sane(conf),
            decreases search.len() - at,
        {
            let (from, to) = token(search, at);
            let Some(domain) = search.get(from..to) else { break; };
            if domain.is_empty() { break; }
            at = to;
            if domain.len() >= 256 - base.len() - 1 { continue; }
            let mut full = [0u8; 256];
            join(&mut full, base, domain);
            *canon = full;
            from_dns(out, canon, &full, family, &conf)?;
            if out.count > 0 { return Ok(()); }
        }
    }
    let mut full = [0u8; 256];
    set_text(&mut full, name);
    set_text(canon, base);
    from_dns(out, canon, &full, family, &conf)
}

/// RFC 6724 policy without the deprecated ranges: (precedence, label, scope).
fn policy_of(a: &[u8; 16]) -> (r: (u8, u8, u8))
    ensures r.0 <= 50, r.2 <= 15,
{
    let run = zeros(a);
    let local = loopback(a, run);
    let (precedence, label) = if local { (50, 0) }
    else if mapped_after(a, run) { (35, 4) }
    else if a[0] == 0x20 && a[1] == 2 { (30, 2) }
    else if a[0] == 0x20 && a[1] == 1 && a[2] == 0 && a[3] == 0 { (5, 5) }
    else if a[0] & 0xfe == 0xfc { (3, 13) }
    else { (40, 1) };
    (precedence, label, scope_of(a, local))
}

spec fn zero_run(a: &[u8; 16], n: usize) -> bool {
    &&& n <= 16
    &&& forall|i: int| 0 <= i < n ==> a@[i] == 0
    &&& n < 16 ==> a@[n as int] != 0
}

/// The number of zero bytes at the start.
fn zeros(a: &[u8; 16]) -> (r: usize)
    ensures zero_run(a, r),
{
    let mut i = 0usize;
    while i < 16 && a[i] == 0
        invariant i <= 16, forall|j: int| 0 <= j < i ==> a@[j] == 0,
        decreases 16 - i,
    {
        i += 1;
    }
    i
}
fn loopback(a: &[u8; 16], run: usize) -> (r: bool)
    requires zero_run(a, run),
    ensures r == (a@[15] == 1 && forall|i: int| 0 <= i < 15 ==> a@[i] == 0),
{
    run == 15 && a[15] == 1
}
fn mapped_after(a: &[u8; 16], run: usize) -> (r: bool)
    requires zero_run(a, run),
    ensures r == (a@[10] == 0xff && a@[11] == 0xff && forall|i: int| 0 <= i < 10 ==> a@[i] == 0),
{
    run == 10 && a[10] == 0xff && a[11] == 0xff
}
/// Whether an IPv4 address is in the IPv6 one.
pub(crate) fn mapped(a: &[u8; 16]) -> (r: bool)
    ensures r == (a@[10] == 0xff && a@[11] == 0xff && forall|i: int| 0 <= i < 10 ==> a@[i] == 0),
{
    mapped_after(a, zeros(a))
}
fn scope_of(a: &[u8; 16], local: bool) -> (r: u8)
    ensures r <= 15,
        r == if a@[0] == 0xff { a@[1] & 15 }
            else if a@[0] == 0xfe && a@[1] & 0xc0 == 0x80 || local { 2 }
            else if a@[0] == 0xfe && a@[1] & 0xc0 == 0xc0 { 5 }
            else { 14 },
{
    let b = a[1];
    let low = b & 15;
    assert(b & 15 <= 15) by (bit_vector);
    if a[0] == 0xff { low }
    else if a[0] == 0xfe && a[1] & 0xc0 == 0x80 || local { 2 }
    else if a[0] == 0xfe && a[1] & 0xc0 == 0xc0 { 5 }
    else { 14 }
}

/// The number of leading bits that two addresses share.
fn common_bits(a: &[u8; 16], b: &[u8; 16]) -> (r: u8)
    ensures r <= 128,
{
    let mut i = 0usize;
    while i < 16
        invariant i <= 16,
        decreases 16 - i,
    {
        let d = a[i] ^ b[i];
        if d != 0 {
            proof { vstd::std_specs::bits::axiom_u8_leading_zeros(d); }
            return i as u8 * 8 + d.leading_zeros() as u8;
        }
        i += 1;
    }
    128
}

/// Source address the kernel selects for a destination. The outer None means
/// that the destination is unusable.
fn source_for(a: &Address) -> Option<Option<[u8; 16]>> {
    let mut to = encode(a.family, a);
    // The reference uses port 65535.
    to.0[2] = 0xff;
    to.0[3] = 0xff;
    match kernel::source(a.family, &to, kernel::address_len(a.family)) {
        None => None,
        Some(None) => Some(None),
        Some(Some(from)) => {
            let (at, end) = if a.family == AF_INET6 { (8usize, 24usize) } else { (4, 8) };
            match from.0.get(at..end) {
                Some(bytes) => Some(Some(Address::new(a.family, bytes).wide())),
                None => None,
            }
        }
    }
}

/// Order destinations by a subset of RFC 6724.
fn order(list: &mut [Address])
    requires old(list).len() <= MAX_ADDRESSES,
    ensures final(list).len() == old(list).len(),
        forall|i: int, j: int| 0 <= i < j < final(list).len() ==> (#[trigger] final(list)@[i]).key >= (#[trigger] final(list)@[j]).key,
{
    let n = list.len();
    let mut i = 0usize;
    while i < n
        invariant i <= n == list.len(), n <= MAX_ADDRESSES,
        decreases n - i,
    {
        let to = list[i].wide();
        let (precedence, label, reach) = policy_of(&to);
        let (mut same_scope, mut same_label, mut prefix) = (false, false, 0u8);
        let source = source_for(&list[i]);
        if let Some(Some(from)) = source {
            let (_, from_label, from_scope) = policy_of(&from);
            same_scope = from_scope == reach;
            same_label = from_label == label;
            prefix = common_bits(&from, &to);
        }
        list[i].key = sort_key(source.is_some(), same_scope, same_label, precedence, reach, prefix, i);
        i += 1;
    }
    // Keys are distinct, so any sorting method gives the same order.
    let mut end = 1usize;
    while end < n
        invariant 1 <= end, end <= n || n == 0, n == list.len(),
            forall|i: int, j: int| 0 <= i < j < end && j < n ==> (#[trigger] list@[i]).key >= (#[trigger] list@[j]).key,
        decreases n - end,
    {
        let mut at = end;
        while at > 0 && list[at - 1].key < list[at].key
            invariant at <= end < n == list.len(),
                forall|i: int, j: int| 0 <= i < j <= end && j != at ==> (#[trigger] list@[i]).key >= (#[trigger] list@[j]).key,
                forall|j: int| at < j <= end ==> list@[at as int].key >= (#[trigger] list@[j]).key,
            decreases at,
        {
            let a = list[at - 1];
            list[at - 1] = list[at];
            list[at] = a;
            at -= 1;
        }
        end += 1;
    }
}

/// Whether one of the first `count` has this family or, without `same`, another.
fn some_family(list: &[Address], count: usize, family: i32, same: bool) -> (r: bool)
    requires count <= list.len(),
    ensures r ==> exists|i: int| 0 <= i < count && (#[trigger] list@[i].family == family) == same,
{
    let mut i = 0usize;
    while i < count
        invariant i <= count <= list.len(),
        decreases count - i,
    {
        if (caller::at(list, i).family == family) == same { return true; }
        i += 1;
    }
    false
}

/// Turn the first `count` into mapped IPv6 addresses. Without `all`, IPv4 ones
/// stay only if there are no others.
fn map(list: &mut [Address], count: usize, all: bool) -> (r: usize)
    requires count <= old(list).len(),
    ensures r <= count, count > 0 ==> r > 0, final(list).len() == old(list).len(),
        forall|i: int| 0 <= i < r ==> (#[trigger] final(list)@[i]).family == AF_INET6,
{
    let ghost size = list.len();
    let mut kept = count;
    if !all && some_family(list, count, AF_INET6, true) {
        let ghost one = choose|i: int| 0 <= i < count && (#[trigger] list@[i].family == AF_INET6) == true;
        kept = 0;
        let mut i = 0usize;
        while i < count
            invariant kept <= i <= count <= size, list.len() == size,
                0 <= one < count, kept > 0 || i <= one && list@[one].family == AF_INET6,
            decreases count - i,
        {
            let a = *caller::at(list, i);
            if a.family == AF_INET6 {
                *caller::at_mut(list, kept) = a;
                kept += 1;
            }
            i += 1;
        }
    }
    let mut i = 0usize;
    while i < kept
        invariant i <= kept <= count <= size, list.len() == size,
            forall|j: int| 0 <= j < i ==> (#[trigger] list@[j]).family == AF_INET6,
        decreases kept - i,
    {
        let mut a = *caller::at(list, i);
        a.bytes = a.wide();
        a.family = AF_INET6;
        *caller::at_mut(list, i) = a;
        i += 1;
    }
    kept
}

/// The complete lookup. Returns the number of addresses.
fn lookup(list: &mut List, canon: &mut Canon, name: Option<&[u8]>, family: i32, flags: i32) -> (r: Result<usize, i32>)
    ensures r matches Ok(n) ==> 0 < n <= MAX_ADDRESSES, final(canon)@[255] == 0,
{
    *canon = [0; 256];
    if let Some(name) = name {
        if name.is_empty() || name.len() >= 255 { return Err(EAI_NONAME); }
        set_text(canon, name);
    }
    // A mapped IPv6 request looks up both families and converts the result.
    let mapping = flags & V4MAPPED != 0 && family == AF_INET6;
    let family = if mapping { AF_UNSPEC } else { family };
    let mut out = Found { list: &mut *list, count: 0 };
    match name {
        None => { from_null(&mut out, family, flags); }
        Some(name) => {
            if let Some(a) = conf::literal(name, family)? {
                out.push(a);
            } else if flags & NUMERICHOST == 0 {
                from_hosts(&mut out, canon, name, family)?;
                if out.count == 0 { from_dns_search(&mut out, canon, name, family)?; }
            }
        }
    }
    let mut count = out.count;
    if count == 0 { return Err(EAI_NONAME); }
    if mapping { count = map(list, count, flags & ALL != 0); }
    if count >= 2 && family != AF_INET && some_family(list, count, AF_INET, false) {
        let state = kernel::mask();
        if let Some(found) = list.get_mut(..count) { order(found); }
        kernel::unmask(state);
    }
    Ok(count)
}

/// # Safety
/// As for `__velc_lookup_name`.
#[inline(always)]
unsafe fn look_up(list: *mut Address, canon: *mut u8, name: *const u8, family: i32, flags: i32) -> i32
    requires lendable(list, MAX_ADDRESSES as int), lendable(canon, 256), name@.addr < usize::MAX,
{
    proof { layouts(); }
    // SAFETY: caller contract.
    let (mut list, mut out) = unsafe { (Room::new(list, MAX_ADDRESSES), Room::new(canon, 256)) };
    let name = if name.addr() == 0 { None } else {
        // SAFETY: caller contract.
        Some(unsafe { caller::measured(name) })
    };
    // A specified numeric name produces at most one address. The caller
    // only reads initialized outputs up to the count and the terminator.
    if let Some(text) = if flags & NUMERICHOST != 0 { name } else { None } {
        if text.is_empty() || text.len() >= 255 { return EAI_NONAME; }
        let mapping = flags & V4MAPPED != 0 && family == AF_INET6;
        let mut addr = match conf::literal(text, if mapping { AF_UNSPEC } else { family }) {
            Ok(Some(addr)) => addr,
            Ok(None) => return EAI_NONAME,
            Err(e) => return e,
        };
        if mapping {
            addr.bytes = addr.wide();
            addr.family = AF_INET6;
        }
        list.set(0, addr);
        out.copy(text);
        out.set(text.len(), 0);
        return 1;
    }
    let mut i = 0usize;
    while i < MAX_ADDRESSES
        invariant i <= MAX_ADDRESSES == list.all().len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] list.all()[j]).is_init(),
        decreases MAX_ADDRESSES - i,
    {
        list.set(i, Address::empty());
        i += 1;
    }
    let mut own = [0; 256];
    let r = lookup(list.array::<MAX_ADDRESSES>(), &mut own, name, family, flags);
    out.copy(&own);
    match r { Ok(n) => n as i32, Err(e) => e }
}
}

/// Complete form of the reference's private `__lookup_name`, for getaddrinfo:
/// returns the address count or a negative EAI code.
///
/// # Safety
/// `list` is writable for 48 addresses and `canon` for 256 bytes; `name` is
/// null or a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_lookup_name(
    list: *mut Address,
    canon: *mut c_char,
    name: *const c_char,
    family: i32,
    flags: i32,
) -> i32 {
    // SAFETY: the same contract.
    unsafe { look_up(list, canon.cast(), name.cast(), family, flags) }
}
