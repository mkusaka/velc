//! What the resolver asks of the kernel. The functions of this file are
//! trusted: each hands live buffers with their own sizes to one system call.
//! Nothing is promised about the results; the callers check them.
use super::{
    AF_INET6,
    gate::{errno, error, point, publish, raw, set_errno, word},
};
use core::{
    ffi::{c_char, c_void},
    ptr,
};
use vstd::prelude::*;

#[repr(C)]
struct Time {
    sec: i64,
    nsec: i64,
}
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
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open_plain(path: *const c_char, flags: i32, ...) -> i32;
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

/// Mask cancellation. The result is the state from before.
#[verifier::external_body]
pub(super) fn mask() -> i32 {
    let mut state = 0;
    // SAFETY: a valid output.
    unsafe { pthread_setcancelstate(1, &raw mut state) };
    state
}

#[verifier::external_body]
pub(super) fn unmask(state: i32) {
    // SAFETY: changes the state of this thread. Null is allowed.
    unsafe { pthread_setcancelstate(state, ptr::null_mut()) };
}

#[verifier::external_body]
pub(super) fn last_error() -> i32 {
    errno()
}

#[verifier::external_body]
pub(super) fn set_error(e: i32) {
    set_errno(e);
}

/// Milliseconds of the monotonic clock.
#[verifier::external_body]
pub(super) fn now() -> u64 {
    let mut t = Time { sec: 0, nsec: 0 };
    // SAFETY: a valid output.
    unsafe { clock_gettime(1, &mut t) };
    t.sec as u64 * 1000 + t.nsec as u64 / 1_000_000
}

/// `kind` has the flags of the new descriptor. A failure is -1 and sets errno,
/// here and below unless something else is said.
#[verifier::external_body]
pub(super) fn socket(family: i32, kind: usize) -> i32 {
    // SAFETY: no pointers.
    publish(unsafe { raw(41, [word(family), kind, 0, 0, 0, 0]) }) as i32
}

/// Closes a descriptor that this exchange opened, or does nothing for -1.
#[verifier::external_body]
pub(super) fn close(fd: i32) {
    if fd >= 0 {
        // SAFETY: no pointers.
        unsafe { raw(3, [word(fd), 0, 0, 0, 0, 0]) };
    }
}

/// Set a socket option of type int. The result is the raw one.
#[verifier::external_body]
pub(super) fn set_option(fd: i32, level: usize, name: usize, value: i32) -> usize {
    // SAFETY: four live bytes.
    unsafe { raw(54, [word(fd), level, name, (&raw const value).expose_provenance(), 4, 0]) }
}

#[verifier::external_body]
pub(super) fn bind(fd: i32, to: &Sock, len: usize) -> isize
    requires len <= 28,
{
    // SAFETY: `len` live bytes.
    publish(unsafe { raw(49, [word(fd), to.0.as_ptr().expose_provenance(), len, 0, 0, 0]) })
}

/// The error, or zero.
#[verifier::external_body]
pub(super) fn connect(fd: i32, to: &Sock, len: usize) -> i32
    requires len <= 28,
{
    // SAFETY: `len` live bytes.
    error(unsafe { raw(42, [word(fd), to.0.as_ptr().expose_provenance(), len, 0, 0, 0]) })
}

/// Send one datagram. A failure only leaves errno: a retry or the timeout
/// follows.
#[verifier::external_body]
pub(super) fn send(fd: i32, query: &[u8], to: &Sock, len: usize)
    requires len <= 28,
{
    // SAFETY: live buffers with their sizes.
    publish(unsafe {
        point(44, [word(fd), query.as_ptr().expose_provenance(), query.len(), NOSIGNAL, to.0.as_ptr().expose_provenance(), len])
    });
}

/// Receive one datagram and the address of its sender, without waiting. The
/// result is the number of bytes, or -1, and whether some were cut off.
#[verifier::external_body]
pub(super) fn receive(fd: i32, answer: &mut [u8], from: &mut Sock, len: usize) -> (r: (isize, bool))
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
    (publish(got), header.flags & 0x20 != 0)
}

/// Send what follows byte `head` of the prefix and byte `skip` of the body, on a
/// stream. The result is the raw one.
#[verifier::external_body]
pub(super) fn send_parts(fd: i32, prefix: &[u8; 2], head: usize, body: &[u8], skip: usize,
    to: Option<(&Sock, usize)>, flags: usize) -> usize
    requires head <= 2, skip <= body.len(), to matches Some((_, len)) ==> len <= 28,
{
    let vectors = [
        Vector { base: prefix.as_ptr().expose_provenance() + head, len: 2 - head },
        Vector { base: body.as_ptr().expose_provenance() + skip, len: body.len() - skip },
    ];
    let header = Header {
        name: to.map_or(0, |t| t.0.0.as_ptr().expose_provenance()),
        name_len: to.map_or(0, |t| t.1),
        vectors: vectors.as_ptr().expose_provenance(),
        count: 2,
        control: 0,
        control_len: 0,
        flags: 0,
    };
    // SAFETY: live headers, and buffers of which the contract gives the rest.
    unsafe { point(46, [word(fd), (&raw const header).expose_provenance(), flags | NOSIGNAL, 0, 0, 0]) }
}

/// Receive into what follows byte `head` of the prefix and byte `skip` of the
/// body. The result is the number of bytes or -1.
#[verifier::external_body]
pub(super) fn receive_parts(fd: i32, prefix: &mut [u8; 2], head: usize, body: &mut [u8], skip: usize) -> isize
    requires head <= 2, skip <= old(body).len(),
    ensures final(body).len() == old(body).len(),
{
    let vectors = [
        Vector { base: prefix.as_mut_ptr().expose_provenance() + head, len: 2 - head },
        Vector { base: body.as_mut_ptr().expose_provenance() + skip, len: body.len() - skip },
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
    // SAFETY: as for `send_parts`; the kernel writes through exposed addresses.
    publish(unsafe { point(47, [word(fd), (&raw mut header).expose_provenance(), 0, 0, 0, 0]) })
}

/// Wait until a descriptor is ready, at most `timeout` milliseconds. Negative
/// descriptors are ignored.
#[verifier::external_body]
pub(super) fn wait(polls: &mut [Poll; WATCHED], timeout: i32) -> i32 {
    // SAFETY: live entries, as many as the type says.
    unsafe { poll(polls.as_mut_ptr(), WATCHED, timeout) }
}

/// The address from which the kernel would send to `to`, by connecting a UDP
/// socket. None if it cannot be reached, and nothing in it if the kernel does not
/// tell. Leaves errno alone.
#[verifier::external_body]
pub(super) fn source(family: i32, to: &Sock, len: usize) -> Option<Option<Sock>>
    requires len <= 28,
{
    // SAFETY: live buffers with their sizes; the socket is closed here.
    unsafe {
        let fd = raw(41, [word(family), 0x80002, 17, 0, 0, 0]);
        if error(fd) != 0 {
            return None;
        }
        let mut result = None;
        if error(raw(42, [fd, to.0.as_ptr().expose_provenance(), len, 0, 0, 0])) == 0 {
            let mut from = Sock([0; 28]);
            let mut size = len as u32;
            let place = [from.0.as_mut_ptr().expose_provenance(), (&raw mut size).expose_provenance()];
            let r = raw(51, [fd, place[0], place[1], 0, 0, 0]);
            result = Some((error(r) == 0).then_some(from));
        }
        raw(3, [fd, 0, 0, 0, 0, 0]);
        result
    }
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
    unsafe { open_plain(path.as_ptr(), CLOEXEC) }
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
