//! The records of the passwd and group files and of the daemon, from the bytes
//! of a line to the structures of the C caller.
//!
//! A record keeps places in its line. Pointers are made only at the end, into the
//! line itself or into the copy for a reentrant function.
#[cfg(verus_keep_ghost)]
use crate::caller::lendable;
use crate::{
    Ch, Gr, Pw, accum, after_colon,
    caller::{Room, at, at_mut},
    copy_room, digit, group_room, heap, login_fits, membership_count, next_colon,
};
use core::{ptr, slice};
use vstd::{prelude::*, raw_ptr::PointsToRaw};

verus! {

/// A block of the allocator that starts with `used` bytes which nobody changes.
pub struct Line {
    data: *mut u8,
    used: usize,
    /// The size that a buffer for this record must have.
    capacity: usize,
    size: Ghost<int>,
    /// Read by proofs only.
    #[allow(dead_code)]
    right: Tracked<heap::Fresh<PointsToRaw>>,
}

impl Line {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.data@.addr + self.used <= usize::MAX
        &&& self.data@.addr != 0 ==> self.used <= self.size@ && heap::owned(self.right@, self.data, self.size@)
    }

    pub uninterp spec fn text(self) -> Seq<u8>;

    pub closed spec fn room(self) -> int {
        self.used as int
    }

    /// # Safety
    /// `data` is a block of the allocator that nobody else uses. Its first `used`
    /// bytes have values.
    #[inline(always)]
    pub unsafe fn new(data: *mut u8, used: usize, capacity: usize) -> Self
        requires data@.addr != 0, data@.addr + used <= usize::MAX,
    {
        // SAFETY: the same promise.
        let (size, right) = unsafe { given(data, used) };
        Self { data, used, capacity, size, right }
    }

    #[verifier::external_body]
    #[inline(always)]
    pub fn bytes(&self) -> (r: &[u8])
        ensures r@ == self.text(), r.len() == self.room(),
    {
        // SAFETY: the promise of `new`.
        unsafe { slice::from_raw_parts(self.data, self.used) }
    }

    #[inline(always)]
    fn area(&self) -> (r: Area)
        ensures r.len() == self.room(),
    {
        proof { use_type_invariant(self); }
        Area { base: self.data, n: self.used }
    }

    /// The C caller has the block from now on, and frees it.
    #[inline(always)]
    fn leave(mut self) {
        proof { use_type_invariant(&self); }
        self.data = ptr::null_mut();
    }
}

impl Drop for Line {
    #[inline(always)]
    fn drop(&mut self)
        opens_invariants none
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        let data = self.data;
        if data.addr() != 0 {
            self.data = ptr::null_mut();
            let tracked mut right = None;
            proof { vstd::modes::tracked_swap(self.right.borrow_mut(), &mut right); }
            // SAFETY: the right to the block was only here.
            unsafe { heap::discard(data, self.size, Tracked(right)) }
        }
    }
}

/// The right to a block that C code allocated and filled.
///
/// Trusted: the promise of `Line::new`.
///
/// # Safety
/// As for `Line::new`.
#[verifier::external_body]
#[inline(always)]
unsafe fn given(data: *mut u8, used: usize) -> (r: (Ghost<int>, Tracked<heap::Fresh<PointsToRaw>>))
    requires data@.addr != 0, data@.addr + used <= usize::MAX,
    ensures data@.addr + used <= usize::MAX, used <= r.0@, heap::owned(r.1@, data, r.0@),
{
    let _ = (data, used);
    (Ghost::assume_new(), Tracked::assume_new())
}

/// Where `n` bytes are.
struct Area {
    base: *mut u8,
    /// Read by proofs only.
    #[allow(dead_code)]
    n: usize,
}

impl Area {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.base@.addr + self.n <= usize::MAX
    }

    closed spec fn len(self) -> int {
        self.n as int
    }

    closed spec fn start(self) -> int {
        self.base@.addr as int
    }

    #[inline(always)]
    fn of(room: &Room<'_, u8>) -> (r: Self)
        ensures r.len() == room.all().len(), r.start() == room.start(),
    {
        broadcast use vstd::layout::layout_of_primitives;
        let n = room.len();
        let _ = room.spot(n);
        Self { base: room.spot(0), n }
    }

    #[inline(always)]
    fn at_start(&self) -> *mut u8 {
        self.base
    }

    #[inline(always)]
    fn at(&self, k: usize) -> (r: *mut u8)
        requires k < self.len(),
        ensures r@.addr == self.start() + k,
    {
        proof { use_type_invariant(self); }
        self.base.with_addr(self.base.addr() + k)
    }
}

/// The value of some digits, and nothing if another byte is there.
fn number(s: &[u8], from: usize, to: usize) -> Option<u32>
    requires from <= to <= s.len(),
{
    let mut n = 0;
    let mut i = from;
    while i < to
        invariant from <= i <= to <= s.len(),
        decreases to - i,
    {
        let d = digit(*at(s, i))?;
        n = accum(n, d);
        i += 1;
    }
    Some(n)
}

/// The places are in order in front of `n`.
pub open spec fn ordered<const N: usize>(cuts: [usize; N], n: int) -> bool {
    &&& forall|i: int| 0 <= i < N ==> 0 < #[trigger] cuts[i] < n
    &&& forall|i: int, j: int| 0 <= i < j < N ==> #[trigger] cuts[i] < #[trigger] cuts[j]
}

/// The colons of a line. The first byte is none.
fn fields<const N: usize>(s: &[u8]) -> (r: Option<[usize; N]>)
    ensures r matches Some(cuts) ==> ordered(cuts, s.len() as int),
{
    let mut cuts = [0; N];
    let mut next = 1;
    let mut i = 0;
    while i < N
        invariant
            i <= N, 0 < next, i > 0 ==> next == cuts[i - 1] + 1,
            forall|k: int| 0 <= k < i ==> 0 < #[trigger] cuts[k] < s.len(),
            forall|k: int, j: int| 0 <= k < j < i ==> #[trigger] cuts[k] < #[trigger] cuts[j],
        decreases N - i,
    {
        let cut = next_colon(s, next)?;
        cuts[i] = cut;
        let behind = after_colon(cut, s.len())?;
        next = behind;
        i += 1;
    }
    Some(cuts)
}

/// Ends each field.
fn cut<const N: usize>(s: &mut [u8], cuts: [usize; N])
    requires ordered(cuts, old(s).len() as int),
    ensures final(s).len() == old(s).len(),
{
    let mut i = 0;
    while i < N
        invariant i <= N, ordered(cuts, s.len() as int), s.len() == old(s).len(),
        decreases N - i,
    {
        *at_mut(s, cuts[i]) = 0;
        i += 1;
    }
}

/// What a line of the passwd file says, before its fields are ended.
pub struct User {
    cuts: [usize; 6],
    pub uid: u32,
    pub gid: u32,
}

impl User {
    pub fn read(s: &[u8]) -> Option<Self> {
        let cuts = fields::<6>(s)?;
        assert(cuts[1] < cuts[2] < cuts[3]);
        let uid = number(s, cuts[1] + 1, cuts[2])?;
        let gid = number(s, cuts[2] + 1, cuts[3])?;
        Some(Self { cuts, uid, gid })
    }

    #[inline(always)]
    pub fn name(&self) -> usize {
        self.cuts[0]
    }

    /// Ends the fields and gives the places of password, gecos, dir and shell.
    pub fn close(&self, s: &mut [u8]) -> (r: Option<[usize; 4]>)
        ensures final(s).len() == old(s).len(),
    {
        let cuts = self.cuts;
        // The line is the one that was read.
        if !inside(&cuts, s.len()) { return None; }
        cut(s, cuts);
        Some([cuts[0] + 1, cuts[3] + 1, cuts[4] + 1, cuts[5] + 1])
    }
}

fn inside<const N: usize>(cuts: &[usize; N], n: usize) -> (r: bool)
    ensures r ==> ordered(*cuts, n as int),
{
    let mut i = 0;
    let mut last = 0;
    while i < N
        invariant
            i <= N, i > 0 ==> last == cuts[i - 1],
            forall|k: int| 0 <= k < i ==> 0 < #[trigger] cuts[k] < n && cuts[k] <= last,
            forall|k: int, j: int| 0 <= k < j < i ==> #[trigger] cuts[k] < #[trigger] cuts[j],
        decreases N - i,
    {
        let cut = cuts[i];
        if cut <= last || cut >= n { return false; }
        last = cut;
        i += 1;
    }
    true
}

/// A record of the passwd file or the daemon: the name is at the start.
pub struct Passwd {
    line: Line,
    /// Password, gecos, dir and shell.
    at: [usize; 4],
    uid: u32,
    gid: u32,
}

/// The structure whose strings are in `area`.
fn passwd(area: &Area, at: &[usize; 4], uid: u32, gid: u32) -> Pw
    requires forall|i: int| 0 <= i < 4 ==> #[trigger] at[i] < area.len(),
{
    Pw {
        name: area.at_start() as Ch,
        password: area.at(at[0]) as Ch,
        uid,
        gid,
        gecos: area.at(at[1]) as Ch,
        dir: area.at(at[2]) as Ch,
        shell: area.at(at[3]) as Ch,
    }
}

impl Passwd {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        forall|i: int| 0 <= i < 4 ==> #[trigger] self.at[i] < self.line.room()
    }

    /// Nothing if a place is not in the line.
    pub fn new(line: Line, at: [usize; 4], uid: u32, gid: u32) -> Option<Self> {
        let n = line.bytes().len();
        if at[0] >= n || at[1] >= n || at[2] >= n || at[3] >= n { return None; }
        Some(Self { line, at, uid, gid })
    }

    /// The structure and the line for the C caller.
    pub fn give(self) -> Pw {
        proof { use_type_invariant(&self); }
        let pw = passwd(&self.line.area(), &self.at, self.uid, self.gid);
        self.line.leave();
        pw
    }

    /// The structure for a copy in `to`, if there is room.
    pub fn copy(&self, mut to: Room<'_, u8>) -> Option<Pw> {
        proof { use_type_invariant(self); }
        let text = self.line.bytes();
        if !copy_room(text.len(), self.line.capacity, to.len()) { return None; }
        to.copy(text);
        Some(passwd(&Area::of(&to), &self.at, self.uid, self.gid))
    }
}

/// What a line of the group file says, before its fields are ended.
pub struct Team {
    cuts: [usize; 3],
    pub gid: u32,
}

impl Team {
    pub fn read(s: &[u8]) -> Option<Self> {
        let cuts = fields::<3>(s)?;
        assert(cuts[1] < cuts[2]);
        let gid = number(s, cuts[1] + 1, cuts[2])?;
        Some(Self { cuts, gid })
    }

    #[inline(always)]
    pub fn name(&self) -> usize {
        self.cuts[0]
    }

    /// Where the members are.
    #[inline(always)]
    pub fn members(&self) -> usize {
        self.cuts[2].wrapping_add(1)
    }

    /// Ends the fields and gives the place of the password.
    pub fn end(&self, s: &mut [u8]) -> (r: Option<usize>)
        ensures final(s).len() == old(s).len(),
    {
        let cuts = self.cuts;
        if !inside(&cuts, s.len()) { return None; }
        cut(s, cuts);
        Some(cuts[0] + 1)
    }
}

/// The strings that end between two places.
spec fn ends(s: Seq<u8>, from: int, to: int) -> int
    decreases to - from,
{
    if to <= from { 0 } else { ends(s, from, to - 1) + if s[to - 1] == 0 { 1int } else { 0 } }
}

proof fn more(s: Seq<u8>, from: int, k: int, to: int)
    requires from <= k <= to,
    ensures 0 <= ends(s, from, k) <= ends(s, from, to) <= to - from,
    decreases to - from,
{
    if from < to { more(s, from, if k < to { k } else { k - 1 }, to - 1); }
    if k == to && from < to { more(s, from, from, to - 1); }
}

/// A record of the group file or the daemon: the name is at the start.
pub struct Group {
    line: Line,
    password: usize,
    gid: u32,
    /// The members, one string after the other up to the end of the line.
    start: usize,
    count: usize,
    /// The members that a buffer for this record must have room for.
    need: usize,
}

/// Fills `slots` with the members and a null pointer at the end.
fn list(text: &[u8], start: usize, count: usize, area: &Area, slots: &mut Room<'_, *mut u8>)
    requires
        text.len() <= area.len(), start <= text.len(), count == ends(text@, start as int, text.len() as int),
        count < old(slots).all().len(),
    ensures
        final(slots).all().len() == old(slots).all().len(), final(slots).start() == old(slots).start(),
        forall|i: int| 0 <= i <= count ==> (#[trigger] final(slots).all()[i]).is_init(),
{
    if count > 0 {
        slots.set(0, area.at(start));
        let mut k = 1;
        let mut j = start;
        while k < count
            invariant
                start <= j <= text.len() <= area.len(), 1 <= k <= count == ends(text@, start as int, text.len() as int),
                k == ends(text@, start as int, j as int) + 1, count < slots.all().len(),
                slots.all().len() == old(slots).all().len(), slots.start() == old(slots).start(),
                forall|i: int| 0 <= i < k ==> (#[trigger] slots.all()[i]).is_init(),
            decreases text.len() - j,
        {
            proof {
                more(text@, start as int, j as int, text.len() as int);
                if j + 1 <= text.len() { more(text@, start as int, j + 1, text.len() as int); }
            }
            if *at(text, j) == 0 {
                slots.set(k, area.at(j + 1));
                k += 1;
            }
            j += 1;
        }
    }
    slots.set(count, ptr::null_mut());
}

impl Group {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.password < self.line.room() && self.start <= self.line.room()
        &&& self.line.text().len() == self.line.room()
        &&& self.count == ends(self.line.text(), self.start as int, self.line.room())
        &&& self.count <= self.need
    }

    /// Nothing if a place is not in the line, or there are more members than `need`.
    pub fn new(line: Line, password: usize, start: usize, gid: u32, need: usize) -> Option<Self> {
        let text = line.bytes();
        let n = text.len();
        if password >= n || start > n { return None; }
        let mut count = 0;
        let mut j = start;
        while j < n
            invariant start <= j <= n == text.len(), count == ends(text@, start as int, j as int), count <= j,
            decreases n - j,
        {
            if *at(text, j) == 0 { count += 1; }
            j += 1;
        }
        if count > need { return None; }
        Some(Self { line, password, gid, start, count, need })
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// The structure, the line and a new list for the C caller. Without memory
    /// there is nothing.
    pub fn give(self) -> Option<Gr> {
        broadcast use {vstd::layout::layout_of_primitives, vstd::layout::layout_of_references_and_pointers_for_sized_types};
        proof { use_type_invariant(&self); }
        let count = self.count;
        if count >= isize::MAX as usize / 8 { return None; }
        assert(heap::width::<*mut u8>() == 8) by { assert(vstd::layout::size_of::<*mut u8>() == vstd::layout::size_of::<usize>()); }
        vstd::layout::layout_for_type_is_valid::<*mut u8>();
        proof {
            let align = heap::grain::<*mut u8>();
            assert(align <= 8) by { if align > 8 { vstd::arithmetic::div_mod::lemma_small_mod(8, align as nat); } }
        }
        let (data, Tracked(map)) = heap::array::<*mut u8>(count + 1)?;
        let mut slots = Room::of(data, count + 1, Tracked(map));
        let area = self.line.area();
        list(self.line.bytes(), self.start, count, &area, &mut slots);
        let gr = Gr {
            name: area.at_start() as Ch,
            password: area.at(self.password) as Ch,
            gid: self.gid,
            members: data as *mut Ch,
        };
        self.line.leave();
        Some(gr)
    }

    /// The structure for a copy in `to`, if there is room for it and the list.
    pub fn copy(&self, to: Room<'_, u8>) -> Option<Gr> {
        broadcast use vstd::layout::layout_of_primitives;
        proof { use_type_invariant(self); }
        let text = self.line.bytes();
        let (padding, bytes) = group_room(self.line.capacity, self.need, to.len(), to.addr() % 16)?;
        if text.len() > self.line.capacity { return None; }
        proof {
            let from = to.start();
            assert(crate::caller::width::<u8>() == 1);
            assert(padding == (16 - from % 16) % 16);
            assert((from + padding) % 8 == 0) by (nonlinear_arith) requires padding == (16 - from % 16) % 16;
        }
        let (_, rest) = to.split(padding);
        let (slots, mut copy) = rest.split(bytes);
        let mut slots = slots.pointers();
        copy.copy(text);
        let area = Area::of(&copy);
        list(text, self.start, self.count, &area, &mut slots);
        Some(Gr {
            name: area.at_start() as Ch,
            password: area.at(self.password) as Ch,
            gid: self.gid,
            members: slots.spot(0) as *mut Ch,
        })
    }
}

/// The groups that `getgrouplist` found, as many as fit in the array.
pub struct Groups<'a> {
    room: Room<'a, u32>,
    count: i32,
    most: i32,
}

impl<'a> Groups<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.count >= 1 && (self.most > 0 ==> self.room.all().len() == self.most)
    }

    /// # Safety
    /// `groups` has room for `most` numbers, unless that is not positive.
    pub(crate) unsafe fn new(groups: *mut u32, most: i32, first: u32) -> Self
        requires lendable(groups, if most > 0 { most as int } else { 0 }),
    {
        // SAFETY: the contract.
        let mut room = unsafe { Room::new(groups, if most > 0 { most as usize } else { 0 }) };
        if most > 0 { room.set(0, first); }
        Self { room, count: 1, most }
    }

    /// Without a result there are more than a number can tell.
    pub fn add(self, id: u32) -> Option<Self> {
        proof { use_type_invariant(&self); }
        let mut room = self.room;
        let count = self.count;
        let most = self.most;
        let (Some(next), write) = membership_count(count, most) else { return None; };
        if write { room.set(count as usize, id); }
        Some(Self { room, count: next, most })
    }

    pub fn count(&self) -> i32 {
        self.count
    }
}

/// The name of the user with its terminator, or ERANGE.
pub fn login(name: &[u8], mut out: Room<'_, u8>) -> i32 {
    if !login_fits(name.len(), out.len()) { return 34; }
    out.copy(name);
    out.set(name.len(), 0);
    0
}

/// Ends the name and the password of a line of the shadow file at `a` and `b`.
/// The result is the place of both, if they are in the line.
pub fn shadow(line: &mut [u8], a: usize, b: usize) -> Option<(Ch, Ch)> {
    if a >= b || b >= line.len() { return None; }
    *at_mut(line, a) = 0;
    *at_mut(line, b) = 0;
    let area = Area::of(&Room::over(line));
    Some((area.at_start() as Ch, area.at(a + 1) as Ch))
}

}
