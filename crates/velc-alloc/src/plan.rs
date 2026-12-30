//! Machine-checked arithmetic for the allocation envelope and payload alignment.
//! Pointer provenance, virtual mapping, page size, and pointer operations are outside this proof.
use vstd::prelude::*;

verus! {

pub(super) open spec fn bad_alignment(a:usize)->bool {
 a!=0 && a & ((a as int-1) as usize)!=0
}
pub(super) open spec fn normalized(a:usize)->int {if a<16 {16int} else {a as int}}
#[inline(always)]
pub(super) fn requested_alignment(a:usize,n:usize,limit:usize)->(r:Result<usize,i32>)
 ensures r==if bad_alignment(a) {Err(22i32)}
  else if n as int+a as int>usize::MAX || a as int>=34359738368int ||
       n as int+normalized(a)-16>=limit as int {Err(12i32)}
  else {Ok(normalized(a) as usize)},
{
 if a!=0 && a & (a-1)!=0 {return Err(22);}
 if n>usize::MAX-a || (a as u64)>=34359738368u64 {return Err(12);}
 let effective=if a<16 {16usize}else{a};
 let slack=effective-16;
 if slack>=limit || n>=limit-slack {Err(12)}else {Ok(effective)}
}

/// So every alignment that is accepted is a multiple of that of a header.
pub(super) proof fn power_of_two(a: usize)
    requires !bad_alignment(a),
    ensures normalized(a) % 16 == 0, normalized(a) >= 16,
{
    if a >= 16 {
        let b = (a - 1) as usize;
        assert(a % 16 == 0) by (bit_vector) requires a >= 16, b == sub(a, 1), a & b == 0;
    }
}

pub(super) proof fn multiple(x: int, align: int)
    requires align > 0, align % 16 == 0, x % align == 0,
    ensures x % 16 == 0,
{
    let (k, q) = (align / 16, x / align);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x, align);
    assert(x == 16 * (k * q)) by (nonlinear_arith) requires x == align * q, align == 16 * k;
}

pub(super) fn mapping_len(size: usize, align: usize) -> (ret: Option<usize>)
    requires align > 0
    ensures match ret {
        Some(len) => len % 4096 == 0
            && len as int >= (if size == 0 { 1int } else { size as int }) + 24 + align - 1
            && len as int <= (if size == 0 { 1int } else { size as int }) + 24 + align - 1 + 4095,
        None => (if size == 0 { 1int } else { size as int }) + 24 + align - 1 + 4095 > usize::MAX
    }
{
    let need = if size == 0 { 1 } else { size };
    if need > usize::MAX - 24 { return None; }
    let need = need + 24;
    let slack = align - 1;
    if need > usize::MAX - slack { return None; }
    let need = need + slack;
    if need > usize::MAX - 4095 { return None; }
    let rounded = need + 4095;
    let len = (rounded / 4096) * 4096;
    assert(len as int == rounded as int - (rounded as int % 4096));
    Some(len)
}

pub(super) fn padding(addr: usize, align: usize) -> (ret: usize)
    requires align > 0
    ensures ret < align, (addr as int + ret as int) % align as int == 0
{
    // Ordinary mappings need only the low four bits, not a variable division.
    let rem = if align == 16 { addr % 16 } else { addr % align };
    if rem == 0 {
        0
    } else {
        let pad = align - rem;
        proof {
            assert(pad as int % align as int == pad as int) by {
                vstd::arithmetic::div_mod::lemma_small_mod(pad as nat, align as nat);
            }
            assert((align as int) % align as int == 0) by {
                vstd::arithmetic::div_mod::lemma_mod_self_0(align as int);
            }
            assert((addr as int + pad as int) % align as int ==
                (addr as int % align as int + pad as int % align as int) % align as int) by {
                vstd::arithmetic::div_mod::lemma_add_mod_noop(addr as int, pad as int, align as int);
            }
        }
        pad
    }
}

pub(super) struct Placement { pub(super) head: usize, pub(super) data: usize }

// A kernel mapping is contiguous and cannot wrap the machine address space.
// The checked early return remains executable if that boundary is violated.
#[inline]
pub(super) fn place(base: usize, _len: usize, _size: usize, align: usize) -> (r: Option<Placement>)
    requires align > 0, (if _size == 0 { 1int } else { _size as int }) + 24 + align - 1 <= _len
    ensures match r {
        Some(p) => p.head + 24 == p.data && p.head < _len && p.data < _len
            && p.data as int + (if _size == 0 { 1int } else { _size as int }) <= _len
            && (base as int + p.data as int) % align as int == 0
            && p.head < align,
        None => base as int + 24 > usize::MAX,
    }
{
    #[allow(clippy::question_mark)]
    let Some(start) = base.checked_add(24) else { return None; };
    let head = padding(start, align);
    Some(Placement { head, data: head + 24 })
}

}
