//! What setenv, putenv and unsetenv do with the records.
//!
//! `environment` and `enlarge` are trusted. Everything that is read or written
//! after them is read or written with the permission for its place.
#[cfg(verus_keep_ghost)]
use crate::caller::{End, content, ends, holds, pointing};
use crate::{
    caller::{Cells, Room, Text},
    heap::{self, at},
};
use core::ptr;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
use vstd::{
    prelude::*,
    raw_ptr::{ptr_mut_write, ptr_ref},
};

verus! {

pub struct Name{pub len:usize,pub eq:bool}
pub open spec fn named(s:Seq<u8>,n:usize,eq:bool)->bool {
    &&& n<=s.len()
    &&& if eq {n<s.len() && s[n as int]==b'='} else {n==s.len()}
    &&& forall |i:int| 0<=i<n ==> #[trigger] s[i]!=b'='
}
/// The length of the name at the start of a string, and whether `=` ends it.
pub(crate) fn name(s:Text<'_,u8>)->(r:Name)
    requires s.rest().len()<usize::MAX
    ensures named(s.rest(),r.len,r.eq)
{
    let ghost all=s.rest();
    let mut left=s.again();
    let mut i=0usize;
    proof {assert(all.skip(0)=~=all);}
    loop invariant all==s.rest(),i<=all.len()<usize::MAX,left.rest()==all.skip(i as int),
        forall |j:int| 0<=j<i ==> #[trigger] all[j]!=b'='
        decreases all.len()-i
    {
        let b= *left.peek();
        if b==b'=' || b==0{return Name{len:i,eq:b==b'='};}
        left.skip();
        proof {assert(all.skip(i as int).skip(1)=~=all.skip(i+1));}
        i+=1;
    }
}
pub open spec fn equal_key(rec:Seq<u8>,key:Seq<u8>,n:usize)->bool {
    &&& n<rec.len() && rec[n as int]==b'='
    &&& forall |j:int| 0<=j<n ==> #[trigger] rec[j]==key[j]
}
pub(crate) fn matches(p:Text<'_,u8>,k:&Text<'_,u8>,n:usize)->(r:bool)
    requires 0<n<=k.rest().len()
    ensures r==equal_key(p.rest(),k.rest(),n)
{
    let ghost (s,t)=(p.rest(),k.rest());
    let (mut a,mut b)=(p.again(),k.again());
    let mut i=0usize;
    proof {assert(s.skip(0)=~=s);assert(t.skip(0)=~=t);}
    loop invariant s==p.rest(),t==k.rest(),0<n<=t.len(),i<=n,i<=s.len(),
        a.rest()==s.skip(i as int),b.rest()==t.skip(i as int),
        forall |j:int| 0<=j<i ==> #[trigger] s[j]==t[j]
        decreases n-i
    {
        let c= *a.peek();
        if i==n{return c==b'=';}
        if c!= *b.peek() {
            proof {assert(i<s.len() ==> s[i as int]!=t[i as int]);}
            return false;
        }
        a.skip();
        b.skip();
        proof {
            assert(s.skip(i as int).skip(1)=~=s.skip(i+1));
            assert(t.skip(i as int).skip(1)=~=t.skip(i+1));
        }
        i+=1;
    }
}
pub fn keep(hit:Option<usize>,overwrite:i32)->(r:bool)
    ensures r==(hit.is_some() && overwrite==0)
{hit.is_some() && overwrite==0}
pub fn retain(read:usize,write:usize,found:bool)->(r:(usize,bool))
    requires write<=read,read<usize::MAX
    ensures r.0<=read+1,
       found ==> r.0==write && !r.1,
       !found ==> r.0==write+1 && r.1
{ let _=read; if found{(write,false)}else{(write+1,true)} }
#[allow(clippy::question_mark)]
pub fn allocation(name:usize,value:usize,header:usize)->(r:Option<usize>)
    ensures r.is_some() == ((name as int)+value+header+2<=isize::MAX),
      r.is_some() ==> (r.unwrap() as int)==(name as int)+value+header+2
{
    let Some(x)=name.checked_add(value) else{return None;};
    let Some(y)=x.checked_add(2) else{return None;};
    let Some(z)=y.checked_add(header) else{return None;};
    if z>isize::MAX as usize {None}else{Some(z)}
}
#[allow(clippy::question_mark)]
pub fn append_size(n:usize)->(r:Option<usize>)
    ensures r.is_some() == (((n as int)+2)*8<=isize::MAX),
      r.is_some() ==> r.unwrap() as int==((n as int)+2)*8
{
    let Some(x)=n.checked_add(2) else{return None;};
    let Some(y)=x.checked_mul(8) else{return None;};
    if y>isize::MAX as usize{None}else{Some(y)}
}

/// The records: the address and the string of each.
pub type Records=Seq<(*mut u8,Seq<u8>)>;

/// The vector `e` has these records, and a null pointer behind them.
pub(crate) open spec fn listed(cells:Cells<*mut u8>,e:*mut *mut u8,v:Records)->bool {
    &&& held(cells,e,v.len() as int)
    &&& cells.map[v.len() as int].value()@.addr==0
    &&& forall |i:int| 0<=i<v.len() ==>
        #[trigger] cells.map[i].value()==v[i].0 && v[i].0@.addr!=0
}
/// Elements 0 to `n` of the vector have a value.
pub(crate) open spec fn held(cells:Cells<*mut u8>,e:*mut *mut u8,n:int)->bool {
    &&& holds(cells,e,n+1)
    &&& forall |i:int| 0<=i<=n ==> (#[trigger] cells.map[i]).is_init()
}
/// Each record is a string.
pub(crate) open spec fn strings(names:Map<int,&Cells<u8>>,v:Records)->bool {
    forall |i:int| 0<=i<v.len() ==> {
        &&& #[trigger] names.dom().contains(i)
        &&& holds(*names[i],v[i].0,v[i].1.len() as int+1)
        &&& ends(*names[i],v[i].1.len() as int)
        &&& v[i].1==content(*names[i],v[i].1.len() as int)
    }
}

type Environment<'a>=(Ghost<Records>,Tracked<Cells<*mut u8>>,Tracked<Map<int,&'a Cells<u8>>>);

/// The environment, which the C program may have replaced or changed.
///
/// # Safety
/// `e` is an array of pointers that ends with null, and each of the others is a
/// string. The strings do not change during `'a`, and nobody else uses the array
/// meanwhile: it is taken only once in a call.
#[verifier::external_body]
#[inline(always)]
unsafe fn environment<'a>(e:*mut *mut u8)
    ->(r:Environment<'a>)
    requires pointing(e)
    ensures listed(r.1@,e,r.0@),strings(r.2@,r.0@)
{
    let _=e;
    (Ghost::assume_new(),Tracked::assume_new(),Tracked::assume_new())
}

/// `realloc` of a vector to `size` bytes. The new one has the first `n` elements of
/// the old one. Null if there is no memory; then nothing has changed.
///
/// # Safety
/// `e` is a block of the C allocator.
#[verifier::external_body]
#[inline(always)]
unsafe fn enlarge(e:*mut *mut u8,size:usize,Ghost(n):Ghost<int>,Tracked(cells):Tracked<Cells<*mut u8>>)
    ->(r:(*mut *mut u8,Tracked<Cells<*mut u8>>))
    requires holds(cells,e,n),0<=n,n*8<=size<=isize::MAX
    ensures r.0@.addr!=0 ==> holds(r.1@,r.0,size as int/8)
        && forall |i:int| 0<=i<n ==> (#[trigger] r.1@.map[i]).opt_value()==cells.map[i].opt_value()
{
    // SAFETY: the contract. The permission for the old block ends here.
    (unsafe{heap::realloc(e.cast(),size)}.cast(),Tracked::assume_new())
}

/// Element `i`.
#[inline(always)]
fn load(e:*mut *mut u8,i:usize,Ghost(n):Ghost<int>,Tracked(cells):Tracked<&Cells<*mut u8>>)->(r:*mut u8)
    requires held(*cells,e,n),i<=n
    ensures r==cells.map[i as int].value()
{
    proof {place::<*mut u8>(e@.addr as int,i as int,n+1);}
    assert(cells.map.dom().contains(i as int));
    *ptr_ref(at(e,i),Tracked(cells.map.tracked_borrow(i as int)))
}
/// Stores into element `i` of `n`.
#[inline(always)]
fn put(e:*mut *mut u8,i:usize,p:*mut u8,Ghost(n):Ghost<int>,Tracked(cells):Tracked<&mut Cells<*mut u8>>)
    requires holds(*old(cells),e,n),i<n
    ensures holds(*final(cells),e,n),final(cells).map[i as int].opt_value()==MemContents::Init(p),
        forall |j:int| 0<=j<n && j!=i ==> #[trigger] final(cells).map[j]==old(cells).map[j]
{
    proof {place::<*mut u8>(e@.addr as int,i as int,n);}
    assert(cells.map.dom().contains(i as int));
    let tracked mut one=cells.map.tracked_remove(i as int);
    ptr_mut_write(at(e,i),Tracked(&mut one),p);
    proof {cells.map.tracked_insert(i as int,one);}
}
/// The address of an element does not wrap.
proof fn place<T>(start:int,i:int,n:int)
    requires 0<=i<n,0<=start,start+n*heap::width::<T>()<=usize::MAX
    ensures 0<=i*heap::width::<T>(),start+i*heap::width::<T>()<=usize::MAX
{
    vstd::arithmetic::mul::lemma_mul_inequality(i,n,heap::width::<T>());
    vstd::arithmetic::mul::lemma_mul_nonnegative(i,heap::width::<T>());
}

/// The vector of the environment, or none.
#[allow(dead_code)] // The ghost fields.
pub(crate) struct Vector<'a> {
    at:*mut *mut u8,
    v:Ghost<Records>,
    cells:Tracked<Cells<*mut u8>>,
    names:Tracked<Map<int,&'a Cells<u8>>>,
}
impl<'a> Vector<'a> {
    pub(crate) closed spec fn sound(self)->bool {
        &&& self.v@.len()<usize::MAX
        &&& strings(self.names@,self.v@)
        &&& if self.at@.addr==0 {self.v@.len()==0} else {listed(self.cells@,self.at,self.v@)}
    }
    pub(crate) closed spec fn records(self)->Records {self.v@}
    /// What the first `n` elements point to now.
    pub(crate) closed spec fn slots(self,n:int)->Seq<*mut u8> {content(self.cells@,n)}

    /// # Safety
    /// `e` is null, or as `environment` says.
    pub(crate) unsafe fn new(e:*mut *mut u8)->(r:Self)
        requires e@.addr==0 || pointing(e)
        ensures r.sound()
    {
        broadcast use {vstd::layout::layout_of_primitives,vstd::layout::layout_of_references_and_pointers_for_sized_types};
        if e.addr()==0 {
            return Self{at:e,v:Ghost(Seq::empty()),cells:nothing(),names:Tracked(Map::tracked_empty())};
        }
        let (v,cells,names)=unsafe{environment(e)};
        proof {
            let n=v@.len()+1;
            assert(n<=n*heap::width::<*mut u8>()) by (nonlinear_arith) requires heap::width::<*mut u8>()>0,n>0;
        }
        Self{at:e,v,cells,names}
    }
    /// Record `i`.
    pub(crate) fn get(&self,i:usize)->(r:*mut u8)
        requires self.sound(),i<self.records().len()
        ensures r==self.records()[i as int].0
    {
        load(self.at,i,Ghost(self.v@.len() as int),Tracked(self.cells.borrow()))
    }
    pub(crate) fn count(&self)->(r:usize)
        requires self.sound()
        ensures r==self.records().len()
    {
        if self.at.addr()==0{return 0;}
        let ghost n=self.v@.len() as int;
        let mut i=0;
        loop
           invariant self.sound(),self.at@.addr!=0,i<=n,n==self.v@.len()
           decreases n-i
        {
            if load(self.at,i,Ghost(n),Tracked(self.cells.borrow())).addr()==0 {return i;}
            i+=1;
        }
    }
    /// The first record from `from` on with the name that the first `n` bytes of `k` are.
    pub(crate) fn first(&self,from:usize,k:&Text<'_,u8>,n:usize)->(r:Option<usize>)
        requires self.sound(),0<n<=k.rest().len(),from<=self.records().len()
        ensures match r {
            Some(i) => from<=i<self.records().len() && equal_key(self.records()[i as int].1,k.rest(),n)
                && no_match(self.records(),k.rest(),n,from as int,i as int),
            None => no_match(self.records(),k.rest(),n,from as int,self.records().len() as int),
        }
    {
        if self.at.addr()==0{return None;}
        let ghost v=self.v@;
        let ghost m=v.len() as int;
        let mut i=from;
        loop
          invariant self.sound(),self.at@.addr!=0,v==self.v@,m==v.len(),0<n<=k.rest().len(),from<=i<=m,
              no_match(v,k.rest(),n,from as int,i as int)
          decreases m-i
        {
            let p=load(self.at,i,Ghost(m),Tracked(self.cells.borrow()));
            if p.addr()==0 {return None;}
            assert(self.names@.dom().contains(i as int));
            let record=Text::known(p as *const u8,Ghost(v[i as int].1.len() as int),
                Tracked(*self.names.borrow().tracked_borrow(i as int)));
            if matches(record,k,n) {return Some(i);}
            i+=1;
        }
    }
    /// Takes the records with this name out, and gives the number of the others.
    pub(crate) fn compact(&mut self,k:&Text<'_,u8>,n:usize)->(r:usize)
        requires old(self).sound(),0<n<=k.rest().len()
        ensures r==kept(old(self).records(),k.rest(),n,old(self).records().len() as int).len(),
            old(self).records().len()>0 ==>
                final(self).slots(r as int)==kept(old(self).records(),k.rest(),n,old(self).records().len() as int)
                && final(self).slots(r+1)[r as int]@.addr==0
    {
        if self.at.addr()==0{return 0;}
        let e=self.at;
        let ghost v=self.v@;
        let ghost m=v.len() as int;
        let mut i=0usize;
        let mut w=0usize;
        let ghost mut prefix:Seq<*mut u8>=Seq::empty();
        loop
           invariant e@.addr!=0,e==self.at,v==old(self).v@,m==v.len()<usize::MAX,0<n<=k.rest().len(),w<=i<=m,
                     strings(self.names@,v),held(self.cells@,e,m),
                     prefix==kept(v,k.rest(),n,i as int),prefix.len()==w,
                     self.cells@.map[m].value()@.addr==0,
                     forall |j:int| 0<=j<w ==> (#[trigger] self.cells@.map[j]).value()==prefix[j],
                     forall |j:int| i<=j<m ==> (#[trigger] self.cells@.map[j]).value()==v[j].0 && v[j].0@.addr!=0
           decreases m-i
        {
            let p=load(e,i,Ghost(m),Tracked(self.cells.borrow()));
            if p.addr()==0 {
                assert(i==m);
                if w<i {put(e,w,ptr::null_mut(),Ghost(m+1),Tracked(self.cells.borrow_mut()));}
                proof {
                    assert(self.slots(w as int)=~=prefix);
                    assert(self.cells@.map[w as int].value()@.addr==0);
                }
                return w;
            }
            assert(i<m);
            assert(self.names@.dom().contains(i as int));
            let record=Text::known(p as *const u8,Ghost(v[i as int].1.len() as int),
                Tracked(*self.names.borrow().tracked_borrow(i as int)));
            let (next,write)=retain(i,w,matches(record,k,n));
            if write {
                if w<i {put(e,w,p,Ghost(m+1),Tracked(self.cells.borrow_mut()));}
                proof {prefix=prefix.push(p);}
            }
            i+=1;
            w=next;
        }
    }
    /// Puts `p` in the place of record `i`.
    pub(crate) fn replace(&mut self,i:usize,p:*mut u8)
        requires old(self).sound(),i<old(self).records().len()
        ensures final(self).slots(old(self).records().len() as int+1)
            ==old(self).slots(old(self).records().len() as int+1).update(i as int,p)
    {
        put(self.at,i,p,Ghost(self.v@.len() as int+1),Tracked(self.cells.borrow_mut()));
        proof {
            let n=self.v@.len() as int+1;
            assert(content(self.cells@,n)=~=content(old(self).cells@,n).update(i as int,p));
        }
    }
    /// The records with `p` behind them in a larger vector, or none without memory.
    /// `same` tells that this vector is a block that may be enlarged.
    ///
    /// # Safety
    /// If `same` is set, the vector is a block of the C allocator.
    #[allow(clippy::question_mark, unused_mut)]
    pub(crate) unsafe fn append(self,n:usize,p:*mut u8,same:bool)->(r:Option<Appended>)
        requires self.sound(),n==self.records().len()
        ensures r matches Some(new) ==> new.has(self.records(),p)
    {
        broadcast use {vstd::layout::layout_of_primitives,vstd::layout::layout_of_references_and_pointers_for_sized_types};
        vstd::layout::layout_for_type_is_valid::<*mut u8>();
        let ghost v=self.v@;
        let size=match append_size(n) {Some(size)=>size,None=>{return None;}};
        let Tracked(old)=self.cells;
        assert(crate::caller::width::<*mut u8>()==8);
        assert(n>0 ==> listed(old,self.at,v));
        assert(size as int/8==n+2);
        let (e,mut cells)=if same && self.at.addr()!=0 {
            let (e,cells)=unsafe{enlarge(self.at,size,Ghost(n as int),Tracked(old))};
            if e.addr()==0 {return None;}
            assert(holds(cells@,e,n+2));
            assert forall |j:int| 0<=j<n implies (#[trigger] cells@.map[j]).opt_value()==MemContents::Init(v[j].0) by {
                assert(old.map[j].is_init() && old.map[j].value()==v[j].0);
            }
            (e,cells)
        } else {
            proof {
                let align=heap::grain::<*mut u8>();
                if align>8 {vstd::arithmetic::div_mod::lemma_small_mod(8,align as nat);}
            }
            let Some((e,Tracked(map)))=heap::array::<*mut u8>(n+2) else {return None;};
            let tracked fresh=Cells{map};
            let mut cells=Tracked(fresh);
            let mut i=0;
            while i<n
                invariant i<=n,n==v.len(),n>0 ==> listed(old,self.at,v),holds(cells@,e,n+2),
                    forall |j:int| 0<=j<i ==> (#[trigger] cells@.map[j]).opt_value()==MemContents::Init(v[j].0)
                decreases n-i
            {
                let one=load(self.at,i,Ghost(n as int),Tracked(&old));
                put(e,i,one,Ghost(n+2),Tracked(cells.borrow_mut()));
                i+=1;
            }
            (e,cells)
        };
        put(e,n,p,Ghost(n+2),Tracked(cells.borrow_mut()));
        put(e,n+1,ptr::null_mut(),Ghost(n+2),Tracked(cells.borrow_mut()));
        Some(Appended{at:e,cells})
    }
}
/// No permission.
#[inline(always)]
fn nothing<T>()->Tracked<Cells<T>> {
    let tracked cells=Cells{map:Map::tracked_empty()};
    Tracked(cells)
}
/// A new vector.
#[allow(dead_code)] // The ghost field.
pub(crate) struct Appended {at:*mut *mut u8,cells:Tracked<Cells<*mut u8>>}
impl Appended {
    /// The records `v`, `p` behind them, and null.
    pub(crate) closed spec fn has(self,v:Records,p:*mut u8)->bool {
        let n=v.len() as int;
        &&& holds(self.cells@,self.at,n+2)
        &&& forall |i:int| 0<=i<n ==> (#[trigger] self.cells@.map[i]).opt_value()==MemContents::Init(v[i].0)
        &&& self.cells@.map[n].opt_value()==MemContents::Init(p)
        &&& self.cells@.map[n+1].is_init() && self.cells@.map[n+1].value()@.addr==0
    }
    pub(crate) fn publish(self)->*mut *mut u8 {self.at}
}
pub open spec fn no_match(v:Records,k:Seq<u8>,n:usize,from:int,to:int)->bool {
    forall |j:int| from<=j<to ==> !equal_key((#[trigger] v[j]).1,k,n)
}
/// The records before `i` with another name.
pub open spec fn kept(v:Records,k:Seq<u8>,n:usize,i:int)->Seq<*mut u8>
    decreases i
{
    if i<=0 {Seq::empty()}
    else if equal_key(v[i-1].1,k,n){kept(v,k,n,i-1)}
    else{kept(v,k,n,i-1).push(v[i-1].0)}
}

/// `name=value` with a zero.
pub open spec fn joined(name:Seq<u8>,value:Seq<u8>)->Seq<u8> {
    (name.push(b'=')+value).push(0)
}
/// A new block with the head of `Owned` and `name=value` behind it, or none
/// without memory.
#[allow(clippy::question_mark)]
pub(crate) fn assemble(name:&[u8],value:&[u8])->(r:Option<Assembled>)
    ensures r matches Some(new) ==> new.has(joined(name@,value@))
{
    let size=match allocation(name.len(),value.len(),8) {Some(size)=>size,None=>{return None;}};
    heap::byte();
    let Some((block,Tracked(map)))=heap::array::<u8>(size) else {return None;};
    let (head,mut text)=Room::of(block,size,Tracked(map)).split(8);
    let mut head=head.pointers();
    head.set(0,ptr::null_mut());
    text.copy(name);
    text.set(name.len(),b'=');
    text.copy_at(name.len()+1,value);
    text.set(name.len()+1+value.len(),0);
    proof {
        let all=joined(name@,value@);
        assert(all.len()==text.all().len());
        assert forall |i:int| 0<=i<all.len() implies #[trigger] text.all()[i]==MemContents::Init(all[i]) by {}
    }
    Some(Assembled{block,text})
}
#[allow(dead_code)] // The proof speaks of the text.
pub(crate) struct Assembled {block:*mut u8,text:Room<'static,u8>}
impl Assembled {
    pub(crate) closed spec fn has(self,s:Seq<u8>)->bool {
        &&& self.text.all().len()==s.len()
        &&& self.text.start()==self.block@.addr+8
        &&& forall |i:int| 0<=i<s.len() ==> #[trigger] self.text.all()[i]==MemContents::Init(s[i])
    }
    pub(crate) fn publish(self)->*mut u8 {self.block}
}
}
