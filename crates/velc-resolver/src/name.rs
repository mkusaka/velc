//! Name to address lookup and address ordering.
use super::{
    AF_INET, AF_INET6, AF_UNSPEC, Address, EAI_AGAIN, EAI_FAIL, EAI_NODATA, EAI_NONAME, EAI_SYSTEM,
    MAX_ADDRESSES,
    conf::{self, Conf, Lines, space, token},
    gate::{error, raw, word},
    query::{Answers, make},
    transport::{Exchange, exchange},
};
use core::{
    ffi::{CStr, c_char},
    ptr,
};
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
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
}

const PASSIVE: i32 = 1;
const NUMERICHOST: i32 = 4;
const V4MAPPED: i32 = 8;
const ALL: i32 = 16;

verus! {
const RR_A: u16 = 1;
const RR_CNAME: u16 = 5;
const RR_AAAA: u16 = 28;

type Canon = [u8; 256];
pub(crate) type List = [Address; MAX_ADDRESSES];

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
    if len < 4 || c == 2 { Some(EAGAIN_CODE) }
    else if c == 3 { Some(0) }
    else if c != 0 { Some(-4) }
    else { None }
}
const EAGAIN_CODE: i32 = -3;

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
        final(to)@[n] == 0 && forall|i: int| 0 <= i < n ==> #[trigger] final(to)@[i] == from@[i]
    }),
{
    let mut i = 0usize;
    while i < 255
        invariant i <= 255, i <= from.len(), forall|j: int| 0 <= j < i ==> #[trigger] to@[j] == from@[j],
        ensures i <= 255, i == 255 || i == from.len(), i <= from.len(),
            forall|j: int| 0 <= j < i ==> #[trigger] to@[j] == from@[j],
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
        forall|i: int| 0 <= i < count && i < MAX_ADDRESSES ==> #[trigger] final(list)@[i] == old(list)@[i],
{
    let mut count = count;
    let ghost start = count;
    let ghost before = list@;
    let mut answers = Answers::new(packet);
    while let Some(a) = answers.next(packet)
        invariant start <= count, count == start || count <= MAX_ADDRESSES,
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
}
const _: () = assert!(EAGAIN_CODE == EAI_AGAIN && EAI_FAIL == -4);

struct Found<'a> {
    list: &'a mut List,
    count: usize,
}
impl Found<'_> {
    fn push(&mut self, a: Address) {
        if let Some(slot) = self.list.get_mut(self.count) {
            *slot = a;
            self.count += 1;
        }
    }
}

fn from_null(out: &mut Found, family: i32, flags: i32) {
    let passive = flags & PASSIVE != 0;
    if family != AF_INET6 {
        out.push(Address::new(
            AF_INET,
            if passive { &[] } else { &[127, 0, 0, 1] },
        ));
    }
    if family != AF_INET {
        let mut a = Address::new(AF_INET6, &[]);
        a.bytes[15] = u8::from(!passive);
        out.push(a);
    }
}

/// Does `line` contain `name` as a word after its first byte?
fn mentions(line: &[u8], name: &[u8]) -> bool {
    line.windows(name.len()).enumerate().any(|(at, w)| {
        at > 0
            && w == name
            && line.get(at - 1).is_some_and(|b| space(*b))
            && line.get(at + name.len()).is_some_and(|b| space(*b))
    })
}

/// A line of an address file without its comment.
pub(crate) fn uncommented(line: &mut [u8]) -> &[u8] {
    match line.iter().position(|b| *b == b'#') {
        Some(at) => {
            if let Some(b) = line.get_mut(at) {
                *b = b'\n';
            }
            line.get(..at + 1).unwrap_or_default()
        }
        None => line,
    }
}

fn from_hosts(out: &mut Found, canon: &mut Canon, name: &[u8], family: i32) -> Result<(), i32> {
    let mut lines = match Lines::open(c"/etc/hosts") {
        Ok(Some(lines)) => lines,
        Ok(None) => return Ok(()),
        Err(()) => return Err(EAI_SYSTEM),
    };
    let mut buf = [0u8; 512];
    let mut wrong_family = false;
    let mut named = false;
    while out.count < MAX_ADDRESSES {
        let Some(line) = lines.next(&mut buf) else {
            break;
        };
        let line = uncommented(line);
        if !mentions(line, name) {
            continue;
        }
        let end = line.iter().position(|b| space(*b)).unwrap_or(line.len());
        match conf::literal(line.get(..end).unwrap_or_default(), family) {
            Ok(Some(a)) => out.push(a),
            Ok(None) => continue,
            Err(_) => wrong_family = true,
        }
        if !named {
            // The first name of the first matching line is canonical.
            let first = token(line.get(end + 1..).unwrap_or_default()).0;
            if valid_host(first) {
                named = true;
                set_text(canon, first);
            }
        }
    }
    if out.count == 0 && wrong_family {
        Err(EAI_NODATA)
    } else {
        Ok(())
    }
}

/// Query both families as needed. Ok with no result means a name error.
fn from_dns(
    out: &mut Found,
    canon: &mut Canon,
    name: &Canon,
    family: i32,
    conf: &Conf,
) -> Result<(), i32> {
    let mut queries = [[0u8; 280]; 2];
    let mut answers = [[0u8; 4800]; 2];
    let mut kinds = [0u16; 2];
    let mut lengths = [0usize; 2];
    let mut n = 0;
    for (skip, kind) in [(AF_INET6, RR_A), (AF_INET, RR_AAAA)] {
        if family == skip {
            continue;
        }
        let first = queries[0][0];
        let (Some(q), Some(k), Some(l)) =
            (queries.get_mut(n), kinds.get_mut(n), lengths.get_mut(n))
        else {
            break;
        };
        // SAFETY: `name` is terminated.
        let Some(len) = (unsafe { make(name.as_ptr().cast(), 1, i32::from(kind), q) }) else {
            return Ok(());
        };
        // No authenticated data flag; distinct identifiers.
        q[3] = 0;
        if n > 0 && q[0] == first {
            q[0] = q[0].wrapping_add(1);
        }
        (*k, *l) = (kind, len);
        n += 1;
    }
    let [a0, a1] = &mut answers;
    let mut items = [
        Exchange {
            query: queries[0].get(..lengths[0]).unwrap_or_default(),
            answer: a0,
            len: 0,
        },
        Exchange {
            query: queries[1].get(..lengths[1]).unwrap_or_default(),
            answer: a1,
            len: 0,
        },
    ];
    let items = items.get_mut(..n).unwrap_or_default();
    if !exchange(items, conf) {
        return Err(EAI_SYSTEM);
    }
    for item in items.iter() {
        match response_status(item.len, item.answer.get(3).copied().unwrap_or(0)) {
            None => {}
            Some(0) => return Ok(()),
            Some(e) => return Err(e),
        }
    }
    // IPv6 records first, then IPv4.
    for (item, kind) in items.iter().zip(&kinds).rev() {
        let packet = item
            .answer
            .get(..item.len.min(item.answer.len()))
            .unwrap_or_default();
        out.count = collect(packet, *kind, out.list, out.count, canon);
    }
    if out.count == 0 {
        Err(EAI_NODATA)
    } else {
        Ok(())
    }
}

fn from_dns_search(
    out: &mut Found,
    canon: &mut Canon,
    name: &[u8],
    family: i32,
) -> Result<(), i32> {
    let conf = conf::load().map_err(|_| -1)?;
    let dots = name.iter().filter(|b| **b == b'.').count();
    let absolute = name.last() == Some(&b'.');
    let base = name.strip_suffix(b".").unwrap_or(name);
    if base.is_empty() || base.last() == Some(&b'.') {
        return Err(EAI_NONAME);
    }
    if dots < conf.dots as usize && !absolute {
        let mut rest = text(&conf.search);
        loop {
            let (domain, next) = token(rest);
            rest = next;
            if domain.is_empty() {
                break;
            }
            if domain.len() >= 256 - base.len() - 1 {
                continue;
            }
            let mut full = [0u8; 256];
            for (to, from) in full.iter_mut().zip(base.iter().chain(b".").chain(domain)) {
                *to = *from;
            }
            *canon = full;
            from_dns(out, canon, &full, family, &conf)?;
            if out.count > 0 {
                return Ok(());
            }
        }
    }
    let mut full = [0u8; 256];
    set_text(&mut full, name);
    set_text(canon, base);
    from_dns(out, canon, &full, family, &conf)
}

struct Policy {
    prefix: [u8; 16],
    /// Leading bytes that must be equal, then a mask for the next byte.
    len: usize,
    mask: u8,
    precedence: u8,
    label: u8,
}
const fn policy(head: &[u8], len: usize, mask: u8, precedence: u8, label: u8) -> Policy {
    let mut prefix = [0; 16];
    let mut i = 0;
    while i < head.len() {
        prefix[i] = head[i];
        i += 1;
    }
    Policy {
        prefix,
        len,
        mask,
        precedence,
        label,
    }
}
/// RFC 6724 policy without the deprecated ranges.
static POLICIES: [Policy; 5] = [
    policy(
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
        15,
        0xff,
        50,
        0,
    ),
    policy(&super::MAPPED_PREFIX, 11, 0xff, 35, 4),
    policy(&[0x20, 2], 1, 0xff, 30, 2),
    policy(&[0x20, 1], 3, 0xff, 5, 5),
    policy(&[0xfc], 0, 0xfe, 3, 13),
];
/// (precedence, label)
fn policy_of(a: &[u8; 16]) -> (u8, u8) {
    POLICIES
        .iter()
        .find(|p| {
            a.iter()
                .zip(&p.prefix)
                .enumerate()
                .take(p.len + 1)
                .all(|(i, (a, b))| (a ^ b) & (if i == p.len { p.mask } else { 0xff }) == 0)
        })
        .map_or((40, 1), |p| (p.precedence, p.label))
}
fn scope_of(a: &[u8; 16]) -> u8 {
    let loopback = u128::from_be_bytes(*a) == 1;
    if a[0] == 0xff {
        a[1] & 15
    } else if a[0] == 0xfe && a[1] & 0xc0 == 0x80 || loopback {
        2
    } else if a[0] == 0xfe && a[1] & 0xc0 == 0xc0 {
        5
    } else {
        14
    }
}

/// Source address the kernel selects for a destination. The outer None means
/// that the destination is unusable.
fn source_for(a: &Address) -> Option<Option<[u8; 16]>> {
    #[repr(C, align(4))]
    struct Sock([u8; 28]);
    let mut to = Sock([0; 28]);
    let family = (a.family as u16).to_ne_bytes();
    let (at, size, len) = if a.family == AF_INET6 {
        (8, 16, 28)
    } else {
        (4, 4, 16)
    };
    // The reference stores port 65535, which has no byte order.
    let head = [family[0], family[1], 0xff, 0xff];
    for (to, from) in to.0.iter_mut().zip(head) {
        *to = from;
    }
    for (to, from) in to.0.iter_mut().skip(at).zip(a.bytes.iter().take(size)) {
        *to = *from;
    }
    if a.family == AF_INET6 {
        for (to, from) in to.0.iter_mut().skip(24).zip(a.scope.to_ne_bytes()) {
            *to = from;
        }
    }
    // SAFETY: live buffers with their sizes; the socket is closed here.
    unsafe {
        let fd = raw(41, [word(a.family), 0x80002, 17, 0, 0, 0]);
        if error(fd) != 0 {
            return None;
        }
        let mut result = None;
        if error(raw(42, [fd, to.0.as_ptr().addr(), len, 0, 0, 0])) == 0 {
            let mut from = Sock([0; 28]);
            let mut size_out = len as u32;
            let r = raw(
                51,
                [
                    fd,
                    from.0.as_mut_ptr().expose_provenance(),
                    (&raw mut size_out).expose_provenance(),
                    0,
                    0,
                    0,
                ],
            );
            let bytes = from.0.get(at..at + size).unwrap_or_default();
            result = Some((error(r) == 0).then(|| Address::new(a.family, bytes).wide()));
        }
        raw(3, [fd, 0, 0, 0, 0, 0]);
        result
    }
}

/// Order destinations by a subset of RFC 6724.
fn order(list: &mut [Address]) {
    for (i, a) in list.iter_mut().enumerate() {
        let to = a.wide();
        let (precedence, label) = policy_of(&to);
        let reach = scope_of(&to);
        let (mut same_scope, mut same_label, mut prefix) = (false, false, 0);
        let source = source_for(a);
        if let Some(Some(from)) = source {
            same_scope = scope_of(&from) == reach;
            same_label = policy_of(&from).1 == label;
            prefix = (u128::from_be_bytes(from) ^ u128::from_be_bytes(to)).leading_zeros() as u8;
        }
        a.key = sort_key(
            source.is_some(),
            same_scope,
            same_label,
            precedence,
            reach,
            prefix,
            i.min(47),
        );
    }
    // Keys are distinct, so any sorting method gives the same order.
    for end in 1..list.len() {
        let mut at = end;
        while let Some([a, b]) = at.checked_sub(1).and_then(|s| list.get_mut(s..=at)) {
            if a.key >= b.key {
                break;
            }
            core::mem::swap(a, b);
            at -= 1;
        }
    }
}

/// The complete lookup. Returns the number of addresses.
pub(crate) fn lookup(
    list: &mut List,
    canon: &mut Canon,
    name: Option<&[u8]>,
    mut family: i32,
    mut flags: i32,
) -> Result<usize, i32> {
    *canon = [0; 256];
    if let Some(name) = name {
        if name.is_empty() || name.len() >= 255 {
            return Err(EAI_NONAME);
        }
        set_text(canon, name);
    }
    // A mapped IPv6 request looks up both families and converts the result.
    if flags & V4MAPPED != 0 {
        if family == AF_INET6 {
            family = AF_UNSPEC;
        } else {
            flags &= !V4MAPPED;
        }
    }
    let mut out = Found { list, count: 0 };
    match name {
        None => from_null(&mut out, family, flags),
        Some(name) => {
            if let Some(a) = conf::literal(name, family)? {
                out.push(a);
            } else if flags & NUMERICHOST == 0 {
                from_hosts(&mut out, canon, name, family)?;
                if out.count == 0 {
                    from_dns_search(&mut out, canon, name, family)?;
                }
            }
        }
    }
    let mut count = out.count;
    if count == 0 {
        return Err(EAI_NONAME);
    }
    if flags & V4MAPPED != 0 {
        let found = list.get_mut(..count).unwrap_or_default();
        if flags & ALL == 0 && found.iter().any(|a| a.family == AF_INET6) {
            let mut kept = 0;
            for i in 0..count {
                if let Some(a) = list.get(i).copied().filter(|a| a.family == AF_INET6)
                    && let Some(slot) = list.get_mut(kept)
                {
                    *slot = a;
                    kept += 1;
                }
            }
            count = kept;
        }
        for a in list.iter_mut().take(count) {
            a.bytes = a.wide();
            a.family = AF_INET6;
        }
    }
    let found = list.get_mut(..count).unwrap_or_default();
    if count >= 2 && family != AF_INET && found.iter().any(|a| a.family != AF_INET) {
        let mut state = 0;
        // SAFETY: valid output slot; the state is restored.
        unsafe { pthread_setcancelstate(1, &raw mut state) };
        order(found);
        // SAFETY: as above.
        unsafe { pthread_setcancelstate(state, ptr::null_mut()) };
    }
    Ok(count)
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
    // SAFETY: caller contract. Both outputs are initialized before use.
    unsafe {
        let list = list.cast::<List>();
        list.write([Address::EMPTY; MAX_ADDRESSES]);
        let name = (!name.is_null()).then(|| CStr::from_ptr(name).to_bytes());
        let mut own = [0; 256];
        let r = lookup(&mut *list, &mut own, name, family, flags);
        canon.cast::<Canon>().write(own);
        r.map_or_else(|e| e, |n| n as i32)
    }
}
