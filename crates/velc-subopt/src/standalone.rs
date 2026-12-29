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
fn first(b:&[u8])->(p:usize)
 ensures p<=b.len(),p<b.len() ==> b[p as int]==44,
 forall|i:int| 0<=i<p ==> #[trigger] b[i]!=44
{
 let mut i=0usize;
 while i<b.len()
 invariant i<=b.len(),forall|j:int| 0<=j<i ==> #[trigger] b[j]!=44
 decreases b.len()-i
 {if b.get(i).copied()==Some(44){return i;}i+=1;}
 i
}
fn cursor(p:usize,n:usize)->(r:(usize,bool))
 requires p<=n
 ensures r.0<=n,r.1==(p<n),
 r.0 as int==if p<n{p as int+1}else{n as int}
{if p<n{(p+1,true)}else{(p,false)}}
fn prefix(b:&[u8],k:&[u8])->(r:bool)
 ensures r == (k.len()<=b.len() && forall|i:int| 0<=i<k.len() ==> #[trigger] k[i]==b[i])
{
 if k.len()>b.len(){return false;}
 let mut i=0usize;
 while i<k.len()
 invariant i<=k.len(),k.len()<=b.len(),forall|j:int| 0<=j<i ==> #[trigger] k[j]==b[j]
 decreases k.len()-i
 {
  if k.get(i)!=b.get(i){
   assert(k[i as int]!=b[i as int]);
   return false;
  }
  i+=1;
 }
 true
}
fn match_key(b:&[u8],k:&[u8])->(r:(bool,Option<usize>))
 ensures r.0==(k.len()<=b.len() && (forall|i:int| 0<=i<k.len() ==> #[trigger] k[i]==b[i]) &&
                  (k.len()==b.len() || b[k.len() as int]==61)),
         r.1.is_some() ==> r.0 && r.1.unwrap() as int==k.len() as int+1 && r.1.unwrap()<=b.len(),
         r.0 && k.len()<b.len() ==> r.1.is_some()
{
 if !prefix(b,k){return(false,None);}
 if k.len()==b.len(){return(true,None);}
 if b.get(k.len()).copied()==Some(61){(true,Some(k.len()+1))}else{(false,None)}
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
{
    broadcast use {vstd::layout::layout_of_primitives, vstd::raw_ptr::group_raw_ptr_axioms};
    let p = *opt;
    ptr_mut_write(value, Tracked(out), ptr::null_mut());
    let (len, at) = {
        let input = Text::known(p as *const u8, Ghost(n), Tracked(&*bytes));
        let b = input.slice();
        (b.len(), first(b))
    };
    let (next, split) = cursor(at, len);
    proof {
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
    let b = token.first(at);
    let mut i = 0usize;
    while i <= i32::MAX as usize
        invariant i <= lengths.len(), dictionary(keys, *table, lengths, *names),
            out.ptr() == value, out.is_init(), out.value()@.addr == 0,
            b.len() == at <= n, p@.addr + n <= usize::MAX,
            p == *old(opt), p@.addr <= (*opt)@.addr <= p@.addr + n,
            caller::holds(*bytes, p, n + 1),
        decreases lengths.len() - i,
    {
        let k = *caller::look(keys, i, Ghost(lengths.len() as int + 1), Tracked(table));
        if k.addr() == 0 { return -1; }
        assert(i < lengths.len());
        assert(names.dom().contains(i as int));
        let key = Text::known(k as *const u8, Ghost(lengths[i as int]), Tracked(*names.tracked_borrow(i as int)));
        let (found, v) = match_key(b, key.slice());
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
