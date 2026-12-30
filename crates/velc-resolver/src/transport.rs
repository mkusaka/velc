//! Query transport: parallel UDP to all name servers with retries, and TCP
//! for truncated answers.
//!
//! Proved for every answer and every result of a system call: no access outside
//! a buffer, a length that an answer has or announced (`answered`), and exact
//! socket addresses. Not proved is what depends on the clock and the servers.
use super::{
    AF_INET, AF_INET6, Address,
    caller::{at, at_mut},
    conf::Conf,
    gate::error,
    kernel::{self, Poll, Sock, WATCHED, address_len, close, now},
};
use vstd::prelude::*;

verus! {
const POLLIN: i16 = 1;
const POLLOUT: i16 = 4;
const EINPROGRESS: i32 = 115;
const EAFNOSUPPORT: i32 = 97;
/// Queries sent together: one per address family.
pub(crate) const MAX_QUERIES: usize = 2;

pub(crate) struct Exchange<'a> {
    pub(crate) query: &'a [u8],
    pub(crate) answer: &'a mut [u8],
    /// Zero without an accepted answer. It can exceed the answer buffer when
    /// a TCP answer was longer.
    pub(crate) len: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict { Accept, Retry, Ignore }

/// Use of an answer by its response code: success and name errors are
/// definite, a server failure is asked again, all others are ignored.
fn verdict(flags: u8) -> (r: Verdict)
    ensures r == if flags & 15 == 0 || flags & 15 == 3 { Verdict::Accept }
        else if flags & 15 == 2 { Verdict::Retry } else { Verdict::Ignore },
{
    let code = flags & 15;
    if code == 0 || code == 3 { Verdict::Accept }
    else if code == 2 { Verdict::Retry }
    else { Verdict::Ignore }
}

/// Interval between retransmissions. Zero attempts retry continuously.
fn interval(timeout: u64, attempts: u32) -> (r: u64)
    ensures attempts == 0 ==> r == 0, attempts > 0 ==> r == timeout / attempts as u64,
{
    if attempts == 0 { 0 } else { timeout / attempts as u64 }
}

/// Whether a TCP answer of announced length `len` is complete after `got`
/// bytes including its two-byte prefix, or fills the buffer.
fn tcp_complete(got: usize, len: usize, room: usize) -> (r: bool)
    requires len <= 0xffff, room <= 0x7fff_ffff,
    ensures r == !(got < len + 2 && got < room + 2),
{
    !(got < len + 2 && got < room + 2)
}

/// Identifier and flags of a datagram of `got` bytes, if it has them. The
/// number comes from the kernel and is not trusted to fit the buffer.
fn reply_head(answer: &[u8], got: usize) -> (r: Option<(u8, u8, u8, u8)>)
    ensures r.is_some() == (4 <= got <= answer.len()),
        r.is_some() ==> r.unwrap() == (answer@[0], answer@[1], answer@[2], answer@[3]),
{
    if got < 4 || got > answer.len() { return None; }
    match (answer.first(), answer.get(1), answer.get(2), answer.get(3)) {
        (Some(&a), Some(&b), Some(&c), Some(&d)) => Some((a, b, c, d)),
        _ => None,
    }
}

/// Whether a query has this identifier.
fn asks(query: &[u8], id0: u8, id1: u8) -> (r: bool)
    ensures r == (query.len() >= 2 && query@[0] == id0 && query@[1] == id1),
{
    match (query.first(), query.get(1)) {
        (Some(&a), Some(&b)) => a == id0 && b == id1,
        _ => false,
    }
}

/// How much of the two-byte prefix and of a body of `room` bytes is done after
/// `done` bytes. Neither is more than there is.
fn split(done: usize, room: usize) -> (r: (usize, usize))
    ensures r.0 <= 2, r.1 <= room,
        r.0 == if done < 2 { done as int } else { 2 },
        r.1 == if done < 2 { 0 } else if done - 2 < room { done - 2 } else { room as int },
{
    let head = if done < 2 { done } else { 2 };
    let rest = done - head;
    (head, if rest < room { rest } else { room })
}

enum Step { More, Fail, Done(usize) }

/// What to do after `got` bytes of a TCP answer and its prefix. The announced
/// length can exceed the buffer; the code is only read after it was received.
fn tcp_step(prefix: [u8; 2], got: usize, answer: &[u8]) -> (r: Step)
    ensures ({
        let total = 256 * prefix[0] + prefix[1];
        let room = if answer.len() < 0x7fff_ffff { answer.len() as int } else { 0x7fff_ffff };
        match r {
            Step::More => got < 2 || total >= 13 && got < total + 2 && got < room + 2,
            Step::Fail => got >= 2 && (total < 13 || answer.len() < 4
                || answer@[3] & 15 != 0 && answer@[3] & 15 != 3),
            Step::Done(n) => n == total && 13 <= n <= 0xffff && answer.len() >= 4 && got >= 6
                && (got >= total + 2 || got >= room + 2)
                && (answer@[3] & 15 == 0 || answer@[3] & 15 == 3),
        }
    }),
{
    if got < 2 { return Step::More; }
    let total = prefix[0] as usize * 256 + prefix[1] as usize;
    if total < 13 { return Step::Fail; }
    let room = if answer.len() < 0x7fff_ffff { answer.len() } else { 0x7fff_ffff };
    if !tcp_complete(got, total, room) { return Step::More; }
    let Some(&flags) = answer.get(3) else { return Step::Fail; };
    match verdict(flags) { Verdict::Accept => Step::Done(total), _ => Step::Fail }
}

/// The big-endian form of the low 16 bits.
fn be_bytes(n: usize) -> (r: [u8; 2])
    ensures 256 * r[0] + r[1] == n % 65536,
{
    [(n / 256 % 256) as u8, (n % 256) as u8]
}

/// Whether `sent` counts a query and its prefix.
fn all_sent(sent: usize, query: usize) -> (r: bool)
    ensures r == (sent == query + 2),
{
    sent >= 2 && sent - 2 == query
}

/// The IPv6 form of an address.
pub(crate) open spec fn wide_form(a: Address) -> Seq<u8> {
    if a.family != AF_INET { a.bytes@ } else {
        Seq::new(16, |i: int| if i < 10 { 0u8 } else if i < 12 { 0xff } else { a.bytes[i - 12] })
    }
}

/// The socket address of a server, port 53. An IPv6 server on an IPv4 socket
/// keeps its own family, so sending to it fails.
pub(crate) open spec fn address_bytes(family: i32, a: Address) -> Seq<u8> {
    let s = a.scope as int;
    let head = seq![AF_INET6 as u8, 0u8, 0u8, 53u8, 0u8, 0u8, 0u8, 0u8];
    if family == AF_INET6 {
        head + wide_form(a) + seq![(s % 256) as u8, (s / 256 % 256) as u8, (s / 65536 % 256) as u8, (s / 0x100_0000) as u8]
    } else if a.family == AF_INET {
        seq![AF_INET as u8, 0u8, 0u8, 53u8] + a.bytes@.subrange(0, 4) + Seq::new(20, |i: int| 0u8)
    } else {
        head + a.bytes@ + Seq::new(4, |i: int| 0u8)
    }
}

/// Store `bytes` at `at`.
fn put(to: &mut Sock, at: usize, bytes: &[u8])
    requires at + bytes.len() <= 28,
    ensures forall|j: int| 0 <= j < 28 ==> #[trigger] final(to).0@[j]
        == if at <= j < at + bytes.len() { bytes@[j - at] } else { old(to).0@[j] },
{
    let ghost before = to.0@;
    let mut i = 0usize;
    while i < bytes.len()
        invariant i <= bytes.len(), at + bytes.len() <= 28,
            forall|j: int| 0 <= j < 28 ==> #[trigger] to.0@[j]
                == if at <= j < at + i { bytes@[j - at] } else { before[j] },
        decreases bytes.len() - i,
    {
        to.0[at + i] = bytes[i];
        i += 1;
    }
}

pub(crate) fn encode(family: i32, a: &Address) -> (r: Sock)
    ensures r.0@ == address_bytes(family, *a),
{
    let mut to = Sock([0; 28]);
    if family == AF_INET6 {
        put(&mut to, 0, &[AF_INET6 as u8, 0, 0, 53]);
        put(&mut to, 8, &a.wide());
        let s = a.scope;
        put(&mut to, 24, &[(s % 256) as u8, (s / 256 % 256) as u8, (s / 65536 % 256) as u8, (s / 0x100_0000) as u8]);
    } else if a.family == AF_INET {
        put(&mut to, 0, &[AF_INET as u8, 0, 0, 53]);
        put(&mut to, 4, &[a.bytes[0], a.bytes[1], a.bytes[2], a.bytes[3]]);
    } else {
        put(&mut to, 0, &[AF_INET6 as u8, 0, 0, 53]);
        put(&mut to, 8, &a.bytes);
    }
    assert(to.0@ =~= address_bytes(family, *a));
    to
}

/// Whether one of the servers has this family or, without `same`, another one.
fn some_server(servers: &[Address], family: i32, same: bool) -> (r: bool)
    ensures r == exists|i: int| 0 <= i < servers.len() && (#[trigger] servers@[i].family == family) == same,
{
    let mut i = 0usize;
    while i < servers.len()
        invariant i <= servers.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] servers@[j].family == family) != same,
        decreases servers.len() - i,
    {
        if (servers[i].family == family) == same { return true; }
        i += 1;
    }
    false
}

/// Encode the servers and open the UDP socket for them: descriptor and family.
fn open(servers: &[Address], to: &mut [Sock; 3]) -> (r: Option<(i32, i32)>)
    requires servers.len() <= 3,
    ensures r matches Some((_, family)) ==> (family == AF_INET || family == AF_INET6)
        && forall|i: int| 0 <= i < servers.len() ==> #[trigger] final(to)@[i].0@ == address_bytes(family, servers@[i]),
{
    let mut family = if some_server(servers, AF_INET6, true) { AF_INET6 } else { AF_INET };
    // SOCK_DGRAM|SOCK_CLOEXEC|SOCK_NONBLOCK
    let mut fd = kernel::socket(family, 0x80802);
    // A system without IPv6 can still use its IPv4 servers.
    if fd < 0 && family == AF_INET6 && kernel::last_error() == EAFNOSUPPORT {
        if !some_server(servers, AF_INET6, false) { return None; }
        family = AF_INET;
        fd = kernel::socket(family, 0x80802);
    }
    if fd < 0 { return None; }
    let mut i = 0usize;
    while i < servers.len()
        invariant i <= servers.len() <= 3,
            forall|j: int| 0 <= j < i ==> #[trigger] to@[j].0@ == address_bytes(family, servers@[j]),
        decreases servers.len() - i,
    {
        to[i] = encode(family, &servers[i]);
        i += 1;
    }
    let mut local = Sock([0; 28]);
    local.0[0] = family as u8;
    if family == AF_INET6 {
        // IPV6_V6ONLY off.
        kernel::set_option(fd, 41, 26, 0);
    }
    if kernel::bind(fd, &local, address_len(family)) < 0 {
        close(fd);
        return None;
    }
    Some((fd, family))
}

/// Connect for one truncated answer. Returns the poll entry and the number of
/// bytes already sent with the connection request.
fn start_tcp(to: &Sock, family: i32, query: &[u8]) -> (Poll, usize) {
    let len = address_len(family);
    let prefix = be_bytes(query.len());
    let fd = kernel::socket(family, 0x80801);
    let mut p = Poll { fd, events: POLLOUT, revents: 0 };
    // TCP_FASTOPEN_CONNECT, then MSG_FASTOPEN.
    let mut r = error(kernel::set_option(fd, 6, 30, 1));
    if r == 0 {
        let sent = kernel::send_parts(fd, &prefix, 0, query, 0, Some((to, len)), 0x2000_0000);
        r = error(sent);
        if r == 0 {
            if all_sent(sent, query.len()) { p.events = POLLIN; }
            return (p, sent);
        }
    }
    kernel::set_error(r);
    if r == EINPROGRESS { return (p, 0); }
    r = kernel::connect(fd, to, len);
    if r != 0 {
        kernel::set_error(r);
        if r != EINPROGRESS {
            close(fd);
            p.fd = -1;
        }
    }
    (p, 0)
}

/// Per-query TCP progress.
#[derive(Clone, Copy)]
struct Tcp {
    /// A truncated answer was seen; the query left the UDP phase.
    active: bool,
    sent: usize,
    got: usize,
    prefix: [u8; 2],
}

/// What a length says: there is no answer, or it fills so many bytes of the
/// buffer, or a TCP answer announced it, with at least its header in the buffer.
pub(crate) open spec fn answered(e: Exchange) -> bool {
    e.len == 0 || 4 <= e.len <= e.answer.len() || 13 <= e.len <= 0xffff && e.answer.len() >= 4
}
/// The query and the size of the buffer are those from before.
pub(crate) open spec fn kept(now: Exchange, before: Exchange) -> bool {
    now.query == before.query && now.answer.len() == before.answer.len()
}
/// This also holds for all of them.
pub(crate) open spec fn same(now: Seq<Exchange>, before: Seq<Exchange>) -> bool {
    &&& now.len() == before.len() <= MAX_QUERIES
    &&& forall|i: int| 0 <= i < now.len() ==> kept(#[trigger] now[i], before[i]) && answered(now[i])
}
/// A datagram may answer another query than the one whose buffer took it.
pub(crate) open spec fn alike(items: Seq<Exchange>) -> bool {
    forall|i: int, j: int| 0 <= i < items.len() && 0 <= j < items.len()
        ==> (#[trigger] items[i]).answer.len() == (#[trigger] items[j]).answer.len()
}
spec fn waits(items: Seq<Exchange>, tcp: Seq<Tcp>, i: int) -> bool {
    items[i].len == 0 && !tcp[i].active
}

/// The first query from `from` on that waits for a datagram.
fn waiting(items: &[Exchange], tcp: &[Tcp; MAX_QUERIES], from: usize) -> (r: Option<usize>)
    requires items.len() <= MAX_QUERIES,
    ensures match r {
        Some(i) => from <= i < items.len() && waits(items@, tcp@, i as int)
            && forall|j: int| from <= j < i ==> !waits(items@, tcp@, j),
        None => forall|i: int| from <= i < items.len() ==> !waits(items@, tcp@, i),
    },
{
    let mut i = from;
    while i < items.len()
        invariant items.len() <= MAX_QUERIES, from <= i,
            forall|j: int| from <= j < i && j < items.len() ==> !waits(items@, tcp@, j),
        decreases items.len() - i,
    {
        if at(items, i).len == 0 && !at(tcp, i).active { return Some(i); }
        i += 1;
    }
    None
}

spec fn pending(items: Seq<Exchange>, tcp: Seq<Tcp>, i: int, id0: u8, id1: u8) -> bool {
    waits(items, tcp, i) && items[i].query.len() >= 2
        && items[i].query@[0] == id0 && items[i].query@[1] == id1
}

/// The first waiting query with this identifier.
fn asked(items: &[Exchange], tcp: &[Tcp; MAX_QUERIES], id0: u8, id1: u8) -> (r: Option<usize>)
    requires items.len() <= MAX_QUERIES,
    ensures match r {
        Some(i) => i < items.len() && pending(items@, tcp@, i as int, id0, id1)
            && forall|j: int| 0 <= j < i ==> !pending(items@, tcp@, j, id0, id1),
        None => forall|j: int| 0 <= j < items.len() ==> !pending(items@, tcp@, j, id0, id1),
    },
{
    let mut from = 0usize;
    loop
        invariant items.len() <= MAX_QUERIES, from <= items.len(),
            forall|j: int| 0 <= j < from ==> !pending(items@, tcp@, j, id0, id1),
        decreases items.len() - from,
    {
        let Some(i) = waiting(items, tcp, from) else { return None; };
        if asks(at(items, i).query, id0, id1) { return Some(i); }
        from = i + 1;
    }
}

fn same_address(a: &Sock, b: &Sock, len: usize) -> (r: bool)
    requires len <= 28,
    ensures r == forall|i: int| 0 <= i < len ==> #[trigger] a.0@[i] == b.0@[i],
{
    let mut i = 0usize;
    while i < len
        invariant i <= len <= 28, forall|j: int| 0 <= j < i ==> #[trigger] a.0@[j] == b.0@[j],
        decreases len - i,
    {
        if a.0[i] != b.0[i] { return false; }
        i += 1;
    }
    true
}

/// The server that has this address.
fn sender(servers: &[Sock], from: &Sock, len: usize) -> (r: Option<usize>)
    requires len <= 28,
    ensures match r {
        Some(i) => i < servers.len() && forall|k: int| 0 <= k < len ==> #[trigger] servers@[i as int].0@[k] == from.0@[k],
        None => true,
    },
{
    let mut i = 0usize;
    while i < servers.len()
        invariant i <= servers.len(), len <= 28,
        decreases servers.len() - i,
    {
        if same_address(&servers[i], from, len) { return Some(i); }
        i += 1;
    }
    None
}

/// Copy the first `n` bytes.
fn move_answer(from: &[u8], to: &mut [u8], n: usize)
    requires n <= from.len(), n <= old(to).len(),
    ensures final(to).len() == old(to).len(),
        forall|i: int| 0 <= i < n ==> #[trigger] final(to)@[i] == from@[i],
{
    let mut i = 0usize;
    let ghost size = to.len();
    while i < n
        invariant i <= n <= from.len(), n <= to.len(), to.len() == size,
            forall|j: int| 0 <= j < i ==> #[trigger] to@[j] == from@[j],
        decreases n - i,
    {
        *at_mut(to, i) = *at(from, i);
        i += 1;
    }
}

/// Read the datagrams that are there. Stop when every query has an answer. That
/// they run out is up to the servers, so no end is claimed.
#[verifier::exec_allows_no_decreases_clause]
fn receive_all(fd: i32, items: &mut [Exchange], tcp: &mut [Tcp; MAX_QUERIES], polls: &mut [Poll; WATCHED],
    servers: &[Sock], family: i32, failures: &mut usize, state: i32)
    requires alike(old(items)@), same(old(items)@, old(items)@),
    ensures same(final(items)@, old(items)@),
{
    let len = address_len(family);
    let ghost before = items@;
    while let Some(slot) = waiting(items, tcp, 0)
        invariant len <= 28, alike(before), same(items@, before),
    {
        // Receive into the first unanswered slot and move it if needed.
        let mut from = Sock([0; 28]);
        let (got, cut) = kernel::receive(fd, at_mut(items, slot).answer, &mut from, len);
        // Failed steps leave errno for callers that report a system error.
        if got < 0 { break; }
        let got = got as usize;
        let Some((id0, id1, flags, code)) = reply_head(at(items, slot).answer, got) else { continue; };
        let Some(server) = sender(servers, &from, len) else { continue; };
        let Some(i) = asked(items, tcp, id0, id1) else { continue; };
        match verdict(code) {
            Verdict::Accept => {}
            Verdict::Retry => {
                if *failures > 0 {
                    *failures -= 1;
                    kernel::send(fd, at(items, i).query, at(servers, server), len);
                }
                continue;
            }
            Verdict::Ignore => { continue; }
        }
        if i > slot {
            let (low, high) = items.split_at_mut(i);
            move_answer(at(low, slot).answer, at_mut(high, 0).answer, got);
        }
        if flags & 2 != 0 || cut {
            // A cancelled thread must not lose the new socket.
            kernel::mask();
            let (p, sent) = start_tcp(at(servers, server), family, at(items, i).query);
            *at_mut(polls, i) = p;
            *at_mut(tcp, i) = Tcp { active: true, sent, got: 0, prefix: [0; 2] };
            kernel::unmask(state);
        } else {
            at_mut(items, i).len = got;
        }
    }
}

/// Go on with the TCP stream of one query. False ends the whole exchange.
fn transfer(item: &mut Exchange, t: &mut Tcp, p: &mut Poll) -> (r: bool)
    requires answered(*old(item)),
    ensures kept(*final(item), *old(item)), answered(*final(item)),
{
    if p.fd < 0 { return true; }
    if p.revents & POLLOUT != 0 {
        let prefix = be_bytes(item.query.len());
        let (head, skip) = split(t.sent, item.query.len());
        let r = kernel::send_parts(p.fd, &prefix, head, item.query, skip, None, 0);
        let e = error(r);
        if e != 0 {
            kernel::set_error(e);
            return false;
        }
        t.sent = t.sent.saturating_add(r);
        if all_sent(t.sent, item.query.len()) { p.events = POLLIN; }
    }
    if p.revents & POLLIN != 0 {
        let (head, skip) = split(t.got, item.answer.len());
        let r = kernel::receive_parts(p.fd, &mut t.prefix, head, item.answer, skip);
        if r <= 0 { return false; }
        t.got = t.got.saturating_add(r as usize);
        match tcp_step(t.prefix, t.got, item.answer) {
            Step::More => {}
            Step::Fail => { return false; }
            Step::Done(total) => {
                item.len = total;
                close(p.fd);
                p.fd = -1;
            }
        }
    }
    true
}

fn all_answered(items: &[Exchange]) -> (r: bool)
    ensures r == forall|i: int| 0 <= i < items.len() ==> (#[trigger] items@[i]).len > 0,
{
    let mut i = 0usize;
    while i < items.len()
        invariant i <= items.len(), forall|j: int| 0 <= j < i ==> (#[trigger] items@[j]).len > 0,
        decreases items.len() - i,
    {
        if items[i].len == 0 { return false; }
        i += 1;
    }
    true
}

/// Send every waiting query to every server.
fn send_all(fd: i32, items: &[Exchange], tcp: &[Tcp; MAX_QUERIES], servers: &[Sock], len: usize)
    requires items.len() <= MAX_QUERIES, len <= 28,
{
    let mut from = 0usize;
    while let Some(i) = waiting(items, tcp, from)
        invariant items.len() <= MAX_QUERIES, from <= items.len(), len <= 28,
        decreases items.len() - from,
    {
        let mut k = 0usize;
        while k < servers.len()
            invariant k <= servers.len(), i < items.len(), len <= 28,
            decreases servers.len() - k,
        {
            kernel::send(fd, at(items, i).query, &servers[k], len);
            k += 1;
        }
        from = i + 1;
    }
}

/// The exchange loop. The last entry of `polls` is the UDP socket, and `state`
/// the caller's cancellation state. The clock ends it, so no end is claimed.
#[verifier::exec_allows_no_decreases_clause]
fn run(items: &mut [Exchange], conf: &Conf, polls: &mut [Poll; WATCHED], servers: &[Sock], family: i32, state: i32)
    requires alike(old(items)@), same(old(items)@, old(items)@),
    ensures same(final(items)@, old(items)@),
{
    let ghost before = items@;
    let len = address_len(family);
    let fd = polls[MAX_QUERIES].fd;
    let mut tcp = [Tcp { active: false, sent: 0, got: 0, prefix: [0; 2] }; MAX_QUERIES];
    let timeout = conf.timeout as u64 * 1000;
    let retry = interval(timeout, conf.attempts);
    let mut failures = 0usize;
    let start = now();
    let mut clock = start;
    let mut sent: Option<u64> = None;
    while clock.wrapping_sub(start) < timeout
        invariant len <= 28, alike(before), before == old(items)@, same(items@, before),
    {
        if all_answered(items) { break; }
        let last = match sent {
            Some(t) if clock.wrapping_sub(t) < retry => t,
            _ => {
                send_all(fd, items, &tcp, servers, len);
                sent = Some(clock);
                failures = 2 * items.len();
                clock
            }
        };
        let left = last.wrapping_add(retry).saturating_sub(clock);
        let ready = kernel::wait(polls, if left < 60_000 { left as i32 } else { 60_000 });
        if ready > 0 {
            receive_all(fd, items, &mut tcp, polls, servers, family, &mut failures, state);
            if waiting(items, &tcp, 0).is_none() { polls[MAX_QUERIES].events = 0; }
            let mut i = 0usize;
            while i < items.len()
                invariant i <= items.len(), before == old(items)@, same(items@, before),
                decreases items.len() - i,
            {
                if !transfer(at_mut(items, i), at_mut(&mut tcp, i), at_mut(polls, i)) { return; }
                i += 1;
            }
        }
        clock = now();
    }
}

/// `run`, so that a cancelled thread closes the descriptors in `polls`. Trusted
/// is only that the wrapper calls it once, with these arguments.
#[verifier::external_body]
#[inline(always)]
fn guarded(items: &mut [Exchange], conf: &Conf, polls: &mut [Poll; WATCHED], servers: &[Sock], family: i32, state: i32)
    requires alike(old(items)@), same(old(items)@, old(items)@),
    ensures same(final(items)@, old(items)@),
{
    kernel::with_cleanup(polls, state, |polls| run(items, conf, polls, servers, family, state));
}

/// Exchange all queries. False only means that no socket could be set up; a
/// query without an answer has length zero.
pub(crate) fn exchange(items: &mut [Exchange], conf: &Conf) -> (r: bool)
    requires alike(old(items)@), same(old(items)@, old(items)@),
    ensures same(final(items)@, old(items)@),
{
    let mut to = [Sock([0; 28]); 3];
    let used = match conf.servers.get(..conf.count) { Some(s) => s, None => &conf.servers };
    // Restored on every path.
    let state = kernel::mask();
    let Some((fd, family)) = open(used, &mut to) else {
        kernel::unmask(state);
        return false;
    };
    let none = Poll { fd: -1, events: 0, revents: 0 };
    let mut polls = [none, none, Poll { fd, events: POLLIN, revents: 0 }];
    let servers = match to.get(..used.len()) { Some(s) => s, None => &to };
    guarded(items, conf, &mut polls, servers, family, state);
    true
}
}
