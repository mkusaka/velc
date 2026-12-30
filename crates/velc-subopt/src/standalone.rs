#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::ptr;
use velc_base::caller::{self, Cells, Text};
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write},
};
const _: () = {
    assert!(size_of::<Ghost<int>>() == 0);
    assert!(size_of::<Ghost<Seq<int>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<*mut u8>>>() == 0);
    assert!(size_of::<Tracked<&mut Cells<u8>>>() == 0);
    assert!(size_of::<Tracked<&Cells<*mut u8>>>() == 0);
    assert!(size_of::<Tracked<&Map<int, &Cells<u8>>>>() == 0);
};
verus! {
fn first(b:&Text<'_,u8>,n:usize)->(p:usize)
 requires n==b.rest().len(),
 ensures p<=n,p<n ==> b.rest()[p as int]==44,
 forall|i:int| 0<=i<p ==> #[trigger] b.rest()[i]!=44
{
 let mut i=0usize;
 while i<n
 invariant i<=n==b.rest().len(),forall|j:int| 0<=j<i ==> #[trigger] b.rest()[j]!=44
 decreases n-i
 {if b.char_at(i)==44{return i;}i+=1;}
 i
}
fn cursor(p:usize,n:usize)->(r:(usize,bool))
 requires p<=n
 ensures r.0<=n,r.1==(p<n),
 r.0 as int==if p<n{p as int+1}else{n as int}
{if p<n{(p+1,true)}else{(p,false)}}
fn prefix(b:&Text<'_,u8>,k:&Text<'_,u8>,n:usize,m:usize)->(r:bool)
 requires n==b.rest().len(), m==k.rest().len(),
 ensures r == (m<=n && forall|i:int| 0<=i<m ==> #[trigger] k.rest()[i]==b.rest()[i])
{
 if m>n{return false;}
 let mut i=0usize;
 while i<m
 invariant i<=m<=n,n==b.rest().len(),m==k.rest().len(),forall|j:int| 0<=j<i ==> #[trigger] k.rest()[j]==b.rest()[j]
 decreases m-i
 {
  if k.char_at(i)!=b.char_at(i){
   assert(k.rest()[i as int]!=b.rest()[i as int]);
   return false;
  }
  i+=1;
 }
 true
}
#[inline(always)]
pub open spec fn matches_key(b: Seq<u8>, k: Seq<u8>) -> bool {
    &&& k.len() <= b.len()
    &&& forall|i:int| 0 <= i < k.len() ==> #[trigger] k[i] == b[i]
    &&& k.len() == b.len() || b[k.len() as int] == 61
}
fn match_key(b:&Text<'_,u8>,k:&Text<'_,u8>,n:usize)->(r:(bool,Option<usize>))
 requires n==b.rest().len(),
 ensures r.0==matches_key(b.rest(), k.rest()),
         r.1.is_some() ==> r.0 && r.1.unwrap() as int==k.rest().len()+1 && r.1.unwrap()<=n,
         r.0 && k.rest().len()<n ==> r.1.is_some()
{
 let m=k.byte_len();
 if !prefix(b,k,n,m){return(false,None);}
 if m==n{return(true,None);}
 if b.char_at(m)==61{(true,Some(m+1))}else{(false,None)}
}

#[inline(always)]
pub open spec fn dictionary(keys: *const *mut u8, table: Cells<*mut u8>, lengths: Seq<int>, names: Map<int, &Cells<u8>>) -> bool {
    &&& caller::holds(table, keys as *mut *mut u8, lengths.len() as int + 1)
    &&& caller::ends(table, lengths.len() as int)
    &&& forall|i: int| 0 <= i < lengths.len() ==> {
        &&& #[trigger] names.dom().contains(i)
        &&& caller::holds(*names[i], table.map[i].value(), lengths[i] + 1)
        &&& caller::ends(*names[i], lengths[i])
    }
}

#[inline(always)]
pub open spec fn separator(b: Seq<u8>, at: int) -> bool {
    &&& 0 <= at <= b.len()
    &&& at < b.len() ==> b[at] == 44
    &&& forall|j: int| 0 <= j < at ==> #[trigger] b[j] != 44
}

#[inline(always)]
pub open spec fn cut(b: Seq<u8>) -> int {
    choose|at: int| separator(b, at)
}

#[inline(always)]
pub open spec fn hit(b: Seq<u8>, names: Map<int, &Cells<u8>>, lengths: Seq<int>, i: int) -> bool {
    matches_key(b, caller::content(*names[i], lengths[i]))
}

/// # Safety
/// The caller lends the writable option string and separate cursor and output slots,
/// and shares the null-terminated key table and its (possibly repeated) strings.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getsubopt(
    opt: &mut *mut u8, keys: *const *mut u8, value: *mut *mut u8,
    Tracked(out): Tracked<&mut PointsTo<*mut u8>>,
    Ghost(n): Ghost<int>, Tracked(bytes): Tracked<&mut Cells<u8>>,
    Tracked(table): Tracked<&Cells<*mut u8>>, Ghost(lengths): Ghost<Seq<int>>,
    Tracked(names): Tracked<&Map<int, &Cells<u8>>>,
) -> (r: i32)
    requires old(out).ptr() == value, dictionary(keys, *table, lengths, *names),
        caller::holds(*old(bytes), *old(opt), n + 1), caller::ends(*old(bytes), n),
    ensures -1 <= r < lengths.len(), final(out).ptr() == value, final(out).is_init(),
        r == -1 ==> final(out).value()@.addr == 0,
        final(out).value()@.addr != 0 ==> (*old(opt))@.addr < final(out).value()@.addr <= (*old(opt))@.addr + n,
        (*old(opt))@.addr <= (*final(opt))@.addr <= (*old(opt))@.addr + n,
        caller::holds(*final(bytes), *old(opt), n + 1),
        ({
            let p = *old(opt);
            let at = cut(caller::content(*old(bytes), n));
            let token = caller::content(*old(bytes), at);
            &&& separator(caller::content(*old(bytes), n), at)
            &&& *final(opt) == p.with_addr((p@.addr + if at < n { at + 1 } else { n }) as usize)
            &&& caller::ends(*final(bytes), at)
            &&& forall|j: int| 0 <= j <= n && j != at ==> #[trigger] final(bytes).map[j] == old(bytes).map[j]
            &&& forall|j: int| 0 <= j < lengths.len() && j <= i32::MAX && (r == -1 || j < r)
                ==> !#[trigger] hit(token, *names, lengths, j)
            &&& r >= 0 ==> hit(token, *names, lengths, r as int)
            &&& final(out).value() == if r >= 0 && lengths[r as int] < at {
                p.with_addr((p@.addr + lengths[r as int] + 1) as usize)
            } else { ptr::null_mut() }
        }),
{
    broadcast use {vstd::layout::layout_of_primitives, vstd::raw_ptr::group_raw_ptr_axioms};
    let p = *opt;
    ptr_mut_write(value, Tracked(out), ptr::null_mut());
    let (len, at) = {
        let input = Text::known(p as *const u8, Ghost(n), Tracked(&*bytes));
        let len = input.byte_len();
        (len, first(&input, len))
    };
    let (next, split) = cursor(at, len);
    proof {
        let s = caller::content(*bytes, n);
        assert(separator(s, at as int));
        assert(separator(s, cut(s)));
        if cut(s) < at { assert(s[cut(s)] != 44); }
        if cut(s) > at { assert(s[at as int] != 44); }
        assert(caller::width::<u8>() == 1);
        caller::inside::<u8>(p@.addr as int, n, n + 1);
        assert(p@.addr + n <= usize::MAX);
    }
    if split {
        caller::put(p, at, 0, Ghost(n + 1), Tracked(bytes));
    }
    *opt = p.with_addr(p.addr() + next);
    assert(caller::holds(*bytes, p, at + 1));
    assert(caller::ends(*bytes, at as int));
    let token = Text::known(p as *const u8, Ghost(at as int), Tracked(&*bytes));
    assert(token.rest() =~= caller::content(*old(bytes), at as int));
    let mut i = 0usize;
    while i <= i32::MAX as usize
        invariant i <= lengths.len(), dictionary(keys, *table, lengths, *names),
            out.ptr() == value, out.is_init(), out.value() == ptr::null_mut::<u8>(),
            token.rest().len() == at <= n, p@.addr + n <= usize::MAX,
            p == *old(opt), *opt == p.with_addr((p@.addr + next) as usize),
            next == if at < n { at + 1 } else { n },
            caller::holds(*bytes, p, n + 1), caller::ends(*bytes, at as int),
            at == cut(caller::content(*old(bytes), n)), separator(caller::content(*old(bytes), n), at as int),
            token.rest() == caller::content(*old(bytes), at as int),
            forall|j: int| 0 <= j <= n && j != at ==> #[trigger] bytes.map[j] == old(bytes).map[j],
            forall|j: int| 0 <= j < i ==> !#[trigger] hit(token.rest(), *names, lengths, j),
        decreases lengths.len() - i,
    {
        let k = *caller::look(keys, i, Ghost(lengths.len() as int + 1), Tracked(table));
        if k.addr() == 0 { assert(i == lengths.len()); return -1; }
        assert(i < lengths.len());
        assert(names.dom().contains(i as int));
        let key = Text::known(k as *const u8, Ghost(lengths[i as int]), Tracked(*names.tracked_borrow(i as int)));
        let (found, v) = match_key(&token, &key, at);
        assert(found == hit(token.rest(), *names, lengths, i as int));
        if found {
            if let Some(v) = v {
                ptr_mut_write(value, Tracked(out), p.with_addr(p.addr() + v));
            }
            return i as i32;
        }
        i += 1;
    }
    -1
}
}
