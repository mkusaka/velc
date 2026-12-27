//! What the kernel reported, in the memory that the C caller gets.
//!
//! The names and flags of the links are also kept in a table, because the
//! addresses that follow refer to them by the number of the link. So a record is
//! never read again, and only the last one is changed, to link the next.
use crate::{
    Any, HASH, IFNAMSIZ,
    buffer::Buf,
    caller::{Room, Text, at, head},
    heap,
};
use core::{ffi::c_char, ptr};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::PointsToRaw;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_ref, ptr_mut_write},
};

verus! {

#[repr(C)]
pub struct IfAddrs {
    pub next: *mut IfAddrs,
    pub name: *mut c_char,
    pub flags: u32,
    pub address: *mut Any,
    pub netmask: *mut Any,
    /// Broadcast or destination address.
    pub other: *mut Any,
    pub data: *mut u8,
}

#[repr(C)]
pub struct Storage {
    public: IfAddrs,
    address: Any,
    netmask: Any,
    other: Any,
    name: [u8; IFNAMSIZ + 1],
}
global layout Storage is size == 184, align == 8;

/// Where the parts of a `Storage` are.
const ADDRESS: usize = 56;
const NETMASK: usize = 92;
const OTHER: usize = 128;
const NAME: usize = 164;
const SIZE: usize = 184;

/// An address, which counts only if it is there. Otherwise it is zero.
#[derive(Clone, Copy)]
pub struct Part {
    pub there: bool,
    pub value: Any,
}

/// One message, before it has a place.
pub struct Entry {
    pub flags: u32,
    pub address: Part,
    pub netmask: Part,
    pub other: Part,
    pub name: Option<[u8; IFNAMSIZ + 1]>,
}

/// The last record, if there is one, and the right to it. The others belong to
/// the C caller.
struct Last {
    at: *mut Storage,
    /// Read by proofs only.
    #[allow(dead_code)]
    cell: Tracked<Option<PointsTo<Storage>>>,
}

impl Last {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.at@.addr != 0 ==> self.cell@ is Some && self.cell@->0.ptr() == self.at && self.cell@->0.is_init()
    }

    /// Links `next` behind it and gives it up. False says that there is no record.
    fn tie(&mut self, next: *mut IfAddrs) -> bool {
        proof { use_type_invariant(&*self); }
        if self.at.addr() == 0 {
            return false;
        }
        let at = self.at;
        self.at = ptr::null_mut();
        let tracked mut cell = None;
        proof { vstd::modes::tracked_swap(self.cell.borrow_mut(), &mut cell); }
        let tracked mut cell = cell.tracked_unwrap();
        ptr_mut_ref(at, Tracked(&mut cell)).public.next = next;
        true
    }
}

/// The records from the first to the last.
pub struct Chain {
    first: *mut IfAddrs,
    last: Last,
}

/// A name or label with its terminator, if it fits.
pub fn fit(data: &[u8]) -> (r: Option<[u8; IFNAMSIZ + 1]>)
    ensures r is Some <==> data.len() <= IFNAMSIZ,
        r matches Some(name) ==> forall|i: int| 0 <= i <= IFNAMSIZ ==>
            #[trigger] name@[i] == if i < data.len() { data@[i] } else { 0 },
{
    if data.len() > IFNAMSIZ {
        return None;
    }
    let mut name = [0; IFNAMSIZ + 1];
    let mut i = 0;
    while i < data.len()
        invariant i <= data.len() <= IFNAMSIZ,
            forall|k: int| 0 <= k <= IFNAMSIZ ==> #[trigger] name@[k] == if k < i { data@[k] } else { 0 },
        decreases data.len() - i,
    {
        name[i] = data[i];
        i += 1;
    }
    Some(name)
}

/// The part at `p`, or nowhere if there is none.
#[inline(always)]
fn part(p: *mut Storage, offset: usize, there: bool) -> (r: *mut Any)
    requires p@.addr + SIZE <= usize::MAX, offset <= SIZE,
    ensures r@.addr == if there { p@.addr + offset } else { 0 },
{
    if there { p.with_addr(p.addr() + offset) as *mut Any } else { ptr::null_mut() }
}

impl Chain {
    pub fn new() -> Self {
        Self { first: ptr::null_mut(), last: Last { at: ptr::null_mut(), cell: Tracked(None) } }
    }

    /// The list for the C caller.
    pub fn first(&self) -> *mut IfAddrs {
        self.first
    }

    /// Appends a record with `extra` bytes behind it that start with `data`. An
    /// entry without a name takes `name`. The result is the name in the record, or
    /// nothing without memory.
    fn append(&mut self, e: Entry, name: *mut c_char, data: Option<&[u8]>) -> Option<*mut c_char> {
        broadcast use {vstd::layout::layout_of_primitives, vstd::raw_ptr::group_raw_ptr_axioms,
            vstd::set_lib::range_set_properties};
        let extra = match data { Some(data) => data.len(), None => 0 };
        if extra > isize::MAX as usize - SIZE {
            return None;
        }
        let size = SIZE + extra;
        let (p, Tracked(memory)) = heap::obtain::<Storage>(size);
        let from = p.addr();
        // No block ends at the last address.
        if from == 0 || from > usize::MAX - size {
            return None;
        }
        vstd::layout::layout_for_type_is_valid::<Storage>();
        heap::byte();
        let tracked (memory, _right) = memory.tracked_unwrap();
        let tracked (left, right) = memory.split(Set::<int>::range(from as int, from + SIZE));
        assert(right.dom() =~= Set::<int>::range(from + SIZE, from + size));
        let tracked mut cell = left.into_typed::<Storage>(from);
        let behind = p.with_addr(from + SIZE) as *mut u8;
        let tracked bytes = heap::elements::<u8>(right, behind, 0, extra as int);
        if let Some(data) = data {
            Room::of(behind, extra, Tracked(bytes)).copy(data);
        }
        let name = if e.name.is_some() { part(p, NAME, true) as *mut c_char } else { name };
        let public = IfAddrs {
            next: ptr::null_mut(),
            name,
            flags: e.flags,
            address: part(p, ADDRESS, e.address.there),
            netmask: part(p, NETMASK, e.netmask.there),
            other: part(p, OTHER, e.other.there),
            data: if data.is_some() { behind } else { ptr::null_mut() },
        };
        ptr_mut_write(p, Tracked(&mut cell), Storage {
            public,
            address: e.address.value,
            netmask: e.netmask.value,
            other: e.other.value,
            name: e.name.unwrap_or([0; IFNAMSIZ + 1]),
        });
        let next = p as *mut IfAddrs;
        if !self.last.tie(next) {
            self.first = next;
        }
        self.last = Last { at: p, cell: Tracked(Some(cell)) };
        Some(name)
    }
}

}

/// A link that an address may refer to.
#[derive(Clone, Copy)]
struct Link {
    /// Before it in the bucket, counted from one.
    next: u32,
    index: u32,
    flags: u32,
    name: *mut c_char,
}

pub struct Lists {
    pub chain: Chain,
    links: Buf<Link>,
    hash: [u32; HASH],
}

impl Lists {
    pub fn new() -> Self {
        Self {
            chain: Chain::new(),
            links: Buf::new(),
            hash: [0; HASH],
        }
    }

    /// A link; they are reported before the addresses. False is an allocation
    /// failure.
    pub fn link(&mut self, index: u32, e: Entry, data: Option<&[u8]>) -> bool {
        // Without a name it is not reported.
        if e.name.is_none() {
            return true;
        }
        let flags = e.flags;
        let Some(name) = self.chain.append(e, ptr::null_mut(), data) else {
            return false;
        };
        let bucket = &mut self.hash[index as usize % HASH];
        let link = Link {
            next: *bucket,
            index,
            flags,
            name,
        };
        *bucket = self.links.len() as u32 + 1;
        self.links.push(link).is_ok()
    }

    /// An address of the last link with this number. Others are left out.
    pub fn address(&mut self, index: u32, mut e: Entry) -> bool {
        let mut at = self.hash[index as usize % HASH];
        while let Some(link) = (at as usize).checked_sub(1).and_then(|i| self.links.get(i)) {
            if link.index == index {
                e.flags = link.flags;
                return self.chain.append(e, link.name, None).is_some();
            }
            at = link.next;
        }
        true
    }
}

/// The names that `if_nameindex` reports, each pair once.
pub struct Names {
    list: Buf<Named>,
    hash: [u32; HASH],
}

impl Names {
    pub fn new() -> Self {
        Self {
            list: Buf::new(),
            hash: [0; HASH],
        }
    }

    /// Records a new pair. False is an allocation failure.
    pub fn add(&mut self, index: u32, text: &[u8]) -> bool {
        let Some([name @ .., _]) = fit(text) else {
            return true;
        };
        let bucket = &mut self.hash[index as usize % HASH];
        let entry = Named {
            next: *bucket,
            index,
            len: text.len() as u8,
            name,
        };
        let mut at = entry.next;
        while let Some(old) = (at as usize).checked_sub(1).and_then(|i| self.list.get(i)) {
            if old.index == index && old.len == entry.len && old.name == entry.name {
                return true;
            }
            at = old.next;
        }
        if self.list.push(entry).is_err() {
            return false;
        }
        *bucket = self.list.len() as u32;
        true
    }

    pub fn output(&self) -> *mut NameIndex {
        table(&self.list)
    }
}

verus! {

/// A number and a name, for `Names`.
#[derive(Clone, Copy)]
pub struct Named {
    next: u32,
    index: u32,
    len: u8,
    name: [u8; IFNAMSIZ],
}

#[repr(C)]
pub struct NameIndex {
    pub index: u32,
    pub name: *mut c_char,
}
global layout NameIndex is size == 16, align == 8;
global size_of usize == 8;

impl Named {
    spec fn extent(self) -> int {
        if self.len <= IFNAMSIZ { self.len as int } else { IFNAMSIZ as int }
    }

    /// The name. It is never longer than its array.
    #[inline(always)]
    fn text(&self) -> (r: &[u8])
        ensures r.len() == self.extent(),
    {
        let n = self.len as usize;
        head(&self.name, if n <= IFNAMSIZ { n } else { IFNAMSIZ })
    }
}

/// The bytes of the first `n` names with their terminators.
spec fn total(list: Seq<Named>, n: int) -> int
    decreases n,
{
    if n <= 0 { 0 } else { total(list, n - 1) + list[n - 1].extent() + 1 }
}

proof fn grows(list: Seq<Named>, i: int, n: int)
    requires 0 <= i <= n,
    ensures 0 <= total(list, i) <= total(list, n) <= 17 * n,
    decreases n,
{
    if n > 0 {
        grows(list, if i < n { i } else { i - 1 }, n - 1);
    }
}

/// The table for the C caller: a record for each name and one at the end, and
/// behind them the names. Null without memory.
fn table(list: &[Named]) -> *mut NameIndex {
    broadcast use {vstd::layout::layout_of_primitives, vstd::raw_ptr::group_raw_ptr_axioms, vstd::set_lib::range_set_properties};
    let n = list.len();
    if n > u32::MAX as usize {
        return ptr::null_mut();
    }
    let mut bytes = 0;
    let mut i = 0;
    while i < n
        invariant i <= n == list.len(), n <= u32::MAX, bytes == total(list@, i as int), bytes <= 17 * i,
        decreases n - i,
    {
        proof { grows(list@, i + 1, i + 1); }
        bytes += at(list, i).text().len() + 1;
        i += 1;
    }
    proof { grows(list@, n as int, n as int); }
    let records = (n + 1) * 16;
    let size = records + bytes;
    let (p, Tracked(memory)) = heap::obtain::<NameIndex>(size);
    let from = p.addr();
    // No block ends at the last address.
    if from == 0 || from > usize::MAX - size {
        return ptr::null_mut();
    }
    vstd::layout::layout_for_type_is_valid::<NameIndex>();
    heap::byte();
    proof { heap::aligned(from as int, 8); }
    let tracked (memory, _right) = memory.tracked_unwrap();
    let tracked (left, right) = memory.split(Set::<int>::range(from as int, from + records));
    assert(right.dom() =~= Set::<int>::range(from + records, from + size));
    let behind = p.with_addr(from + records) as *mut u8;
    let tracked left = heap::elements::<NameIndex>(left, p, 0, n + 1);
    let tracked right = heap::elements::<u8>(right, behind, 0, bytes as int);
    let mut out = Room::of(p, n + 1, Tracked(left));
    let mut text = Room::of(behind, bytes, Tracked(right));
    let mut used = 0;
    let mut i = 0;
    while i < n
        invariant i <= n == list.len(), out.all().len() == n + 1, text.all().len() == bytes == total(list@, n as int),
            used == total(list@, i as int),
        decreases n - i,
    {
        proof {
            grows(list@, i as int, n as int);
            grows(list@, i + 1, n as int);
        }
        let entry = at(list, i);
        let name = entry.text();
        out.set(i, NameIndex { index: entry.index, name: text.spot(used) as *mut c_char });
        text.copy_at(used, name);
        text.set(used + name.len(), 0);
        used += name.len() + 1;
        i += 1;
    }
    out.set(n, NameIndex { index: 0, name: ptr::null_mut() });
    p
}

/// The start of a name of the C caller as the kernel takes it, with zeros behind.
pub fn cut(mut name: Text<'_, u8>) -> [u8; IFNAMSIZ] {
    let mut out = [0; IFNAMSIZ];
    let mut i = 0;
    while i < IFNAMSIZ
        invariant i <= IFNAMSIZ,
        decreases IFNAMSIZ - i,
    {
        let b = *name.peek();
        if b == 0 {
            break;
        }
        out[i] = b;
        name.skip();
        i += 1;
    }
    out
}

/// What the kernel answered, for the array of the C caller. As with `strncpy`
/// the bytes behind the terminator are cleared.
pub(crate) fn give(mut name: [u8; IFNAMSIZ], to: Room<'_, u8>)
    requires to.all().len() == IFNAMSIZ,
{
    let mut to = to;
    let mut ended = false;
    let mut i = 0;
    while i < IFNAMSIZ
        invariant i <= IFNAMSIZ,
        decreases IFNAMSIZ - i,
    {
        ended = ended || name[i] == 0;
        if ended {
            name[i] = 0;
        }
        i += 1;
    }
    to.copy(&name);
}

}
