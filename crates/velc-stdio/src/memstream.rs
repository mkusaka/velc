//! Streams over memory: a fixed area, a growing string of bytes or of wide
//! characters, and the wide string that swscanf reads.
use super::*;
use crate::buffer::{Bytes, at, copy_within, store, valued, zero};
#[cfg(verus_keep_ghost)]
use crate::buffer::{part, reachable, stays};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::Dealloc;
const O_CREAT: i32 = 0o100;

verus! {
const LIMIT: usize = isize::MAX as usize;
/// Position after a seek, which may not leave `0..=cap`.
fn position(pos:usize,len:usize,cap:usize,offset:i64,origin:i32)->(r:Option<usize>)
 requires pos<=i64::MAX,len<=i64::MAX,cap<=i64::MAX
 ensures r.is_some()==(0<=origin<=2 &&
     0 <= (if origin==0 {0} else if origin==1 {pos as int} else {len as int})+offset <=cap),
     r.is_some() ==> r.unwrap() as int==(if origin==0 {0} else if origin==1 {pos as int} else {len as int})+offset
{
 let base=if origin==0 {0} else if origin==1 {pos} else if origin==2 {len} else {return None;};
 let target=base as i128+offset as i128;
 if target<0||target>cap as i128{None}else{Some(target as usize)}
}
fn available(pos:usize,end:usize,want:usize)->(r:usize)
 ensures r<=want,r==if pos>=end{0}else if end-pos<want{end-pos}else{want as int},
    r>0 ==> pos as int+r<=end
{ if pos>=end{0}else if end-pos<want{end-pos}else{want} }
/// Size of the storage of a growing stream once `n` more elements and a
/// terminator are in it. None if that exceeds `limit`.
fn storage(old:u64,pos:u64,n:u64,limit:u64)->(r:Option<u64>)
 requires old<=limit<=i64::MAX
 ensures r.is_some() ==> pos as int+n<r.unwrap()<=limit && old<=r.unwrap(),
   pos as int+n<old ==> r==Some(old),
   pos as int+n>=limit ==> r.is_none()
{
 if n>=limit || pos>=limit-n {return None;}
 let end=pos+n;
 if end<old {return Some(old);}
 let (a,b)=(2*old+1,end+1);
 let r=a|b;
 assert(r>=a && r>=b) by(bit_vector) requires r==a|b;
 if r<=limit {Some(r)} else {None}
}

/// The memory of fmemopen. All `cap` bytes have a value.
struct Fixed {
    data: *mut u8,
    cap: usize,
    pos: usize,
    len: usize,
    #[allow(dead_code)]
    bytes: Tracked<Bytes>,
}

impl Fixed {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.pos <= LIMIT && self.len <= self.cap <= LIMIT && self.data@.addr + self.cap <= usize::MAX
        &&& self.bytes@.holds(self.data, self.data@.addr as int, self.data@.addr + self.cap)
        &&& self.bytes@.filled(self.data@.addr as int, self.data@.addr + self.cap)
    }

    /// The bytes in use.
    closed spec fn view(self) -> Seq<u8> {
        self.bytes@.text(self.data@.addr as int, self.data@.addr + self.len)
    }

    /// The first `cap` bytes at `data`, of which `len` are in use.
    ///
    /// # Safety
    /// The stream alone uses all of them.
    unsafe fn new(data: *mut u8, cap: usize, len: usize, at_end: bool) -> (r: Self)
        requires reachable(data, 0, cap as int),
        ensures
            r.cap <= cap, cap <= LIMIT && len <= cap ==> r.cap == cap && r.len == len,
            r.pos == if at_end { r.len } else { 0 },
    {
        let cap = if cap <= LIMIT { cap } else { LIMIT };
        let len = if len <= cap { len } else { cap };
        Self { data, cap, pos: if at_end { len } else { 0 }, len, bytes: unsafe { valued(data, cap) } }
    }

    fn seek(&mut self, off: i64, whence: i32) -> (r: Option<usize>)
        ensures final(self)@ == old(self)@, r matches Some(to) ==> final(self).pos == to && to <= final(self).cap,
    {
        proof { use_type_invariant(&*self); }
        let to = position(self.pos, self.len, self.cap, off, whence)?;
        self.pos = to;
        Some(to)
    }

    /// Move at most `n` bytes from the position to `dst`.
    ///
    /// # Safety
    /// `to` is the right to write `n` bytes at `dst`.
    unsafe fn read(&mut self, dst: *mut u8, n: usize, Tracked(to): Tracked<Bytes>) -> (r: (usize, Tracked<Bytes>))
        requires to.holds(dst, dst@.addr as int, dst@.addr + n),
        ensures
            r.0 <= n, r.0 < n ==> final(self).pos >= final(self)@.len(),
            final(self)@ == old(self)@, final(self).pos == old(self).pos + r.0,
            r.1@.filled(dst@.addr as int, dst@.addr + r.0),
            r.0 > 0 ==> r.1@.text(dst@.addr as int, dst@.addr + r.0)
                == old(self)@.subrange(old(self).pos as int, old(self).pos + r.0),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let n = available(self.pos, self.len, n);
        let tracked mut to = to;
        if n != 0 {
            let from = at(self.data, self.pos);
            proof {
                part(self.bytes@, self.data, self.data@.addr as int, self.data@.addr + self.cap, from@.addr as int, n as int);
            }
            // SAFETY: these bytes are in use.
            unsafe { copy_within(from as *const u8, dst, n, Tracked(self.bytes.borrow()), Tracked(&mut to)) };
            self.pos += n;
            proof {
                assert(to.text(dst@.addr as int, dst@.addr + n)
                    =~= old(self)@.subrange(old(self).pos as int, old(self).pos + n));
            }
        }
        (n, Tracked(to))
    }

    /// Fill the buffer of the stream from the position.
    fn load(&mut self, buffer: &mut Buffer)
        ensures
            final(self)@ == old(self)@, final(self).pos == old(self).pos + final(buffer)@.unread.len(),
            old(self).pos < old(self)@.len() ==> final(buffer)@.unread
                == old(self)@.subrange(old(self).pos as int, final(self).pos as int),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let n = available(self.pos, self.len, usize::MAX);
        if n == 0 {
            buffer.clear();
            return;
        }
        let from = at(self.data, self.pos);
        proof {
            part(self.bytes@, self.data, self.data@.addr as int, self.data@.addr + self.cap, from@.addr as int, n as int);
        }
        // SAFETY: these bytes are in use.
        let got = unsafe { buffer.load(from as *const u8, n, Tracked(self.bytes.borrow())) };
        self.pos += got;
        proof { assert(buffer@.unread =~= old(self)@.subrange(old(self).pos as int, self.pos as int)); }
    }

    /// Store at most `n` bytes at the position, or at the end of those in use.
    /// A zero follows if the bytes in use became more and there is room. With
    /// `last` the last byte is zero without room too.
    ///
    /// # Safety
    /// `from` is the right to read `n` bytes at `p`.
    unsafe fn write(&mut self, p: *const u8, n: usize, append: bool, last: bool, Tracked(from): Tracked<&Bytes>) -> (r: usize)
        requires
            from.holds(p as *mut u8, p@.addr as int, p@.addr + n),
            from.filled(p@.addr as int, p@.addr + n),
        ensures
            r <= n, r < n ==> final(self).pos >= final(self).cap, final(self).cap == old(self).cap,
            final(self).pos == if append { old(self)@.len() as int } else { old(self).pos as int } + r,
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        if append {
            self.pos = self.len;
        }
        let n = available(self.pos, self.cap, n);
        if n != 0 {
            proof {
                let (low, to) = (self.data@.addr as int, self.data@.addr + self.pos);
                part(self.bytes@, self.data, low, low + self.cap, to, n as int);
                stays(self.bytes@, self.data, low, low + self.cap, to, to + n);
                assert(from.holds(p as *mut u8, p@.addr as int, p@.addr + n));
            }
            // SAFETY: the bytes from the position to the end of the memory.
            unsafe { copy_within(p, at(self.data, self.pos), n, Tracked(from), Tracked(self.bytes.borrow_mut())) };
            self.pos += n;
        }
        if self.pos > self.len && self.pos <= self.cap {
            self.len = self.pos;
            proof { use_type_invariant(&*self); }
            if self.len < self.cap {
                self.end(self.len);
            } else if last {
                self.end(self.cap - 1);
            }
        }
        n
    }

    fn end(&mut self, i: usize)
        requires i < old(self).cap,
        ensures
            final(self).pos == old(self).pos, final(self).len == old(self).len, final(self).cap == old(self).cap,
            forall|j: int| 0 <= j < old(self)@.len() && j != i ==> final(self)@[j] == old(self)@[j],
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof {
            use_type_invariant(&*self);
            assert(self.bytes@.at.dom().contains(self.data@.addr + i));
        }
        store(at(self.data, i), 0, Tracked(self.bytes.borrow_mut()));
    }
}

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
struct Heap;

/// The block of a growing stream. The program sees it and frees it in the end.
#[cfg(verus_keep_ghost)]
tracked struct Heap {
    tracked bytes: Bytes,
    tracked right: Dealloc,
}

/// The size of the block for `cap` elements of `W` bytes. The first one is
/// there from the beginning.
spec fn extent(cap: int, width: int) -> int {
    if cap == 0 { width } else { cap * width }
}

#[cfg(verus_keep_ghost)]
impl Heap {
    spec fn owns(self, data: *mut u8, size: int) -> bool {
        &&& data@.addr != 0 && data@.addr + size <= usize::MAX
        &&& self.bytes.holds(data, data@.addr as int, data@.addr + size)
        &&& self.right.addr() == data@.addr && self.right.size() == size && self.right.provenance() == data@.provenance
    }
}

/// C `malloc`.
#[verifier::external_body]
#[inline(always)]
fn allocate(size: usize) -> (r: (*mut u8, Tracked<Option<Heap>>))
    requires 0 < size,
    ensures match r.1@ { Some(block) => block.owns(r.0, size as int), None => r.0@.addr == 0 },
    opens_invariants none
    no_unwind
{
    // SAFETY: any size may be asked for.
    (unsafe { malloc(size) }.cast(), Tracked::assume_new())
}

/// C `realloc`. A failure gives null and keeps the old block. Otherwise the old
/// one is gone and the new one has its contents.
#[verifier::external_body]
#[inline(always)]
unsafe fn resize(from: *mut u8, size: usize, Ghost(old_size): Ghost<int>, Tracked(block): Tracked<&mut Heap>) -> (r: *mut u8)
    requires old(block).owns(from, old_size), old_size <= size, 0 < size,
    ensures
        r@.addr == 0 ==> *final(block) == *old(block),
        r@.addr != 0 ==> {
            &&& final(block).owns(r, size as int)
            &&& forall|i: int| 0 <= i < old_size ==>
                (#[trigger] final(block).bytes.at[r@.addr + i]).opt_value() == old(block).bytes.at[from@.addr + i].opt_value()
        },
    opens_invariants none
    no_unwind
{
    // SAFETY: `from` is a live block, which the program may not free yet.
    unsafe { realloc(from.cast(), size) }.cast()
}

/// What a growing stream did to make room.
enum Grown {
    Same,
    /// The program has to learn the new address.
    Moved,
    NoMemory,
    /// The size would not fit in a `ptrdiff_t`.
    TooLarge,
}

/// The memory of a growing stream: `cap` elements of `W` bytes, of which `len`
/// are in use.
struct Growing<const W: usize> {
    data: *mut u8,
    cap: usize,
    pos: usize,
    len: usize,
    #[allow(dead_code)]
    block: Tracked<Heap>,
}

impl<const W: usize> Growing<W> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& 0 < W <= 4 && self.pos <= LIMIT && self.len <= LIMIT && self.cap * W <= LIMIT
        &&& self.block@.owns(self.data, extent(self.cap as int, W as int))
        &&& self.block@.bytes.filled(self.data@.addr as int, self.data@.addr + extent(self.cap as int, W as int))
    }

    /// One element, which is zero and is not counted. None without memory.
    fn new() -> (r: Option<Self>)
        ensures r matches Some(m) ==> m.pos == 0 && m.len == 0 && m.cap == 0,
    {
        if W == 0 || W > 4 {
            return None;
        }
        let (data, Tracked(block)) = allocate(W);
        if data.addr() == 0 {
            return None;
        }
        let tracked mut block = block.tracked_unwrap();
        // SAFETY: the new block.
        unsafe { zero(data, W, Tracked(&mut block.bytes)) };
        proof { vstd::arithmetic::mul::lemma_mul_basics(W as int); }
        Some(Self { data, cap: 0, pos: 0, len: 0, block: Tracked(block) })
    }

    fn seek(&mut self, off: i64, whence: i32) -> (r: Option<usize>)
        ensures r matches Some(to) ==> final(self).pos == to && to * W <= LIMIT,
    {
        proof { use_type_invariant(&*self); }
        let limit = LIMIT / W;
        let to = position(self.pos, self.len, limit, off, whence)?;
        proof { product(to as int, limit as int, W as int); }
        self.pos = to;
        Some(to)
    }

    /// Make room for `n` more elements and a terminator. New memory is zero.
    fn reserve(&mut self, n: usize) -> (r: Grown)
        ensures
            final(self).pos == old(self).pos, final(self).len == old(self).len, final(self).cap >= old(self).cap,
            r is Same || r is Moved ==> final(self).pos + n < final(self).cap,
            !(r is Moved) ==> final(self).data == old(self).data && final(self).cap == old(self).cap,
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        let limit = LIMIT / W;
        proof { quotient(self.cap as int, W as int); }
        let Some(cap) = storage(self.cap as u64, self.pos as u64, n as u64, limit as u64) else {
            return Grown::TooLarge;
        };
        let cap = cap as usize;
        if cap == self.cap {
            return Grown::Same;
        }
        proof { product(cap as int, limit as int, W as int); product(self.cap as int, cap as int, W as int); }
        if enlarge::<W>(&mut self.data, &mut self.cap, cap, Tracked(self.block.borrow_mut())) {
            Grown::Moved
        } else {
            Grown::NoMemory
        }
    }

    /// Take `n` more elements into use.
    fn advance(&mut self, n: usize)
        ensures
            n <= old(self).cap - old(self).pos ==> final(self).pos == old(self).pos + n,
            final(self).len >= old(self).len, final(self).len >= final(self).pos,
            final(self).cap == old(self).cap, final(self).data == old(self).data, final(self).block == old(self).block,
    {
        proof { use_type_invariant(&*self); }
        if self.pos <= self.cap && n <= self.cap - self.pos {
            proof {
                quotient(self.cap as int, W as int);
                vstd::arithmetic::div_mod::lemma_div_is_ordered_by_denominator(LIMIT as int, 1, W as int);
            }
            self.pos += n;
        }
        if self.pos > self.len {
            self.len = self.pos;
        }
    }
}

impl Growing<1> {
    /// Store `n` bytes at the position, for which `reserve` made room.
    ///
    /// # Safety
    /// `from` is the right to read `n` bytes at `p`.
    unsafe fn write(&mut self, p: *const u8, n: usize, Tracked(from): Tracked<&Bytes>)
        requires
            from.holds(p as *mut u8, p@.addr as int, p@.addr + n),
            from.filled(p@.addr as int, p@.addr + n),
        ensures
            n <= old(self).cap - old(self).pos ==> final(self).pos == old(self).pos + n
                && final(self).block@.bytes.text(final(self).data@.addr + old(self).pos, final(self).data@.addr + old(self).pos + n)
                    == from.text(p@.addr as int, p@.addr + n),
            final(self).data == old(self).data, final(self).cap == old(self).cap,
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        if self.pos <= self.cap && n <= self.cap - self.pos {
            if n != 0 {
                let to = at(self.data, self.pos);
                proof {
                    let low = self.data@.addr as int;
                    part(self.block@.bytes, self.data, low, low + self.cap, to@.addr as int, n as int);
                    stays(self.block@.bytes, self.data, low, low + self.cap, to@.addr as int, to@.addr + n);
                }
                // SAFETY: the elements after the position.
                unsafe { copy_within(p, to, n, Tracked(from), Tracked(&mut self.block.borrow_mut().bytes)) };
            }
            self.advance(n);
            proof {
                if n == 0 {
                    assert(self.block@.bytes.text(self.data@.addr + old(self).pos, self.data@.addr + old(self).pos + n)
                        =~= from.text(p@.addr as int, p@.addr + n));
                }
            }
        }
    }
}

impl Growing<4> {
    /// Store a character `i` places after the position, if there is room.
    #[inline(always)]
    fn put(&mut self, i: usize, c: i32)
        ensures
            final(self).pos == old(self).pos, final(self).len == old(self).len,
            final(self).data == old(self).data, final(self).cap == old(self).cap,
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&*self); }
        if self.pos >= self.cap || i >= self.cap - self.pos {
            return;
        }
        let to = at(self.data, (self.pos + i) * 4);
        // The bytes in the order of both targets.
        let c = c as u32;
        self.byte(to, c as u8);
        self.byte(at(to, 1), (c >> 8) as u8);
        self.byte(at(to, 2), (c >> 16) as u8);
        self.byte(at(to, 3), (c >> 24) as u8);
    }

    #[inline(always)]
    fn byte(&mut self, to: *mut u8, b: u8)
        requires
            old(self).data@.addr <= to@.addr < old(self).data@.addr + old(self).cap * 4,
            to@.provenance == old(self).data@.provenance,
        ensures
            final(self).pos == old(self).pos, final(self).len == old(self).len,
            final(self).data == old(self).data, final(self).cap == old(self).cap,
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof {
            use_type_invariant(&*self);
            assert(self.block@.bytes.at.dom().contains(to@.addr as int));
        }
        store(to, b, Tracked(&mut self.block.borrow_mut().bytes));
    }
}

/// Make room for `new` elements, or change nothing.
fn enlarge<const W: usize>(data: &mut *mut u8, cap: &mut usize, new: usize, Tracked(block): Tracked<&mut Heap>) -> (r: bool)
    requires
        0 < W <= 4, *old(cap) < new, new * W <= LIMIT, W <= new * W, *old(cap) * W <= new * W, 0 <= *old(cap) * W,
        old(block).owns(*old(data), extent(*old(cap) as int, W as int)),
        old(block).bytes.filled(old(data)@.addr as int, old(data)@.addr + extent(*old(cap) as int, W as int)),
    ensures
        !r ==> *final(data) == *old(data) && *final(cap) == *old(cap) && *final(block) == *old(block),
        r ==> {
            &&& *final(cap) == new && final(block).owns(*final(data), new * W)
            &&& final(block).bytes.filled(final(data)@.addr as int, final(data)@.addr + new * W)
            &&& forall|i: int| 0 <= i < *old(cap) * W ==>
                (#[trigger] final(block).bytes.at[final(data)@.addr + i]).value() == old(block).bytes.at[old(data)@.addr + i].value()
            &&& forall|i: int| *old(cap) * W <= i < new * W ==>
                (#[trigger] final(block).bytes.at[final(data)@.addr + i]).value() == 0
        },
    opens_invariants none
    no_unwind
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    // SAFETY: the block of the stream.
    let next = unsafe { resize(*data, new * W, Ghost(extent(*cap as int, W as int)), Tracked(&mut *block)) };
    if next.addr() == 0 {
        return false;
    }
    let old_size = *cap * W;
    let ghost moved = block.bytes;
    proof {
        part(block.bytes, next, next@.addr as int, next@.addr + new * W, next@.addr + old_size, new * W - old_size);
        assert forall|i: int| 0 <= i < old_size implies (#[trigger] moved.at[next@.addr + i]).is_init()
            && moved.at[next@.addr + i].value() == old(block).bytes.at[data@.addr + i].value() by {
            assert(old(block).bytes.at[data@.addr + i].is_init());
        }
    }
    // SAFETY: the new part.
    unsafe { zero(at(next, old_size), new * W - old_size, Tracked(&mut block.bytes)) };
    proof {
        assert forall|a: int| next@.addr <= a < next@.addr + new * W implies (#[trigger] block.bytes.at[a]).is_init() by {
            if a < next@.addr + old_size { assert(moved.at[next@.addr + (a - next@.addr)].is_init()); }
        }
        assert forall|i: int| 0 <= i < old_size implies
            (#[trigger] block.bytes.at[next@.addr + i]).value() == old(block).bytes.at[data@.addr + i].value() by {
            assert(block.bytes.at[next@.addr + i] == moved.at[next@.addr + i]);
        }
        assert forall|i: int| old_size <= i < new * W implies (#[trigger] block.bytes.at[next@.addr + i]).value() == 0 by {
            assert(next@.addr + old_size <= next@.addr + i < next@.addr + new * W);
        }
    }
    let ghost before = (data@.addr as int, *cap * W);
    *data = next;
    *cap = new;
    proof {
        assert(before == (old(data)@.addr as int, *old(cap) * W));
        assert(block.bytes.holds(next, next@.addr as int, next@.addr + new * W)) by {
            assert(block.bytes.at.dom() == moved.at.dom());
        }
        assert(block.right.size() == new * W);
        assert(block.owns(*data, new * W));
        assert forall|i: int| 0 <= i < *old(cap) * W implies
            (#[trigger] block.bytes.at[data@.addr + i]).value() == old(block).bytes.at[old(data)@.addr + i].value() by {
            assert(block.bytes.at[next@.addr + i].value() == old(block).bytes.at[before.0 + i].value());
        }
        assert forall|i: int| *old(cap) * W <= i < new * W implies (#[trigger] block.bytes.at[data@.addr + i]).value() == 0 by {
            assert(block.bytes.at[next@.addr + i].value() == 0);
        }
    }
    true
}

/// `limit` is the most elements that fit.
proof fn quotient(n: int, width: int)
    requires 0 < width <= 4, 0 <= n, n * width <= LIMIT,
    ensures n <= LIMIT as int / width,
{
    vstd::arithmetic::div_mod::lemma_div_is_ordered(n * width, LIMIT as int, width);
    vstd::arithmetic::div_mod::lemma_div_by_multiple(n, width);
}

proof fn product(n: int, limit: int, width: int)
    requires 0 < width <= 4, 0 <= n <= limit,
    ensures n * width <= limit * width, limit == LIMIT as int / width ==> n * width <= LIMIT, n > 0 ==> n * width >= width,
        0 <= n * width, limit * width >= 0,
{
    assert(n * width <= limit * width) by(nonlinear_arith) requires n <= limit, 0 < width;
    assert(0 <= n * width) by(nonlinear_arith) requires 0 <= n, 0 < width;
    if n > 0 { assert(n * width >= width) by(nonlinear_arith) requires n >= 1, 0 < width; }
    if limit == LIMIT as int / width {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(LIMIT as int, width);
        assert(width * limit == limit * width) by(nonlinear_arith);
    }
}
}

static FIXED: Backend = Backend {
    read: fixed_read,
    write: fixed_write,
    seek: |f, off, whence| sought(state::<Area>(f).memory.seek(off, whence)),
    close: |_| 0,
};
static GROWING: Backend = Backend {
    read: |_, _, _| 0,
    write: growing_write,
    seek: |f, off, whence| sought(state::<Storage<1>>(f).memory.seek(off, whence)),
    close: |_| 0,
};
static WIDE: Backend = Backend {
    read: |_, _, _| 0,
    write: wide_write,
    seek: |f, off, whence| {
        let m = state::<Storage<4>>(f);
        let to = m.memory.seek(off, whence);
        if to.is_some() {
            m.partial = 0;
        }
        sought(to)
    },
    close: |_| 0,
};
static SOURCE: Backend = Backend {
    read: source_read,
    write: |_, _, _| 0,
    seek: |_, _, _| -1,
    close: |_| 0,
};

/// The state of fmemopen.
struct Area {
    memory: Fixed,
    append: bool,
}
/// The state of open_memstream and open_wmemstream, which tell the program
/// about the memory and the position.
struct Storage<const W: usize> {
    memory: Growing<W>,
    slots: (*mut *mut u8, *mut usize),
    /// Conversion state of a multibyte character that is not complete.
    partial: u32,
}
// The lock of the stream serializes access, and no call below reenters it.
#[allow(clippy::mut_from_ref)]
fn state<T>(f: &File) -> &mut T {
    // SAFETY: `create` put a state of the type that the backend uses there.
    unsafe { &mut *f.cookie.get().cast() }
}
fn sought(to: Option<usize>) -> i64 {
    to.map_or_else(|| fail(EINVAL, -1), |to| to as i64)
}
impl<const W: usize> Storage<W> {
    fn reserve(&mut self, n: usize) -> bool {
        match self.memory.reserve(n) {
            Grown::Same => {}
            // SAFETY: the slots of the program stay writable until close.
            Grown::Moved => unsafe { self.slots.0.write(self.memory.data) },
            Grown::NoMemory => return false,
            Grown::TooLarge => {
                if W == 1 {
                    errno(ENOMEM);
                }
                return false;
            }
        }
        true
    }
    fn publish(&self) {
        // SAFETY: as in `reserve`.
        unsafe { self.slots.1.write(self.memory.pos) };
    }
}
fn fixed_read(f: &File, dst: *mut u8, n: usize) -> usize {
    let m = &mut state::<Area>(f).memory;
    // SAFETY: `dst` has room for `n` bytes.
    let (got, _) = unsafe { m.read(dst, n, wanted(dst, n)) };
    if got < n {
        f.raise(F_EOF);
    }
    // SAFETY: the reference is gone after this.
    m.load(unsafe { f.buffer() });
    got
}
fn fixed_write(f: &File, p: *const u8, n: usize) -> usize {
    if !f.send_pending() {
        return 0;
    }
    let m = state::<Area>(f);
    let last = f.has(F_NORD);
    // SAFETY: the bytes of the C caller.
    unsafe { m.memory.write(p, n, m.append, last, given(p, n)) }
}
fn growing_write(f: &File, p: *const u8, n: usize) -> usize {
    if !f.send_pending() {
        return 0;
    }
    let m = state::<Storage<1>>(f);
    if !m.reserve(n) {
        return 0;
    }
    // SAFETY: the bytes of the C caller.
    unsafe { m.memory.write(p, n, given(p, n)) };
    m.publish();
    n
}
fn wide_write(f: &File, p: *const u8, n: usize) -> usize {
    if !f.send_pending() {
        return 0;
    }
    let m = state::<Storage<4>>(f);
    if !m.reserve(n) {
        return 0;
    }
    // At most one character per byte, so `reserve` made room for all.
    let mut count = 0;
    for &b in unsafe { bytes(p, n) } {
        match wide_streams::decode_byte(b, &mut m.partial, f.utf()) {
            wide_streams::Decoded::Bad => return 0,
            wide_streams::Decoded::More => {}
            wide_streams::Decoded::Char(c) => {
                m.memory.put(count, c);
                if c == 0 {
                    break;
                }
                count += 1;
            }
        }
    }
    m.memory.advance(count);
    m.publish();
    n
}
/// Reads the wide string in pieces that fill the buffer. The end and a
/// character without an encoding stop the scan without a stream status.
fn source_read(f: &File, dst: *mut u8, n: usize) -> usize {
    let at = f.cookie.get().cast::<*const i32>();
    let mut src = unsafe { at.read() };
    if src.is_null() {
        return 0;
    }
    // SAFETY: nothing else uses it until the end of `encode_piece`.
    let buffer = unsafe { f.buffer() };
    buffer.clear();
    let room = buffer.capacity();
    // SAFETY: the rest of the string of the C caller.
    let mut text = unsafe { Text::wide(src) };
    let Some((got, ended)) = wide_streams::encode_piece(&mut text, room, f.utf(), buffer) else {
        f.stop_reading();
        return 0;
    };
    src = if ended { ptr::null() } else { text.place() };
    unsafe { at.write(src) };
    if n == 0 || got == 0 {
        return 0;
    }
    // SAFETY: `dst` has room for `n` bytes.
    unsafe { f.take(dst, 1) }
}
/// Run a scan over a terminated wide string with a stream that exists only
/// for this call.
pub(crate) unsafe fn with_scan_source<T>(
    mut src: *const i32,
    run: impl FnOnce(*const c_void) -> T,
) -> T {
    let mut own = MaybeUninit::<[u8; UNGET + 256]>::uninit();
    let start = own.as_mut_ptr().cast::<u8>().wrapping_add(UNGET);
    // SAFETY: the array lives as long as the stream.
    let buffer = unsafe { Buffer::new(start, 256) };
    let f = File::new(-1, F_NOWR, &SOURCE, buffer);
    f.cookie.set((&raw mut src).cast());
    run(ptr::from_ref(&f).cast())
}

/// # Safety
/// `buf` is null or has `size` bytes that live until the stream is closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fmemopen(buf: *mut u8, size: usize, mode: *const u8) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(&Text::bytes(mode)) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    let private = buf.is_null();
    if private && size > LIMIT {
        return fail(ENOMEM, ptr::null_mut());
    }
    let size = size.min(LIMIT);
    let extra = if private { size } else { 0 };
    // SAFETY: no byte. The memory follows when it is known.
    let nothing = unsafe { Fixed::new(ptr::null_mut(), 0, 0, false) };
    let area = Area {
        memory: nothing,
        append: m.append,
    };
    let p = create(-1, permissions(m.access), &FIXED, area, extra);
    if p.is_null() {
        return ptr::null_mut();
    }
    let data = if private {
        // SAFETY: `create` made the block larger by `size`.
        unsafe {
            let data = p.add(1).cast::<u8>();
            data.write_bytes(0, size);
            data
        }
    } else {
        buf
    };
    let len = if m.flags & O_CREAT == 0 {
        size
    } else if m.append {
        unsafe { str_len(data, size) }
    } else {
        if m.access & RD != 0 && size != 0 {
            unsafe { data.write(0) };
        }
        0
    };
    // SAFETY: the memory of the program or the end of the block.
    unsafe { (*p).state.memory = Fixed::new(data, size, len, m.append) };
    link(p.cast())
}
fn growing<const W: usize>(
    slot: *mut *mut u8,
    size: *mut usize,
    backend: &'static Backend,
) -> *mut File {
    let Some(memory) = Growing::<W>::new() else {
        return ptr::null_mut();
    };
    let data = memory.data;
    let storage = Storage {
        memory,
        slots: (slot, size),
        partial: 0,
    };
    let p = create(-1, F_NORD, backend, storage, 0);
    unsafe {
        if p.is_null() {
            // The program never saw the block.
            free(data.cast());
        } else {
            crate::stream_lock::end_elision();
            slot.write(data);
            size.write(0);
        }
    }
    p.cast()
}
/// # Safety
/// Both slots are writable until the stream is closed. The program then owns
/// the storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn open_memstream(slot: *mut *mut u8, size: *mut usize) -> *mut c_void {
    let p = growing::<1>(slot, size, &GROWING);
    if p.is_null() {
        return p.cast();
    }
    unsafe { (*p).mode.set(-1) };
    link(p)
}
/// # Safety
/// As for open_memstream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn open_wmemstream(slot: *mut *mut i32, size: *mut usize) -> *mut c_void {
    let p = growing::<4>(slot.cast(), size, &WIDE);
    if p.is_null() {
        return p.cast();
    }
    unsafe {
        (*p).unbuffered();
        (*p).orient(1);
    }
    link(p)
}
