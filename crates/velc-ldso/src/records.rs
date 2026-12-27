//! Records that a file, the kernel or the static linker laid out one after the
//! other: tag and value pairs, program headers, relocations, function arrays.
//!
//! Each kind is a cursor. Its invariant holds the right to read what is left,
//! so its safe functions ask for nothing and never leave the records. What the
//! records are said to be is the condition of the one function that makes the
//! cursor.
#[cfg(verus_keep_ghost)]
use super::mapping::{half_of, short_of, word_of};
use super::memory::{Row, cell, get, load, load_half, put};
#[cfg(verus_keep_ghost)]
use super::memory::{half, word};
use vstd::prelude::*;

verus! {

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Phdr {
    pub kind: u32,
    pub flags: u32,
    pub offset: usize,
    pub vaddr: usize,
    pub paddr: usize,
    pub filesz: usize,
    pub memsz: usize,
    pub align: usize,
}

/// The numbers are those at byte `i`, in the order of the ELF format.
pub open spec fn written(p: Phdr, row: Row<u8>, i: int) -> bool {
    &&& p.kind == half(row, i) && p.flags == half(row, i + 4)
    &&& p.offset == word(row, i + 8) && p.vaddr == word(row, i + 16) && p.paddr == word(row, i + 24)
    &&& p.filesz == word(row, i + 32) && p.memsz == word(row, i + 40) && p.align == word(row, i + 48)
}

pub const HEADER: usize = 56;

/// The header of a file with these numbers from byte `i` on.
pub open spec fn header_at(b: Seq<u8>, i: int) -> Phdr {
    Phdr {
        kind: half_of(b, i), flags: half_of(b, i + 4), offset: word_of(b, i + 8), vaddr: word_of(b, i + 16),
        paddr: word_of(b, i + 24), filesz: word_of(b, i + 32), memsz: word_of(b, i + 40), align: word_of(b, i + 48),
    }
}

#[inline(always)]
fn four(b: &[u8], i: usize) -> (r: u32)
    requires i + 4 <= b@.len() <= usize::MAX,
    ensures r == half_of(b@, i as int),
{
    ((b[i] as u16) | (b[i + 1] as u16) << 8) as u32 | (((b[i + 2] as u16) | (b[i + 3] as u16) << 8) as u32) << 16
}

#[inline(always)]
fn eight(b: &[u8], i: usize) -> (r: usize)
    requires i + 8 <= b@.len() <= usize::MAX,
    ensures r == word_of(b@, i as int),
{
    (four(b, i) as usize) | (four(b, i + 4) as usize) << 32
}

/// The program headers of a file, in bytes that nobody changes.
#[derive(Clone, Copy)]
pub struct Table<'a> {
    bytes: &'a [u8],
    from: usize,
    count: usize,
    step: usize,
}

/// `count` headers from byte `from` on, `step` bytes from one to the next.
pub open spec fn headers_of(b: Seq<u8>, from: int, count: nat, step: int) -> Seq<Phdr> {
    Seq::new(count, |i: int| header_at(b, from + i * step))
}

impl<'a> Table<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& headers_fit(self.from as int, self.count as int, self.step as int, self.bytes@.len() as int)
        &&& self.bytes@.len() <= usize::MAX
    }

    pub closed spec fn list(self) -> Seq<Phdr> {
        headers_of(self.bytes@, self.from as int, self.count as nat, self.step as int)
    }

    /// The headers, if all of them are in these bytes. Nothing is taken for
    /// granted about the bytes or the numbers.
    pub fn new(bytes: &'a [u8], from: usize, count: usize, step: usize) -> (r: Option<Self>)
        ensures
            r is Some <==> headers_fit(from as int, count as int, step as int, bytes@.len() as int),
            r matches Some(t) ==> t.list() == headers_of(bytes@, from as int, count as nat, step as int),
    {
        let len = bytes.len();
        if count > 0 {
            let before = (count - 1).checked_mul(step)?;
            let last = before.checked_add(from)?;
            if last > len || len - last < HEADER { return None; }
        }
        Some(Self { bytes, from, count, step })
    }

    #[inline(always)]
    pub fn len(&self) -> (r: usize)
        ensures r == self.list().len(),
    {
        self.count
    }

    /// Bytes from the first header to the end of the last one.
    #[allow(dead_code)] // Used where files are checked.
    pub fn span(&self) -> (r: usize)
        ensures r == 0 <==> self.list().len() == 0, r != 0 ==> r >= HEADER,
    {
        proof { use_type_invariant(self); }
        if self.count == 0 { return 0; }
        assert(0 <= (self.count - 1) * self.step) by (nonlinear_arith) requires self.count >= 1, self.step >= 0;
        (self.count - 1) * self.step + HEADER
    }

    #[inline(always)]
    pub fn header(&self, i: usize) -> (r: Phdr)
        requires i < self.list().len(),
        ensures r == self.list()[i as int],
    {
        proof {
            use_type_invariant(self);
            assert(0 <= i * self.step <= (self.count - 1) * self.step) by (nonlinear_arith)
                requires 0 <= i <= self.count - 1, self.step >= 0;
        }
        let at = self.from + i * self.step;
        match self.bytes.get(at..at + HEADER) {
            Some(part) => {
                proof {
                    let all = self.bytes@;
                    assert(part@.len() == HEADER);
                    assert forall|k: int| 0 <= k < HEADER implies #[trigger] part@[k] == all[at + k] by {}
                    assert forall|k: int| 0 <= k <= HEADER - 4 implies #[trigger] half_of(part@, k) == half_of(all, at + k) by {
                        assert(part@[k + 1] == all[at + k + 1] && part@[k + 2] == all[at + k + 2] && part@[k + 3] == all[at + k + 3]);
                    }
                    assert forall|k: int| 0 <= k <= HEADER - 8 implies #[trigger] word_of(part@, k) == word_of(all, at + k) by {
                        assert(half_of(part@, k) == half_of(all, at + k) && half_of(part@, k + 4) == half_of(all, at + (k + 4)));
                    }
                }
                Phdr {
                    kind: four(part, 0), flags: four(part, 4), offset: eight(part, 8), vaddr: eight(part, 16),
                    paddr: eight(part, 24), filesz: eight(part, 32), memsz: eight(part, 40), align: eight(part, 48),
                }
            },
            None => {
                assert(false);
                Phdr { kind: 0, flags: 0, offset: 0, vaddr: 0, paddr: 0, filesz: 0, memsz: 0, align: 0 }
            },
        }
    }
}

/// E4: a tag of zero ends the vector here, all before it is there, and its address
/// is a multiple of eight. Nothing here can show it: the caller promises it.
pub uninterp spec fn ended(at: *const usize) -> bool;

/// E4: this too, and all of it may be written.
pub uninterp spec fn lent(at: *mut usize) -> bool;

/// E5: as many bytes are here, from a multiple of eight on.
pub uninterp spec fn given(at: *const usize, bytes: usize) -> bool;

/// The value of the last pair with this tag, from pair `i` to a tag of zero.
pub open spec fn last(row: Row<usize>, i: int, n: int, key: usize) -> Option<usize>
    decreases n - i,
{
    if i >= n || row.at(2 * i) == 0 { None } else {
        match last(row, i + 1, n, key) {
            Some(v) => Some(v),
            None => if row.at(2 * i) == key { Some(row.at(2 * i + 1)) } else { None },
        }
    }
}

/// The value of the first pair with this tag, from pair `i` to a tag of zero.
pub open spec fn first(row: Row<usize>, i: int, n: int, key: usize) -> Option<usize>
    decreases n - i,
{
    if i >= n || row.at(2 * i) == 0 { None } else if row.at(2 * i) == key { Some(row.at(2 * i + 1)) } else {
        first(row, i + 1, n, key)
    }
}

/// Tag and value pairs before a tag of zero: a dynamic section, or the
/// auxiliary vector of the kernel.
#[allow(dead_code)] // The ghost fields.
pub struct Pairs<'a> {
    at: *const usize,
    i: usize,
    n: Ghost<int>,
    row: Tracked<&'a Row<usize>>,
}

impl<'a> Pairs<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.row@.holds(self.at, 2 * self.n@ + 1) && self.n@ <= usize::MAX / 16
        &&& 0 <= self.i <= self.n@
        &&& self.row@.at(2 * self.n@) == 0
    }

    /// How many pairs are left at most.
    pub closed spec fn left(self) -> nat {
        (self.n@ - self.i) as nat
    }

    pub closed spec fn last(self, key: usize) -> Option<usize> {
        last(*self.row@, self.i as int, self.n@, key)
    }

    pub closed spec fn first(self, key: usize) -> Option<usize> {
        first(*self.row@, self.i as int, self.n@, key)
    }

    /// The pairs of a row that ends with a tag of zero.
    #[allow(dead_code)] // Used where files are checked.
    pub fn of(at: *const usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&'a Row<usize>>) -> (r: Self)
        requires row.holds(at, 2 * n + 1), 0 <= n <= usize::MAX / 16, row.at(2 * n) == 0,
        ensures forall|key: usize| #[trigger] r.last(key) == last(*row, 0, n, key),
            forall|key: usize| #[trigger] r.first(key) == first(*row, 0, n, key),
    {
        Self { at, i: 0, n: Ghost(n), row: Tracked(row) }
    }

    /// # Safety
    /// The precondition: a tag of zero ends the vector, all before it is there,
    /// and it is aligned. Nobody changes it while the cursor is used.
    #[inline(always)]
    pub unsafe fn new(at: *const usize) -> Self
        requires ended(at),
    {
        let (n, row) = unsafe { vector(at) };
        Self { at, i: 0, n, row }
    }

    #[inline(always)]
    pub fn next(&mut self) -> (r: Option<(usize, usize)>)
        ensures
            r is Some ==> final(self).left() < old(self).left(),
            r is None ==> forall|key: usize| (#[trigger] old(self).last(key)) is None,
            r is None ==> forall|key: usize| (#[trigger] old(self).first(key)) is None,
            r matches Some((k, v)) ==> forall|key: usize| #![trigger old(self).last(key)] #![trigger final(self).last(key)]
                old(self).last(key) == match final(self).last(key) {
                    Some(x) => Some(x),
                    None => if k == key { Some(v) } else { None },
                },
            r matches Some((k, v)) ==> forall|key: usize| #![trigger old(self).first(key)] #![trigger final(self).first(key)]
                old(self).first(key) == if k == key { Some(v) } else { final(self).first(key) },
    {
        proof { use_type_invariant(&*self); }
        let ghost cells = 2 * self.n@ + 1;
        let key = get(self.at, 2 * self.i, Ghost(cells), Tracked(self.row.borrow()));
        if key == 0 { return None; }
        let value = get(self.at, 2 * self.i + 1, Ghost(cells), Tracked(self.row.borrow()));
        self.i += 1;
        Some((key, value))
    }
}

/// The value of the first pair with this tag.
pub fn search(pairs: Pairs, key: usize) -> (r: Option<usize>)
    ensures r == pairs.first(key),
{
    let mut rest = pairs;
    while let Some((k, value)) = rest.next()
        invariant_except_break rest.first(key) == pairs.first(key),
        ensures pairs.first(key) is None,
        decreases rest.left(),
    {
        if k == key { return Some(value); }
    }
    None
}

/// How many pairs have this tag.
pub fn count(mut pairs: Pairs, key: usize) -> usize {
    let mut n: usize = 0;
    proof { use_type_invariant(&pairs); }
    while let Some((k, _)) = pairs.next()
        invariant_except_break n + pairs.left() <= usize::MAX / 16,
        ensures n <= usize::MAX / 16,
        decreases pairs.left(),
    {
        if k == key { n += 1; }
    }
    n
}

/// How many bytes the pairs have, with the tag of zero.
pub fn size(mut pairs: Pairs) -> usize {
    let mut n: usize = 0;
    proof { use_type_invariant(&pairs); }
    loop
        invariant_except_break n + pairs.left() <= usize::MAX / 16,
        ensures n <= usize::MAX / 16,
        decreases pairs.left(),
    {
        if pairs.next().is_none() { break; }
        n += 1;
    }
    16 * n + 8
}

/// Give every pair with this tag another value.
///
/// # Safety
/// The precondition: as for `Pairs::new`, all of the vector may be written, and
/// nobody else uses it during the call.
pub unsafe fn assign(at: *mut usize, key: usize, value: usize)
    requires lent(at),
{
    let (Ghost(n), Tracked(row)) = unsafe { vector_mut(at) };
    let ghost cells = 2 * n + 1;
    let ghost before = *row;
    let mut i: usize = 0;
    loop
        invariant
            row.holds(at as *const usize, cells), cells == 2 * n + 1, 0 <= i <= n <= usize::MAX / 16,
            row.at(2 * n) == 0,
            // The tags stay, and so do the values of all other tags.
            forall|j: int| 0 <= j < cells ==> #[trigger] row.at(j) == if j % 2 == 1 && j < 2 * i && before.at(j - 1) == key {
                value
            } else {
                before.at(j)
            },
        decreases n - i,
    {
        let k = get(at as *const usize, 2 * i, Ghost(cells), Tracked(&*row));
        if k == 0 { return; }
        if k == key { put(at as *const usize, 2 * i + 1, value, Ghost(cells), Tracked(&mut *row)); }
        i += 1;
    }
}

/// The auxiliary vector on the stack of a new process: behind the count of the
/// arguments, the arguments, a null, the environment and another null.
///
/// # Safety
/// This is the stack as the kernel made it.
pub unsafe fn auxiliary(stack: *const usize) -> *const usize
    requires stacked(stack),
{
    let (Ghost(n), Tracked(row)) = unsafe { process(stack) };
    let tracked row = &row;
    let mut i = get(stack, 0, Ghost(n), Tracked(row)) + 2;
    while get(stack, i, Ghost(n), Tracked(row)) != 0
        invariant row.holds(stack, n), i < n - 1, row.at(n - 2) == 0,
        decreases n - i,
    {
        i += 1;
    }
    cell(stack, i + 1, Ghost(n), Tracked(row))
}

/// The arguments of a new process, on its stack.
#[allow(dead_code)] // The ghost fields.
pub struct Arguments {
    stack: *const usize,
    n: Ghost<int>,
    row: Tracked<Row<usize>>,
}

impl Arguments {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.row@.holds(self.stack, self.n@) && self.row@.at(0) + 3 < self.n@ <= usize::MAX
    }

    pub closed spec fn count(self) -> int {
        self.row@.at(0) as int
    }

    /// Argument `i`.
    pub closed spec fn nth(self, i: int) -> usize {
        self.row@.at(i + 1)
    }

    /// # Safety
    /// This is the stack as the kernel made it, and nobody else uses the arguments and
    /// their count while this is used.
    pub unsafe fn new(stack: *mut usize) -> Self
        requires stacked(stack as *const usize),
    {
        let (n, row) = unsafe { process(stack as *const usize) };
        Self { stack: stack as *const usize, n, row }
    }

    /// The address of argument `i`, or zero behind the last one.
    pub fn argument(&self, i: usize) -> (r: usize)
        ensures r == if i < self.count() { self.nth(i as int) } else { 0 },
    {
        proof { use_type_invariant(self); }
        if i >= get(self.stack, 0, Ghost(self.n@), Tracked(self.row.borrow())) { return 0; }
        get(self.stack, i + 1, Ghost(self.n@), Tracked(self.row.borrow()))
    }

    /// Leave out the first arguments, but not more than there are. The stack that begins with
    /// the count of the others.
    pub fn skip(self, k: usize) -> *mut usize {
        proof { use_type_invariant(&self); }
        let (stack, n) = (self.stack, self.n);
        let tracked mut row = self.row.get();
        let count = get(stack, 0, Ghost(n@), Tracked(&row));
        let k = if k > count { count } else { k };
        shorten(stack, k, n, Tracked(&mut row));
        cell(stack, k, n, Tracked(&row)) as *mut usize
    }
}

/// Store the count of the arguments behind the first `k`, in the word before them.
fn shorten(stack: *const usize, k: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&mut Row<usize>>)
    requires old(row).holds(stack, n), k <= old(row).at(0) < n,
    ensures
        final(row).holds(stack, n), final(row).at(k as int) == old(row).at(0) - k,
        forall|j: int| 0 <= j < n && j != k ==> #[trigger] final(row).at(j) == old(row).at(j),
{
    let count = get(stack, 0, Ghost(n), Tracked(&*row));
    put(stack, k, count - k, Ghost(n), Tracked(&mut *row));
}

/// The last value of each tag below `N`.
pub struct Tags<const N: usize> {
    present: u64,
    values: [usize; N],
}

/// Mark `a`: the other marks stay.
proof fn marks(present: u64, a: u64, b: u64)
    requires a < 64, b < 64,
    ensures ((present | 1u64 << a) >> b) & 1 != 0 <==> a == b || (present >> b) & 1 != 0,
{
    assert(((present | 1u64 << a) >> b) & 1 != 0 <==> a == b || (present >> b) & 1 != 0) by (bit_vector)
        requires a < 64, b < 64;
}

pub open spec fn marked(present: u64, key: usize) -> bool {
    (present >> (key as u64 & 63)) & 1 != 0
}

impl<const N: usize> Tags<N> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        forall|k: int| 0 <= k < N && !marked(self.present, k as usize) ==> #[trigger] self.values@[k] == 0
    }

    pub closed spec fn value(self, key: usize) -> Option<usize> {
        if key < N && marked(self.present, key) { Some(self.values@[key as int]) } else { None }
    }

    pub fn read(mut pairs: Pairs) -> (r: Self)
        ensures N <= 64 ==> forall|key: usize| key < N ==> #[trigger] r.value(key) == pairs.last(key),
    {
        let mut present: u64 = 0;
        let mut values = [0usize; N];
        let ghost all = pairs;
        proof {
            assert forall|k: usize| !#[trigger] marked(0, k) by {
                let b = k as u64 & 63;
                assert((0u64 >> b) & 1 == 0) by (bit_vector);
            }
        }
        while let Some((key, value)) = pairs.next()
            invariant_except_break
                N <= 64 ==> forall|k: usize| #![trigger all.last(k)] #![trigger pairs.last(k)] k < N ==> all.last(k) == match pairs.last(k) {
                    Some(x) => Some(x),
                    None => if marked(present, k) { Some(values@[k as int]) } else { None },
                },
            invariant
                forall|k: int| 0 <= k < N && !marked(present, k as usize) ==> #[trigger] values@[k] == 0,
            ensures
                N <= 64 ==> forall|k: usize| #![trigger all.last(k)] k < N ==> all.last(k)
                    == if marked(present, k) { Some(values@[k as int]) } else { None },
            decreases pairs.left(),
        {
            let ghost before = present;
            if key < N {
                values[key] = value;
                let bit = key as u64 & 63;
                assert(bit < 64) by (bit_vector) requires bit == key as u64 & 63;
                present |= 1u64 << bit;
                proof {
                    assert forall|k: usize| #[trigger] marked(present, k) <==> (k as u64 & 63) == bit || marked(before, k) by {
                        let b = k as u64 & 63;
                        assert(b < 64) by (bit_vector) requires b == k as u64 & 63;
                        marks(before, bit, b);
                    }
                    if N <= 64 {
                        assert forall|k: usize| k < 64 implies #[trigger] (k as u64 & 63) == k by {
                            let w = k as u64;
                            assert(w & 63 == w) by (bit_vector) requires w < 64;
                        }
                    }
                }
            }
        }
        Tags { present, values }
    }

    #[inline(always)]
    pub fn get(&self, key: usize) -> (r: usize)
        ensures r == (match self.value(key) { Some(v) => v, None => 0 }),
    {
        proof { use_type_invariant(self); }
        if key < N { self.values[key] } else { 0 }
    }

    #[inline(always)]
    pub fn has(&self, key: usize) -> (r: bool)
        ensures r == self.value(key) is Some,
    {
        let bit = key as u64 & 63;
        assert(bit < 64) by (bit_vector) requires bit == key as u64 & 63;
        key < N && (self.present >> bit) & 1 != 0
    }
}

/// Words of memory, taken from the front or from the back.
#[allow(dead_code)] // The ghost fields.
pub struct Words {
    at: *const usize,
    i: usize,
    n: usize,
    all: Ghost<int>,
    row: Tracked<&'static Row<usize>>,
}

impl Words {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.row@.holds(self.at, self.all@) && self.i <= self.n <= self.all@
    }

    pub closed spec fn left(self) -> nat {
        (self.n - self.i) as nat
    }

    /// # Safety
    /// The precondition: these `bytes` bytes are there, from a multiple of eight on,
    /// and nobody changes them while the cursor is used.
    #[inline(always)]
    pub unsafe fn new(at: *const usize, bytes: usize) -> (r: Self)
        requires given(at, bytes),
        ensures r.left() == bytes / 8,
    {
        let row = unsafe { words(at, bytes) };
        let n = bytes / 8;
        Self { at, i: 0, n, all: Ghost(n as int), row }
    }

    #[inline(always)]
    pub fn next(&mut self) -> (r: Option<usize>)
        ensures
            r is Some <==> old(self).left() > 0,
            r is Some ==> final(self).left() == old(self).left() - 1,
            r is None ==> *final(self) == *old(self),
    {
        proof { use_type_invariant(&*self); }
        if self.i >= self.n { return None; }
        let word = get(self.at, self.i, Ghost(self.all@), Tracked(self.row.borrow()));
        self.i += 1;
        Some(word)
    }

    #[inline(always)]
    pub fn next_back(&mut self) -> (r: Option<usize>)
        ensures r is Some ==> final(self).left() < old(self).left(),
    {
        proof { use_type_invariant(&*self); }
        if self.i >= self.n { return None; }
        let word = get(self.at, self.n - 1, Ghost(self.all@), Tracked(self.row.borrow()));
        self.n -= 1;
        Some(word)
    }
}

/// One relocation of a table.
#[derive(Clone, Copy)]
pub struct Entry {
    pub offset: usize,
    pub info: usize,
    /// None when the addend is stored at the target, as in REL tables.
    pub addend: Option<usize>,
}

/// A REL table, or a RELA table, whose entries have an addend.
pub struct Relocations {
    words: Words,
    addends: bool,
}

impl Relocations {
    pub closed spec fn left(self) -> nat {
        self.words.left()
    }

    /// # Safety
    /// The precondition, as for `Words::new`: none of its relocations changes the
    /// table.
    #[inline(always)]
    pub unsafe fn new(at: *const usize, bytes: usize, addends: bool) -> Self
        requires given(at, bytes),
    {
        Self { words: unsafe { Words::new(at, bytes) }, addends }
    }

    /// The next whole entry.
    #[inline(always)]
    pub fn next(&mut self) -> (r: Option<Entry>)
        ensures r is Some ==> final(self).left() < old(self).left(),
    {
        let offset = self.words.next()?;
        let info = self.words.next()?;
        if !self.addends { return Some(Entry { offset, info, addend: None }); }
        let addend = self.words.next()?;
        Some(Entry { offset, info, addend: Some(addend) })
    }
}

/// Program headers in memory, `step` bytes from one to the next.
#[allow(dead_code)] // The ghost fields.
pub struct Headers<'a> {
    at: *const u8,
    next: usize,
    left: usize,
    step: usize,
    n: Ghost<int>,
    row: Tracked<&'a Row<u8>>,
}

/// Whether `count` headers from byte `from` on are in `n` bytes.
pub open spec fn headers_fit(from: int, count: int, step: int, n: int) -> bool {
    count > 0 ==> from + (count - 1) * step + HEADER <= n
}

/// So many headers can be here, `step` bytes apart.
pub open spec fn headed(at: usize, count: usize, step: usize) -> bool {
    count > 0 ==> at != 0 && at + (count - 1) * step + HEADER <= usize::MAX
}

impl<'a> Headers<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.row@.holds(self.at, self.n@)
        &&& headers_fit(self.next as int, self.left as int, self.step as int, self.n@)
    }

    pub closed spec fn rest(self) -> nat {
        self.left as nat
    }

    /// The headers of an object in memory.
    ///
    /// # Safety
    /// They are there, and nobody changes them while the cursor is used.
    #[inline(always)]
    pub unsafe fn of_image(at: *const Phdr, count: usize, step: usize) -> Self
        requires headed(at@.addr, count, step),
    {
        let (n, row) = unsafe { headers(at as *const u8, count, step) };
        Self { at: at as *const u8, next: 0, left: count, step, n, row }
    }

    #[inline(always)]
    pub fn next(&mut self) -> (r: Option<Phdr>)
        ensures r is Some ==> final(self).rest() < old(self).rest(),
    {
        proof { use_type_invariant(&*self); }
        if self.left == 0 { return None; }
        proof {
            let (left, step) = (self.left as int, self.step as int);
            assert((left - 1) * step == step + (left - 2) * step) by (nonlinear_arith);
            assert(0 <= (left - 1) * step) by (nonlinear_arith) requires left >= 1, step >= 0;
            assert(left >= 2 ==> 0 <= (left - 2) * step) by (nonlinear_arith) requires step >= 0;
        }
        let header = read_header(self.at, self.next, Ghost(self.n@), Tracked(self.row.borrow()));
        self.left -= 1;
        if self.left > 0 { self.next += self.step; }
        Some(header)
    }
}

/// # Safety
/// As for `Pairs::new`.
#[verifier::external_body]
#[inline(always)]
unsafe fn vector(at: *const usize) -> (r: (Ghost<int>, Tracked<&'static Row<usize>>))
    requires ended(at),
    ensures
        0 <= r.0@ <= usize::MAX / 16, r.1@.holds(at, 2 * r.0@ + 1), r.1@.at(2 * r.0@) == 0,
{
    let _ = at;
    (Ghost::assume_new(), Tracked::assume_new())
}

/// # Safety
/// As for `assign`.
#[verifier::external_body]
#[inline(always)]
unsafe fn vector_mut<'a>(at: *mut usize) -> (r: (Ghost<int>, Tracked<&'a mut Row<usize>>))
    requires lent(at),
    ensures
        0 <= r.0@ <= usize::MAX / 16, r.1@.holds(at as *const usize, 2 * r.0@ + 1), r.1@.at(2 * r.0@) == 0,
{
    let _ = at;
    (Ghost::assume_new(), Tracked::assume_new())
}

/// A count of zero, the two nulls and a first tag can be here.
pub open spec fn stacked(at: *const usize) -> bool {
    at@.addr != 0 && at@.addr % 8 == 0 && at@.addr + 32 <= usize::MAX
}

/// The stack up to the first word of the auxiliary vector.
///
/// # Safety
/// As for `auxiliary` or `Arguments::new`.
#[verifier::external_body]
#[inline(always)]
unsafe fn process(at: *const usize) -> (r: (Ghost<int>, Tracked<Row<usize>>))
    requires stacked(at),
    ensures r.1@.holds(at, r.0@), r.1@.at(0) + 2 < r.0@ - 1, r.0@ <= usize::MAX, r.1@.at(r.0@ - 2) == 0,
{
    let _ = at;
    (Ghost::assume_new(), Tracked::assume_new())
}

/// # Safety
/// As for `Words::new`.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn words(at: *const usize, bytes: usize) -> (r: Tracked<&'static Row<usize>>)
    requires given(at, bytes),
    ensures r@.holds(at, bytes as int / 8),
{
    let _ = (at, bytes);
    Tracked::assume_new()
}

/// # Safety
/// As for `Headers::of_image`.
#[verifier::external_body]
#[inline(always)]
unsafe fn headers<'a>(at: *const u8, count: usize, step: usize) -> (r: (Ghost<int>, Tracked<&'a Row<u8>>))
    requires headed(at@.addr, count, step),
    ensures r.1@.holds(at, r.0@), headers_fit(0, count as int, step as int, r.0@),
{
    let _ = (at, count, step);
    (Ghost::assume_new(), Tracked::assume_new())
}

/// The eight integers of a program header, at any alignment.
#[inline(always)]
fn read_header(at: *const u8, i: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&Row<u8>>) -> (r: Phdr)
    requires row.holds(at, n), i + HEADER <= n, n <= usize::MAX,
    ensures written(r, *row, i as int),
{
    Phdr {
        kind: load_half(at, i, Ghost(n), Tracked(row)),
        flags: load_half(at, i + 4, Ghost(n), Tracked(row)),
        offset: load(at, i + 8, Ghost(n), Tracked(row)),
        vaddr: load(at, i + 16, Ghost(n), Tracked(row)),
        paddr: load(at, i + 24, Ghost(n), Tracked(row)),
        filesz: load(at, i + 32, Ghost(n), Tracked(row)),
        memsz: load(at, i + 40, Ghost(n), Tracked(row)),
        align: load(at, i + 48, Ghost(n), Tracked(row)),
    }
}

}
const _: () = assert!(size_of::<Phdr>() == HEADER);
