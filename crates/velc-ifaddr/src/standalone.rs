#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(unused_braces)] // `global` puts them there.
//! Network interface enumeration over rtnetlink and the two name ioctls.
use core::{
    ffi::{c_char, c_void},
    ptr,
};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::{errno, point, publish, raw, set_errno, word};
#[path = "../../velc-regex/src/block.rs"]
mod block;
#[path = "../../velc-regex/src/bounds.rs"]
#[allow(dead_code)]
mod bounds;
#[path = "../../velc-regex/src/buffer.rs"]
#[allow(dead_code)]
mod buffer;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-regex/src/heap.rs"]
mod heap;
mod lists;
use caller::{Room, Text};
use lists::{Entry, IfAddrs, Lists, NameIndex, Names, Part};

unsafe extern "C" {
    fn free(p: *mut c_void);
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
}

const NEWLINK: u16 = 16;
const AF_INET: u8 = 2;
const AF_INET6: u8 = 10;
const AF_PACKET: u16 = 17;
/// Both `struct ifinfomsg` (16) and `struct ifaddrmsg` (8) follow the header.
const HEADER: usize = 16;

verus! {
pub const IFNAMSIZ: usize = 16;
const HASH: usize = 64;
pub const SPACE: i32 = 12;
/// Largest socket address stored: a packet address with 24 address bytes.
type Any = [u32; 9];

/// Four-byte netlink alignment.
#[allow(clippy::manual_div_ceil)]
fn aligned(n: usize) -> (r: usize)
    requires n <= 0x1_0000,
    ensures r % 4 == 0, n <= r < n + 4,
{
    (n + 3) / 4 * 4
}

/// Extent of a record whose header claims `claimed` bytes, `room` of which
/// exist: (payload end, start of the next record). None ends the walk.
fn extent(claimed: usize, header: usize, room: usize) -> (r: Option<(usize, usize)>)
    requires room <= 0x1_0000,
    ensures
        r.is_some() == (header <= claimed <= room),
        r.is_some() ==> r.unwrap().0 == claimed && claimed <= r.unwrap().1 < claimed + 4,
{
    if claimed < header || claimed > room { None } else { Some((claimed, aligned(claimed))) }
}

/// Byte `i` of a network mask with `prefix` leading one bits.
fn mask_byte(prefix: u8, i: usize) -> (r: u8)
    requires i < 16,
    ensures
        prefix as int >= 8 * (i as int + 1) ==> r == 255,
        prefix as int <= 8 * i as int ==> r == 0,
{
    let start = 8 * i;
    let p = prefix as usize;
    if p >= start + 8 { 255 }
    else if p <= start { 0 }
    else {
        match p - start { 1 => 0x80, 2 => 0xc0, 3 => 0xe0, 4 => 0xf0, 5 => 0xf8, 6 => 0xfc, _ => 0xfe }
    }
}
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    match b.get(at..).and_then(|b| b.first_chunk::<4>()) {
        Some(v) => u32::from_ne_bytes(*v),
        None => 0,
    }
}
fn u16_at(b: &[u8], at: usize) -> u16 {
    match b.get(at..).and_then(|b| b.first_chunk::<2>()) {
        Some(v) => u16::from_ne_bytes(*v),
        None => 0,
    }
}

/// One netlink message: its type, fixed part and attribute bytes.
struct Message<'a> {
    kind: u16,
    fixed: &'a [u8],
    attributes: &'a [u8],
}
/// Iterates over (type, payload) attribute pairs.
struct Attributes<'a>(&'a [u8]);
impl<'a> Iterator for Attributes<'a> {
    type Item = (u16, &'a [u8]);
    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        let b = self.0;
        let (end, next) = extent(usize::from(u16_at(b, 0)), 4, b.len())?;
        self.0 = b.get(next..).unwrap_or_default();
        Some((u16_at(b, 2), b.get(4..end)?))
    }
}

fn dump(
    fd: usize,
    sequence: u32,
    kind: u16,
    family: u8,
    each: &mut dyn FnMut(Message) -> bool,
) -> bool {
    #[repr(C, align(4))]
    struct Buffer([u8; 8192]);
    let mut buf = Buffer([0; 8192]);
    // nlmsghdr{len, type, NLM_F_DUMP|NLM_F_REQUEST, seq, pid} and rtgenmsg.
    let request: [u32; 5] = [
        20,
        u32::from(kind) | 0x301 << 16,
        sequence,
        0,
        u32::from(family),
    ];
    // SAFETY: the request is live and has the given size.
    if publish(unsafe { point(44, [fd, request.as_ptr().expose_provenance(), 20, 0, 0, 0]) }) < 0 {
        return false;
    }
    loop {
        // SAFETY: the buffer is writable for its size; 0x40 is MSG_DONTWAIT.
        let got = publish(unsafe {
            point(
                45,
                [
                    fd,
                    buf.0.as_mut_ptr().expose_provenance(),
                    buf.0.len(),
                    0x40,
                    0,
                    0,
                ],
            )
        });
        if got <= 0 {
            return false;
        }
        let mut rest = buf.0.get(..got as usize).unwrap_or_default();
        while let Some((end, next)) = extent(u32_at(rest, 0) as usize, HEADER, rest.len()) {
            let kind = u16_at(rest, 4);
            if kind == 3 {
                return true;
            }
            if kind == 2 {
                return false;
            }
            let split = HEADER + if kind == NEWLINK { 16 } else { 8 };
            let message = Message {
                kind,
                fixed: rest.get(HEADER..end).unwrap_or_default(),
                attributes: rest.get(split..end).unwrap_or_default(),
            };
            if !each(message) {
                return false;
            }
            rest = rest.get(next..).unwrap_or_default();
        }
    }
}

/// All links, then all addresses of `family`.
fn enumerate(family: u8, each: &mut dyn FnMut(Message) -> bool) -> bool {
    // SAFETY: no pointer arguments: AF_NETLINK, SOCK_RAW|SOCK_CLOEXEC.
    let fd = publish(unsafe { raw(41, [16, 0x80003, 0, 0, 0, 0]) });
    if fd < 0 {
        return false;
    }
    let fd = fd as usize;
    let ok = dump(fd, 1, 18, 0, each) && dump(fd, 2, 22, family, each);
    // SAFETY: closes the socket opened above.
    unsafe {
        raw(3, [fd, 0, 0, 0, 0, 0]);
    }
    ok
}

/// Write an address and return whether the family and length were usable.
fn put_address(to: &mut Any, family: u8, data: &[u8], index: u32) -> bool {
    let word = |i: usize| u32_at(data, 4 * i);
    match family {
        AF_INET if data.len() >= 4 => to[1] = word(0),
        AF_INET6 if data.len() >= 16 => {
            for i in 0..4 {
                to[2 + i] = word(i);
            }
            let head = word(0).to_ne_bytes();
            let link_local =
                head[0] == 0xfe && head[1] & 0xc0 == 0x80 || head[0] == 0xff && head[1] & 0xf == 2;
            if link_local {
                to[6] = index;
            }
        }
        _ => return false,
    }
    put_family(to, u16::from(family));
    true
}
fn put_family(to: &mut Any, family: u16) {
    let [_, _, c, d] = to[0].to_ne_bytes();
    let [a, b] = family.to_ne_bytes();
    to[0] = u32::from_ne_bytes([a, b, c, d]);
}
/// Hardware address as sockaddr_ll with room for long addresses.
fn put_hardware(to: &mut Any, data: &[u8], index: u32, kind: u16) -> bool {
    if data.len() > 24 {
        return false;
    }
    put_family(to, AF_PACKET);
    to[1] = index;
    let [a, b] = kind.to_ne_bytes();
    to[2] = u32::from_ne_bytes([a, b, 0, data.len() as u8]);
    for (slot, bytes) in to[3..].iter_mut().zip(data.chunks(4)) {
        let mut word = [0u8; 4];
        for (w, b) in word.iter_mut().zip(bytes) {
            *w = *b;
        }
        *slot = u32::from_ne_bytes(word);
    }
    true
}

/// One link or address of the kernel. False reports an allocation failure.
fn add(lists: &mut Lists, m: Message) -> bool {
    let index = u32_at(m.fixed, 4);
    let mut e = Entry {
        flags: 0,
        address: NOTHING,
        netmask: NOTHING,
        other: NOTHING,
        name: None,
    };
    if m.kind == NEWLINK {
        e.flags = u32_at(m.fixed, 8);
        let kind = u16_at(m.fixed, 2);
        let mut statistics: Option<&[u8]> = None;
        for (tag, data) in Attributes(m.attributes) {
            match tag {
                1 => put(&mut e.address, |to| put_hardware(to, data, index, kind)),
                2 => put(&mut e.other, |to| put_hardware(to, data, index, kind)),
                3 => e.name = lists::fit(data).or(e.name),
                7 => statistics = Some(data),
                _ => {}
            }
        }
        return lists.link(index, e, statistics);
    }
    let family = m.fixed.first().copied().unwrap_or(0);
    for (tag, data) in Attributes(m.attributes) {
        let write = |to: &mut Any| put_address(to, family, data, index);
        match tag {
            // A preceding local address makes this the peer.
            1 if e.address.there => put(&mut e.other, write),
            1 => put(&mut e.address, write),
            2 => {
                // The peer moves out of the way of the local one.
                if e.address.there {
                    e.other = e.address;
                    e.address.value = [0; 9];
                }
                put(&mut e.address, write);
            }
            3 => e.name = lists::fit(data).or(e.name),
            4 => put(&mut e.other, write),
            _ => {}
        }
    }
    if e.address.there {
        let prefix = m.fixed.get(1).copied().unwrap_or(0);
        let mut bytes = [0u8; 16];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = mask_byte(prefix, i);
        }
        put(&mut e.netmask, |to| put_address(to, family, &bytes, 0));
    }
    lists.address(index, e)
}
const NOTHING: Part = Part {
    there: false,
    value: [0; 9],
};
/// An address, if `write` accepts it. Otherwise `write` changes nothing.
#[inline(always)]
fn put(slot: &mut Part, write: impl FnOnce(&mut Any) -> bool) {
    slot.there |= write(&mut slot.value);
}

/// # Safety
/// `list` is null or the unmodified result of `getifaddrs`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freeifaddrs(mut list: *mut IfAddrs) {
    while !list.is_null() {
        // SAFETY: each record was allocated separately.
        unsafe {
            let next = (*list).next;
            free(list.cast());
            list = next;
        }
    }
}

/// # Safety
/// `out` is writable. It is left unchanged on failure.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getifaddrs(out: *mut *mut IfAddrs) -> i32 {
    let mut lists = Lists::new();
    // SAFETY: the list owns its records; `out` is writable.
    unsafe {
        if enumerate(0, &mut |m| add(&mut lists, m)) {
            out.write(lists.chain.first());
            0
        } else {
            freeifaddrs(lists.chain.first());
            -1
        }
    }
}

/// The reference sets errno to ENOBUFS even when it succeeds.
#[unsafe(no_mangle)]
pub extern "C" fn if_nameindex() -> *mut NameIndex {
    let mut state = 0;
    // SAFETY: a valid state and a live output.
    unsafe { pthread_setcancelstate(1, &raw mut state) };
    let mut names = Names::new();
    let found = enumerate(AF_INET, &mut |m| {
        match Attributes(m.attributes).find(|a| a.0 == 3) {
            // The payload includes its terminator.
            Some((_, [text @ .., _])) => names.add(u32_at(m.fixed, 4), text),
            _ => true,
        }
    });
    let out = if found {
        names.output()
    } else {
        ptr::null_mut()
    };
    // SAFETY: the state that was read above.
    unsafe { pthread_setcancelstate(state, ptr::null_mut()) };
    drop(names);
    set_errno(105);
    out
}

/// # Safety
/// `list` is null or the result of `if_nameindex`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn if_freenameindex(list: *mut NameIndex) {
    // SAFETY: the result is one allocation.
    unsafe { free(list.cast()) }
}

/// Kernel `struct ifreq` with the two members used here.
#[repr(C)]
struct Request {
    name: [u8; IFNAMSIZ],
    index: i32,
    rest: [u32; 5],
}
const _: () = assert!(size_of::<Request>() == 40);

fn request(op: usize, r: &mut Request) -> bool {
    // SAFETY: AF_UNIX datagram socket; the request is live for the ioctl.
    unsafe {
        let fd = publish(raw(41, [1, 0x80002, 0, 0, 0, 0]));
        if fd < 0 {
            return false;
        }
        let status = publish(raw(
            16,
            [
                word(fd as i32),
                op,
                ptr::from_mut(r).expose_provenance(),
                0,
                0,
                0,
            ],
        ));
        raw(3, [fd as usize, 0, 0, 0, 0, 0]);
        status >= 0
    }
}

/// # Safety
/// `name` is writable for IF_NAMESIZE (16) bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn if_indextoname(index: u32, name: *mut c_char) -> *mut c_char {
    let mut r = Request {
        name: [0; IFNAMSIZ],
        index: index as i32,
        rest: [0; 5],
    };
    if !request(0x8910, &mut r) {
        if errno() == 19 {
            set_errno(6);
        }
        return ptr::null_mut();
    }
    // SAFETY: caller contract.
    lists::give(r.name, unsafe { Room::new(name.cast(), IFNAMSIZ) });
    name
}

/// # Safety
/// `name` is a readable C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn if_nametoindex(name: *const c_char) -> u32 {
    let mut r = Request {
        // SAFETY: caller contract.
        name: lists::cut(unsafe { Text::bytes(name.cast()) }),
        index: 0,
        rest: [0; 5],
    };
    if request(0x8933, &mut r) {
        r.index as u32
    } else {
        0
    }
}
