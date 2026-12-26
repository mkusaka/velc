//! Query transport: parallel UDP to all name servers with retries, and TCP
//! for truncated answers.
use super::{
    AF_INET, AF_INET6,
    conf::Conf,
    gate::{errno, error, point, publish, raw, set_errno, word},
};
use core::{ffi::c_void, ptr};
use vstd::prelude::*;

#[repr(C)]
#[derive(Clone, Copy)]
struct Poll {
    fd: i32,
    events: i16,
    revents: i16,
}
#[repr(C)]
struct Time {
    sec: i64,
    nsec: i64,
}
/// sockaddr_in or sockaddr_in6; `len` bytes of it are significant.
#[repr(C, align(4))]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Sock([u8; 28]);
#[repr(C)]
struct Vector {
    base: usize,
    len: usize,
}
#[repr(C)]
struct Header {
    name: usize,
    name_len: usize,
    vectors: usize,
    count: usize,
    control: usize,
    control_len: usize,
    flags: i32,
}
#[repr(C)]
struct Cleanup([usize; 3]);
unsafe extern "C" {
    fn poll(p: *mut Poll, n: usize, timeout: i32) -> i32;
    fn clock_gettime(id: i32, t: *mut Time) -> i32;
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
    fn _pthread_cleanup_push(
        node: *mut Cleanup,
        run: unsafe extern "C" fn(*mut c_void),
        arg: *mut c_void,
    );
    fn _pthread_cleanup_pop(node: *mut Cleanup, run: i32);
}

const POLLIN: i16 = 1;
const POLLOUT: i16 = 4;
const NOSIGNAL: usize = 0x4000;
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

verus! {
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
}

fn now() -> u64 {
    let mut t = Time { sec: 0, nsec: 0 };
    // SAFETY: valid output.
    unsafe { clock_gettime(1, &mut t) };
    t.sec as u64 * 1000 + t.nsec as u64 / 1_000_000
}
fn close(fd: i32) {
    if fd >= 0 {
        // SAFETY: closes a socket owned by the current exchange.
        unsafe {
            raw(3, [word(fd), 0, 0, 0, 0, 0]);
        }
    }
}
unsafe extern "C" fn close_all(p: *mut c_void) {
    // SAFETY: registered with the live poll array of `exchange`.
    for p in unsafe { &*p.cast::<[Poll; MAX_QUERIES + 1]>() } {
        close(p.fd);
    }
}

fn put(to: &mut Sock, at: usize, bytes: &[u8]) {
    for (to, from) in to.0.iter_mut().skip(at).zip(bytes) {
        *to = *from;
    }
}

/// Send to one server. A failure only leaves errno: a retry or the timeout
/// follows.
fn send(fd: i32, query: &[u8], to: &Sock, len: usize) {
    // SAFETY: live buffers with their sizes.
    publish(unsafe {
        point(
            44,
            [
                word(fd),
                query.as_ptr().addr(),
                query.len(),
                NOSIGNAL,
                to.0.as_ptr().addr(),
                len,
            ],
        )
    });
}

/// Transfer the parts of `prefix` followed by `body` after `done` bytes.
///
/// # Safety
/// The address ranges are valid for the operation (46 sendmsg, 47 recvmsg).
unsafe fn stream(
    op: usize,
    fd: i32,
    prefix: usize,
    body: (usize, usize),
    done: usize,
    to: Option<(&Sock, usize)>,
    flags: usize,
) -> usize {
    let (head, skip) = split(done, body.1);
    let vectors = [
        Vector {
            base: prefix + head,
            len: 2 - head,
        },
        Vector {
            base: body.0 + skip,
            len: body.1 - skip,
        },
    ];
    let header = Header {
        name: to.map_or(0, |t| t.0.0.as_ptr().addr()),
        name_len: to.map_or(0, |t| t.1),
        vectors: vectors.as_ptr().addr(),
        count: 2,
        control: 0,
        control_len: 0,
        flags: 0,
    };
    // SAFETY: caller contract; the headers are live.
    unsafe { point(op, [word(fd), (&raw const header).addr(), flags, 0, 0, 0]) }
}

/// Connect for one truncated answer. Returns the poll entry and the number of
/// bytes already sent with the connection request.
fn start_tcp(to: &Sock, len: usize, family: i32, query: &[u8]) -> (Poll, usize) {
    let mut p = Poll {
        fd: -1,
        events: POLLOUT,
        revents: 0,
    };
    let on = 1i32;
    let prefix = (query.len() as u16).to_be_bytes();
    // SAFETY: live local buffers with their sizes.
    unsafe {
        p.fd = publish(raw(41, [word(family), 0x80801, 0, 0, 0, 0])) as i32;
        // TCP_FASTOPEN_CONNECT, then MSG_FASTOPEN.
        let fast = raw(54, [word(p.fd), 6, 30, (&raw const on).addr(), 4, 0]);
        if publish(fast) == 0 {
            let body = (query.as_ptr().addr(), query.len());
            let flags = 0x2000_0000 | NOSIGNAL;
            let sent = stream(
                46,
                p.fd,
                prefix.as_ptr().addr(),
                body,
                0,
                Some((to, len)),
                flags,
            );
            if publish(sent) >= 0 {
                if sent == query.len() + 2 {
                    p.events = POLLIN;
                }
                return (p, sent);
            }
            if error(sent) == EINPROGRESS {
                return (p, 0);
            }
        }
        let r = error(raw(42, [word(p.fd), to.0.as_ptr().addr(), len, 0, 0, 0]));
        if r != 0 {
            set_errno(r);
        }
        if r != 0 && r != EINPROGRESS {
            close(p.fd);
            p.fd = -1;
        }
    }
    (p, 0)
}

/// Encode the servers and open the UDP socket for them.
fn open(conf: &Conf, servers: &mut [Sock; 3]) -> Option<(i32, i32, usize)> {
    let used = || conf.servers.iter().take(conf.count);
    let mut family = if used().any(|s| s.family == AF_INET6) {
        AF_INET6
    } else {
        AF_INET
    };
    let udp = |family: i32| {
        // SAFETY: no pointer arguments: SOCK_DGRAM|SOCK_CLOEXEC|SOCK_NONBLOCK.
        publish(unsafe { raw(41, [word(family), 0x80802, 0, 0, 0, 0]) }) as i32
    };
    let mut fd = udp(family);
    // A system without IPv6 can still use its IPv4 servers.
    if fd < 0 && family == AF_INET6 && errno() == EAFNOSUPPORT {
        if used().all(|s| s.family == AF_INET6) {
            return None;
        }
        family = AF_INET;
        fd = udp(family);
    }
    if fd < 0 {
        return None;
    }
    let mut local = Sock([0; 28]);
    put(&mut local, 0, &(family as u16).to_ne_bytes());
    let len = if family == AF_INET6 { 28 } else { 16 };
    for (to, a) in servers.iter_mut().zip(used()) {
        put(to, 0, &(family as u16).to_ne_bytes());
        put(to, 2, &53u16.to_be_bytes());
        if family == AF_INET6 {
            put(to, 8, &a.wide());
            put(to, 24, &a.scope.to_ne_bytes());
        } else if a.family == AF_INET {
            put(to, 4, a.bytes.get(..4).unwrap_or_default());
        } else {
            // Unreachable from this socket; sending to it fails.
            put(to, 0, &(AF_INET6 as u16).to_ne_bytes());
            put(to, 8, &a.bytes);
        }
    }
    // SAFETY: live buffers with their sizes.
    unsafe {
        if family == AF_INET6 {
            let off = 0i32;
            raw(54, [word(fd), 41, 26, (&raw const off).addr(), 4, 0]);
        }
        if publish(raw(49, [word(fd), local.0.as_ptr().addr(), len, 0, 0, 0])) < 0 {
            close(fd);
            return None;
        }
    }
    Some((fd, family, len))
}

/// Per-query TCP progress.
#[derive(Clone, Copy, Default)]
struct Tcp {
    /// A truncated answer was seen; the query left the UDP phase.
    active: bool,
    sent: usize,
    got: usize,
    prefix: [u8; 2],
}

/// Exchange all queries. False only means that no socket could be set up; a
/// query without an answer has length zero.
pub(crate) fn exchange(items: &mut [Exchange], conf: &Conf) -> bool {
    if items.len() > MAX_QUERIES {
        return false;
    }
    let mut state = 0;
    let mut servers = [Sock([0; 28]); 3];
    // SAFETY: valid output slot; restored on every path.
    unsafe { pthread_setcancelstate(1, &raw mut state) };
    let opened = open(conf, &mut servers);
    let Some((fd, family, len)) = opened else {
        // SAFETY: restores the state.
        unsafe { pthread_setcancelstate(state, ptr::null_mut()) };
        return false;
    };
    let mut polls = [Poll {
        fd: -1,
        events: 0,
        revents: 0,
    }; MAX_QUERIES + 1];
    polls[MAX_QUERIES] = Poll {
        fd,
        events: POLLIN,
        revents: 0,
    };
    let mut node = Cleanup([0; 3]);
    // SAFETY: the array and node outlive the matching pop.
    unsafe {
        _pthread_cleanup_push(&raw mut node, close_all, (&raw mut polls).cast());
        pthread_setcancelstate(state, ptr::null_mut());
        run(items, conf, &raw mut polls, &servers, (family, len), state);
        _pthread_cleanup_pop(&raw mut node, 1);
    }
    true
}

/// The exchange loop. `polls` stays reachable for the cancellation cleanup.
///
/// # Safety
/// `polls` is live and exclusively used here; its last entry is the UDP
/// socket. `state` is the caller's cancellation state.
unsafe fn run(
    items: &mut [Exchange],
    conf: &Conf,
    polls: *mut [Poll; MAX_QUERIES + 1],
    servers: &[Sock; 3],
    (family, len): (i32, usize),
    state: i32,
) {
    // SAFETY: see above; no other reference exists while this one is used,
    // and the cleanup handler only runs instead of the remaining code.
    let polls = unsafe { &mut *polls };
    let fd = polls[MAX_QUERIES].fd;
    let servers = servers.get(..conf.count).unwrap_or_default();
    let mut tcp = [Tcp::default(); MAX_QUERIES];
    let timeout = u64::from(conf.timeout) * 1000;
    let retry = interval(timeout, conf.attempts);
    let mut failures = 0;
    let start = now();
    let mut clock = start;
    let mut sent: Option<u64> = None;
    while clock.wrapping_sub(start) < timeout {
        if items.iter().all(|i| i.len > 0) {
            break;
        }
        if sent.is_none_or(|t| clock.wrapping_sub(t) >= retry) {
            for (item, t) in items.iter().zip(&tcp) {
                if item.len == 0 && !t.active {
                    for s in servers {
                        send(fd, item.query, s, len);
                    }
                }
            }
            sent = Some(clock);
            failures = 2 * items.len();
        }
        let left = (sent.unwrap_or(clock) + retry).saturating_sub(clock);
        // SAFETY: three live entries; negative descriptors are ignored.
        let ready = unsafe { poll(polls.as_mut_ptr(), MAX_QUERIES + 1, left as i32) };
        if ready <= 0 {
            clock = now();
            continue;
        }

        // UDP answers. Stop reading when every query has one.
        while let Some(slot) = items
            .iter()
            .zip(&tcp)
            .position(|(i, t)| i.len == 0 && !t.active)
        {
            // Receive into the first unanswered slot and move it if needed.
            let mut from = Sock([0; 28]);
            let Some(target) = items.get_mut(slot) else {
                break;
            };
            let vector = Vector {
                base: target.answer.as_mut_ptr().expose_provenance(),
                len: target.answer.len(),
            };
            let mut header = Header {
                name: from.0.as_mut_ptr().addr(),
                name_len: len,
                vectors: (&raw const vector).addr(),
                count: 1,
                control: 0,
                control_len: 0,
                flags: 0,
            };
            // SAFETY: all headers and buffers are live. The kernel writes
            // through the exposed addresses.
            let got = unsafe {
                _ = from.0.as_mut_ptr().expose_provenance();
                point(
                    47,
                    [word(fd), (&raw mut header).expose_provenance(), 0, 0, 0, 0],
                )
            };
            // Failed steps leave errno for callers that report a system error.
            if publish(got) < 0 {
                break;
            }
            let Some((id0, id1, flags, code)) =
                items.get(slot).and_then(|i| reply_head(i.answer, got))
            else {
                continue;
            };
            let Some(server) = servers.iter().find(|s| s.0.get(..len) == from.0.get(..len)) else {
                continue;
            };
            let Some(i) = items
                .iter()
                .zip(&tcp)
                .position(|(i, t)| i.len == 0 && !t.active && asks(i.query, id0, id1))
            else {
                continue;
            };
            let (Some(item), Some(t), Some(p)) = (items.get(i), tcp.get_mut(i), polls.get_mut(i))
            else {
                continue;
            };
            match verdict(code) {
                Verdict::Accept => {}
                Verdict::Retry => {
                    if failures > 0 {
                        failures -= 1;
                        send(fd, item.query, server, len);
                    }
                    continue;
                }
                Verdict::Ignore => continue,
            }
            if flags & 2 != 0 || header.flags & 0x20 != 0 {
                t.active = true;
                // SAFETY: a cancelled thread must not lose the new socket.
                unsafe { pthread_setcancelstate(1, ptr::null_mut()) };
                (*p, t.sent) = start_tcp(server, len, family, item.query);
                // SAFETY: restores the caller's state.
                unsafe { pthread_setcancelstate(state, ptr::null_mut()) };
            }
            if i != slot {
                let (low, high) = items.split_at_mut(i);
                if let (Some(from), Some(to)) = (low.get(slot), high.first_mut()) {
                    for (to, b) in to.answer.iter_mut().zip(from.answer.iter().take(got)) {
                        *to = *b;
                    }
                }
            }
            if !t.active
                && let Some(item) = items.get_mut(i)
            {
                item.len = got;
            }
        }
        if items.iter().zip(&tcp).all(|(i, t)| i.len > 0 || t.active) {
            polls[MAX_QUERIES].events = 0;
        }

        for ((item, t), p) in items.iter_mut().zip(&mut tcp).zip(polls.iter_mut()) {
            if p.fd < 0 {
                continue;
            }
            if p.revents & POLLOUT != 0 {
                let prefix = (item.query.len() as u16).to_be_bytes();
                let body = (item.query.as_ptr().addr(), item.query.len());
                // SAFETY: live prefix and query.
                let r = unsafe {
                    stream(
                        46,
                        p.fd,
                        prefix.as_ptr().addr(),
                        body,
                        t.sent,
                        None,
                        NOSIGNAL,
                    )
                };
                if publish(r) < 0 {
                    return;
                }
                t.sent += r;
                if t.sent == item.query.len() + 2 {
                    p.events = POLLIN;
                }
            }
            if p.revents & POLLIN != 0 {
                let body = (
                    item.answer.as_mut_ptr().expose_provenance(),
                    item.answer.len(),
                );
                // SAFETY: live prefix and answer buffers.
                let r = unsafe {
                    let prefix = t.prefix.as_mut_ptr().expose_provenance();
                    stream(47, p.fd, prefix, body, t.got, None, 0)
                };
                if publish(r) <= 0 {
                    return;
                }
                t.got += r;
                item.len = match tcp_step(t.prefix, t.got, item.answer) {
                    Step::More => continue,
                    Step::Fail => return,
                    Step::Done(total) => total,
                };
                close(p.fd);
                p.fd = -1;
            }
        }
        clock = now();
    }
}
