//! What the resolver asks of the kernel. Each trusted function of this file hands
//! live buffers with their own sizes to one system call or one function of C.
//! Nothing is promised about the results; the callers check them.
use super::{
    AF_INET6,
    caller::{tail, tail_mut},
    cancel::point,
    files::__velc_open_plain,
    gate::{errno, error, raw, set_errno, word},
};
use core::{ffi::c_void, ptr};
use vstd::prelude::*;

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
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read_plain(fd: i32, buf: *mut c_void, n: usize) -> isize;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close_plain(fd: i32) -> i32;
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
const NOSIGNAL: usize = 0x4000;
const CLOEXEC: i32 = 0o2000000;

/// Closes the descriptors of an exchange whose thread is cancelled.
///
/// # Safety
/// `p` is the live array that `with_cleanup` registered.
unsafe extern "C" fn close_all(p: *mut c_void) {
    // SAFETY: see above.
    for p in unsafe { &*p.cast::<[Poll; WATCHED]>() } {
        close(p.fd);
    }
}

/// Run `body` with `polls`. If the thread is cancelled in it, and also after it,
/// the descriptors there are closed. `state` is set before `body` runs.
#[inline(always)]
pub(super) fn with_cleanup(
    polls: &mut [Poll; WATCHED],
    state: i32,
    body: impl FnOnce(&mut [Poll; WATCHED]),
) {
    let mut node = Cleanup([0; 3]);
    let polls = ptr::from_mut(polls);
    // SAFETY: the array and node outlive the matching pop. The handler only
    // runs instead of the remaining code, so `body` is alone with the array.
    unsafe {
        _pthread_cleanup_push(&raw mut node, close_all, polls.cast());
        pthread_setcancelstate(state, ptr::null_mut());
        body(&mut *polls);
        _pthread_cleanup_pop(&raw mut node, 1);
    }
}

verus! {
#[repr(C)]
struct Time { sec: i64, nsec: i64 }

/// Descriptors watched together: one TCP stream for each query, and UDP.
pub(super) const WATCHED: usize = super::transport::MAX_QUERIES + 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Poll {
    pub(super) fd: i32,
    pub(super) events: i16,
    pub(super) revents: i16,
}

/// sockaddr_in or sockaddr_in6, which has 16 or 28 bytes.
#[repr(C, align(4))]
#[derive(Clone, Copy)]
pub(super) struct Sock(pub(crate) [u8; 28]);

/// The bytes of a socket address that the kernel reads.
pub(super) fn address_len(family: i32) -> (r: usize)
    ensures r == if family == AF_INET6 { 28int } else { 16 },
{
    if family == AF_INET6 { 28 } else { 16 }
}

/// Set the state of cancellation. The result is the one from before.
#[verifier::external_body]
#[inline(always)]
fn cancelability(state: i32) -> i32 {
    let mut old = 0;
    // SAFETY: a valid output.
    unsafe { pthread_setcancelstate(state, &raw mut old) };
    old
}

/// Mask cancellation. The result is the state from before.
pub(super) fn mask() -> i32 { cancelability(1) }

pub(super) fn unmask(state: i32) { let _ = cancelability(state); }

#[verifier::external_body]
#[inline(always)]
pub(super) fn last_error() -> i32 {
    errno()
}

#[verifier::external_body]
#[inline(always)]
pub(super) fn set_error(e: i32) {
    set_errno(e);
}

/// The C form of a raw result: a failure is -1 and sets errno.
#[inline(always)]
fn publish(r: usize) -> (c: isize)
    ensures r >= usize::MAX - 4094 ==> c == -1, r < usize::MAX - 4094 ==> c == r as isize,
{
    let e = error(r);
    if e != 0 { set_error(e); -1 } else { r as isize }
}

/// `clock_gettime` of the monotonic clock.
#[verifier::external_body]
#[inline(always)]
fn clock(t: &mut Time) {
    // SAFETY: a valid output.
    unsafe { clock_gettime(1, t) };
}

/// Milliseconds of the monotonic clock. Share the conversion across the retry loop.
#[inline(never)]
pub(super) fn now() -> (r: u64)
{
    let mut t = Time { sec: 0, nsec: 0 };
    clock(&mut t);
    milliseconds(&t)
}

fn milliseconds(t: &Time) -> (r: u64)
    ensures 0 <= t.sec < 0x10_0000_0000_0000 && 0 <= t.nsec < 1_000_000_000 ==> r == t.sec * 1000 + t.nsec / 1_000_000,
{
    (t.sec as u64).wrapping_mul(1000).wrapping_add(t.nsec as u64 / 1_000_000)
}

/// The raw result of `socket`.
#[verifier::external_body]
#[inline(always)]
fn new_socket(family: i32, kind: usize, protocol: usize) -> usize {
    // SAFETY: no pointers.
    unsafe { raw(41, [word(family), kind, protocol, 0, 0, 0]) }
}

/// `kind` has the flags of the new descriptor. A failure is -1 and sets errno,
/// here and below unless something else is said.
#[inline(never)]
pub(super) fn socket(family: i32, kind: usize) -> i32 {
    publish(new_socket(family, kind, 0)) as i32
}

/// Any number may be given; it is a descriptor that this exchange opened.
#[verifier::external_body]
#[inline(always)]
fn give_up(fd: i32) {
    // SAFETY: no pointers.
    unsafe { raw(3, [word(fd), 0, 0, 0, 0, 0]) };
}

/// Closes a descriptor that this exchange opened, or does nothing for -1.
pub(super) fn close(fd: i32) {
    if fd >= 0 { give_up(fd); }
}

/// Set a socket option of type int. The result is the raw one.
#[verifier::external_body]
pub(super) fn set_option(fd: i32, level: usize, name: usize, value: i32) -> usize {
    // SAFETY: four live bytes.
    unsafe { raw(54, [word(fd), level, name, (&raw const value).expose_provenance(), 4, 0]) }
}

/// The raw result of `bind`.
#[verifier::external_body]
#[inline(always)]
fn bind_to(fd: i32, to: &Sock, len: usize) -> usize
    requires len <= 28,
{
    // SAFETY: `len` live bytes.
    unsafe { raw(49, [word(fd), to.0.as_ptr().expose_provenance(), len, 0, 0, 0]) }
}

pub(super) fn bind(fd: i32, to: &Sock, len: usize) -> isize
    requires len <= 28,
{
    publish(bind_to(fd, to, len))
}

/// The raw result of `connect`.
#[verifier::external_body]
#[inline(always)]
fn connect_to(fd: i32, to: &Sock, len: usize) -> usize
    requires len <= 28,
{
    // SAFETY: `len` live bytes.
    unsafe { raw(42, [word(fd), to.0.as_ptr().expose_provenance(), len, 0, 0, 0]) }
}

/// The error, or zero.
pub(super) fn connect(fd: i32, to: &Sock, len: usize) -> i32
    requires len <= 28,
{
    error(connect_to(fd, to, len))
}

/// The raw result of `sendto`.
#[verifier::external_body]
#[inline(always)]
fn send_to(fd: i32, query: &[u8], to: &Sock, len: usize) -> usize
    requires len <= 28,
{
    // SAFETY: live buffers with their sizes.
    unsafe {
        point(44, [word(fd), query.as_ptr().expose_provenance(), query.len(), NOSIGNAL, to.0.as_ptr().expose_provenance(), len])
    }
}

/// Send one datagram. A failure only leaves errno: a retry or the timeout
/// follows.
#[inline(never)]
pub(super) fn send(fd: i32, query: &[u8], to: &Sock, len: usize)
    requires len <= 28,
{
    let _ = publish(send_to(fd, query, to, len));
}

/// The raw result of `recvmsg` for one buffer, and the flags of the message.
#[verifier::external_body]
#[inline(always)]
fn receive_from(fd: i32, answer: &mut [u8], from: &mut Sock, len: usize) -> (r: (usize, i32))
    requires len <= 28,
    ensures final(answer).len() == old(answer).len(),
{
    let vector = Vector { base: answer.as_mut_ptr().expose_provenance(), len: answer.len() };
    let mut header = Header {
        name: from.0.as_mut_ptr().expose_provenance(),
        name_len: len,
        vectors: (&raw const vector).expose_provenance(),
        count: 1,
        control: 0,
        control_len: 0,
        flags: 0,
    };
    // SAFETY: all headers and buffers are live, with their sizes. The kernel
    // writes through the exposed addresses.
    let got = unsafe { point(47, [word(fd), (&raw mut header).expose_provenance(), 0, 0, 0, 0]) };
    (got, header.flags)
}

/// Receive one datagram and the address of its sender, without waiting. The
/// result is the number of bytes, or -1, and whether some were cut off.
pub(super) fn receive(fd: i32, answer: &mut [u8], from: &mut Sock, len: usize) -> (r: (isize, bool))
    requires len <= 28,
    ensures final(answer).len() == old(answer).len(),
{
    let (got, flags) = receive_from(fd, answer, from, len);
    (publish(got), flags & 0x20 != 0)
}

/// The raw result of `sendmsg` for two buffers.
#[verifier::external_body]
#[inline(always)]
fn send_two(fd: i32, first: &[u8], second: &[u8], to: Option<&Sock>, len: usize, flags: usize) -> usize
    requires len <= 28,
{
    let vectors = [
        Vector { base: first.as_ptr().expose_provenance(), len: first.len() },
        Vector { base: second.as_ptr().expose_provenance(), len: second.len() },
    ];
    let header = Header {
        name: to.map_or(ptr::null(), ptr::from_ref).expose_provenance(),
        name_len: len,
        vectors: vectors.as_ptr().expose_provenance(),
        count: 2,
        control: 0,
        control_len: 0,
        flags: 0,
    };
    // SAFETY: live headers, and buffers with their sizes.
    unsafe { point(46, [word(fd), (&raw const header).expose_provenance(), flags | NOSIGNAL, 0, 0, 0]) }
}

/// Send what follows byte `head` of the prefix and byte `skip` of the body, on a
/// stream. The result is the raw one.
#[inline(never)]
pub(super) fn send_parts(fd: i32, prefix: &[u8; 2], head: usize, body: &[u8], skip: usize,
    to: Option<(&Sock, usize)>, flags: usize) -> usize
    requires head <= 2, skip <= body.len(), to matches Some((_, len)) ==> len <= 28,
{
    let (to, len) = match to { Some((to, len)) => (Some(to), len), None => (None, 0) };
    send_two(fd, tail(prefix, head), tail(body, skip), to, len, flags)
}

/// The raw result of `recvmsg` for two buffers.
#[verifier::external_body]
#[inline(always)]
fn receive_two(fd: i32, first: &mut [u8], second: &mut [u8]) -> usize
    ensures final(first).len() == old(first).len(), final(second).len() == old(second).len(),
{
    let vectors = [
        Vector { base: first.as_mut_ptr().expose_provenance(), len: first.len() },
        Vector { base: second.as_mut_ptr().expose_provenance(), len: second.len() },
    ];
    let mut header = Header {
        name: 0,
        name_len: 0,
        vectors: vectors.as_ptr().expose_provenance(),
        count: 2,
        control: 0,
        control_len: 0,
        flags: 0,
    };
    // SAFETY: as for `send_two`; the kernel writes through exposed addresses.
    unsafe { point(47, [word(fd), (&raw mut header).expose_provenance(), 0, 0, 0, 0]) }
}

/// Receive into what follows byte `head` of the prefix and byte `skip` of the
/// body. The result is the number of bytes or -1.
pub(super) fn receive_parts(fd: i32, prefix: &mut [u8; 2], head: usize, body: &mut [u8], skip: usize) -> isize
    requires head <= 2, skip <= old(body).len(),
    ensures final(body).len() == old(body).len(),
{
    publish(receive_two(fd, tail_mut(prefix, head), tail_mut(body, skip)))
}

/// Wait until a descriptor is ready, at most `timeout` milliseconds. Negative
/// descriptors are ignored.
#[verifier::external_body]
pub(super) fn wait(polls: &mut [Poll; WATCHED], timeout: i32) -> i32 {
    // SAFETY: live entries, as many as the type says.
    unsafe { poll(polls.as_mut_ptr(), WATCHED, timeout) }
}

/// The raw result of `getsockname`.
#[verifier::external_body]
#[inline(always)]
fn own_address(fd: i32, from: &mut Sock, size: &mut u32) -> usize
    requires *old(size) <= 28,
{
    let place = [from.0.as_mut_ptr().expose_provenance(), ptr::from_mut(size).expose_provenance()];
    // SAFETY: a live buffer, whose size the contract limits, and a live length.
    unsafe { raw(51, [word(fd), place[0], place[1], 0, 0, 0]) }
}

/// The address from which the kernel would send to `to`, by connecting a UDP
/// socket. None if it cannot be reached, and nothing in it if the kernel does not
/// tell. Leaves errno alone.
pub(super) fn source(family: i32, to: &Sock, len: usize) -> Option<Option<Sock>>
    requires len <= 28,
{
    let r = new_socket(family, 0x80002, 17);
    if error(r) != 0 { return None; }
    let fd = r as i32;
    let mut result = None;
    if connect(fd, to, len) == 0 {
        let mut from = Sock([0; 28]);
        let mut size = len as u32;
        result = Some(if error(own_address(fd, &mut from, &mut size)) == 0 { Some(from) } else { None });
    }
    give_up(fd);
    result
}

/// The files that are read here.
#[derive(Clone, Copy)]
pub(super) enum Source { Conf, Hosts }
/// Bytes that are read at once.
pub(super) const BLOCK: usize = 1024;

#[verifier::external_body]
pub(super) fn open(source: Source) -> i32 {
    let path = match source { Source::Conf => c"/etc/resolv.conf", Source::Hosts => c"/etc/hosts" };
    // SAFETY: the path is terminated.
    unsafe { __velc_open_plain(path.as_ptr(), CLOEXEC, 0) }
}

#[verifier::external_body]
#[inline(always)]
pub(super) fn read(fd: i32, block: &mut [u8; BLOCK]) -> isize {
    // SAFETY: the block takes as many bytes as the call says.
    unsafe { read_plain(fd, block.as_mut_ptr().cast(), BLOCK) }
}

#[verifier::external_body]
#[inline(always)]
pub(super) fn close_file(fd: i32)
    opens_invariants none
    no_unwind
{
    // SAFETY: no pointers.
    unsafe { close_plain(fd) };
}

}
