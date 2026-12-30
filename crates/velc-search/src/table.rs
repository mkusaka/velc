//! The table of `hsearch`: its memory, and that a search meets the entry of a key.
use super::{checked_span, errno::set_errno, hash_step, heap, index, probe_step, slots, threshold};
use core::{
    ffi::{c_char, c_void},
    ptr::null_mut,
};
use heap::Block;
use velc_base::caller::Text;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::Dealloc;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_read, ptr_mut_ref, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Own;
#[cfg(not(verus_keep_ghost))]
struct Slots;
#[cfg(not(verus_keep_ghost))]
struct Keys;

unsafe extern "C" {
    fn calloc(n: usize, width: usize) -> *mut c_void;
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

/// The program lends a key: these bytes are at this place, and nobody changes them or frees
/// the place while this is there. So a pointer alone says nothing about the bytes: the
/// program may use the place for another key after the call, if the table did not enter it.
#[allow(dead_code)] // Only the proof has one.
#[verifier::external_body]
pub tracked struct Lent { no_copy: NoCopy }

impl Lent {
    pub uninterp spec fn at(self) -> Key;
    pub uninterp spec fn text(self) -> Seq<u8>;
}

/// What a slot has, with the bytes of the key.
#[allow(dead_code)] // Only the proof has one.
pub ghost struct Item { pub e: Entry, pub text: Seq<u8> }

pub open spec fn named(e: Entry) -> bool {
    e.key@.addr != 0
}

pub open spec fn full(x: Item) -> bool { named(x.e) }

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
pub open spec fn passes(s: Seq<Item>, k: Seq<u8>, n: int) -> bool {
    forall|t: int| 0 <= t < n ==> {
        let e = s[#[trigger] spot(k, t, s.len() as int)];
        full(e) && e.text != k
    }
}

/// It gets to slot `i` after `n` steps.
pub open spec fn meets(s: Seq<Item>, k: Seq<u8>, n: int, i: int) -> bool {
    0 <= n < s.len() && spot(k, n, s.len() as int) == i && passes(s, k, n)
}

/// A search gets to each entry.
pub open spec fn sound(s: Seq<Item>) -> bool {
    forall|i: int| 0 <= i < s.len() && full(#[trigger] s[i]) ==> exists|n: int| meets(s, s[i].text, n, i)
}

pub open spec fn within(s: Seq<Item>, to: int, e: Item) -> bool {
    exists|i: int| 0 <= i < to && #[trigger] s[i] == e
}

/// There is an entry with this key.
pub open spec fn known(s: Seq<Item>, k: Seq<u8>) -> bool {
    exists|i: int| 0 <= i < s.len() && full(#[trigger] s[i]) && s[i].text == k
}

/// `b` has the first `to` entries of `a`, and no others.
pub open spec fn moved(a: Seq<Item>, to: int, b: Seq<Item>) -> bool {
    &&& forall|i: int| 0 <= i < to && full(#[trigger] a[i]) ==> within(b, b.len() as int, a[i])
    &&& forall|j: int| 0 <= j < b.len() && full(#[trigger] b[j]) ==> within(a, to, b[j])
}

/// `b` has the entries of `a` and this one.
pub open spec fn joined(a: Seq<Item>, e: Item, b: Seq<Item>) -> bool {
    &&& within(b, b.len() as int, e)
    &&& forall|i: int| 0 <= i < a.len() && full(#[trigger] a[i]) ==> within(b, b.len() as int, a[i])
    &&& forall|j: int| 0 <= j < b.len() && full(#[trigger] b[j]) ==> b[j] == e || within(a, a.len() as int, b[j])
}

/// No key is in two slots.
proof fn single(s: Seq<Item>, i: int, j: int)
    requires
        sound(s), 0 <= i < s.len(), 0 <= j < s.len(), full(s[i]), full(s[j]), s[i].text == s[j].text,
    ensures i == j,
{
    let k = s[i].text;
    let n = choose|n: int| meets(s, k, n, i);
    let m = choose|n: int| meets(s, k, n, j);
    if n < m {
        assert(full(s[spot(k, n, s.len() as int)]) && s[spot(k, n, s.len() as int)].text != k);
    } else if m < n {
        assert(full(s[spot(k, m, s.len() as int)]) && s[spot(k, m, s.len() as int)].text != k);
    }
}

/// A key is not there if the search for it ends at a free slot, or not at all.
proof fn absent(s: Seq<Item>, k: Seq<u8>, n: int)
    requires
        sound(s), 0 <= n <= s.len(), passes(s, k, n),
        n < s.len() ==> !full(s[spot(k, n, s.len() as int)]),
    ensures !known(s, k),
{
    if known(s, k) {
        let i = choose|i: int| 0 <= i < s.len() && full(#[trigger] s[i]) && s[i].text == k;
        let m = choose|m: int| meets(s, k, m, i);
        if m < n {
            assert(s[spot(k, m, s.len() as int)].text != k);
        } else if n < m {
            assert(full(s[spot(k, n, s.len() as int)]));
        }
    }
}

/// A search still gets to each entry after a free slot at its end got this one.
proof fn put(s: Seq<Item>, e: Item, n: int, i: int)
    requires
        sound(s), full(e), 0 <= i < s.len() <= usize::MAX, !full(s[i]), meets(s, e.text, n, i),
    ensures sound(s.update(i, e)),
{
    let now = s.update(i, e);
    assert forall|j: int| 0 <= j < now.len() && full(#[trigger] now[j]) implies
        exists|m: int| meets(now, now[j].text, m, j) by {
        let k = now[j].text;
        let m = if j == i { n } else {
            assert(now[j] == s[j]);
            choose|m: int| meets(s, k, m, j)
        };
        assert forall|t: int| 0 <= t < m implies full(now[#[trigger] spot(k, t, now.len() as int)])
            && now[spot(k, t, now.len() as int)].text != k by {
            let at = spot(k, t, s.len() as int);
            assert(full(s[at]) && s[at].text != k);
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

/// The slots of a table, and the bytes of the key in each.
#[cfg(verus_keep_ghost)]
tracked struct Slots {
    tracked block: Block<Entry>,
    ghost texts: Seq<Seq<u8>>,
}

/// The keys that a table entered.
#[cfg(verus_keep_ghost)]
tracked struct Keys {
    tracked lent: Map<(Key, Seq<u8>), Lent>,
}

#[cfg(verus_keep_ghost)]
impl Keys {
    /// It has the key of each entry, with these bytes.
    spec fn cover(self, s: Seq<Item>) -> bool {
        forall|i: int| 0 <= i < s.len() && full(#[trigger] s[i]) ==> self.has(s[i])
    }

    spec fn has(self, x: Item) -> bool {
        let k = (x.e.key, x.text);
        self.lent.dom().contains(k) && self.lent[k].at() == x.e.key && self.lent[k].text() == x.text
    }

    proof fn one<'a>(tracked &'a self, x: Item) -> (tracked r: &'a Lent)
        requires self.has(x),
        ensures r.at() == x.e.key, r.text() == x.text,
    {
        self.lent.tracked_borrow((x.e.key, x.text))
    }

    proof fn enter(tracked &mut self, tracked l: Lent, x: Item)
        requires l.at() == x.e.key, l.text() == x.text,
        ensures final(self).has(x), forall|y: Item| old(self).has(y) ==> #[trigger] final(self).has(y),
    {
        self.lent.tracked_insert((x.e.key, x.text), l);
    }
}

/// These are all slots of a table.
spec fn whole(data: *mut Entry, len: usize, slots: Slots) -> bool {
    8 <= len && data@.addr != 0 && slots.block.owns(data, len as int) && slots.block.filled(len as int) && slots.texts.len() == len
}

/// The address of a slot does not wrap.
proof fn there(data: *mut Entry, len: usize, slots: Slots, i: int)
    requires whole(data, len, slots), 0 <= i < len,
    ensures
        data@.addr + i * heap::width::<Entry>() <= usize::MAX, i * heap::width::<Entry>() <= usize::MAX,
        slots.block.items.dom().contains(i), len < usize::MAX,
{
    broadcast use vstd::set_lib::range_set_properties;
    assert(heap::width::<Entry>() == 16);
    assert(len * heap::width::<Entry>() == len * 16 && i * heap::width::<Entry>() == i * 16);
}

spec fn entries(slots: Slots, len: usize) -> Seq<Item> {
    Seq::new(len as nat, |i: int| Item { e: slots.block.items[i].value(), text: slots.texts[i] })
}

pub open spec fn limit(len: int) -> int {
    len - 1 - (len - 1) / 4
}

/// The memory of a table and the right to free it, and the keys that it entered.
#[cfg(verus_keep_ghost)]
pub tracked struct Own {
    tracked table: PointsTo<Table>,
    tracked right: Dealloc,
    tracked slots: Slots,
    tracked keys: Keys,
}

#[cfg(verus_keep_ghost)]
impl Own {
    pub closed spec fn entries(self) -> Seq<Item> {
        entries(self.slots, self.table.value().len)
    }

    /// This is the table at `t`.
    pub closed spec fn valid(self, t: *mut Table) -> bool { self.shaped(t) && self.keys.cover(self.entries()) }

    /// It is, but nothing is said about the keys.
    closed spec fn shaped(self, t: *mut Table) -> bool {
        let v = self.table.value();
        &&& t@.addr != 0 && self.table.ptr() == t && self.table.is_init() && heap::frees(self.right, t, 24)
        &&& whole(v.entries, v.len, self.slots) && v.used <= limit(v.len as int)
        &&& sound(self.entries())
    }

    pub closed spec fn slot(self, i: int) -> *mut Entry {
        heap::place(self.table.value().entries, i)
    }
}

/// What the program promises for a key.
///
/// # Safety
/// A string is at `p`. Nobody changes it, or frees its place, before this call from C returns,
/// and if the table enters it, before the table goes.
#[verifier::external_body]
#[inline(always)]
unsafe fn lend(p: Key) -> (r: Tracked<Lent>)
    requires p@.addr != 0,
    ensures r@.at() == p,
{
    let _ = p;
    Tracked::assume_new()
}

/// The bytes of a key.
#[verifier::external_body]
#[inline(always)]
fn key<'a>(p: Key, Tracked(_lent): Tracked<&'a Lent>) -> (r: Text<'a, u8>)
    requires _lent.at() == p,
    ensures r.rest() == _lent.text(), r.rest().len() < usize::MAX,
{
    // SAFETY: as with musl's hash and strcmp, the caller lends the key through its zero.
    unsafe { Text::bytes(p.cast()) }
}

/// C `calloc` for `n` free slots. A word of zeros is a null pointer.
#[verifier::external_body]
#[inline(always)]
fn zeroed(n: usize) -> (r: (*mut Entry, Tracked<Option<Block<Entry>>>))
    requires 0 < n, n * 16 <= isize::MAX,
    ensures r.0@.addr != 0 ==> r.1@ is Some && {
        let block = r.1@->0;
        &&& block.owns(r.0, n as int) && block.filled(n as int)
        &&& forall|i: int| 0 <= i < n ==> !named((#[trigger] block.items[i]).value())
    },
{
    // SAFETY: `calloc` accepts every size.
    (unsafe { calloc(n, 16) }.cast(), Tracked::assume_new())
}

/// Frees all slots.
#[inline(always)]
fn discard(data: *mut Entry, Ghost(len): Ghost<usize>, Tracked(slots): Tracked<Slots>)
    requires whole(data, len, slots),
{
    let tracked Block { items, right } = slots.block;
    let tracked bytes = heap::bytes(items, data, len as int);
    // SAFETY: these are all bytes of the block, and the right to free it.
    unsafe { heap::release(data, Ghost(len * 16), Tracked(bytes), Tracked(right.tracked_unwrap())) }
}

#[inline(always)]
fn same(a: &Text<u8>, b: &Text<u8>) -> (r: bool)
    requires a.rest().len() < usize::MAX,
    ensures r == (a.rest() == b.rest()),
{
    let mut i = 0;
    loop
        invariant i <= a.rest().len(), i <= b.rest().len(), a.rest().len() < usize::MAX,
            a.rest().take(i as int) == b.rest().take(i as int),
        decreases a.rest().len() - i,
    {
        let x = a.char_at(i);
        let y = b.char_at(i);
        if x != y {
            assert(a.rest() == b.rest() ==> x == y);
            return false;
        }
        if x == 0 {
            assert(y == 0);
            assert(a.rest().len() == i && b.rest().len() == i);
            assert(a.rest().take(i as int) =~= a.rest());
            assert(b.rest().take(i as int) =~= b.rest());
            return true;
        }
        assert(a.rest().take(i + 1) =~= b.rest().take(i + 1));
        i += 1;
    }
}

#[inline(always)]
fn hash(s: &Text<u8>) -> (h: usize)
    requires s.rest().len() < usize::MAX,
    ensures h == hash_of(s.rest()),
{
    let mut h = 0;
    let mut i = 0;
    loop
        invariant i <= s.rest().len(), s.rest().len() < usize::MAX,
            h == hash_of(s.rest().take(i as int)),
        decreases s.rest().len() - i,
    {
        let byte = s.char_at(i);
        if byte == 0 {
            assert(s.rest().take(i as int) =~= s.rest());
            return h;
        }
        h = hash_step(h, byte);
        i += 1;
        assert(s.rest().take(i as int).drop_last() =~= s.rest().take(i - 1));
    }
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
fn locate(data: *mut Entry, len: usize, k: &Text<u8>, hashed: usize, Tracked(slots): Tracked<&Slots>, Tracked(keys): Tracked<&Keys>)
    -> (r: (*mut Entry, Ghost<(int, int)>))
    requires whole(data, len, *slots), keys.cover(entries(*slots, len)),
        k.rest().len() < usize::MAX, hashed == hash_of(k.rest()),
    ensures
        r.0@.addr == 0 ==> passes(entries(*slots, len), k.rest(), len as int),
        r.0@.addr != 0 ==> {
            let s = entries(*slots, len);
            let (n, i) = r.1@;
            &&& 0 <= i < len && r.0 == heap::place(data, i) && meets(s, k.rest(), n, i)
            &&& full(s[i]) ==> s[i].text == k.rest()
        },
{
    let ghost s = entries(*slots, len);
    let mut h = hashed;
    let mut step = 1;
    while step <= len
        invariant
            whole(data, len, *slots), s == entries(*slots, len), keys.cover(s), 1 <= step <= len + 1,
            k.rest().len() < usize::MAX,
            h == probe(hash_of(k.rest()), step - 1), passes(s, k.rest(), step - 1),
        decreases len + 1 - step,
    {
        let i = index(h, len - 1);
        assert(i == spot(k.rest(), step - 1, len as int));
        proof { there(data, len, *slots, i as int); }
        let at = heap::at(data, i);
        let tracked cell = slots.block.items.tracked_borrow(i as int);
        assert(s[i as int].e == cell.value());
        let p = ptr_ref(at, Tracked(cell)).key;
        if p.addr() == 0 || same(&key(p, Tracked(keys.one(s[i as int]))), k) {
            return (at, Ghost((step - 1, i as int)));
        }
        h = probe_step(h, step);
        step += 1;
    }
    (null_mut(), Ghost((0, 0)))
}

/// Writes an entry in a free slot.
#[allow(clippy::too_many_arguments)] // Ghost views are erased.
#[inline(always)]
fn enter(Ghost(data): Ghost<*mut Entry>, Ghost(len): Ghost<usize>, at: *mut Entry, e: Entry, Ghost(text): Ghost<Seq<u8>>, Ghost(n): Ghost<int>,
    Ghost(i): Ghost<int>, Tracked(slots): Tracked<&mut Slots>)
    requires
        whole(data, len, *old(slots)), sound(entries(*old(slots), len)), named(e), 0 <= i < len,
        at == heap::place(data, i), !full(entries(*old(slots), len)[i]),
        meets(entries(*old(slots), len), text, n, i),
    ensures
        whole(data, len, *final(slots)), sound(entries(*final(slots), len)),
        entries(*final(slots), len) == entries(*old(slots), len).update(i, Item { e, text }),
{
    broadcast use vstd::set_lib::range_set_properties;
    let ghost before = *slots;
    let ghost s = entries(before, len);
    let tracked cell = slots.block.items.tracked_borrow_mut(i);
    ptr_mut_write(at, Tracked(cell), e);
    proof {
        slots.texts = slots.texts.update(i, text);
        assert(slots.block.items.dom() =~= before.block.items.dom());
        assert forall|j: int| 0 <= j < len && j != i implies #[trigger] slots.block.items[j] == before.block.items[j] by {}
        assert(entries(*slots, len) =~= s.update(i, Item { e, text }));
        put(s, Item { e, text }, n, i);
    }
}

/// Puts all entries into other slots, which are free at first. It fails if there is no
/// place for one.
fn refill(from: *mut Entry, len: usize, to: *mut Entry, new: usize, Tracked(have): Tracked<&Slots>, Tracked(keys): Tracked<&Keys>,
    Tracked(slots): Tracked<&mut Slots>) -> (r: bool)
    requires
        whole(from, len, *have), sound(entries(*have, len)), keys.cover(entries(*have, len)), whole(to, new, *old(slots)),
        forall|i: int| 0 <= i < new ==> !full(#[trigger] entries(*old(slots), new)[i]),
    ensures
        whole(to, new, *final(slots)),
        r ==> sound(entries(*final(slots), new)) && moved(entries(*have, len), len as int, entries(*final(slots), new)),
{
    let ghost a = entries(*have, len);
    let mut idx = 0;
    while idx < len
        invariant
            whole(from, len, *have), a == entries(*have, len), sound(a), keys.cover(a), whole(to, new, *slots), idx <= len,
            sound(entries(*slots, new)), moved(a, idx as int, entries(*slots, new)),
        decreases len - idx,
    {
        proof { there(from, len, *have, idx as int); }
        let tracked cell = have.block.items.tracked_borrow(idx as int);
        let ghost x = a[idx as int];
        assert(x.e == cell.value());
        let e = *ptr_ref(heap::at(from, idx), Tracked(cell));
        let ghost b = entries(*slots, new);
        if e.key.addr() != 0 {
            proof {
                assert forall|j: int| 0 <= j < b.len() && full(#[trigger] b[j]) implies keys.has(b[j]) by {
                    let i = choose|i: int| 0 <= i < idx && #[trigger] a[i] == b[j];
                    assert(full(a[i]));
                }
            }
            let k = key(e.key, Tracked(keys.one(x)));
            let (at, Ghost(place)) = locate(to, new, &k, hash(&k), Tracked(&*slots), Tracked(keys));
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
            enter(Ghost(to), Ghost(new), at, e, Ghost(x.text), Ghost(n), Ghost(i), Tracked(&mut *slots));
            assert(entries(*slots, new) == b.update(i, x));
            proof { shifted(a, idx as int, b, i, x); }
        }
        idx += 1;
        proof {
            let c = entries(*slots, new);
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
proof fn shifted(a: Seq<Item>, idx: int, b: Seq<Item>, i: int, e: Item)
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
proof fn added(a: Seq<Item>, b: Seq<Item>, i: int, e: Item)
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
        set_errno(12);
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
    let tracked slots = Slots { block: block.tracked_unwrap(), texts: Seq::new(len as nat, |i: int| Seq::empty()) };
    let tracked own = Own { table, right, slots, keys: Keys { lent: Map::tracked_empty() } };
    assert forall|i: int| 0 <= i < len implies !full(#[trigger] own.entries()[i]) by {
        assert(!named(own.slots.block.items[i].value()));
    }
    (t, Tracked(Some(own)))
}

/// Frees a table.
fn destroy(t: *mut Table, Tracked(own): Tracked<Own>)
    requires own.valid(t),
{
    let tracked Own { mut table, right, slots, .. } = own;
    let v = ptr_mut_read(t, Tracked(&mut table));
    discard(v.entries, Ghost(v.len), Tracked(slots));
    let tracked bytes = table.into_raw();
    // SAFETY: all bytes of the block, and the right to free it.
    unsafe { heap::release(t, Ghost(24), Tracked(bytes), Tracked(right)) };
}

/// Finds the entry of a key, or enters a new one if the program asks for that. Null means
/// that the key is not there and the table is as before.
fn find(item: Entry, Tracked(lent): Tracked<Lent>, new: bool, t: *mut Table, Tracked(own): Tracked<&mut Own>) -> (r: (*mut Entry, Ghost<int>))
    requires old(own).valid(t), named(item), lent.at() == item.key,
    ensures
        final(own).valid(t),
        r.0@.addr == 0 ==> final(own).entries() == old(own).entries() && !known(old(own).entries(), lent.text()),
        r.0@.addr != 0 ==> {
            let (a, b, i) = (old(own).entries(), final(own).entries(), r.1@);
            let x = Item { e: item, text: lent.text() };
            &&& 0 <= i < b.len() && r.0 == final(own).slot(i)
            &&& if known(a, x.text) { b == a && full(b[i]) && b[i].text == x.text }
                else { new && b[i] == x && joined(a, x, b) }
        },
{
    let ghost a = own.entries();
    let ghost x = Item { e: item, text: lent.text() };
    let k = key(item.key, Tracked(&lent));
    let hashed = hash(&k);
    let v = ptr_ref(t, Tracked(&own.table));
    let (data, len, used) = (v.entries, v.len, v.used);
    let (at, Ghost(place)) = locate(data, len, &k, hashed, Tracked(&own.slots), Tracked(&own.keys));
    let ghost (n, i) = place;
    if at.addr() == 0 {
        proof { absent(a, k.rest(), len as int); }
        set_errno(12);
        return (at, Ghost(0));
    }
    broadcast use vstd::set_lib::range_set_properties;
    let taken = ptr_ref(at, Tracked(own.slots.block.items.tracked_borrow(i))).key.addr() != 0;
    assert(a[i].e == own.slots.block.items[i].value());
    if taken {
        return (at, Ghost(i));
    }
    proof { absent(a, k.rest(), n); }
    if !new {
        return (null_mut(), Ghost(0));
    }
    let used = used + 1;
    if used <= threshold(len - 1) {
        enter(Ghost(data), Ghost(len), at, item, Ghost(x.text), Ghost(n), Ghost(i), Tracked(&mut own.slots));
        ptr_mut_ref(t, Tracked(&mut own.table)).used = used;
        proof {
            assert forall|j: int| 0 <= j < a.len() && full(#[trigger] a[j]) implies within(a, a.len() as int, a[j]) by {}
            added(a, a, i, x);
            own.keys.enter(lent, x);
        }
        return (at, Ghost(i));
    }
    let r = grow(item, &k, hashed, used, t, Tracked(own));
    proof {
        if r.0@.addr != 0 {
            let b = own.entries();
            own.keys.enter(lent, x);
            assert forall|j: int| 0 <= j < b.len() && full(#[trigger] b[j]) implies own.keys.has(b[j]) by {
                if b[j] != x {
                    let m = choose|m: int| 0 <= m < a.len() && #[trigger] a[m] == b[j];
                    assert(full(a[m]));
                }
            }
        }
    }
    r
}

/// Enters the item in a bigger table. The caller then has to give the table the key.
#[cold]
fn grow(item: Entry, k: &Text<u8>, hashed: usize, used: usize, t: *mut Table, Tracked(own): Tracked<&mut Own>)
    -> (r: (*mut Entry, Ghost<int>))
    requires
        old(own).valid(t), named(item), k.rest().len() < usize::MAX,
        hashed == hash_of(k.rest()), !known(old(own).entries(), k.rest()), 2 * used <= usize::MAX,
    ensures
        final(own).shaped(t), final(own).keys == old(own).keys,
        r.0@.addr == 0 ==> final(own).entries() == old(own).entries(),
        r.0@.addr != 0 ==> {
            let (b, i) = (final(own).entries(), r.1@);
            let x = Item { e: item, text: k.rest() };
            &&& 0 <= i < b.len() && r.0 == final(own).slot(i) && b[i] == x
            &&& joined(old(own).entries(), x, b)
        },
{
    let ghost a = own.entries();
    let Some(new) = capacity(2 * used) else {
        set_errno(12);
        return (null_mut(), Ghost(0));
    };
    let (to, Tracked(block)) = zeroed(new);
    if to.addr() == 0 {
        return (to, Ghost(0));
    }
    let tracked mut slots = Slots { block: block.tracked_unwrap(), texts: Seq::new(new as nat, |i: int| Seq::empty()) };
    assert forall|i: int| 0 <= i < new implies !full(#[trigger] entries(slots, new)[i]) by {
        assert(!named(slots.block.items[i].value()));
    }
    let v = ptr_ref(t, Tracked(&own.table));
    let (data, len) = (v.entries, v.len);
    let filled = refill(data, len, to, new, Tracked(&own.slots), Tracked(&own.keys), Tracked(&mut slots));
    proof {
        if filled {
            let b = entries(slots, new);
            assert forall|j: int| 0 <= j < b.len() && full(#[trigger] b[j]) implies own.keys.has(b[j]) by {
                let m = choose|m: int| 0 <= m < a.len() && #[trigger] a[m] == b[j];
                assert(full(a[m]));
            }
        }
    }
    let (at, Ghost(place)) = if filled {
        locate(to, new, k, hashed, Tracked(&slots), Tracked(&own.keys))
    } else {
        (null_mut(), Ghost((0, 0)))
    };
    if at.addr() == 0 {
        discard(to, Ghost(new), Tracked(slots));
        set_errno(12);
        return (null_mut(), Ghost(0));
    }
    let ghost (n, i) = place;
    let ghost b = entries(slots, new);
    let ghost x = Item { e: item, text: k.rest() };
    proof {
        if full(b[i]) {
            let j = choose|j: int| 0 <= j < a.len() && #[trigger] a[j] == b[i];
            assert(full(a[j]) && a[j].text == k.rest());
        }
    }
    enter(Ghost(to), Ghost(new), at, item, Ghost(k.rest()), Ghost(n), Ghost(i), Tracked(&mut slots));
    ptr_mut_write(t, Tracked(&mut own.table), Table { entries: to, len: new, used });
    proof {
        vstd::modes::tracked_swap(&mut own.slots, &mut slots);
        added(a, b, i, x);
    }
    discard(data, Ghost(len), Tracked(slots));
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
/// it left. The program did not use a copy of it, and changed no entry but its data.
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
pub unsafe fn make(request: usize, h: *mut Hdata) -> (r: i32)
    requires seated(h),
    ensures r == 0 || r == 1,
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
/// As for `kept`, and as for `lend` for the key.
pub unsafe fn search(item: Entry, new: bool, h: *mut Hdata) -> *mut Entry
    requires seated(h), named(item),
{
    let (at, Tracked(cell), Tracked(own)) = unsafe { kept(h) };
    let t = *ptr_ref(at, Tracked(&cell));
    if t.addr() == 0 {
        set_errno(22);
        return null_mut();
    }
    let tracked mut own = own.tracked_unwrap();
    let lent = unsafe { lend(item.key) };
    let r = find(item, lent, new, t, Tracked(&mut own)).0;
    // What `kept` takes for granted.
    assert(own.valid(cell.value()));
    r
}

}
