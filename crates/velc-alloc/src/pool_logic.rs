//! Verified production arithmetic for slab slot ownership boundaries.
use vstd::prelude::*;

verus! {

pub(super) open spec fn capacity_for(i: int) -> int {
    if i == 0 { 16 } else if i == 1 { 32 } else if i == 2 { 64 } else if i == 3 { 128 }
    else if i == 4 { 256 } else if i == 5 { 512 } else if i == 6 { 1024 }
    else if i == 7 { 2048 } else { 4096 }
}

pub(super) open spec fn class_index(size: usize) -> int {
    if size <= 16 { 0 } else if size <= 32 { 1 } else if size <= 64 { 2 } else if size <= 128 { 3 }
    else if size <= 256 { 4 } else if size <= 512 { 5 } else if size <= 1024 { 6 }
    else if size <= 2048 { 7 } else { 8 }
}

#[inline]
pub(super) fn route(size: usize) -> (r: Option<usize>)
    ensures match r {
        Some(i) => i < 9 && i == class_index(size) && size <= capacity_for(i as int)
            && (i > 0 ==> size > capacity_for(i as int - 1)),
        None => size > 4096,
    }
{
    match size {
        0..=16 => Some(0),
        17..=32 => Some(1),
        33..=64 => Some(2),
        65..=128 => Some(3),
        129..=256 => Some(4),
        257..=512 => Some(5),
        513..=1024 => Some(6),
        1025..=2048 => Some(7),
        2049..=4096 => Some(8),
        _ => None,
    }
}

pub(super) fn claim_bump(issued: usize, slots: usize) -> (r: Option<(usize, usize)>)
    requires issued <= slots
    ensures match r {
        Some((slot, next)) => slot == issued && next == issued + 1
            && slot < slots && next <= slots,
        None => issued == slots,
    }
{
    if issued == slots { None } else { Some((issued, issued + 1)) }
}

pub(super) open spec fn slot_start(slot: int, stride: int) -> int { slot * stride }

// Wrappers establish slab length and valid index/stride from the class.
#[inline]
pub(super) fn range(slot: usize, stride: usize, slab: usize) -> (r: Option<usize>)
    requires stride >= 32, stride % 16 == 0
    ensures match r {
        Some(data) => data as int == slot as int * stride as int + 32
            && data >= 32 && data % 16 == 0 && data as int + (stride as int - 32) <= slab
            && forall |before: int| 0 <= before < slot ==> #[trigger] slot_start(before, stride as int) + stride as int <= data as int - 32,
        None => (slot as int + 1) * stride as int > slab,
    }
{
    let Some(base) = slot.checked_mul(stride) else {
        assert((slot as int + 1) * stride as int > slab) by(nonlinear_arith)
            requires slot as int * stride as int > usize::MAX;
        return None;
    };
    if stride > slab || base > slab - stride {
        assert((slot as int + 1) * stride as int > slab) by(nonlinear_arith)
            requires base as int == slot as int * stride as int, stride > slab || base as int + stride as int > slab;
        return None;
    }
    assert(base % 16 == 0) by {
        let q = stride as int / 16;
        assert(stride as int == q * 16);
        assert(base as int == (slot as int * q) * 16) by(nonlinear_arith)
            requires stride as int == q * 16, base as int == slot as int * stride as int;
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(0, slot as int * q, 16);
        assert(base as int % 16 == 0);
    }
    proof {
        assert forall |before: int| 0 <= before < slot implies
            #[trigger] slot_start(before, stride as int) + stride as int <= base by {
                assert(before * stride as int + stride as int <= base) by(nonlinear_arith)
                    requires 0 <= before < slot, base as int == slot as int * stride as int, stride > 0;
            }
    }
    Some(base + 32)
}

#[inline]
#[allow(clippy::question_mark)]
pub(super) fn slot_of(base: usize, data: usize, stride: usize, slots: usize) -> (r: Option<usize>)
    ensures match r {
        Some(i) => i < slots && stride >= 32
            && data as int == base as int + 32 + i as int * stride as int,
        None => stride < 32 || (data as int) < base as int + 32 || {
            let d = data as int - base as int - 32;
            d % stride as int != 0 || d / stride as int >= slots
        },
    }
{
    if stride < 32 { return None; }
    let Some(offset) = data.checked_sub(base) else { return None; };
    let Some(s) = offset.checked_sub(32) else { return None; };
    if s % stride != 0 { return None; }
    let i = s / stride;
    if i >= slots { return None; }
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(s as int, stride as int);
        assert(s as int == stride as int * i as int);
        assert(s as int == i as int * stride as int) by(nonlinear_arith)
            requires s as int == stride as int * i as int;
        assert(data as int == base as int + 32 + s as int);
    }
    Some(i)
}

/// The slot that byte `d` of a slab belongs to.
pub(super) open spec fn slot_place(d: int, stride: int) -> usize { (d / stride) as usize }

pub(super) proof fn slot_holds(d: int, stride: int, slot: int)
    requires stride > 0, 0 <= d <= usize::MAX, 0 <= slot <= usize::MAX,
    ensures slot_place(d, stride) == slot <==> slot * stride <= d < slot * stride + stride,
{
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(d, stride);
    vstd::arithmetic::div_mod::lemma_mod_bound(d, stride);
    let q = d / stride;
    assert(0 <= q <= d) by (nonlinear_arith) requires d == stride * q + d % stride, 0 <= d % stride < stride, d >= 0, stride > 0;
    if slot * stride <= d < slot * stride + stride {
        assert(q == slot) by (nonlinear_arith)
            requires d == stride * q + d % stride, 0 <= d % stride < stride, slot * stride <= d < slot * stride + stride;
    }
    assert(stride * q == q * stride) by (nonlinear_arith);
}

proof fn exact_division(d: int, stride: int, slot: int)
    requires d == stride * slot, stride > 0
    ensures d / stride == slot, d % stride == 0,
{
    assert(d == slot * stride + 0) by (nonlinear_arith) requires d == stride * slot;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(d, stride, slot, 0);
}

pub(super) fn remaining(base: usize, data: usize, mapped: usize) -> (r: usize)
    requires base <= data, data - base <= mapped
    ensures r == mapped - (data - base),
            data as int + r as int == base as int + mapped as int
{
    mapped - (data - base)
}

pub(super) fn product(count: usize, size: usize) -> (r: Option<usize>)
    ensures match r {
        Some(n) => n as int == count as int * size as int,
        None => count as int * size as int > usize::MAX,
    }
{
    count.checked_mul(size)
}

pub(super) fn resize_size(old: usize, new: usize) -> (r: usize)
    ensures r <= old, r <= new, r == old || r == new
{
    if old < new { old } else { new }
}

}

verus! {

pub(super) struct SlotStack {
    pub(super) issued: usize,
    pub(super) recycled: usize,
    pub(super) ids: [u16; 2730],
}

impl SlotStack {
    pub(super) const fn empty() -> (s: Self)
        ensures forall |slots: usize| slots <= 2730 ==> #[trigger] s.valid(slots),
            forall |id: usize| !#[trigger] s.live(id)
    {
        Self { issued: 0, recycled: 0, ids: [0; 2730] }
    }

    pub(super) open spec fn free(self, i: usize) -> bool {
        exists |j: int| 0 <= j < self.recycled && #[trigger] self.ids@[j] == i
    }

    pub(super) open spec fn live(self, i: usize) -> bool {
        i < self.issued && !self.free(i)
    }

    /// Slot `i` was not free, and is the only one that is now.
    pub(super) open spec fn took(self, after: Self, i: usize) -> bool {
        self.live(i) && !after.live(i) && forall |j: usize| j != i ==> #[trigger] after.live(j) == self.live(j)
    }

    /// Slot `i` was free, and is the only one that is no more.
    pub(super) open spec fn gives(self, after: Self, i: usize, slots: usize) -> bool {
        i < slots && !self.live(i) && after.live(i)
            && forall |j: usize| j != i ==> #[trigger] after.live(j) == self.live(j)
    }

    pub(super) open spec fn valid(self, slots: usize) -> bool {
        self.recycled <= self.issued <= slots <= 2730
        && forall |j: int| 0 <= j < self.recycled ==> #[trigger] self.ids@[j] < self.issued
        && forall |j: int,k: int| 0 <= j < k < self.recycled ==>
            #[trigger] self.ids@[j] != #[trigger] self.ids@[k]
    }

    // Releasing the backing mapping is valid only after *every* issued slot
    // has returned. The unique recycled-ID invariant makes the equality sufficient.
    #[inline]
    pub(super) fn reset_idle(&mut self, _slots:usize)->(r:bool)
      requires old(self).valid(_slots)
      ensures final(self).valid(_slots),
        r==(old(self).recycled==old(self).issued),
        r ==> final(self).issued==0 && final(self).recycled==0 &&
              forall |i:usize| !#[trigger] old(self).live(i),
        !r ==> *final(self)==*old(self)
    {
       if self.recycled!=self.issued {return false;}
       proof {
         let before=*self;
         assert(before.valid(2730));
         assert forall |i:usize| !#[trigger] before.live(i) by {
            if before.live(i){live_frees_room(before,i);}
         }
       }
       self.recycled=0;self.issued=0;true
    }
    #[inline]
    pub(super) fn take(&mut self, slots: usize) -> (r: Option<usize>)
        requires old(self).valid(slots)
        ensures final(self).valid(slots),
            match r {
                Some(i) => i < slots && !old(self).live(i) && final(self).live(i)
                    && forall |j: usize| j != i ==> #[trigger] final(self).live(j) == old(self).live(j),
                None => final(self).issued == slots && final(self).recycled == 0
                    && forall |j: usize| #[trigger] final(self).live(j) == old(self).live(j),
            }
    {
        let ghost before = *self;
        if self.recycled > 2730 { return None; }
        if self.recycled > 0 {
            let last = self.recycled - 1;
            let i = self.ids[last] as usize;
            self.recycled = last;
            assert(!self.free(i)) by {
                if self.free(i) {
                    let k = choose |j: int| 0 <= j < self.recycled && self.ids@[j] == i;
                    assert(before.ids@[k] == before.ids@[last as int]);
                }
            }
            assert(before.free(i));
            assert forall |other: usize| other != i implies
                #[trigger] self.free(other) == before.free(other) by {
                if before.free(other) && !self.free(other) {
                    let k = choose |j: int| 0 <= j < before.recycled && before.ids@[j] == other;
                    assert(k != last);
                    assert(self.ids@[k] == other);
                }
            }
            Some(i)
        } else if let Some((i, next)) = claim_bump(self.issued, slots) {
            self.issued = next;
            Some(i)
        } else {
            None
        }
    }

    #[inline]
    #[allow(clippy::question_mark)]
    pub(super) fn take_offset(
        &mut self,
        slots: usize,
        stride: usize,
        slab: usize,
    ) -> (r: Option<super::plan::Placement>)
        requires old(self).valid(slots), stride >= 32, stride % 16 == 0,
            slots as int * stride as int <= slab
        ensures final(self).valid(slots),
            match r {
                Some(place) => exists |i: usize| #[trigger] old(self).gives(*final(self), i, slots)
                    && place.data as int == i as int * stride as int + 32
                    && place.data >= 32 && place.data % 16 == 0
                    && place.head + 24 == place.data && place.head >= 8
                    && place.data as int + stride as int - 32 <= slab,
                None => final(self).issued == slots && final(self).recycled == 0
                    && forall |j: usize| #[trigger] final(self).live(j) == old(self).live(j),
            }
    {
        let Some(i) = self.take(slots) else { return None; };
        assert((i as int + 1) * stride as int <= slots as int * stride as int) by(nonlinear_arith)
            requires i < slots, stride > 0;
        let result = range(i, stride, slab);
        assert(result.is_some());
        assert(old(self).gives(*self, i, slots));
        let Some(data) = result else { return None; };
        Some(super::plan::Placement { head: data - 24, data })
    }

    // The caller owns the exact live pointer and supplies its slab base and stride.
    #[inline]
    pub(super) fn put_address(
        &mut self, base: usize, data: usize, stride: usize, slots: usize,
    )
        requires old(self).valid(slots), stride >= 32,
            exists |id: usize| #[trigger] old(self).live(id) &&
                data as int == base as int + 32 + stride as int * id as int,
        ensures final(self).valid(slots),
            exists |id: usize| #[trigger] old(self).took(*final(self), id)
                && data as int == base as int + 32 + stride as int * id as int,
    {
        let ghost before = *self;
        let ghost id = choose |id: usize| #[trigger] before.live(id) &&
            data as int == base as int + 32 + stride as int * id as int;
        let slot = slot_of(base, data, stride, slots);
        proof {
            let d = data as int - base as int - 32;
            exact_division(d, stride as int, id as int);
            assert(slot.is_some());
            let k = slot.unwrap();
            let k2 = k as int;
            assert(k2 * stride as int == stride as int * k2) by (nonlinear_arith);
            assert(d == k2 * stride as int);
            assert(d == stride as int * k2);
            exact_division(d, stride as int, k2);
            assert(k == id);
        }
        if let Some(index) = slot { self.put(slots, index); }
        assert(before.took(*self, id));
    }

    #[inline]
    pub(super) fn put(&mut self, _slots: usize, slot: usize)
        requires old(self).valid(_slots), old(self).live(slot)
        ensures final(self).valid(_slots), !final(self).live(slot),
            forall |j: usize| j != slot ==> #[trigger] final(self).live(j) == old(self).live(j)
    {
        let ghost before = *self;
        proof {
            assert(self.recycled < self.issued) by {
                if self.recycled == self.issued {
                    // Under the FFI contract, at least this slot is live.
                    // Finite cardinality lemma instantiated before inserting.
                    live_frees_room(before, slot);
                }
            }
        }
        if self.recycled >= 2730 { return; }
        self.ids[self.recycled] = slot as u16;
        self.recycled += 1;
        assert(self.ids@[before.recycled as int] == slot);
        assert(self.free(slot)) by {
            assert(exists |j: int| 0 <= j < self.recycled && #[trigger] self.ids@[j] == slot);
        }
        assert forall |i: int,j: int| 0 <= i < j < self.recycled implies
            #[trigger] self.ids@[i] != #[trigger] self.ids@[j] by {
            if j == before.recycled {
                assert(self.ids@[i] == before.ids@[i]);
                assert(!before.free(slot));
                if self.ids@[i] == slot {
                    assert(exists |k: int| 0 <= k < before.recycled && #[trigger] before.ids@[k] == slot);
                }
            } else {
                assert(self.ids@[i] == before.ids@[i] && self.ids@[j] == before.ids@[j]);
            }
        }
        assert forall |j: usize| j != slot implies
            #[trigger] self.free(j) == before.free(j) by {
            if self.free(j) && !before.free(j) {
                let k = choose |i: int| 0 <= i < self.recycled && self.ids@[i] == j;
                assert(k != before.recycled);
                assert(before.ids@[k] == j);
                assert(exists |i: int| 0 <= i < before.recycled && #[trigger] before.ids@[i] == j);
            }
            if before.free(j) && !self.free(j) {
                let k = choose |i: int| 0 <= i < before.recycled && before.ids@[i] == j;
                assert(self.ids@[k] == j);
                assert(exists |i: int| 0 <= i < self.recycled && #[trigger] self.ids@[i] == j);
            }
        }
    }
}

// Additional lazy banks are reserved only for the two hot small size classes.
// At most four working slabs are retained per active class; other empty slabs
// are still returned to Linux under their own existing class lock.
#[inline(always)]
pub(super) fn bank_count(capacity:usize)->(r:usize)
 ensures r==if capacity==32 || capacity==64 {128usize}else{32usize}
{if capacity==32 || capacity==64 {128}else{32}}
#[inline(always)]
pub(super) fn bank_index(hot:usize,step:usize,count:usize)->(r:usize)
    requires hot<count,step<count,(count==32 || count==128)
    ensures r<count, r as int==(hot as int+step as int) % count as int
{
 let x=hot+step;if x<count{x}else{x-count}
}
pub(super) open spec fn bank_base(c:usize)->int {
 if c==0 {0} else if c==1 {32} else if c==2 {160} else {288+32*(c as int-3)}
}
#[cfg_attr(velc_mmap_only, allow(dead_code))]
#[inline(always)]
pub(super) fn fork_coordinate(step:usize)->(r:Option<(usize,usize)>)
 ensures
  step>=480 ==> r.is_none(),
  step<480 ==> r.is_some() && r.unwrap().0<9 &&
    r.unwrap().1<(if r.unwrap().0==1 || r.unwrap().0==2 {128usize} else {32usize}) &&
    bank_base(r.unwrap().0)+r.unwrap().1 as int==step as int,
{
 if step>=480 {return None;}
 if step<32{Some((0,step))}
 else if step<160{Some((1,step-32))}
 else if step<288{Some((2,step-160))}
 else{let j=step-288;Some((3+j/32,j%32))}
}
#[inline(always)]
pub(super) fn trim_bank(bank:usize)->(r:bool)
   ensures r==(bank>=2)
{bank>=2}
// The common hint's bit 7 latches contention, and the seven low bits name a
// valid slab. Relaxed atomics affect hints only, never slot ownership.
#[inline(always)]
pub(super) fn stripe_lane(tid:u32)->(r:usize)
 ensures r<4, r as int==tid as int%4,
{(tid%4) as usize}
#[inline(always)]
pub(super) fn hint_bank(word:usize)->(r:usize)
 ensures r<128, r as int==word as int%128,
{word%128}
#[inline(always)]
pub(super) fn hint_word(previous:usize,bank:usize)->(r:usize)
 requires bank<128
 ensures r<256, r%128==bank, (r>=128)==(previous>=128),
{if previous>=128 {128+bank} else {bank}}
#[inline(always)]
pub(super) fn stripe_trim(bank:usize,active:bool)->(r:bool)
 ensures r==(bank>=if active {4usize} else {2usize}),
{trim_bank(bank) && (!active || bank>=4)}
proof fn live_frees_room(s: SlotStack, slot: usize)
    requires s.valid(2730), s.live(slot)
    ensures s.recycled < s.issued
{
    let ids = s.ids@.subrange(0, s.recycled as int);
    assert(ids.no_duplicates());
    assert forall |i: int| 0 <= i < ids.len() implies #[trigger] ids[i] != slot by {
        assert(ids[i] == s.ids@[i]);
    }
    let full = ids.push(slot as u16);
    assert(full.no_duplicates());
    assert forall |i: int| 0 <= i < full.len() implies #[trigger] full[i] < s.issued by {
        if i < ids.len() { assert(full[i] == s.ids@[i]); }
    }
    bounded_unique(full, s.issued as nat);
}

proof fn bounded_unique(seq: Seq<u16>, bound: nat)
    requires seq.no_duplicates(), bound <= 2730,
        forall |i: int| 0 <= i < seq.len() ==> #[trigger] seq[i] < bound
    ensures seq.len() <= bound
    decreases bound
{
    if bound > 0 {
        if seq.contains((bound - 1) as u16) {
            let target = (bound - 1) as u16;
            let at = choose |i: int| 0 <= i < seq.len() && seq[i] == target;
            let rest = seq.remove(at);
            assert(rest.no_duplicates());
            assert forall |i: int| 0 <= i < rest.len() implies #[trigger] rest[i] < bound - 1 by {
                if i >= at { assert(rest[i] == seq[i + 1]); }
                else { assert(rest[i] == seq[i]); }
            }
            assert(rest.len() + 1 == seq.len());
            bounded_unique(rest, (bound - 1) as nat);
        } else {
            assert forall |i: int| 0 <= i < seq.len() implies #[trigger] seq[i] < bound - 1 by {
                if seq[i] == bound - 1 { assert(seq.contains(seq[i])); }
            }
            bounded_unique(seq, (bound - 1) as nat);
        }
    } else if seq.len() > 0 {
        assert(seq[0] < bound);
    }
}

}

verus! {
pub(super) open spec fn recycle_extent(i:int) -> int {
 if i==0 {8192} else if i==1 {20480} else if i==2 {69632}
 else if i==3 {36864} else if i==4 {135168} else {0}
}
// The first drawer of each original extent. The storage protocol and
// atomic CAS linearization are trusted separately.
pub(super) proof fn recycle_idle_extent(a:bool,b:bool,c:bool)
 ensures
   (if a {recycle_extent(0)} else {0})+
   (if b {recycle_extent(1)} else {0})+
   (if c {recycle_extent(2)} else {0})<=98304,
   recycle_extent(0)+recycle_extent(1)+recycle_extent(2)==98304
{}

pub(super) open spec fn recycle_limit(i:int) -> int {
 if i==0 || i==1 {64} else if i==2 {8} else if i==3 {32} else if i==4 {4} else {0}
}

pub(super) const DIRECT_PAGE: usize = 4096;

// Each occupied drawer holds one whole mapping. This is the requested byte
// count; the kernel can round each mapping up to a larger native page.
pub(super) proof fn burst_idle_extent(a:int,b:int,c:int,d:int,e:int,page:bool)
 requires 0<=a<=recycle_limit(0), 0<=b<=recycle_limit(1), 0<=c<=recycle_limit(2),
          0<=d<=recycle_limit(3), 0<=e<=recycle_limit(4),
 ensures a*recycle_extent(0)+b*recycle_extent(1)+c*recycle_extent(2)+
         d*recycle_extent(3)+e*recycle_extent(4)+(if page {DIRECT_PAGE as int} else {0})<=4116480,
         recycle_limit(0)*recycle_extent(0)+recycle_limit(1)*recycle_extent(1)+
         recycle_limit(2)*recycle_extent(2)+recycle_limit(3)*recycle_extent(3)+
         recycle_limit(4)*recycle_extent(4)+DIRECT_PAGE as int==4116480,
{}

#[inline(always)]
pub(super) fn recycle_depth(i:usize)->(r:usize)
 requires i<5,
 ensures 4<=r<=64, r==recycle_limit(i as int),
{match i {0|1=>64,2=>8,3=>32,_=>4}}

// Rotate just the first cache lines. Any lane can still reach every slot.
#[inline(always)]
pub(super) fn recycle_index(lane:usize, depth:usize, step:usize)->(j:usize)
 requires lane<8, 4<=depth<=64, step<depth,
 ensures j<depth,
         j==if depth>=8 && step<8 {(lane+step)%8} else if step<4 {(lane+step)%4} else {step as int},
{
 if depth>=8 && step<8 {(lane+step)%8} else if step<4 {(lane+step)%4} else {step}
}

#[inline(always)]
pub(super) fn recycle_slot(n:usize)->(r:Option<usize>)
 ensures r==match n {8192=>Some(0usize),20480=>Some(1usize),69632=>Some(2usize),
                     36864=>Some(3usize),135168=>Some(4usize),_=>None},
   r.is_some() ==> r.unwrap()<5 && recycle_extent(r.unwrap() as int)==n
{match n {8192=>Some(0),20480=>Some(1),69632=>Some(2),36864=>Some(3),135168=>Some(4),_=>None}}
#[inline(always)]
pub(super) fn recycle_publish(data:usize,base:usize,len:usize)->(r:Option<usize>)
 ensures r.is_some() <==> data as int==base as int+32 &&
                      (len==8192 || len==20480 || len==69632 || len==36864 || len==135168),
   r.is_some() ==> r.unwrap()<5 && recycle_extent(r.unwrap() as int)==len &&
                      data%16==base%16
{
 if data.checked_sub(base)!=Some(32) {return None;}
 recycle_slot(len)
}
}
