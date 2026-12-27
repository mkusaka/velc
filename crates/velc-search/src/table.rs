//! The table of `hsearch`: its memory, and that a search meets the entry of a key.
use super::{checked_span, hash_step, heap, index, probe_step, slots, threshold};
use core::{
    ffi::{CStr, c_char, c_void},
    ptr::null_mut,
};
use heap::Block;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::Dealloc;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_read, ptr_mut_ref, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Own;

unsafe extern "C" {
    fn calloc(n: usize, width: usize) -> *mut c_void;
    fn __errno_location() -> *mut i32;
}

verus! {

pub type Key = *mut c_char;

/// ENTRY. A slot is free if it has no key.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entry {
    pub key: Key,
    pub data: *mut u8,
}

/// struct hsearch_data.
#[repr(C)]
pub struct Hdata {
    pub tab: *mut Table,
    pub unused: [u32; 2],
}

#[repr(C)]
pub struct Table {
    entries: *mut Entry,
    len: usize,
    used: usize,
}

global layout Entry is size == 16, align == 8;
global layout Table is size == 24, align == 8;
global layout usize is size == 8, align == 8;

/// The bytes of a key, which the program keeps as they are while the table has it.
pub uninterp spec fn text(p: Key) -> Seq<u8>;

pub open spec fn full(e: Entry) -> bool {
    e.key@.addr != 0
}

/// The hash of musl.
pub open spec fn hash_of(s: Seq<u8>) -> usize
    decreases s.len(),
{
    if s.len() == 0 { 0 } else {
        ((31 * hash_of(s.drop_last()) + s.last()) % (usize::MAX + 1)) as usize
    }
}

/// Where the search goes after `n` steps, before it is cut to the table.
pub open spec fn probe(h: usize, n: int) -> usize
    decreases n,
{
    if n <= 0 { h } else {
        let sum = probe(h, n - 1) + n;
        (if sum <= usize::MAX { sum } else { sum - usize::MAX - 1 }) as usize
    }
}

pub open spec fn spot(k: Seq<u8>, n: int, len: int) -> int {
    (probe(hash_of(k), n) & (len - 1) as usize) as int
}

/// The search for `k` passes `n` slots with other keys.
pub open spec fn passes(s: Seq<Entry>, k: Seq<u8>, n: int) -> bool {
    forall|t: int| 0 <= t < n ==> {
        let e = s[#[trigger] spot(k, t, s.len() as int)];
        full(e) && text(e.key) != k
    }
}

/// It gets to slot `i` after `n` steps.
pub open spec fn meets(s: Seq<Entry>, k: Seq<u8>, n: int, i: int) -> bool {
    0 <= n < s.len() && spot(k, n, s.len() as int) == i && passes(s, k, n)
}

/// A search gets to each entry.
pub open spec fn sound(s: Seq<Entry>) -> bool {
    forall|i: int| 0 <= i < s.len() && full(#[trigger] s[i]) ==> exists|n: int| meets(s, text(s[i].key), n, i)
}

pub open spec fn within(s: Seq<Entry>, to: int, e: Entry) -> bool {
    exists|i: int| 0 <= i < to && #[trigger] s[i] == e
}

/// There is an entry with this key.
pub open spec fn known(s: Seq<Entry>, k: Seq<u8>) -> bool {
    exists|i: int| 0 <= i < s.len() && full(#[trigger] s[i]) && text(s[i].key) == k
}

/// `b` has the first `to` entries of `a`, and no others.
pub open spec fn moved(a: Seq<Entry>, to: int, b: Seq<Entry>) -> bool {
    &&& forall|i: int| 0 <= i < to && full(#[trigger] a[i]) ==> within(b, b.len() as int, a[i])
    &&& forall|j: int| 0 <= j < b.len() && full(#[trigger] b[j]) ==> within(a, to, b[j])
}

/// `b` has the entries of `a` and this one.
pub open spec fn joined(a: Seq<Entry>, e: Entry, b: Seq<Entry>) -> bool {
    &&& within(b, b.len() as int, e)
    &&& forall|i: int| 0 <= i < a.len() && full(#[trigger] a[i]) ==> within(b, b.len() as int, a[i])
    &&& forall|j: int| 0 <= j < b.len() && full(#[trigger] b[j]) ==> b[j] == e || within(a, a.len() as int, b[j])
}

/// No key is in two slots.
proof fn single(s: Seq<Entry>, i: int, j: int)
    requires
        sound(s), 0 <= i < s.len(), 0 <= j < s.len(), full(s[i]), full(s[j]), text(s[i].key) == text(s[j].key),
    ensures i == j,
{
    let k = text(s[i].key);
    let n = choose|n: int| meets(s, k, n, i);
    let m = choose|n: int| meets(s, k, n, j);
    if n < m {
        assert(full(s[spot(k, n, s.len() as int)]) && text(s[spot(k, n, s.len() as int)].key) != k);
    } else if m < n {
        assert(full(s[spot(k, m, s.len() as int)]) && text(s[spot(k, m, s.len() as int)].key) != k);
    }
}

/// A key is not there if the search for it ends at a free slot, or not at all.
proof fn absent(s: Seq<Entry>, k: Seq<u8>, n: int)
    requires
        sound(s), 0 <= n <= s.len(), passes(s, k, n),
        n < s.len() ==> !full(s[spot(k, n, s.len() as int)]),
    ensures !known(s, k),
{
    if known(s, k) {
        let i = choose|i: int| 0 <= i < s.len() && full(#[trigger] s[i]) && text(s[i].key) == k;
        let m = choose|m: int| meets(s, k, m, i);
        if m < n {
            assert(text(s[spot(k, m, s.len() as int)].key) != k);
        } else if n < m {
            assert(full(s[spot(k, n, s.len() as int)]));
        }
    }
}

/// A search still gets to each entry after a free slot at its end got this one.
proof fn put(s: Seq<Entry>, e: Entry, n: int, i: int)
    requires
        sound(s), full(e), 0 <= i < s.len() <= usize::MAX, !full(s[i]), meets(s, text(e.key), n, i),
    ensures sound(s.update(i, e)),
{
    let now = s.update(i, e);
    assert forall|j: int| 0 <= j < now.len() && full(#[trigger] now[j]) implies
        exists|m: int| meets(now, text(now[j].key), m, j) by {
        let k = text(now[j].key);
        let m = if j == i { n } else {
            assert(now[j] == s[j]);
            choose|m: int| meets(s, k, m, j)
        };
        assert forall|t: int| 0 <= t < m implies full(now[#[trigger] spot(k, t, now.len() as int)])
            && text(now[spot(k, t, now.len() as int)].key) != k by {
            let at = spot(k, t, s.len() as int);
            assert(full(s[at]) && text(s[at].key) != k);
            assert(at != i);
            inside(k, t, s.len() as int);
        }
        assert(meets(now, k, m, j));
    }
}

/// A place of the search is one of the table.
proof fn inside(k: Seq<u8>, t: int, len: int)
    requires 0 < len <= usize::MAX,
    ensures 0 <= spot(k, t, len) < len,
{
    let (h, mask) = (probe(hash_of(k), t), (len - 1) as usize);
    assert(h & mask <= mask) by (bit_vector);
}

/// The key is a string that the program keeps as it is while a table has it.
pub uninterp spec fn lasting(p: Key) -> bool;

/// These are all slots of a table.
pub open spec fn whole(data: *mut Entry, len: usize, block: Block<Entry>) -> bool {
    &&& 8 <= len && data@.addr != 0 && block.owns(data, len as int) && block.filled(len as int)
    &&& forall|i: int| 0 <= i < len && full((#[trigger] block.items[i]).value()) ==> lasting(block.items[i].value().key)
}

/// The address of a slot does not wrap.
proof fn there(data: *mut Entry, len: usize, block: Block<Entry>, i: int)
    requires whole(data, len, block), 0 <= i < len,
    ensures
        data@.addr + i * heap::width::<Entry>() <= usize::MAX, i * heap::width::<Entry>() <= usize::MAX,
        block.items.dom().contains(i), len < usize::MAX,
{
    broadcast use vstd::set_lib::range_set_properties;
    assert(heap::width::<Entry>() == 16);
    assert(len * heap::width::<Entry>() == len * 16 && i * heap::width::<Entry>() == i * 16);
}

pub open spec fn entries(block: Block<Entry>, len: usize) -> Seq<Entry> {
    Seq::new(len as nat, |i: int| block.items[i].value())
}

pub open spec fn limit(len: int) -> int {
    len - 1 - (len - 1) / 4
}

/// The memory of a table and the right to free it.
#[cfg(verus_keep_ghost)]
pub tracked struct Own {
    pub tracked table: PointsTo<Table>,
    pub tracked right: Dealloc,
    pub tracked slots: Block<Entry>,
}

#[cfg(verus_keep_ghost)]
impl Own {
    pub closed spec fn entries(self) -> Seq<Entry> {
        entries(self.slots, self.table.value().len)
    }

    /// This is the table at `t`.
    pub closed spec fn valid(self, t: *mut Table) -> bool {
        let v = self.table.value();
        &&& t@.addr != 0 && self.table.ptr() == t && self.table.is_init() && heap::frees(self.right, t, 24)
        &&& whole(v.entries, v.len, self.slots) && v.used <= limit(v.len as int)
        &&& sound(self.entries())
    }

    pub closed spec fn slot(self, i: int) -> *mut Entry {
        heap::place(self.table.value().entries, i)
    }
}

#[verifier::external_body]
#[inline(always)]
pub(crate) fn set_err(e: i32) {
    // SAFETY: errno of this thread.
    unsafe { __errno_location().write(e) }
}

/// The bytes of a key.
///
/// # Safety
/// `'a` ends before the program may change or free the key.
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn key<'a>(p: Key) -> (r: &'a [u8])
    requires p@.addr != 0, lasting(p),
    ensures r@ == text(p),
{
    // SAFETY: this is a string that nobody changes.
    unsafe { CStr::from_ptr(p).to_bytes() }
}

/// C `calloc` for `n` free slots. A word of zeros is a null pointer.
#[verifier::external_body]
#[inline(always)]
fn zeroed(n: usize) -> (r: (*mut Entry, Tracked<Option<Block<Entry>>>))
    requires 0 < n, n * 16 <= isize::MAX,
    ensures r.0@.addr != 0 ==> r.1@ is Some && {
        let block = r.1@->0;
        &&& block.owns(r.0, n as int) && block.filled(n as int)
        &&& forall|i: int| 0 <= i < n ==> !full((#[trigger] block.items[i]).value())
    },
{
    // SAFETY: `calloc` accepts every size.
    (unsafe { calloc(n, 16) }.cast(), Tracked::assume_new())
}

/// Frees all slots.
#[inline(always)]
fn discard(data: *mut Entry, Ghost(len): Ghost<usize>, Tracked(block): Tracked<Block<Entry>>)
    requires whole(data, len, block),
{
    let tracked Block { items, right } = block;
    let tracked bytes = heap::bytes(items, data, len as int);
    // SAFETY: these are all bytes of the block, and the right to free it.
    unsafe { heap::release(data, Ghost(len * 16), Tracked(bytes), Tracked(right.tracked_unwrap())) }
}

fn same(a: &[u8], b: &[u8]) -> (r: bool)
    ensures r == (a@ == b@),
{
    let r = *a == *b;
    assert(r ==> a@ =~= b@);
    r
}

fn hash(s: &[u8]) -> (h: usize)
    ensures h == hash_of(s@),
{
    let mut h = 0;
    let mut i = 0;
    while i < s.len()
        invariant i <= s.len(), h == hash_of(s@.subrange(0, i as int)),
        decreases s.len() - i,
    {
        h = hash_step(h, s[i]);
        i += 1;
        assert(s@.subrange(0, i as int).drop_last() =~= s@.subrange(0, i - 1));
    }
    assert(s@.subrange(0, i as int) =~= s@);
    h
}

/// The slots for so many entries.
fn capacity(request: usize) -> (r: Option<usize>)
    ensures r matches Some(n) ==> 8 <= n && request <= n && n * 16 <= isize::MAX,
{
    let n = slots(request as u64) as usize;
    checked_span(n, 16)?;
    Some(n)
}

/// Finds the slot of a key, or the free one for it. Null means that the search passed other
/// keys only.
fn locate(data: *mut Entry, len: usize, k: &[u8], hashed: usize, Tracked(block): Tracked<&Block<Entry>>)
    -> (r: (*mut Entry, Ghost<(int, int)>))
    requires whole(data, len, *block), hashed == hash_of(k@),
    ensures
        r.0@.addr == 0 ==> passes(entries(*block, len), k@, len as int),
        r.0@.addr != 0 ==> {
            let s = entries(*block, len);
            let (n, i) = r.1@;
            &&& 0 <= i < len && r.0 == heap::place(data, i) && meets(s, k@, n, i)
            &&& full(s[i]) ==> text(s[i].key) == k@
        },
{
    let ghost s = entries(*block, len);
    let mut h = hashed;
    let mut step = 1;
    while step <= len
        invariant
            whole(data, len, *block), s == entries(*block, len), 1 <= step <= len + 1,
            h == probe(hash_of(k@), step - 1), passes(s, k@, step - 1),
        decreases len + 1 - step,
    {
        let i = index(h, len - 1);
        assert(i == spot(k@, step - 1, len as int));
        proof { there(data, len, *block, i as int); }
        let at = heap::at(data, i);
        let tracked cell = block.items.tracked_borrow(i as int);
        assert(s[i as int] == cell.value());
        let p = ptr_ref(at, Tracked(cell)).key;
        // SAFETY: the program keeps the keys that it entered.
        if p.addr() == 0 || same(unsafe { key(p) }, k) {
            return (at, Ghost((step - 1, i as int)));
        }
        h = probe_step(h, step);
        step += 1;
    }
    (null_mut(), Ghost((0, 0)))
}

/// Writes an entry in a free slot.
#[inline(always)]
fn enter(Ghost(data): Ghost<*mut Entry>, Ghost(len): Ghost<usize>, at: *mut Entry, e: Entry, Ghost(n): Ghost<int>, Ghost(i): Ghost<int>,
    Tracked(block): Tracked<&mut Block<Entry>>)
    requires
        whole(data, len, *old(block)), sound(entries(*old(block), len)), full(e), lasting(e.key), 0 <= i < len,
        at == heap::place(data, i), !full(entries(*old(block), len)[i]),
        meets(entries(*old(block), len), text(e.key), n, i),
    ensures
        whole(data, len, *final(block)), sound(entries(*final(block), len)),
        entries(*final(block), len) == entries(*old(block), len).update(i, e),
{
    broadcast use vstd::set_lib::range_set_properties;
    let ghost before = *block;
    let ghost s = entries(before, len);
    let tracked cell = block.items.tracked_borrow_mut(i);
    ptr_mut_write(at, Tracked(cell), e);
    proof {
        assert(block.items.dom() =~= before.items.dom());
        assert forall|j: int| 0 <= j < len && j != i implies #[trigger] block.items[j] == before.items[j] by {}
        assert(entries(*block, len) =~= s.update(i, e));
        put(s, e, n, i);
    }
}

/// Puts all entries into other slots, which are free at first. It fails if there is no
/// place for one.
fn refill(from: *mut Entry, len: usize, to: *mut Entry, new: usize, Tracked(have): Tracked<&Block<Entry>>,
    Tracked(block): Tracked<&mut Block<Entry>>) -> (r: bool)
    requires
        whole(from, len, *have), sound(entries(*have, len)), whole(to, new, *old(block)),
        forall|i: int| 0 <= i < new ==> !full((#[trigger] old(block).items[i]).value()),
    ensures
        whole(to, new, *final(block)),
        r ==> sound(entries(*final(block), new)) && moved(entries(*have, len), len as int, entries(*final(block), new)),
{
    let ghost a = entries(*have, len);
    let mut idx = 0;
    assert forall|i: int| 0 <= i < new implies !full(#[trigger] entries(*block, new)[i]) by {
        assert(!full(block.items[i].value()));
    }
    while idx < len
        invariant
            whole(from, len, *have), a == entries(*have, len), sound(a), whole(to, new, *block), idx <= len,
            sound(entries(*block, new)), moved(a, idx as int, entries(*block, new)),
        decreases len - idx,
    {
        proof { there(from, len, *have, idx as int); }
        let tracked cell = have.items.tracked_borrow(idx as int);
        assert(a[idx as int] == cell.value());
        let e = *ptr_ref(heap::at(from, idx), Tracked(cell));
        let ghost b = entries(*block, new);
        if e.key.addr() != 0 {
            // SAFETY: the program keeps the keys that it entered.
            let k = unsafe { key(e.key) };
            let (at, Ghost(place)) = locate(to, new, k, hash(k), Tracked(&*block));
            let ghost (n, i) = place;
            if at.addr() == 0 {
                return false;
            }
            proof {
                if full(b[i]) {
                    let j = choose|j: int| 0 <= j < idx && #[trigger] a[j] == b[i];
                    single(a, j, idx as int);
                }
            }
            enter(Ghost(to), Ghost(new), at, e, Ghost(n), Ghost(i), Tracked(&mut *block));
            assert(entries(*block, new) == b.update(i, e));
            proof { shifted(a, idx as int, b, i, e); }
        }
        idx += 1;
        proof {
            let c = entries(*block, new);
            assert forall|j: int| 0 <= j < c.len() && full(#[trigger] c[j]) implies within(a, idx as int, c[j]) by {
                if within(a, idx - 1, c[j]) {
                    let i = choose|i: int| 0 <= i < idx - 1 && #[trigger] a[i] == c[j];
                    assert(a[i] == c[j]);
                }
            }
        }
    }
    true
}

/// One more entry was moved.
proof fn shifted(a: Seq<Entry>, idx: int, b: Seq<Entry>, i: int, e: Entry)
    requires 0 <= idx < a.len(), moved(a, idx, b), 0 <= i < b.len(), !full(b[i]), a[idx] == e,
    ensures moved(a, idx + 1, b.update(i, e)),
{
    let c = b.update(i, e);
    assert forall|j: int| 0 <= j < idx + 1 && full(#[trigger] a[j]) implies within(c, c.len() as int, a[j]) by {
        if j == idx { assert(c[i] == a[j]); } else {
            let m = choose|m: int| 0 <= m < b.len() && #[trigger] b[m] == a[j];
            assert(c[m] == a[j]);
        }
    }
    assert forall|j: int| 0 <= j < c.len() && full(#[trigger] c[j]) implies within(a, idx + 1, c[j]) by {
        if j == i { assert(a[idx] == c[j]); } else {
            assert(c[j] == b[j]);
            let m = choose|m: int| 0 <= m < idx && #[trigger] a[m] == b[j];
            assert(a[m] == c[j]);
        }
    }
}

/// An entry with a new key went into slot `i` of `b`, which has the entries of `a`.
proof fn added(a: Seq<Entry>, b: Seq<Entry>, i: int, e: Entry)
    requires moved(a, a.len() as int, b), 0 <= i < b.len(), !full(b[i]),
    ensures joined(a, e, b.update(i, e)),
{
    let c = b.update(i, e);
    assert(c[i] == e);
    assert forall|j: int| 0 <= j < a.len() && full(#[trigger] a[j]) implies within(c, c.len() as int, a[j]) by {
        let m = choose|m: int| 0 <= m < b.len() && #[trigger] b[m] == a[j];
        assert(c[m] == a[j]);
    }
    assert forall|j: int| 0 <= j < c.len() && full(#[trigger] c[j]) implies c[j] == e || within(a, a.len() as int, c[j]) by {
        if j != i { assert(c[j] == b[j]); }
    }
}

/// A new table without entries, or null.
fn create(request: usize) -> (r: (*mut Table, Tracked<Option<Own>>))
    ensures r.0@.addr != 0 ==> r.1@ is Some && (r.1@->0).valid(r.0)
        && forall|i: int| 0 <= i < (r.1@->0).entries().len() ==> !full(#[trigger] (r.1@->0).entries()[i]),
{
    let Some(len) = capacity(request) else {
        set_err(12);
        return (null_mut(), Tracked(None));
    };
    let (t, Tracked(memory)) = heap::fresh::<Table>();
    if t.addr() == 0 {
        return (t, Tracked(None));
    }
    let tracked (mut table, right) = memory.tracked_unwrap();
    let (data, Tracked(block)) = zeroed(len);
    if data.addr() == 0 {
        proof { table.leak_contents(); }
        let tracked bytes = table.into_raw();
        // SAFETY: all bytes of the block, and the right to free it.
        unsafe { heap::release(t, Ghost(24), Tracked(bytes), Tracked(right)) };
        return (null_mut(), Tracked(None));
    }
    ptr_mut_write(t, Tracked(&mut table), Table { entries: data, len, used: 0 });
    let tracked own = Own { table, right, slots: block.tracked_unwrap() };
    assert forall|i: int| 0 <= i < len implies !full(#[trigger] own.entries()[i]) by {
        assert(!full(own.slots.items[i].value()));
    }
    (t, Tracked(Some(own)))
}

/// Frees a table.
fn destroy(t: *mut Table, Tracked(own): Tracked<Own>)
    requires own.valid(t),
{
    let tracked Own { mut table, right, slots } = own;
    let v = ptr_mut_read(t, Tracked(&mut table));
    discard(v.entries, Ghost(v.len), Tracked(slots));
    let tracked bytes = table.into_raw();
    // SAFETY: all bytes of the block, and the right to free it.
    unsafe { heap::release(t, Ghost(24), Tracked(bytes), Tracked(right)) };
}

/// Finds the entry of a key, or enters a new one if the program asks for that. Null means
/// that the key is not there and the table is as before.
fn find(item: Entry, new: bool, t: *mut Table, Tracked(own): Tracked<&mut Own>) -> (r: (*mut Entry, Ghost<int>))
    requires old(own).valid(t), full(item), lasting(item.key),
    ensures
        final(own).valid(t),
        r.0@.addr == 0 ==> final(own).entries() == old(own).entries() && !known(old(own).entries(), text(item.key)),
        r.0@.addr != 0 ==> {
            let (a, b, i) = (old(own).entries(), final(own).entries(), r.1@);
            &&& 0 <= i < b.len() && r.0 == final(own).slot(i)
            &&& if known(a, text(item.key)) { b == a && full(b[i]) && text(b[i].key) == text(item.key) }
                else { new && b[i] == item && joined(a, item, b) }
        },
{
    let ghost a = own.entries();
    // SAFETY: the item that the program lends, whose key lives as long as the table has it.
    let k = unsafe { key(item.key) };
    let hashed = hash(k);
    let v = ptr_ref(t, Tracked(&own.table));
    let (data, len, used) = (v.entries, v.len, v.used);
    let (at, Ghost(place)) = locate(data, len, k, hashed, Tracked(&own.slots));
    let ghost (n, i) = place;
    if at.addr() == 0 {
        proof { absent(a, k@, len as int); }
        set_err(12);
        return (at, Ghost(0));
    }
    broadcast use vstd::set_lib::range_set_properties;
    let taken = ptr_ref(at, Tracked(own.slots.items.tracked_borrow(i))).key.addr() != 0;
    assert(a[i] == own.slots.items[i].value());
    if taken {
        return (at, Ghost(i));
    }
    proof { absent(a, k@, n); }
    if !new {
        return (null_mut(), Ghost(0));
    }
    let used = used + 1;
    if used <= threshold(len - 1) {
        enter(Ghost(data), Ghost(len), at, item, Ghost(n), Ghost(i), Tracked(&mut own.slots));
        ptr_mut_ref(t, Tracked(&mut own.table)).used = used;
        proof {
            assert forall|j: int| 0 <= j < a.len() && full(#[trigger] a[j]) implies within(a, a.len() as int, a[j]) by {}
            added(a, a, i, item);
        }
        return (at, Ghost(i));
    }
    grow(item, k, hashed, used, t, Tracked(own))
}

/// Enters the item in a bigger table.
#[cold]
fn grow(item: Entry, k: &[u8], hashed: usize, used: usize, t: *mut Table, Tracked(own): Tracked<&mut Own>)
    -> (r: (*mut Entry, Ghost<int>))
    requires
        old(own).valid(t), full(item), lasting(item.key), k@ == text(item.key), hashed == hash_of(k@), !known(old(own).entries(), k@),
        2 * used <= usize::MAX,
    ensures
        final(own).valid(t),
        r.0@.addr == 0 ==> final(own).entries() == old(own).entries(),
        r.0@.addr != 0 ==> {
            let (b, i) = (final(own).entries(), r.1@);
            &&& 0 <= i < b.len() && r.0 == final(own).slot(i) && b[i] == item
            &&& joined(old(own).entries(), item, b)
        },
{
    let ghost a = own.entries();
    let Some(new) = capacity(2 * used) else {
        set_err(12);
        return (null_mut(), Ghost(0));
    };
    let (to, Tracked(block)) = zeroed(new);
    if to.addr() == 0 {
        return (to, Ghost(0));
    }
    let tracked mut block = block.tracked_unwrap();
    let v = ptr_ref(t, Tracked(&own.table));
    let (data, len) = (v.entries, v.len);
    let filled = refill(data, len, to, new, Tracked(&own.slots), Tracked(&mut block));
    let (at, Ghost(place)) = if filled {
        locate(to, new, k, hashed, Tracked(&block))
    } else {
        (null_mut(), Ghost((0, 0)))
    };
    if at.addr() == 0 {
        discard(to, Ghost(new), Tracked(block));
        set_err(12);
        return (null_mut(), Ghost(0));
    }
    let ghost (n, i) = place;
    let ghost b = entries(block, new);
    proof {
        if full(b[i]) {
            let j = choose|j: int| 0 <= j < a.len() && #[trigger] a[j] == b[i];
            assert(full(a[j]) && text(a[j].key) == k@);
        }
    }
    enter(Ghost(to), Ghost(new), at, item, Ghost(n), Ghost(i), Tracked(&mut block));
    ptr_mut_write(t, Tracked(&mut own.table), Table { entries: to, len: new, used });
    proof {
        vstd::modes::tracked_swap(&mut own.slots, &mut block);
        added(a, b, i, item);
    }
    discard(data, Ghost(len), Tracked(block));
    (at, Ghost(i))
}

/// A `struct hsearch_data` can be here.
pub open spec fn seated(h: *mut Hdata) -> bool {
    h@.addr != 0 && h@.addr % 8 == 0 && h@.addr + 16 <= usize::MAX
}

/// The field for a table, whatever it has now.
///
/// # Safety
/// `h` may be written, and nobody else uses it meanwhile.
#[verifier::external_body]
#[inline(always)]
unsafe fn field(h: *mut Hdata) -> (r: (*mut *mut Table, Tracked<PointsTo<*mut Table>>))
    requires seated(h),
    ensures r.0 == h as *mut *mut Table, r.1@.ptr() == r.0,
{
    // SAFETY: only the address of a field of a live object is made.
    (unsafe { &raw mut (*h).tab }, Tracked::assume_new())
}

/// The field with what the last call left there, and its table.
///
/// # Safety
/// As for `field`. The field is null, or has what the last `make`, `search` or `free` for
/// it left. The program did not use a copy of it, changed no key, and keeps the keys.
#[verifier::external_body]
#[inline(always)]
unsafe fn kept(h: *mut Hdata) -> (r: (*mut *mut Table, Tracked<PointsTo<*mut Table>>, Tracked<Option<Own>>))
    requires seated(h),
    ensures
        r.0 == h as *mut *mut Table, r.1@.ptr() == r.0, r.1@.is_init(),
        r.1@.value()@.addr != 0 ==> r.2@ is Some && (r.2@->0).valid(r.1@.value()),
{
    // SAFETY: only the address of a field of a live object is made.
    (unsafe { &raw mut (*h).tab }, Tracked::assume_new(), Tracked::assume_new())
}

/// hcreate_r. An old table is lost, as in musl.
///
/// # Safety
/// As for `field`.
pub unsafe fn make(request: usize, h: *mut Hdata) -> i32
    requires seated(h),
{
    let (at, Tracked(mut cell)) = unsafe { field(h) };
    let (t, Tracked(own)) = create(request);
    ptr_mut_write(at, Tracked(&mut cell), t);
    // What `kept` takes for granted.
    assert(t@.addr != 0 ==> own is Some && (own->0).valid(cell.value()));
    if t.addr() == 0 { 0 } else { 1 }
}

/// hdestroy_r.
///
/// # Safety
/// As for `kept`, and the program does not use the entries any more.
pub unsafe fn free(h: *mut Hdata)
    requires seated(h),
{
    let (at, Tracked(mut cell), Tracked(own)) = unsafe { kept(h) };
    let t = *ptr_ref(at, Tracked(&cell));
    if t.addr() != 0 {
        destroy(t, Tracked(own.tracked_unwrap()));
        ptr_mut_write(at, Tracked(&mut cell), null_mut());
    }
}

/// hsearch_r.
///
/// # Safety
/// As for `kept`.
pub unsafe fn search(item: Entry, new: bool, h: *mut Hdata) -> *mut Entry
    requires seated(h), full(item), lasting(item.key),
{
    let (at, Tracked(cell), Tracked(own)) = unsafe { kept(h) };
    let t = *ptr_ref(at, Tracked(&cell));
    if t.addr() == 0 {
        set_err(22);
        return null_mut();
    }
    let tracked mut own = own.tracked_unwrap();
    let r = find(item, new, t, Tracked(&mut own)).0;
    // What `kept` takes for granted.
    assert(own.valid(cell.value()));
    r
}

}
