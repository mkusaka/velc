#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Network interface enumeration over rtnetlink and the two name ioctls.
use core::{
    ffi::{c_char, c_void},
    ptr,
};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::{errno, point, publish, raw, set_errno, word};

unsafe extern "C" {
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
}

const IFNAMSIZ: usize = 16;
const HASH: usize = 64;
const NEWLINK: u16 = 16;
const AF_INET: u8 = 2;
const AF_INET6: u8 = 10;
const AF_PACKET: u16 = 17;
/// Both `struct ifinfomsg` (16) and `struct ifaddrmsg` (8) follow the header.
const HEADER: usize = 16;
/// Largest socket address stored: a packet address with 24 address bytes.
type Any = [u32; 9];

verus! {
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

#[repr(C)]
pub struct IfAddrs {
    next: *mut IfAddrs,
    name: *mut c_char,
    flags: u32,
    address: *mut Any,
    netmask: *mut Any,
    /// Broadcast or destination address.
    other: *mut Any,
    data: *mut c_void,
}
#[repr(C)]
struct Storage {
    public: IfAddrs,
    hash_next: *mut Storage,
    address: Any,
    netmask: Any,
    other: Any,
    index: u32,
    name: [u8; IFNAMSIZ + 1],
}
const _: () = assert!(size_of::<IfAddrs>() == 56 && size_of::<Storage>().is_multiple_of(8));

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

/// Store a terminated interface name or address label that fits.
///
/// # Safety
/// `p` is an exclusively owned zeroed record.
unsafe fn store_name(p: *mut Storage, data: &[u8]) {
    if data.len() < IFNAMSIZ + 1 {
        // SAFETY: the array has room for the data.
        unsafe {
            let name = (&raw mut (*p).name).cast::<u8>();
            ptr::copy_nonoverlapping(data.as_ptr(), name, data.len());
            (*p).public.name = name.cast();
        }
    }
}

struct Lists {
    first: *mut IfAddrs,
    last: *mut IfAddrs,
    hash: [*mut Storage; HASH],
}
impl Lists {
    /// Append one message. False reports an allocation failure.
    ///
    /// # Safety
    /// Every stored pointer refers to a live record of this list.
    unsafe fn add(&mut self, m: Message) -> bool {
        let link = m.kind == NEWLINK;
        let index = u32_at(m.fixed, 4);
        let family = m.fixed.first().copied().unwrap_or(0);
        let mut parent = ptr::null_mut::<Storage>();
        let mut extra = 0;
        // SAFETY: zeroed records are valid; `s` is exclusively owned until it
        // is linked, and field borrows below do not overlap.
        unsafe {
            if link {
                extra = Attributes(m.attributes)
                    .find(|a| a.0 == 7)
                    .map_or(0, |a| a.1.len());
            } else {
                parent = self.hash[index as usize % HASH];
                while !parent.is_null() && (*parent).index != index {
                    parent = (*parent).hash_next;
                }
                if parent.is_null() {
                    return true;
                }
            }
            let p = calloc(1, size_of::<Storage>() + extra).cast::<Storage>();
            if p.is_null() {
                return false;
            }
            let address = &raw mut (*p).address;
            let other = &raw mut (*p).other;
            if link {
                (*p).index = index;
                (*p).public.flags = u32_at(m.fixed, 8);
                let kind = u16_at(m.fixed, 2);
                for (tag, data) in Attributes(m.attributes) {
                    match tag {
                        1 if put_hardware(&mut *address, data, index, kind) => {
                            (*p).public.address = address;
                        }
                        2 if put_hardware(&mut *other, data, index, kind) => {
                            (*p).public.other = other;
                        }
                        3 => store_name(p, data),
                        7 if data.len() <= extra => {
                            let at = p.add(1).cast::<u8>();
                            ptr::copy_nonoverlapping(data.as_ptr(), at, data.len());
                            (*p).public.data = at.cast();
                        }
                        _ => {}
                    }
                }
                if !(*p).public.name.is_null() {
                    let bucket = index as usize % HASH;
                    (*p).hash_next = self.hash[bucket];
                    self.hash[bucket] = p;
                }
            } else {
                (*p).public.name = (*parent).public.name;
                (*p).public.flags = (*parent).public.flags;
                for (tag, data) in Attributes(m.attributes) {
                    match tag {
                        // A preceding local address makes this the peer.
                        1 => {
                            let peer = !(*p).public.address.is_null();
                            let to = if peer { other } else { address };
                            if put_address(&mut *to, family, data, index) {
                                if peer {
                                    (*p).public.other = to;
                                } else {
                                    (*p).public.address = to;
                                }
                            }
                        }
                        2 => {
                            // The peer moves out of the way of the local one.
                            if !(*p).public.address.is_null() {
                                other.write(address.read());
                                (*p).public.other = other;
                                address.write([0; 9]);
                            }
                            if put_address(&mut *address, family, data, index) {
                                (*p).public.address = address;
                            }
                        }
                        3 => store_name(p, data),
                        4 if put_address(&mut *other, family, data, index) => {
                            (*p).public.other = other;
                        }
                        _ => {}
                    }
                }
                if !(*p).public.address.is_null() {
                    let prefix = m.fixed.get(1).copied().unwrap_or(0);
                    let mut bytes = [0u8; 16];
                    for (i, b) in bytes.iter_mut().enumerate() {
                        *b = mask_byte(prefix, i);
                    }
                    let mask = &raw mut (*p).netmask;
                    if put_address(&mut *mask, family, &bytes, 0) {
                        (*p).public.netmask = mask;
                    }
                }
            }
            if (*p).public.name.is_null() {
                free(p.cast());
                return true;
            }
            let public = p.cast::<IfAddrs>();
            if self.first.is_null() {
                self.first = public;
            } else {
                (*self.last).next = public;
            }
            self.last = public;
        }
        true
    }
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
    let mut lists = Lists {
        first: ptr::null_mut(),
        last: ptr::null_mut(),
        hash: [ptr::null_mut(); HASH],
    };
    // SAFETY: the list owns its records; `out` is writable.
    unsafe {
        if enumerate(0, &mut |m| lists.add(m)) {
            out.write(lists.first);
            0
        } else {
            freeifaddrs(lists.first);
            -1
        }
    }
}

#[repr(C)]
pub struct NameIndex {
    index: u32,
    name: *mut c_char,
}
#[derive(Clone, Copy)]
struct Named {
    next: u32,
    index: u32,
    len: u8,
    name: [u8; IFNAMSIZ],
}
struct Names {
    list: *mut Named,
    count: usize,
    room: usize,
    bytes: usize,
    hash: [u32; HASH],
}
impl Names {
    /// Record a new (index, name) pair. False is an allocation failure.
    ///
    /// # Safety
    /// `list` holds `count` initialized records and `room` slots.
    unsafe fn add(&mut self, m: Message) -> bool {
        let tag = 3;
        let Some((_, data)) = Attributes(m.attributes).find(|a| a.0 == tag) else {
            return true;
        };
        // The payload includes its terminator.
        let Some(text) = data
            .split_last()
            .map(|v| v.1)
            .filter(|t| t.len() <= IFNAMSIZ)
        else {
            return true;
        };
        let index = u32_at(m.fixed, 4);
        let bucket = index as usize % HASH;
        let mut entry = Named {
            next: self.hash[bucket],
            index,
            len: text.len() as u8,
            name: [0; IFNAMSIZ],
        };
        for (to, from) in entry.name.iter_mut().zip(text) {
            *to = *from;
        }
        // SAFETY: links are one-based positions below `count`.
        unsafe {
            let mut at = entry.next;
            while at != 0 {
                let old = &*self.list.add(at as usize - 1);
                if old.index == index && old.len == entry.len && old.name == entry.name {
                    return true;
                }
                at = old.next;
            }
            if self.count >= self.room {
                let room = if self.room == 0 { 8 } else { self.room * 2 + 1 };
                let list = realloc(self.list.cast(), room * size_of::<Named>()).cast::<Named>();
                if list.is_null() {
                    return false;
                }
                self.list = list;
                self.room = room;
            }
            self.list.add(self.count).write(entry);
        }
        self.count += 1;
        self.bytes += text.len() + 1;
        self.hash[bucket] = self.count as u32;
        true
    }
}

/// The reference sets errno to ENOBUFS even when it succeeds.
#[unsafe(no_mangle)]
pub extern "C" fn if_nameindex() -> *mut NameIndex {
    let mut state = 0;
    let mut names = Names {
        list: ptr::null_mut(),
        count: 0,
        room: 0,
        bytes: 0,
        hash: [0; HASH],
    };
    let mut out = ptr::null_mut::<NameIndex>();
    // SAFETY: the allocation holds count+1 records followed by all names.
    unsafe {
        pthread_setcancelstate(1, &raw mut state);
        if enumerate(AF_INET, &mut |m| names.add(m)) {
            let table = (names.count + 1) * size_of::<NameIndex>();
            out = malloc(table + names.bytes).cast();
        }
        if !out.is_null() {
            let mut text = out.add(names.count + 1).cast::<u8>();
            for i in 0..names.count {
                let n = &*names.list.add(i);
                out.add(i).write(NameIndex {
                    index: n.index,
                    name: text.cast(),
                });
                let len = usize::from(n.len);
                ptr::copy_nonoverlapping(n.name.as_ptr(), text, len);
                text.add(len).write(0);
                text = text.add(len + 1);
            }
            out.add(names.count).write(NameIndex {
                index: 0,
                name: ptr::null_mut(),
            });
        }
        pthread_setcancelstate(state, ptr::null_mut());
        free(names.list.cast());
    }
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
    // Bytes after the terminator are cleared, as strncpy does.
    let mut ended = false;
    for b in &mut r.name {
        ended |= *b == 0;
        if ended {
            *b = 0;
        }
    }
    // SAFETY: caller contract.
    unsafe { ptr::copy_nonoverlapping(r.name.as_ptr(), name.cast(), IFNAMSIZ) };
    name
}

/// # Safety
/// `name` is a readable C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn if_nametoindex(name: *const c_char) -> u32 {
    let mut r = Request {
        name: [0; IFNAMSIZ],
        index: 0,
        rest: [0; 5],
    };
    for (i, b) in r.name.iter_mut().enumerate() {
        // SAFETY: reading stops at the terminator.
        *b = unsafe { name.cast::<u8>().add(i).read() };
        if *b == 0 {
            break;
        }
    }
    if request(0x8933, &mut r) {
        r.index as u32
    } else {
        0
    }
}
