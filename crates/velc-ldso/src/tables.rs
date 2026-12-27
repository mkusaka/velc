//! The symbol, string, hash and version tables of an object, and searches in
//! them.
//!
//! musl reads these tables of a mapped file without a check, and so does this
//! linker: `Image::describes` says exactly what a file has to keep. Verus proves
//! that a search of such tables reads only cells that they have, that it ends,
//! and that a symbol which is found has the wanted name.
#![allow(unused_braces)] // `global` puts them there.
#[cfg(verus_keep_ghost)]
use super::memory::place;
use super::memory::{Row, cell, get, same};
use super::plan;
use core::ffi::c_char;
use core::ptr;
use vstd::prelude::*;

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Image;

verus! {

global size_of usize == 8;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Sym {
    pub name: u32,
    pub info: u8,
    pub other: u8,
    pub shndx: u16,
    pub value: usize,
    pub size: usize,
}

pub const STT_TLS: u8 = 6;

/// NOTYPE, OBJECT, FUNC, COMMON or TLS; GLOBAL, WEAK or GNU_UNIQUE.
pub open spec fn exported(s: Sym) -> bool {
    let kind = s.info & 15;
    let bind = s.info >> 4;
    &&& kind == 0 || kind == 1 || kind == 2 || kind == 5 || kind == 6
    &&& bind == 1 || bind == 2 || bind == 10
}

impl Sym {
    pub fn kind(&self) -> (r: u8)
        ensures r == self.info & 15, r < 16,
    {
        let info = self.info;
        assert(info & 15 < 16) by (bit_vector);
        info & 15
    }

    pub fn bind(&self) -> (r: u8)
        ensures r == self.info >> 4, r < 16,
    {
        let info = self.info;
        assert(info >> 4 < 16) by (bit_vector);
        info >> 4
    }

    /// No search for the name: a local symbol. A build with `velc_protected_local`
    /// also takes the object's own protected function; musl searches all objects.
    #[inline(always)]
    pub fn own(&self, protected: bool) -> (r: bool)
        ensures r == (self.info >> 4 == 0
            || protected && self.info & 15 == 2 && self.other & 3 == 3 && 0 < self.shndx < 0xff00),
    {
        self.bind() == 0 || protected && self.kind() == 2 && self.other & 3 == 3 && self.shndx != 0 && self.shndx < 0xff00
    }

    pub fn visible(&self) -> (r: bool)
        ensures r == exported(*self),
    {
        let (kind, bind) = (self.kind() as u32, self.bind() as u32);
        assert(kind < 16 ==> ((0x67u32 >> kind) & 1 != 0 <==>
            kind == 0 || kind == 1 || kind == 2 || kind == 5 || kind == 6)) by (bit_vector);
        assert(bind < 16 ==> ((0x406u32 >> bind) & 1 != 0 <==> bind == 1 || bind == 2 || bind == 10)) by (bit_vector);
        (0x67u32 >> kind) & 1 != 0 && (0x406u32 >> bind) & 1 != 0
    }
}

/// Where the tables of an object are. A table that it does not have is null.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Tables {
    pub syms: *const Sym,
    pub strings: *const u8,
    pub hash: *const u32,
    pub ghash: *const u32,
    pub versym: *const i16,
}

/// The least that `Image::describes` speaks of can be here: a zero in the string
/// table, the counts and one bucket of the System V table, and the head of the GNU
/// table with one word of its filter and one bucket.
pub open spec fn placed(t: Tables) -> bool {
    &&& 0 < t.strings@.addr < usize::MAX
    &&& t.hash@.addr != 0 ==> t.hash@.addr % 4 == 0 && t.hash@.addr + 12 <= usize::MAX
    &&& t.ghash@.addr != 0 ==> t.ghash@.addr % 8 == 0 && t.ghash@.addr + 28 <= usize::MAX
}

/// The right to read the tables of an object, and how large they are.
#[cfg(verus_keep_ghost)]
pub tracked struct Image {
    pub tracked syms: Row<Sym>,
    pub tracked strings: Row<u8>,
    pub tracked hash: Row<u32>,
    pub tracked ghash: Row<u32>,
    pub tracked bloom: Row<u64>,
    pub tracked versym: Row<i16>,
    /// Number of symbols, bytes of strings, cells of the two hash tables.
    pub ghost count: int,
    pub ghost bytes: int,
    pub ghost cells: int,
    pub ghost gcells: int,
    /// The symbols on the chains of the System V table, and what falls along
    /// each chain.
    pub ghost linked: spec_fn(int) -> bool,
    pub ghost rank: spec_fn(int) -> nat,
    /// The last symbol of the GNU chain that starts at a symbol.
    pub ghost end: spec_fn(int) -> int,
}

/// Buckets of a table; one is read even if it says that it has none.
pub open spec fn buckets(n: u32) -> int {
    if n == 0 { 1 } else { n as int }
}

#[cfg(verus_keep_ghost)]
impl Image {
    /// What musl takes for granted about a file, and this linker with it.
    pub open spec fn describes(self, t: Tables) -> bool {
        &&& self.named(t)
        &&& t.hash@.addr != 0 ==> self.sysv(t)
        &&& t.ghash@.addr != 0 ==> self.gnu(t)
    }

    /// The names of all symbols are strings of the string table.
    pub open spec fn named(self, t: Tables) -> bool {
        &&& 0 <= self.count <= 0x1_0000_0000
        &&& self.syms.holds(t.syms, self.count)
        &&& self.strings.text(t.strings, self.bytes)
        &&& forall|i: int| 0 <= i < self.count ==> (#[trigger] self.syms.at(i)).name < self.bytes
        &&& t.versym@.addr != 0 ==> self.versym.holds(t.versym, self.count)
    }

    /// Every number on a chain of the System V table is one of a symbol, and no
    /// chain comes back to one of its symbols.
    pub open spec fn sysv(self, t: Tables) -> bool {
        let n = self.hash.at(0);
        &&& self.hash.holds(t.hash, self.cells)
        &&& 2 + buckets(n) <= self.cells && 2 + n + self.hash.at(1) <= self.cells
        &&& self.hash.at(1) <= self.count
        &&& forall|b: int| 2 <= b < 2 + buckets(n) ==> #[trigger] self.hash.at(b) == 0 || (self.linked)(self.hash.at(b) as int)
        &&& forall|i: int| #[trigger] (self.linked)(i) ==> 0 < i < self.hash.at(1) && {
            let next = self.hash.at(2 + n + i) as int;
            next == 0 || (self.linked)(next) && (self.rank)(next) < (self.rank)(i)
        }
    }

    /// Cell of the GNU table with the first bucket, and with the first hash.
    pub open spec fn first_bucket(self) -> int {
        4 + 2 * self.ghash.at(2)
    }

    pub open spec fn first_hash(self) -> int {
        self.first_bucket() + self.ghash.at(0)
    }

    /// A symbol number in the GNU table is zero or starts a chain, whose last
    /// hash has the lowest bit.
    pub open spec fn starts(self, i: u32) -> bool {
        i != 0 ==> {
            let last = (self.end)(i as int);
            let at = self.first_hash() + last - self.ghash.at(1);
            &&& self.ghash.at(1) <= i <= last < self.count
            &&& at < self.gcells && self.ghash.at(at) & 1 != 0
        }
    }

    pub open spec fn gnu(self, t: Tables) -> bool {
        &&& self.ghash.holds(t.ghash, self.gcells)
        &&& self.ghash.at(2) > 0
        &&& self.bloom.holds(place(t.ghash, 4) as *const u64, self.ghash.at(2) as int)
        &&& self.first_bucket() + buckets(self.ghash.at(0)) <= self.gcells
        &&& forall|b: int| self.first_bucket() <= b < self.first_bucket() + buckets(self.ghash.at(0)) ==>
            #[trigger] self.starts(self.ghash.at(b))
    }

    /// Symbol `i` is one of the object, has the name, and has a version that
    /// may be used without naming it.
    pub open spec fn matches(self, t: Tables, i: int, name: Row<u8>) -> bool {
        &&& 0 < i < self.count
        &&& self.strings.same(self.syms.at(i).name as int, name, 0)
        &&& t.versym@.addr != 0 ==> self.versym.at(i) >= 0
    }
}

#[inline(always)]
fn eligible(t: &Tables, i: usize, name: *const u8, Ghost(n): Ghost<int>, Tracked(text): Tracked<&Row<u8>>,
    Tracked(image): Tracked<&Image>) -> (r: bool)
    requires image.named(*t), 0 < i < image.count, text.text(name, n),
    ensures r == image.matches(*t, i as int, *text),
{
    if t.versym.addr() != 0 && get(t.versym, i, Ghost(image.count), Tracked(&image.versym)) < 0 { return false; }
    let symbol = get(t.syms, i, Ghost(image.count), Tracked(&image.syms));
    same(t.strings, symbol.name as usize, Ghost(image.bytes), Tracked(&image.strings), name, 0, Ghost(n), Tracked(text))
}

/// Number of the symbol in the System V table, or zero.
fn by_sysv(t: &Tables, h: u32, name: *const u8, Ghost(n): Ghost<int>, Tracked(text): Tracked<&Row<u8>>,
    Tracked(image): Tracked<&Image>) -> (r: usize)
    requires image.describes(*t), text.text(name, n),
    ensures r != 0 ==> image.matches(*t, r as int, *text),
{
    if t.hash.addr() == 0 { return 0; }
    let count = get(t.hash, 0, Ghost(image.cells), Tracked(&image.hash));
    let bucket = h.checked_rem(count).unwrap_or(0) as usize;
    proof {
        if count > 0 { vstd::arithmetic::div_mod::lemma_mod_bound(h as int, count as int); }
        assert(count != 0 ==> bucket < count);
    }
    let mut i = get(t.hash, 2 + bucket, Ghost(image.cells), Tracked(&image.hash)) as usize;
    while i != 0
        invariant
            image.describes(*t), text.text(name, n), t.hash@.addr != 0, count == image.hash.at(0),
            i == 0 || (image.linked)(i as int),
        decreases if i == 0 { 0 } else { (image.rank)(i as int) + 1 },
    {
        if eligible(t, i, name, Ghost(n), Tracked(text), Tracked(image)) { return i; }
        i = get(t.hash, 2 + count as usize + i, Ghost(image.cells), Tracked(&image.hash)) as usize;
    }
    0
}

/// Number of the symbol in the GNU table, or zero.
fn by_gnu(t: &Tables, h: u32, name: *const u8, Ghost(n): Ghost<int>, Tracked(text): Tracked<&Row<u8>>,
    Tracked(image): Tracked<&Image>) -> (r: usize)
    requires image.describes(*t), t.ghash@.addr != 0, text.text(name, n),
    ensures r != 0 ==> image.matches(*t, r as int, *text),
{
    let g = t.ghash;
    let ghost cells = image.gcells;
    let count = get(g, 0, Ghost(cells), Tracked(&image.ghash));
    let first = get(g, 1, Ghost(cells), Tracked(&image.ghash));
    let words = get(g, 2, Ghost(cells), Tracked(&image.ghash));
    let shift = get(g, 3, Ghost(cells), Tracked(&image.ghash));
    let bloom = cell(g, 4, Ghost(cells), Tracked(&image.ghash)) as *const u64;
    let at = (h / 64) & (words - 1);
    proof {
        let (x, w) = (h / 64, words);
        assert(w > 0 ==> x & sub(w, 1) < w) by (bit_vector);
    }
    let word = get(bloom, at as usize, Ghost(words as int), Tracked(&image.bloom));
    let (one, two) = (h & 63, h.wrapping_shr(shift) & 63);
    proof {
        let other = h.wrapping_shr(shift);
        assert(h & 63 < 64 && other & 63 < 64) by (bit_vector);
    }
    if (word >> one) & (word >> two) & 1 == 0 { return 0; }
    let bucket = h.checked_rem(count).unwrap_or(0) as usize;
    proof {
        if count > 0 { vstd::arithmetic::div_mod::lemma_mod_bound(h as int, count as int); }
        assert(count != 0 ==> bucket < count);
    }
    let table = 4 + words as usize * 2;
    let start = get(g, table + bucket, Ghost(cells), Tracked(&image.ghash));
    if start == 0 { return 0; }
    proof {
        assert(table == image.first_bucket());
        assert(image.starts(image.ghash.at(table + bucket)));
    }
    let hashes = table + count as usize;
    let mut i = start;
    loop
        invariant
            image.describes(*t), text.text(name, n), t.ghash@.addr != 0, start != 0, image.starts(start),
            start <= i <= (image.end)(start as int), cells == image.gcells, first == image.ghash.at(1),
            hashes == image.first_hash(), g == t.ghash,
        decreases (image.end)(start as int) - i,
    {
        let other = get(g, hashes + (i - first) as usize, Ghost(cells), Tracked(&image.ghash));
        if (h | 1) == (other | 1) && eligible(t, i as usize, name, Ghost(n), Tracked(text), Tracked(image)) {
            return i as usize;
        }
        if other & 1 != 0 { return 0; }
        i += 1;
    }
}

/// How many symbols there are, from whichever hash table exists.
fn symbol_count(t: &Tables, Tracked(image): Tracked<&Image>) -> (r: usize)
    requires image.describes(*t),
    ensures r <= image.count,
{
    if t.hash.addr() != 0 { return get(t.hash, 1, Ghost(image.cells), Tracked(&image.hash)) as usize; }
    if t.ghash.addr() == 0 { return 0; }
    let g = t.ghash;
    let ghost cells = image.gcells;
    let count = get(g, 0, Ghost(cells), Tracked(&image.ghash)) as usize;
    let first = get(g, 1, Ghost(cells), Tracked(&image.ghash));
    let table = 4 + get(g, 2, Ghost(cells), Tracked(&image.ghash)) as usize * 2;
    let mut last: u32 = 0;
    let mut b: usize = 0;
    while b < count
        invariant
            image.describes(*t), t.ghash@.addr != 0, g == t.ghash, cells == image.gcells,
            count == image.ghash.at(0), table == image.first_bucket(), image.starts(last),
        decreases count - b,
    {
        let start = get(g, table + b, Ghost(cells), Tracked(&image.ghash));
        proof { assert(image.starts(image.ghash.at(table + b))); }
        if start > last { last = start; }
        b += 1;
    }
    if last == 0 { return 0; }
    let ghost start = last;
    let hashes = table + count;
    while get(g, hashes + (last - first) as usize, Ghost(cells), Tracked(&image.ghash)) & 1 == 0
        invariant
            image.describes(*t), t.ghash@.addr != 0, g == t.ghash, cells == image.gcells,
            hashes == image.first_hash(), first == image.ghash.at(1), start != 0, image.starts(start),
            start <= last <= (image.end)(start as int),
        decreases (image.end)(start as int) - last,
    {
        last += 1;
    }
    last as usize + 1
}

/// A symbol that covers or precedes an address: one that can be found from
/// outside, with an address of its own.
pub open spec fn located(image: Image, base: usize, at: usize, i: int) -> bool {
    let s = image.syms.at(i);
    let here = base.wrapping_add(s.value);
    s.value != 0 && exported(s) && 0 < here <= at
}

/// The tables of an object of which somebody promised that musl could search
/// them. The searches ask for nothing more.
#[allow(dead_code)] // The ghost fields.
pub struct Readable<'a> {
    t: &'a Tables,
    image: Tracked<&'a Image>,
}

impl<'a> Readable<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.image@.describes(*self.t)
    }

    pub closed spec fn tables(self) -> Tables {
        *self.t
    }

    pub closed spec fn image(self) -> Image {
        *self.image@
    }

    /// # Safety
    /// The object was mapped by the kernel or by this linker and is still there.
    /// Its file keeps what `Image::describes` says, and nobody writes to its
    /// tables.
    #[inline(always)]
    pub unsafe fn new(t: &'a Tables) -> (r: Self)
        requires placed(*t),
        ensures r.tables() == *t,
    {
        let image = unsafe { image(t) };
        Self { t, image }
    }

    /// The last symbol at or before an address, and where it starts.
    pub fn nearest(&self, base: usize, at: usize) -> (r: Option<(Sym, usize)>)
        ensures r matches Some(found) ==> {
            &&& found.1 == base.wrapping_add(found.0.value)
            &&& exists|i: int| 0 <= i < self.image().count && #[trigger] located(self.image(), base, at, i)
                && self.image().syms.at(i) == found.0
        },
    {
        proof { use_type_invariant(self); }
        let t = self.t;
        let tracked image = *self.image.borrow();
        assert(*image == self.image() && *t == self.tables());
        let count = symbol_count(t, Tracked(image));
        let mut best: Option<(Sym, usize)> = None;
        let mut i: usize = 0;
        while i < count
            invariant
                image.describes(*t), i <= count <= image.count, *image == self.image(),
                best matches Some(found) ==> {
                    &&& found.1 == base.wrapping_add(found.0.value)
                    &&& exists|j: int| 0 <= j < image.count && #[trigger] located(*image, base, at, j)
                        && image.syms.at(j) == found.0
                },
            decreases count - i,
        {
            let s = get(t.syms, i, Ghost(image.count), Tracked(&image.syms));
            let start = match best { Some(found) => found.1, None => 0 };
            let here = base.wrapping_add(s.value);
            if s.value != 0 && here <= at && here > start && s.visible() {
                proof { assert(located(*image, base, at, i as int)); }
                best = Some((s, here));
                if here == at { return best; }
            }
            i += 1;
        }
        best
    }

    /// The definition in these tables, or null. `defined` rejects undefined
    /// entries that carry a canonical address.
    pub fn find(&self, wanted: &Wanted, defined: bool) -> (r: *const Sym)
        ensures r@.addr != 0 ==> exists|i: int| {
            &&& #[trigger] self.image().matches(self.tables(), i, wanted.text().row())
            &&& r as *mut Sym == place(self.tables().syms, i)
            &&& exported(self.image().syms.at(i)) && (defined ==> self.image().syms.at(i).shndx != 0)
        },
    {
        proof {
            use_type_invariant(self);
            use_type_invariant(&wanted.text);
        }
        let t = self.t;
        let tracked image = *self.image.borrow();
        assert(*image == self.image() && *t == self.tables());
        let name = wanted.text.at;
        let ghost n = wanted.text.n@;
        let tracked text = *wanted.text.row.borrow();
        assert(*text == wanted.text().row());
        let i = if t.ghash.addr() == 0 {
            by_sysv(t, wanted.sysv, name, Ghost(n), Tracked(text), Tracked(image))
        } else {
            by_gnu(t, wanted.gnu, name, Ghost(n), Tracked(text), Tracked(image))
        };
        if i == 0 { return ptr::null(); }
        let at = cell(t.syms, i, Ghost(image.count), Tracked(&image.syms));
        let s = get(t.syms, i, Ghost(image.count), Tracked(&image.syms));
        let tls = s.kind() == STT_TLS;
        if s.shndx == 0 && (defined || tls) || s.value == 0 && !tls || !s.visible() { return ptr::null(); }
        proof { assert(image.matches(*t, i as int, *text)); }
        at
    }
}
impl Tables {
    /// The address of a string of the string table.
    #[inline(always)]
    pub fn string(&self, offset: usize) -> *const c_char {
        self.strings.with_addr(self.strings.addr().wrapping_add(offset)) as *const c_char
    }
}

/// Besides, symbol `i` can be here.
pub open spec fn reaches(t: Tables, i: int) -> bool {
    &&& placed(t) && 0 <= i < 0x1_0000_0000
    &&& t.syms@.addr != 0 && t.syms@.addr as int % vstd::layout::align_of::<Sym>() as int == 0
    &&& t.syms@.addr + (i + 1) * vstd::layout::size_of::<Sym>() <= usize::MAX
}

/// Symbol `i`, where it is, and its name.
///
/// # Safety
/// As for `Readable::new`, and a relocation of the file names the symbol: musl takes
/// for granted that the symbol table has it.
#[inline(always)]
pub unsafe fn symbol(t: &Tables, i: usize) -> (*const Sym, Sym, *const c_char)
    requires reaches(*t, i as int),
{
    let Tracked(image) = unsafe { image_with(t, i) };
    let at = cell(t.syms, i, Ghost(image.count), Tracked(&image.syms));
    let s = get(t.syms, i, Ghost(image.count), Tracked(&image.syms));
    let name = cell(t.strings, s.name as usize, Ghost(image.bytes), Tracked(&image.strings));
    (at, s, name as *const c_char)
}

/// # Safety
/// As for `symbol`.
#[verifier::external_body]
#[inline(always)]
unsafe fn image_with<'a>(t: &Tables, i: usize) -> (r: Tracked<&'a Image>)
    requires reaches(*t, i as int),
    ensures r@.describes(*t), i < r@.count,
{
    let _ = (t, i);
    Tracked::assume_new()
}

/// The hashes of the first `k` bytes of a text.
pub open spec fn gnu_hash(name: Row<u8>, k: int) -> int
    decreases k,
{
    if k <= 0 { 5381 } else { (33 * gnu_hash(name, k - 1) + name.at(k - 1)) % 0x1_0000_0000 }
}

/// A C string of which somebody promised that it is one.
#[allow(dead_code)] // The ghost fields.
#[derive(Clone, Copy)]
pub struct Text<'a> {
    at: *const u8,
    n: Ghost<int>,
    row: Tracked<&'a Row<u8>>,
}

impl<'a> Text<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.row@.text(self.at, self.n@)
    }

    pub closed spec fn row(self) -> Row<u8> {
        *self.row@
    }

    /// # Safety
    /// It is a C string, and nobody changes it while this is used.
    #[inline(always)]
    #[allow(clippy::unnecessary_cast)] // The sign of c_char differs.
    pub unsafe fn new(at: *const c_char) -> Self
        requires 0 < at@.addr < usize::MAX,
    {
        let at = at as *const u8;
        let (n, row) = unsafe { string(at) };
        Self { at, n, row }
    }

    /// Whether the other string is equal.
    #[inline(always)]
    pub fn equals(&self, other: &Text) -> (r: bool)
        ensures r == self.row().same(0, other.row(), 0),
    {
        proof {
            use_type_invariant(self);
            use_type_invariant(other);
        }
        same(self.at, 0, self.n, self.row, other.at, 0, other.n, other.row)
    }
}

/// The name that is wanted, with both of its hashes.
pub struct Wanted<'a> {
    text: Text<'a>,
    gnu: u32,
    sysv: u32,
}

impl<'a> Wanted<'a> {
    pub closed spec fn text(self) -> Text<'a> {
        self.text
    }

    pub closed spec fn gnu(self) -> u32 {
        self.gnu
    }

    pub fn new(string: Text<'a>) -> (r: Self)
        ensures
            r.text() == string,
            exists|k: int| 0 <= k && string.row().at(k) == 0 && #[trigger] gnu_hash(string.row(), k) == r.gnu(),
    {
        proof { use_type_invariant(&string); }
        let name = string.at;
        let ghost n = string.n@;
        let tracked text = *string.row.borrow();
        assert(*text == string.row());
        let mut sysv: u32 = 0;
        let mut i: usize = 0;
        loop
            invariant text.text(name, n), i < n, n <= usize::MAX,
            decreases n - i,
        {
            let c = get(name, i, Ghost(n), Tracked(text));
            if c == 0 { break; }
            sysv = plan::sysv_step(sysv, c);
            i += 1;
        }
        let mut gnu: u32 = 5381;
        let mut i: usize = 0;
        loop
            invariant text.text(name, n), i < n, n <= usize::MAX, gnu == gnu_hash(*text, i as int),
            ensures text.at(i as int) == 0,
            decreases n - i,
        {
            let c = get(name, i, Ghost(n), Tracked(text));
            if c == 0 { break; }
            gnu = plan::gnu_step(gnu, c);
            i += 1;
        }
        Self { text: string, gnu, sysv }
    }
}

/// Length of a name without the `64` at its end, if the whole has two to 18 bytes.
fn stem(name: *const u8, Ghost(n): Ghost<int>, Tracked(text): Tracked<&Row<u8>>) -> (r: Option<usize>)
    requires text.text(name, n),
    ensures r matches Some(k) ==> k + 2 < n && text.at(k as int) == 54 && text.at(k + 1) == 52 && text.at(k + 2) == 0
        && forall|j: int| 0 <= j < k ==> #[trigger] text.at(j) != 0,
{
    let mut k: usize = 0;
    while k < 18 && get(name, k, Ghost(n), Tracked(text)) != 0
        invariant text.text(name, n), k < n, k <= 18, forall|j: int| 0 <= j < k ==> #[trigger] text.at(j) != 0,
        decreases 18 - k,
    {
        k += 1;
    }
    if k < 2 || get(name, k, Ghost(n), Tracked(text)) != 0 { return None; }
    if get(name, k - 2, Ghost(n), Tracked(text)) != b'6' || get(name, k - 1, Ghost(n), Tracked(text)) != b'4' {
        return None;
    }
    Some(k - 2)
}

/// The entry at `at` has `k` bytes, and the name is these with `64` after them.
pub open spec fn listed(list: Seq<u8>, at: int, name: Row<u8>, k: int) -> bool {
    &&& 0 < k && 0 <= at && at + k < list.len() && list[at + k] == 0
    &&& name.at(k) == 54 && name.at(k + 1) == 52 && name.at(k + 2) == 0
    &&& forall|j: int| 0 <= j < k ==> #[trigger] list[at + j] == name.at(j)
}

/// Where a list of strings has the name without the `64` at its end. The list
/// ends with an empty string.
pub fn without64(list: &[u8], string: &Text) -> (r: Option<usize>)
    ensures r is Some ==> exists|k: int| #[trigger] listed(list@, r->0 as int, string.row(), k),
{
    proof { use_type_invariant(string); }
    let name = string.at;
    let ghost n = string.n@;
    let tracked text = *string.row.borrow();
    assert(*text == string.row());
    let k = stem(name, Ghost(n), Tracked(text))?;
    let mut at: usize = 0;
    while at < list.len() && list[at] != 0
        invariant text.text(name, n), k + 2 < n, *text == string.row(),
            text.at(k as int) == 54 && text.at(k + 1) == 52 && text.at(k + 2) == 0,
            forall|j: int| 0 <= j < k ==> #[trigger] text.at(j) != 0,
        decreases list.len() - at,
    {
        let ghost entry = at;
        let mut i: usize = 0;
        while i < k && at < list.len() && list[at] == get(name, i, Ghost(n), Tracked(text))
            invariant text.text(name, n), k + 2 < n, i <= k, at == entry + i, entry < list.len(), at <= list.len(),
                list@[entry as int] != 0, text.at(k as int) == 54 && text.at(k + 1) == 52 && text.at(k + 2) == 0,
                forall|j: int| 0 <= j < k ==> #[trigger] text.at(j) != 0,
                forall|j: int| 0 <= j < i ==> #[trigger] list@[entry + j] == text.at(j),
            decreases k - i,
        {
            i += 1;
            at += 1;
        }
        // The first byte of an entry is not zero, so the stem is not empty here.
        if i == k && at < list.len() && list[at] == 0 {
            let r = Some(at - k);
            proof {
                assert(listed(list@, entry as int, *text, k as int));
                assert(r->0 == entry);
            }
            return r;
        }
        while at < list.len() && list[at] != 0
            invariant entry <= at <= list.len(), entry < list.len(), at > entry || list@[at as int] != 0,
            ensures at > entry,
            decreases list.len() - at,
        {
            at += 1;
        }
        if at < list.len() { at += 1; }
    }
    None
}

/// # Safety
/// As for `Readable::new`.
#[verifier::external_body]
#[inline(always)]
unsafe fn image<'a>(t: &Tables) -> (r: Tracked<&'a Image>)
    requires placed(*t),
    ensures r@.describes(*t),
{
    let _ = t;
    Tracked::assume_new()
}

/// A C string, with the zero byte at its end.
///
/// # Safety
/// As for `Text::new`.
#[verifier::external_body]
#[inline(always)]
unsafe fn string<'a>(p: *const u8) -> (r: (Ghost<int>, Tracked<&'a Row<u8>>))
    requires 0 < p@.addr < usize::MAX,
    ensures r.1@.text(p, r.0@),
{
    let _ = p;
    (Ghost::assume_new(), Tracked::assume_new())
}

}
