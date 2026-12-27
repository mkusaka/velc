//! The items %c, %s and %[: bytes that a set admits, stored as they are or as
//! wide characters. Width and membership concern the bytes.
#![allow(
    clippy::collapsible_if,
    clippy::manual_unwrap_or,
    clippy::manual_unwrap_or_default
)] // as the verifier reads them
use super::super::caller::{Cells, Room, put};
#[cfg(verus_keep_ghost)]
use super::super::caller::{holds, inside, lendable, place, width};
use super::item::{Item, Source};
use super::{Fail, alloc_extend, alloc_extent, alloc_initial, decode_outcome, errno, observed};
use core::ffi::c_void;
use core::ptr::null_mut;
use vstd::prelude::*;
use vstd::raw_ptr::{PointsTo, ptr_mut_write};

unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn mbrtowc(dst: *mut i32, src: *const u8, n: usize, state: *mut [u32; 2]) -> usize;
    fn mbsinit(state: *const [u32; 2]) -> i32;
}

verus! {
const ENOMEM:i32=12;
/// Whether the set text in `at..end` names `c`. A dash between two characters
/// is a range; the upper end belongs to the set even if the range is empty.
pub open spec fn names(f:Seq<u8>,at:int,end:int,c:u8)->bool
    decreases end-at
{
    if at>=end {false}
    else if f[at]==45 && at+1<end {f[at-1]<=c<=f[at+1] || c==f[at+1] || names(f,at+2,end,c)}
    else {c==f[at] || names(f,at+1,end,c)}
}
pub(super) struct Set {inside:[bool;256]}
impl Set {
    pub closed spec fn has(self,c:u8)->bool {self.inside@[c as int]}
    #[inline(always)]
    pub(super) fn contains(&self,c:u8)->(r:bool)
        ensures r==self.has(c)
    {self.inside[c as usize]}
    #[inline(always)]
    fn full(value:bool)->(r:Self)
        ensures forall|c:u8| r.has(c)==value
    {Self{inside:[value;256]}}
    #[inline(always)]
    fn put(&mut self,b:u8,value:bool)
        ensures forall|c:u8| final(self).has(c)==if c==b{value}else{old(self).has(c)}
    {self.inside[b as usize]=value;}
    #[inline(always)]
    pub(super) fn all()->(r:Self)
        ensures forall|c:u8| r.has(c)
    {Self::full(true)}
    /// Everything but the blanks. The set must be `all`.
    #[inline(always)]
    pub(super) fn drop_blanks(&mut self)
        requires forall|c:u8| old(self).has(c)
        ensures forall|c:u8| final(self).has(c)==!(9<=c<=13||c==32)
    {
        self.put(9,false);self.put(10,false);self.put(11,false);
        self.put(12,false);self.put(13,false);self.put(32,false);
    }
    /// Give what the text at `p` names the value `on`. Returns its end.
    #[inline(always)]
    fn name(&mut self,f:&[u8],p:usize,end:usize,on:bool)->(q:usize)
        requires 0<p<end<f@.len()
        ensures p<q<=end,
            forall|c:u8| (#[trigger] final(self).has(c)==on || names(f@,q as int,end as int,c))
                ==(old(self).has(c)==on || names(f@,p as int,end as int,c))
    {
        let b=observed(f,p);
        let ghost before=*self;
        let mut q=p+1;
        if b==45 && q<end {
            let low=observed(f,p-1);
            let high=observed(f,q);
            let mut c=low;
            while c<high
                invariant low<=c,c<=high||c==low,
                    forall|x:u8| #[trigger] self.has(x)==if low<=x<c {on}else{before.has(x)}
                decreases high-c
            {self.put(c,on);c+=1;}
            self.put(high,on);
            q+=1;
        } else {
            self.put(b,on);
        }
        q
    }
    /// Become the set whose text starts at `from`. Returns where that ends.
    pub(super) fn parse(&mut self,f:&[u8],from:usize)->(r:Option<usize>)
        requires from<=f@.len(),f@.len()<usize::MAX
        ensures r.is_some() ==> {
            let invert=from<f@.len() && f@[from as int]==94;
            let first=if invert{from as int+1}else{from as int};
            let end=r.unwrap();
            &&& first<end<f@.len() && f@[end as int]==93
            &&& forall|j:int| first<j<end ==> f@[j]!=93
            &&& forall|c:u8| final(self).has(c)==((c==f@[first] || names(f@,first+1,end as int,c))!=invert)
        }
    {
        let invert=from<f.len() && observed(f,from)==94;
        let first=if invert{from+1}else{from};
        if first>=f.len() {return None;}
        let mut end=first+1;
        while end<f.len() && observed(f,end)!=93
            invariant first<end<=f@.len(),f@.len()<usize::MAX,
                forall|j:int| first<j<end ==> f@[j]!=93
            decreases f@.len()-end
        {end+=1;}
        if end>=f.len() {return None;}
        self.inside=[invert;256];
        self.put(observed(f,first),!invert);
        let mut p=first+1;
        while p<end
            invariant first<p<=end<f@.len(),
                forall|c:u8| ((self.has(c)!=invert) || names(f@,p as int,end as int,c))
                    ==(c==f@[first as int] || names(f@,first+1,end as int,c))
            decreases end-p
        {p=self.name(f,p,end,!invert);}
        Some(end)
    }
}

/// A unit in memory has so many bytes.
pub(super) open spec fn unit(wide:bool)->int {if wide{4}else{1}}
/// The right to the storage at `at`, which `malloc` or `realloc` gave.
#[verifier::external_body]
tracked struct Block {_p:core::marker::PhantomData<*mut u8>}
impl Block {
    uninterp spec fn at(self)->*mut u8;
}
/// Storage as bytes or as wide characters.
#[allow(dead_code)] // Only the proof reads the fields.
tracked struct Storage {bytes:Cells<u8>,words:Cells<i32>,block:Block}
impl Storage {
    /// This is storage at `at` for `n` units.
    spec fn is(self,at:*mut u8,n:int,wide:bool)->bool {
        &&& self.block.at()==at
        &&& if wide {holds(self.words,at as *mut i32,n)} else {holds(self.bytes,at,n)}
    }
}
/// Storage for `n` units instead of that for `cap`, whose units stay. No change if there
/// is no memory.
#[verifier::external_body]
#[inline(always)]
fn enlarge(at:&mut *mut u8,cap:&mut usize,n:usize,bytes:usize,wide:bool,Tracked(own):Tracked<&mut Option<Storage>>)->(r:bool)
    requires 0<n,bytes==n*unit(wide),*old(cap)<n,
        *old(cap)==0 ==> old(at)@.addr==0,
        *old(cap)!=0 ==> *old(own) is Some && old(own)->0.is(*old(at),*old(cap) as int,wide)
    ensures !r ==> *final(own)==*old(own) && *final(at)==*old(at) && *final(cap)==*old(cap),
        r ==> *final(cap)==n && final(at)@.addr!=0 && *final(own) is Some
            && final(own)->0.is(*final(at),n as int,wide)
    opens_invariants none
    no_unwind
{
    let _=wide;
    // SAFETY: null, or a block of the allocator that goes away.
    let new=unsafe {if at.is_null() {malloc(bytes)} else {realloc(at.cast(),bytes)}};
    if new.is_null() {return false;}
    *at=new.cast();
    *cap=n;
    true
}
/// Give storage back.
#[verifier::external_body]
#[inline(always)]
fn give_back(at:*mut u8,cap:&mut usize,Tracked(own):Tracked<&mut Option<Storage>>)
    requires *old(cap)!=0,*old(own) is Some,old(own)->0.block.at()==at
    ensures *final(cap)==0,*final(own) is None
    opens_invariants none
    no_unwind
{
    *cap=0;
    // SAFETY: a block of the allocator that nobody uses any more.
    unsafe {free(at.cast())}
}
/// The array of the C caller, whose units of so many bytes up to `next` are used.
#[verifier::external_body]
tracked struct Array {_p:core::marker::PhantomData<*mut u8>}
impl Array {
    uninterp spec fn at(self)->*mut u8;
    uninterp spec fn unit(self)->int;
    uninterp spec fn next(self)->int;
}
/// The C caller has units of so many bytes at `at`, as many as the item needs with the zero
/// behind it. Only `promised` says so.
pub(super) uninterp spec fn enough(at:*mut u8,unit:int)->bool;
/// A destination without storage of its own: null, or an aligned array that is long enough.
/// Its first unit ends in front of the end of the address space.
pub(super) open spec fn receives(at:*mut u8,unit:int)->bool {
    at@.addr==0 || enough(at,unit) && at@.addr as int%unit==0 && at@.addr+unit<=usize::MAX
}
/// The array of the C caller.
///
/// # Safety
/// `receives` says what `at` is. Nobody else uses the array.
#[verifier::external_body]
#[inline(always)]
unsafe fn array(at:*mut u8,Ghost(unit):Ghost<int>)->(r:Tracked<Array>)
    requires receives(at,unit)
    ensures r@.at()==at,r@.unit()==unit,r@.next()==0
{
    let _=at;
    Tracked::assume_new()
}
/// The place of the next unit of the item. How long an item gets is not known, so the
/// caller promises it for each unit. All units have the size that the array has, so that
/// no two places overlap.
#[verifier::external_body]
#[inline(always)]
fn claim<T>(at:*mut u8,used:&mut usize,Tracked(array):Tracked<&mut Array>)->(r:Tracked<PointsTo<T>>)
    requires at@.addr!=0,old(array).at()==at,old(array).unit()==width::<T>(),old(array).next()==*old(used)
    ensures final(array).at()==at,final(array).unit()==old(array).unit(),final(array).next()==*final(used),*final(used)==*old(used)+1,
        at@.addr+*final(used)*width::<T>()<=usize::MAX,r@.ptr()==place(at as *mut T,*old(used) as int)
    opens_invariants none
    no_unwind
{
    let _=at;
    *used=used.wrapping_add(1);
    Tracked::assume_new()
}
/// Store unit `k` of storage.
#[inline(always)]
fn keep(at:*mut u8,k:usize,unit:i32,wide:bool,Ghost(cap):Ghost<int>,Tracked(own):Tracked<&mut Option<Storage>>)
    requires k<cap,*old(own) is Some,old(own)->0.is(at,cap,wide)
    ensures *final(own) is Some,final(own)->0.is(at,cap,wide)
    opens_invariants none
    no_unwind
{
    let tracked own=own.tracked_borrow_mut();
    if wide {
        put(at as *mut i32,k,unit,Ghost(cap),Tracked(&mut own.words));
    } else {
        put(at,k,unit as u8,Ghost(cap),Tracked(&mut own.bytes));
    }
}
/// Store one element of the caller's array.
#[inline(always)]
fn put_one<T>(at:*mut T,k:usize,v:T,Tracked(cell):Tracked<PointsTo<T>>)
    requires cell.ptr()==place(at,k as int),at@.addr+(k+1)*width::<T>()<=usize::MAX
{
    proof {
        inside::<T>(at@.addr as int,k as int,k+1);
    }
    let tracked mut cell=cell;
    ptr_mut_write(at.with_addr(at.addr()+k*size_of::<T>()),Tracked(&mut cell),v);
}

/// Where the units go: nowhere (null), the caller's array, or storage of `cap`
/// units that is freed unless it is published.
#[allow(dead_code)] // Only the proof reads two of the fields.
struct Store {
    at:*mut u8,
    cap:usize,
    used:usize,
    wide:bool,
    own:Tracked<Option<Storage>>,
    array:Tracked<Array>,
    /// The program has the storage now.
    done:Ghost<bool>,
}
impl Store {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.cap==0&&!self.done@ ==> self.array@.at()==self.at
            && self.array@.unit()==unit(self.wide) && self.array@.next()==self.used
        &&& self.cap!=0 ==> self.at@.addr!=0 && self.used<=self.cap && self.own@ is Some
            && self.own@->0.is(self.at,self.cap as int,self.wide)
    }
    /// There is a place for one more unit.
    spec fn free(self)->bool {!self.done@ && (self.cap!=0 ==> self.used<self.cap)}
    /// Make the storage `cap` units long, which is more than before.
    fn resize(&mut self,cap:Option<usize>)->(r:Result<(),Fail>)
        requires !old(self).done@,old(self).cap==0 ==> old(self).at@.addr==0 && old(self).used==0,
            cap.is_some() ==> cap.unwrap()>old(self).cap
        ensures r.is_ok() ==> final(self).free() && final(self).cap!=0,final(self).wide==old(self).wide,
            final(self).used==old(self).used
    {
        proof {use_type_invariant(&*self);}
        let n=match cap {Some(n)=>n,None=>0};
        let bytes=match alloc_extent(n,self.wide) {Some(k)=>k,None=>0};
        if bytes==0 {
            errno(ENOMEM);
            return Err(Fail::Input);
        }
        if enlarge(&mut self.at,&mut self.cap,n,bytes,self.wide,Tracked(self.own.borrow_mut())) {Ok(())}
        else {Err(Fail::Input)}
    }
    /// Store a unit as the next one.
    #[inline(always)]
    fn write(&mut self,unit:i32)
        requires old(self).at@.addr!=0,old(self).free()
        ensures final(self).at==old(self).at,final(self).cap==old(self).cap,final(self).wide==old(self).wide,
            final(self).used==old(self).used+1,!final(self).done@
    {
        proof {use_type_invariant(&*self);}
        broadcast use vstd::layout::layout_of_primitives;
        let at=self.at;
        let k=self.used;
        if self.cap==0 {
            if self.wide {
                let Tracked(cell)=claim::<i32>(at,&mut self.used,Tracked(self.array.borrow_mut()));
                put_one(at as *mut i32,k,unit,Tracked(cell));
            } else {
                let Tracked(cell)=claim::<u8>(at,&mut self.used,Tracked(self.array.borrow_mut()));
                put_one(at,k,unit as u8,Tracked(cell));
            }
            return;
        }
        keep(at,k,unit,self.wide,Ghost(self.cap as int),Tracked(self.own.borrow_mut()));
        self.used=k+1;
    }
    #[inline(always)]
    fn push(&mut self,unit:i32)->(r:Result<(),Fail>)
        requires old(self).free()
        ensures r.is_ok() ==> final(self).free()
    {
        if self.at.addr()==0 {return Ok(());}
        self.write(unit);
        if self.used==self.cap {
            self.resize(alloc_extend(self.cap))?;
        }
        Ok(())
    }
}
impl Store {
    /// The storage, which is the program's from now on.
    #[inline(always)]
    fn publish(&mut self)->*mut u8 {
        proof {use_type_invariant(&*self);}
        self.done=Ghost(true);
        self.cap=0;
        self.at
    }
}
impl Drop for Store {
    #[inline(always)]
    fn drop(&mut self)
        opens_invariants none
        no_unwind
    {
        proof {use_type_invariant(&*self);}
        self.done=Ghost(true);
        if self.cap!=0 {give_back(self.at,&mut self.cap,Tracked(self.own.borrow_mut()));}
    }
}
/// The next character of a multibyte string, or why there is none.
#[verifier::external_body]
#[inline(always)]
fn feed(b:u8,unit:&mut i32,state:&mut [u32;2])->usize {
    // SAFETY: references to one byte, one character and a state.
    unsafe {mbrtowc(unit,&b,1,state)}
}
/// Whether the last character is complete.
#[verifier::external_body]
#[inline(always)]
fn complete(state:&[u32;2])->bool {
    // SAFETY: a reference to a state.
    unsafe {mbsinit(state)!=0}
}

/// Read the open item, which is `width` bytes for %c. `dest` is null, an
/// array, or with `allocate` a slot for the storage.
///
/// # Safety
/// `dest` is as said, and nobody else uses it.
#[verifier::exec_allows_no_decreases_clause]
pub(super) unsafe fn field<S:Source>(c:&mut Item<S>,set:&Set,chars:Option<usize>,wide:bool,allocate:bool,dest:*mut u8)
    ->Result<(),Fail>
    requires if allocate {lendable(dest as *mut *mut u8,1)} else {receives(dest,unit(wide))}
{
    let at=if allocate {null_mut()} else {dest};
    let array=unsafe {array(at,Ghost(unit(wide)))};
    let mut store=Store{at,cap:0,used:0,wide,own:Tracked(None),array,done:Ghost(false)};
    if allocate {
        store.resize(alloc_initial(chars))?;
    }
    let mut state=[0u32;2];
    loop
        invariant store.free()
    {
        let b=c.get();
        if b<0 || !set.contains(b as u8) {break;}
        let mut unit=b;
        if wide {
            let outcome=decode_outcome(feed(b as u8,&mut unit,&mut state));
            if outcome==0 {return Err(Fail::Input);}
            if outcome==1 {continue;}
        }
        store.push(unit)?;
    }
    // The byte that ends the item inside of a character stays consumed.
    if wide && !complete(&state) {return Err(Fail::Input);}
    c.unget();
    if c.taken()==0 {return Err(Fail::Match);}
    if let Some(n)=chars {
        if n!=c.taken() {return Err(Fail::Match);}
    }
    if chars.is_none() && store.at.addr()!=0 {
        store.write(0);
    }
    if allocate {
        let mut slot=unsafe {Room::new(dest as *mut *mut u8,1)};
        slot.set(0,store.publish());
    }
    Ok(())
}
}
