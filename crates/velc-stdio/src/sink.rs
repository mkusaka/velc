//! Where the printf family puts its text: the array of a C caller, or a stream.
//!
//! A C caller of `sprintf` does not say how long its array is, and one of
//! `snprintf` may give a size that no object has. What it promises is a place for
//! each element of the output and for the zero behind it, but not more than the
//! size it gave. `Grant` is this promise, and `Places` is the right to these places. It
//! gives each element once, and only one that is there: how many these are is known of a slice from the start, and
//! of the array of a C caller piece by piece (`printed`), because the caller promises
//! places for an output whose length only the printing tells.
#![allow(
    clippy::extra_unused_type_parameters,
    clippy::len_zero,
    clippy::match_like_matches_macro
)] // as the verifier reads them
use super::caller::{Cells, copy, head, put};
#[cfg(verus_keep_ghost)]
use super::caller::{holds, inside, place, pointing, width};
#[cfg(verus_keep_ghost)]
use super::output_bounds::MAX;
use super::output_bounds::{append, nul_at};
use super::reads::Stream;
use super::streams::{__errno_location, wide_streams};
use core::{marker::PhantomData, ptr};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{MemContents, PointsTo};

verus! {

pub(super) const EOVERFLOW:i32=75;

/// The promise about the array at `at`: it has as many places as the output and its zero
/// need, but at most `cap`. It counts the places that it gave, so it gives each one once.
#[verifier::external_body]
pub(super) tracked struct Grant {}
/// Nothing is known for another type than that of the elements.
impl Grant {
    uninterp spec fn at<T>(self)->*mut T;
    uninterp spec fn cap<T>(self)->int;
    uninterp spec fn given<T>(self)->int;
}
/// The elements from `next` on of the array at `at`, which has `cap` at most. The
/// first `size` are there for certain. The array of the promise can start `gone` before.
#[allow(dead_code)] // Only the proof reads the fields.
pub(super) tracked struct Places<T> {
    tracked grant:Grant,
    tracked cells:Cells<T>,
    ghost at:*mut T,
    ghost gone:int,
    ghost cap:int,
    ghost size:int,
    ghost next:int,
}
/// The right and the promise fit together.
spec fn good<T>(p:Places<T>)->bool {
    &&& 0<=p.next<=p.size<=p.cap && 0<=p.gone
    &&& p.grant.given::<T>()==p.gone+p.size && p.grant.cap::<T>()==p.gone+p.cap
    &&& if p.gone==0 {p.at==p.grant.at::<T>()} else {
        &&& p.at==place(p.grant.at::<T>(),p.gone)
        &&& p.grant.at::<T>()@.addr+p.gone*width::<T>()<=usize::MAX
    }
    &&& p.size>0 ==> p.at@.addr+p.size*width::<T>()<=usize::MAX
    &&& forall |i:int| p.next<=i<p.size ==>
        #[trigger] p.cells.map.dom().contains(i) && p.cells.map[i].ptr()==place(p.at,i)
}
/// The array of a C caller.
///
/// # Safety
/// `at` is an array with a place for each element of the output and for the zero
/// behind it, but at most `cap`. They need not have a value, and nobody else uses them.
#[verifier::external_body]
#[inline(always)]
unsafe fn grant<T>(at:*mut T,cap:usize)->(r:Tracked<Grant>)
    requires cap==0 || pointing(at),
    ensures r@.at::<T>()==at,r@.cap::<T>()==cap,r@.given::<T>()==0,
{
    let _=(at,cap);
    Tracked::assume_new()
}
/// The elements of a slice, which are all there.
/// # Safety
/// The right does not know how long the slice is lent: its holder must not outlive that.
#[verifier::external_body]
#[inline(always)]
unsafe fn whole<T>(data:&mut [T])->(r:(*mut T,Tracked<Places<T>>))
    ensures
        good(r.1@),r.1@.at==r.0,r.1@.cap==old(data).len(),r.1@.size==old(data).len(),r.1@.next==0,
{
    (data.as_mut_ptr(),Tracked::assume_new())
}
/// The promise of a C caller about the next piece of the output or the zero behind it:
/// the array has a place for all of it. No proof here knows how long an output gets, so
/// none can check it. All places that were given before have a value, so it is one piece
/// at a time.
///
/// # Safety
/// This piece, and no other, is stored in these places before anything else is asked for.
/// Whoever made the right promised a place for all that is stored, and for nothing more:
/// if the piece is another one, or that promise is broken, false follows.
#[verifier::external_body]
#[inline(always)]
unsafe fn printed<T>(piece:&Piece<'_,T>,Ghost(cells):Ghost<Cells<T>>,Tracked(places):Tracked<&mut Places<T>>)
    requires
        good(*old(places)),0<many(*piece),old(places).next+many(*piece)<=old(places).cap,
        stored(cells,old(places).at,old(places).next),
    ensures
        good(*final(places)),final(places).at==old(places).at,final(places).cap==old(places).cap,
        final(places).next==old(places).next,final(places).next+many(*piece)<=final(places).size,
    opens_invariants none
    no_unwind
{
    let _=piece;
}
/// The next `n` places, which are there.
proof fn claim<T>(tracked places:&mut Places<T>,n:int)->(tracked r:Cells<T>)
    requires good(*old(places)),0<=n,old(places).next+n<=old(places).size,
    ensures
        good(*final(places)),final(places).at==old(places).at,final(places).cap==old(places).cap,
        final(places).size==old(places).size,final(places).next==old(places).next+n,
        n>0 ==> old(places).at@.addr+final(places).next*width::<T>()<=usize::MAX,
        r.map.dom()==vstd::set_lib::set_int_range(old(places).next,final(places).next),
        forall |i:int| old(places).next<=i<final(places).next ==> (#[trigger] r.map[i]).ptr()==place(old(places).at,i),
{
    let part=vstd::set_lib::set_int_range(places.next,places.next+n);
    assert forall |i:int| #[trigger] part.contains(i) implies places.cells.map.dom().contains(i) by {}
    if n>0 {inside::<T>(places.at@.addr as int,places.next+n,places.size);}
    let ghost before=places.cells.map;
    let tracked map=places.cells.map.tracked_remove_keys(part);
    places.next=places.next+n;
    assert forall |i:int| places.next<=i<places.size implies
        #[trigger] places.cells.map.dom().contains(i) && places.cells.map[i].ptr()==place(places.at,i) by {
        assert(before.dom().contains(i));
    }
    assert forall |i:int| part.contains(i) implies (#[trigger] map[i]).ptr()==place(places.at,i) by {
        assert(before.dom().contains(i));
    }
    assert(map.dom()=~=part);
    Cells{map}
}
/// The elements that are not given yet, as an array of their own.
proof fn others<T>(tracked places:Places<T>)->(tracked r:Places<T>)
    requires good(places),0<places.next,
    ensures
        good(r),r.at==place(places.at,places.next),r.cap==places.cap-places.next,
        r.size==places.size-places.next,r.next==0,
{
    let tracked Places{grant,cells,at,gone,cap,size,next}=places;
    let ghost all=cells.map;
    let tracked map=Map::tracked_map_keys(
        cells.map,Map::new(vstd::set_lib::set_int_range(0,size-next),|i:int| i+next));
    let to=place(at,next);
    inside::<T>(at@.addr as int,next,size);
    assert(next*width::<T>()+(size-next)*width::<T>()==size*width::<T>()) by(nonlinear_arith);
    assert(gone*width::<T>()+next*width::<T>()==(gone+next)*width::<T>()) by(nonlinear_arith);
    assert forall |i:int| 0<=i<size-next implies #[trigger] map.dom().contains(i) && map[i].ptr()==place(to,i) by {
        assert(all.dom().contains(i+next));
        inside::<T>(at@.addr as int,i+next,size);
        assert((i+next)*width::<T>()==i*width::<T>()+next*width::<T>()) by(nonlinear_arith);
    }
    Places{grant,cells:Cells{map},at:to,gone:gone+next,cap:cap-next,size:size-next,next:0}
}

/// The array that gets the output. The elements so far have a value.
pub(super) struct Array<'a,T> {
    at:*mut T,
    cap:usize,
    places:Tracked<Places<T>>,
    #[allow(dead_code)] // Only the proof reads it.
    cells:Tracked<Cells<T>>,
    life:PhantomData<&'a mut T>,
}
/// No element.
proof fn none<T>()->(tracked r:Cells<T>)
    ensures r.map==Map::<int,PointsTo<T>>::empty(),
{Cells{map:Map::tracked_empty()}}
/// The first `n` elements at `at` are here and have a value.
spec fn stored<T>(cells:Cells<T>,at:*mut T,n:int)->bool {
    &&& n>0 ==> holds(cells,at,n)
    &&& forall |i:int| 0<=i<n ==> (#[trigger] cells.map[i]).is_init()
}
/// They have these values.
spec fn values<T>(cells:Cells<T>,n:int)->Seq<T> {Seq::new(n as nat,|i:int| cells.map[i].value())}

/// The right to the places of the next piece.
/// # Safety
/// As for `printed`.
#[inline(always)]
unsafe fn reach<T>(Ghost(at):Ghost<*mut T>,piece:Piece<'_,T>,Tracked(places):Tracked<&mut Places<T>>,
    Tracked(cells):Tracked<&mut Cells<T>>)
    requires
        0<many(piece),old(places).next+many(piece)<=old(places).cap,old(places).at==at,good(*old(places)),
        stored(*old(cells),at,old(places).next),
    ensures
        final(places).at==at,final(places).cap==old(places).cap,
        final(places).next==old(places).next+many(piece),
        good(*final(places)),
        holds(*final(cells),at,final(places).next),
        forall |i:int| 0<=i<old(places).next ==> #[trigger] final(cells).map[i]==old(cells).map[i],
    opens_invariants none
    no_unwind
{
    let ghost used=places.next;
    let ghost n=many(piece);
    // SAFETY: the same piece.
    unsafe{printed(&piece,Ghost(*cells),Tracked(places))};
    proof {
        let tracked Cells{map}=claim::<T>(places,n);
        cells.map.tracked_union_prefer_right(map);
        assert forall |i:int| 0<=i<used+n implies
            #[trigger] cells.map.dom().contains(i) && cells.map[i].ptr()==place(at,i) by {}
    }
}
/// `memset` of `n` bytes from element `k` on.
#[verifier::external_body]
#[inline(always)]
fn set_bytes(at:*mut u8,k:usize,b:u8,n:usize,Tracked(cells):Tracked<&mut Cells<u8>>)
    requires holds(*old(cells),at,k+n),
    ensures
        holds(*final(cells),at,k+n),
        forall |i:int| 0<=i<k+n ==> (#[trigger] final(cells).map[i]).opt_value()
            ==if k<=i {MemContents::Init(b)} else {old(cells).map[i].opt_value()},
    opens_invariants none
    no_unwind
{
    // SAFETY: the precondition.
    unsafe{ptr::write_bytes(at.add(k),b,n)}
}

/// Element `k` gets a value.
#[inline(always)]
fn add_one<T>(at:*mut T,k:usize,v:T,Tracked(places):Tracked<&mut Places<T>>,Tracked(cells):Tracked<&mut Cells<T>>)
    requires
        old(places).at==at,old(places).next==k,k+1<=old(places).cap,
        good(*old(places)),stored(*old(cells),at,k as int),
    ensures
        final(places).at==at,final(places).cap==old(places).cap,final(places).next==k+1,
        good(*final(places)),stored(*final(cells),at,k+1),
        values(*final(cells),k+1)==values(*old(cells),k as int).push(v),
    opens_invariants none
    no_unwind
{
    let ghost before=*cells;
    // SAFETY: `put` stores this element there.
    unsafe{reach::<T>(Ghost(at),Piece::Same(&v,1),Tracked(places),Tracked(cells))};
    put(at,k,v,Ghost(k+1),Tracked(cells));
    proof {assert(values(*cells,k+1)=~=values(before,k as int).push(v));}
}
/// These bytes are the elements from `k` on.
#[inline(always)]
fn add_bytes(at:*mut u8,k:usize,from:&[u8],Tracked(places):Tracked<&mut Places<u8>>,Tracked(cells):Tracked<&mut Cells<u8>>)
    requires
        0<from.len(),old(places).at==at,old(places).next==k,k+from.len()<=old(places).cap,
        good(*old(places)),stored(*old(cells),at,k as int),
    ensures
        final(places).at==at,final(places).cap==old(places).cap,final(places).next==k+from.len(),
        good(*final(places)),stored(*final(cells),at,k+from.len()),
        values(*final(cells),k+from.len())==values(*old(cells),k as int)+from@,
    opens_invariants none
    no_unwind
{
    let ghost before=*cells;
    // SAFETY: `copy` stores these bytes there.
    unsafe{reach::<u8>(Ghost(at),Piece::All(from),Tracked(places),Tracked(cells))};
    copy(from,at,k,Ghost(k+from.len()),Tracked(cells));
    proof {assert(values(*cells,k+from.len())=~=values(before,k as int)+from@);}
}
/// `n` equal bytes are the elements from `k` on.
#[inline(always)]
fn add_equal(at:*mut u8,k:usize,b:u8,n:usize,Tracked(places):Tracked<&mut Places<u8>>,Tracked(cells):Tracked<&mut Cells<u8>>)
    requires
        0<n,old(places).at==at,old(places).next==k,k+n<=old(places).cap,
        good(*old(places)),stored(*old(cells),at,k as int),
    ensures
        final(places).at==at,final(places).cap==old(places).cap,final(places).next==k+n,
        good(*final(places)),stored(*final(cells),at,k+n),
        values(*final(cells),k+n)==values(*old(cells),k as int)+Seq::new(n as nat,|i:int| b),
    opens_invariants none
    no_unwind
{
    let ghost before=*cells;
    // SAFETY: `set_bytes` stores these bytes there.
    unsafe{reach::<u8>(Ghost(at),Piece::Same(&b,n),Tracked(places),Tracked(cells))};
    set_bytes(at,k,b,n,Tracked(cells));
    proof {assert(values(*cells,k+n)=~=values(before,k as int)+Seq::new(n as nat,|i:int| b));}
}

impl<'a,T> Array<'a,T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.places@.at==self.at
        &&& self.places@.cap==self.cap
        &&& good(self.places@)
        &&& stored(self.cells@,self.at,self.places@.next)
    }
    /// What was put here.
    pub(super) closed spec fn all(self)->Seq<T> {values(self.cells@,self.places@.next)}
    /// How many elements there can be.
    pub(super) closed spec fn most(self)->int {self.cap as int}

    /// # Safety
    /// As for `grant`.
    #[inline(always)]
    pub(super) unsafe fn new(at:*mut T,cap:usize)->(r:Self)
        requires cap==0 || pointing(at),
        ensures r.most()==cap,r.all()==Seq::<T>::empty(),
    {
        let Tracked(grant)=unsafe{grant::<T>(at,cap)};
        let tracked places=Places{grant,cells:none(),at,gone:0,cap:cap as int,size:0,next:0};
        let r=Self{at,cap,places:Tracked(places),cells:Tracked(none()),life:PhantomData};
        proof {assert(r.all()=~=Seq::<T>::empty());}
        r
    }
    /// All of a slice.
    #[inline(always)]
    pub(super) fn over(data:&'a mut [T])->(r:Self)
        ensures r.most()==old(data).len(),r.all()==Seq::<T>::empty(),
    {
        let cap=data.len();
        // SAFETY: the array keeps the right to itself, and `life` lends the slice as long.
        let (at,places)=unsafe {whole(data)};
        let r=Self{at,cap,places,cells:Tracked(none()),life:PhantomData};
        proof {assert(r.all()=~=Seq::<T>::empty());}
        r
    }
    #[inline(always)]
    pub(super) fn cap(&self)->(r:usize)
        ensures r==self.most(),
        opens_invariants none
        no_unwind
    {self.cap}
    /// Stores the next element.
    #[inline(always)]
    pub(super) fn push(&mut self,k:usize,v:T)
        requires k==old(self).all().len(),k<old(self).most(),
        ensures final(self).all()==old(self).all().push(v),final(self).most()==old(self).most(),
        opens_invariants none
        no_unwind
    {
        proof {use_type_invariant(&*self);}
        add_one::<T>(self.at,k,v,Tracked(self.places.borrow_mut()),Tracked(self.cells.borrow_mut()));
    }
}
impl<'a> Array<'a,u8> {
    /// What is behind the first `k` elements, which are done.
    #[inline(always)]
    pub(super) fn rest(self,k:usize)->(r:Self)
        requires k==self.all().len(),
        ensures r.most()==self.most()-k,r.all()==Seq::<u8>::empty(),
    {
        broadcast use vstd::layout::layout_of_primitives;
        proof {use_type_invariant(&self);}
        if k==0 {
            proof {assert(self.all()=~=Seq::<u8>::empty());}
            return self;
        }
        proof {
            assert(holds(self.cells@,self.at,k as int));
            assert(k*width::<u8>()==k) by(nonlinear_arith) requires width::<u8>()==1;
        }
        let Tracked(places)=self.places;
        let at=self.at.with_addr(self.at.addr()+k);
        assert(at==place(self.at,k as int));
        let r=Self{at,cap:self.cap-k,places:Tracked(others(places)),cells:Tracked(none()),life:PhantomData};
        proof {assert(r.all()=~=Seq::<u8>::empty());}
        r
    }
    /// Stores the next elements.
    #[inline(always)]
    pub(super) fn store(&mut self,k:usize,from:&[u8])
        requires k==old(self).all().len(),k+from.len()<=old(self).most(),
        ensures final(self).all()==old(self).all()+from@,final(self).most()==old(self).most(),
        opens_invariants none
        no_unwind
    {
        proof {use_type_invariant(&*self);}
        if from.len()==0 {
            proof {assert(self.all()=~=old(self).all()+from@);}
            return;
        }
        add_bytes(self.at,k,from,Tracked(self.places.borrow_mut()),Tracked(self.cells.borrow_mut()));
    }
    /// Stores the same byte `n` times.
    #[inline(always)]
    fn store_equal(&mut self,k:usize,b:u8,n:usize)
        requires k==old(self).all().len(),k+n<=old(self).most(),
        ensures final(self).all()==old(self).all()+Seq::new(n as nat,|i:int| b),final(self).most()==old(self).most(),
        opens_invariants none
        no_unwind
    {
        proof {use_type_invariant(&*self);}
        if n==0 {
            proof {assert(self.all()=~=old(self).all()+Seq::new(n as nat,|i:int| b));}
            return;
        }
        add_equal(self.at,k,b,n,Tracked(self.places.borrow_mut()),Tracked(self.cells.borrow_mut()));
    }
}
/// Each byte as a wide character.
pub(super) open spec fn wide(s:Seq<u8>)->Seq<i32> {Seq::new(s.len(),|i:int| s[i] as i32)}
/// The same character `n` times.
pub(super) open spec fn spread(b:u8,n:int)->Seq<i32> {Seq::new(n as nat,|i:int| b as i32)}
/// Each character as a byte.
pub(super) open spec fn narrowed(s:Seq<i32>)->Seq<u8> {Seq::new(s.len(),|i:int| s[i] as u8)}

impl<'a> Array<'a,i32> {
    /// Stores ASCII characters as the next elements.
    #[inline(always)]
    fn widen(&mut self,k:usize,from:&[u8])
        requires k==old(self).all().len(),k+from.len()<=old(self).most(),
        ensures final(self).all()==old(self).all()+wide(from@),final(self).most()==old(self).most(),
        opens_invariants none
        no_unwind
    {
        let n=from.len();
        let mut i=0;
        while i<n
            invariant
                n==from.len(),i<=n,k==old(self).all().len(),k+n<=self.most(),self.most()==old(self).most(),
                self.all()==old(self).all()+wide(from@.take(i as int)),
            decreases n-i,
        {
            let ghost before=self.all();
            self.push(k+i,from[i] as i32);
            proof {assert(self.all()=~=old(self).all()+wide(from@.take(i+1)));}
            i+=1;
        }
        proof {
            assert(from@.take(n as int)=~=from@);
            assert(self.all()=~=old(self).all()+wide(from@));
        }
    }
    /// Stores the same character `n` times.
    #[inline(always)]
    fn widen_equal(&mut self,k:usize,b:u8,n:usize)
        requires k==old(self).all().len(),k+n<=old(self).most(),
        ensures final(self).all()==old(self).all()+spread(b,n as int),final(self).most()==old(self).most(),
        opens_invariants none
        no_unwind
    {
        let mut i=0;
        proof {assert(self.all()=~=old(self).all()+spread(b,0));}
        while i<n
            invariant
                i<=n,k==old(self).all().len(),k+n<=self.most(),self.most()==old(self).most(),
                self.all()==old(self).all()+spread(b,i as int),
            decreases n-i,
        {
            self.push(k+i,b as i32);
            proof {assert(self.all()=~=old(self).all()+spread(b,i+1));}
            i+=1;
        }
    }
}

/// The bytes go to the stream.
#[inline(always)]
fn send(f:&mut Stream<'_>,s:&[u8])
    opens_invariants none
    no_unwind
{
    f.text(s);
}
/// A character, in the encoding of the stream.
#[verifier::external_body]
#[inline(always)]
fn send_wide(f:&mut Stream<'_>,c:i32)
    opens_invariants none
    no_unwind
{
    wide_streams::put(f.file(),c);
}
/// Whether a write failed.
#[verifier::external_body]
#[inline(always)]
fn broken(f:&Stream<'_>)->bool
    opens_invariants none
    no_unwind
{f.file().failed()}
/// Whether the stream has a buffer that it writes to.
#[verifier::external_body]
#[inline(always)]
fn started(f:&Stream<'_>)->bool {f.file().writes()}
/// The error number of this thread.
#[verifier::external_body]
#[inline(always)]
fn last_error()->i32 {
    // SAFETY: the runtime owns one slot for each thread.
    unsafe{*__errno_location()}
}

/// How much of an output with `len` elements an array of `cap` gets, without the zero.
pub(super) open spec fn kept(len:int,cap:int)->int {
    if cap<=0 {0} else if len<cap {len} else {cap-1}
}
impl<'a> Target<'a> {
    /// Nothing was printed there.
    pub(super) open spec fn empty(self)->bool {
        match self {
            Target::Buffer(a)=>a.all().len()==0,
            Target::Wide(a)=>a.all().len()==0,
            Target::Stream(_)=>true,
        }
    }
    /// This is there after `text` was printed.
    spec fn has(self,text:Seq<i32>)->bool {
        match self {
            Target::Buffer(a)=>a.all()==narrowed(text.take(kept(text.len() as int,a.most()))),
            Target::Wide(a)=>a.all()==text.take(kept(text.len() as int,a.most())),
            Target::Stream(_)=>true,
        }
    }
    /// So many elements fit, with the zero.
    spec fn most(self)->int {
        match self {Target::Buffer(a)=>a.most(),Target::Wide(a)=>a.most(),Target::Stream(_)=>0}
    }
    #[inline(always)]
    fn room(&self)->(r:usize)
        ensures r==self.most(),
    {match self {Target::Buffer(a)=>a.cap(),Target::Wide(a)=>a.cap(),Target::Stream(_)=>0}}
    #[inline(always)]
    fn is_stream(&self)->(r:bool)
        ensures r==(self is Stream),
    {match self {Target::Stream(_)=>true,_=>false}}
    /// Prints `s`, of which `part` fits into an array.
    #[inline(always)]
    fn put_bytes(&mut self,len:&mut usize,next:usize,s:&[u8],part:&[u8],text:&mut Ghost<Seq<i32>>)
        requires
            old(self).has(old(text)@),*old(len)==old(text)@.len(),next==*old(len)+s.len(),next<=MAX,part.len()<=s.len(),part@==s@.take(part.len() as int),
            kept(*old(len) as int,old(self).most())+part.len()==kept(next as int,old(self).most()),
            part.len()>0 ==> kept(*old(len) as int,old(self).most())==*old(len),
        ensures final(self).has(final(text)@),final(text)@==old(text)@+wide(s@),*final(len)==next,
        opens_invariants none
        no_unwind
    {
        let at= *len;
        let ghost all=text@+wide(s@);
        *text=Ghost(all);
        *len=next;
        match self {
            Target::Buffer(a)=>{
                if part.len()!=0 {a.store(at,part);}
                proof {assert(a.all()=~=narrowed(all.take(kept(all.len() as int,a.most()))));}
            }
            Target::Wide(a)=>{
                if part.len()!=0 {a.widen(at,part);}
                proof {assert(a.all()=~=all.take(kept(all.len() as int,a.most())));}
            }
            Target::Stream(f)=>{
                // Later output is dropped once a write failed.
                if !broken(f) {send(f,s);}
            }
        }
    }
    /// Prints one character, which an array of bytes would get as a byte.
    #[inline(always)]
    fn put_unit(&mut self,len:&mut usize,next:usize,c:i32,fits:bool,text:&mut Ghost<Seq<i32>>)
        requires
            old(self).has(old(text)@),*old(len)==old(text)@.len(),next==*old(len)+1,next<=MAX,
            kept(*old(len) as int,old(self).most())+(if fits {1int} else {0})==kept(next as int,old(self).most()),
            fits ==> kept(*old(len) as int,old(self).most())==*old(len),
        ensures final(self).has(final(text)@),final(text)@==old(text)@.push(c),*final(len)==next,
        opens_invariants none
        no_unwind
    {
        let at= *len;
        let ghost all=text@.push(c);
        *text=Ghost(all);
        *len=next;
        match self {
            Target::Buffer(a)=>{
                if fits {a.push(at,c as u8);}
                proof {assert(a.all()=~=narrowed(all.take(kept(all.len() as int,a.most()))));}
            }
            Target::Wide(a)=>{
                if fits {a.push(at,c);}
                proof {assert(a.all()=~=all.take(kept(all.len() as int,a.most())));}
            }
            Target::Stream(f)=>{
                if !broken(f) {send_wide(f,c);}
            }
        }
    }
    /// Stores `n` equal characters, of which `k` fit.
    #[inline(always)]
    fn put_equal(&mut self,len:&mut usize,next:usize,b:u8,k:usize,Ghost(n):Ghost<int>,text:&mut Ghost<Seq<i32>>)
        requires
            !(*old(self) is Stream),old(self).has(old(text)@),*old(len)==old(text)@.len(),next==*old(len)+n,next<=MAX,0<=k<=n,
            kept(*old(len) as int,old(self).most())+k==kept(next as int,old(self).most()),
            k>0 ==> kept(*old(len) as int,old(self).most())==*old(len),
        ensures final(self).has(final(text)@),final(text)@==old(text)@+spread(b,n),*final(len)==next,
        opens_invariants none
        no_unwind
    {
        let at= *len;
        let ghost all=text@+spread(b,n);
        *text=Ghost(all);
        *len=next;
        match self {
            Target::Buffer(a)=>{
                if k!=0 {a.store_equal(at,b,k);}
                proof {assert(a.all()=~=narrowed(all.take(kept(all.len() as int,a.most()))));}
            }
            Target::Wide(a)=>{
                if k!=0 {a.widen_equal(at,b,k);}
                proof {assert(a.all()=~=all.take(kept(all.len() as int,a.most())));}
            }
            Target::Stream(_)=>{}
        }
    }
}
/// Nothing counts as printed.
fn clear(len:&mut usize,text:&mut Ghost<Seq<i32>>)
    ensures *final(len)==0,final(text)@==Seq::<i32>::empty(),
    opens_invariants none
    no_unwind
{
    *len=0;
    *text=Ghost(Seq::empty());
}
/// The output of a printf: where it goes, and how long it would be there.
pub(super) struct Out<'a> {
    target:Target<'a>,
    len:usize,
    /// All of it, also what an array has no place for.
    text:Ghost<Seq<i32>>,
}
impl<'a> Out<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.len<=MAX && self.text@.len()==self.len
        &&& self.target.has(self.text@)
    }
    /// What was printed.
    pub(super) closed spec fn text(self)->Seq<i32> {self.text@}
    /// It counts as an `int`.
    pub(super) proof fn limit(tracked &self)
        ensures self.text().len()<=MAX,
    {use_type_invariant(self);}

    #[inline(always)]
    pub(super) fn new(target:Target<'a>)->(r:Self)
        requires target.empty(),
        ensures r.text()==Seq::<i32>::empty(),
    {
        let ghost text=Seq::<i32>::empty();
        let ghost to=target;
        proof {
            match to {
                Target::Buffer(a)=>{assert(a.all()=~=narrowed(text.take(0)));}
                Target::Wide(a)=>{assert(a.all()=~=text.take(0));}
                Target::Stream(_)=>{}
            }
        }
        Self{target,len:0,text:Ghost(text)}
    }
    #[inline(always)]
    pub(super) fn len(&self)->(r:usize)
        ensures r==self.text().len(),r<=MAX,
    {
        proof {use_type_invariant(self);}
        self.len
    }
    #[inline(always)]
    pub(super) fn bytes(&mut self,s:&[u8])->(r:Result<(),i32>)
        ensures match r {
            Ok(_)=>final(self).text()==old(self).text()+wide(s@),
            Err(e)=>e==EOVERFLOW && final(self).text()==old(self).text() && old(self).text().len()+s.len()>MAX,
        },
    {
        // An empty piece can only start the writing of a stream.
        if s.len()==0 {
            let start=match &self.target {Target::Stream(f)=>!started(f),_=>false};
            if !start {
                proof {assert(self.text()=~=old(self).text()+wide(s@));use_type_invariant(&*self);}
                return Ok(());
            }
        }
        self.piece(s)
    }
    // Share the three output paths across fields, keeping the empty check in the caller.
    #[inline(never)]
    fn piece(&mut self,s:&[u8])->(r:Result<(),i32>)
        ensures match r {
            Ok(_)=>final(self).text()==old(self).text()+wide(s@),
            Err(e)=>e==EOVERFLOW && final(self).text()==old(self).text() && old(self).text().len()+s.len()>MAX,
        },
    {
        proof {use_type_invariant(&*self);}
        let Some((next,n))=append(self.len,s.len(),self.target.room()) else {return Err(EOVERFLOW);};
        self.target.put_bytes(&mut self.len,next,s,head(s,n),&mut self.text);
        Ok(())
    }
    /// Prints one wide character.
    #[inline(always)]
    pub(super) fn unit(&mut self,c:i32)->(r:Result<(),i32>)
        ensures match r {
            Ok(_)=>final(self).text()==old(self).text().push(c),
            Err(e)=>e==EOVERFLOW && final(self).text()==old(self).text() && old(self).text().len()+1>MAX,
        },
    {
        proof {use_type_invariant(&*self);}
        let Some((next,k))=append(self.len,1,self.target.room()) else {return Err(EOVERFLOW);};
        self.target.put_unit(&mut self.len,next,c,k!=0,&mut self.text);
        Ok(())
    }
    /// The stream that gets the output.
    #[inline(always)]
    pub(super) fn stream(&self)->Option<&Stream<'a>> {
        match &self.target {Target::Stream(f)=>Some(f),_=>None}
    }
    #[inline(always)]
    pub(super) fn repeat(&mut self,b:u8,n:usize)->(r:Result<(),i32>)
        ensures match r {
            Ok(_)=>final(self).text()==old(self).text()+spread(b,n as int),
            Err(e)=>e==EOVERFLOW && old(self).text().len()+n>MAX,
        },
    {
        if n==0 {
            proof {assert(self.text()=~=old(self).text()+spread(b,0));}
            Ok(())
        } else {
            self.fill(b,n)
        }
    }
    /// Prints `b` to an array for as long as the length can be counted. The reference counts a
    /// field that it prints in pieces only behind it, so an array is full after the error.
    /// These are the first of the `asked` characters of that field, so they are output.
    #[cold]
    fn flood(&mut self,b:u8,Ghost(asked):Ghost<int>)
        requires old(self).text().len()+asked>MAX,
        ensures final(self).target is Stream || final(self).text()==old(self).text()+spread(b,MAX-old(self).text().len()),
    {
        proof {use_type_invariant(&*self);}
        let n=2147483647-self.len;
        if self.target.is_stream() {return;}
        if let Some((next,k))=append(self.len,n,self.target.room()) {
            self.target.put_equal(&mut self.len,next,b,k,Ghost(n as int),&mut self.text);
        }
    }
    fn fill(&mut self,b:u8,n:usize)->(r:Result<(),i32>)
        ensures match r {
            Ok(_)=>final(self).text()==old(self).text()+spread(b,n as int),
            Err(e)=>e==EOVERFLOW && old(self).text().len()+n>MAX,
        },
    {
        proof {use_type_invariant(&*self);}
        let Some((next,k))=append(self.len,n,self.target.room()) else {
            self.flood(b,Ghost(n as int));
            return Err(EOVERFLOW);
        };
        if !self.target.is_stream() {
            self.target.put_equal(&mut self.len,next,b,k,Ghost(n as int),&mut self.text);
            return Ok(());
        }
        let chunk=[b;256];
        let mut left=n;
        proof {assert(self.text()=~=old(self).text()+spread(b,0));}
        while left!=0
            invariant
                left<=n,forall |i:int| 0<=i<256 ==> chunk@[i]==b,
                self.text()==old(self).text()+spread(b,n-left),
                old(self).text().len()+n<=MAX,
            decreases left,
        {
            let k=if left<256 {left} else {256};
            let piece=head(&chunk,k);
            let ghost done=n-left;
            self.bytes(piece)?;
            proof {assert(self.text()=~=old(self).text()+spread(b,done+k));}
            left-=k;
        }
        Ok(())
    }
    /// Where a piece ends matters only to a stream.
    #[inline(always)]
    pub(super) fn is_stream(&self)->bool {self.target.is_stream()}
    /// A conversion whose length does not fit writes nothing.
    #[inline(always)]
    pub(super) fn admits(&self,n:usize)->(r:Result<(),i32>)
        ensures match r {Ok(_)=>self.text().len()+n<=MAX,Err(e)=>e==EOVERFLOW && self.text().len()+n>MAX},
    {
        proof {use_type_invariant(self);}
        if append(self.len,n,0).is_none() {Err(EOVERFLOW)} else {Ok(())}
    }
    /// Before a field of `n` elements that the reference prints before it counts it. Whether it
    /// makes the output too long: the caller fails behind the field. A stream gets all of the
    /// field in any case, so its count starts again here.
    #[inline(always)]
    pub(super) fn begin(&mut self,n:usize)->(r:Result<bool,i32>)
        ensures match r {
            Ok(false)=>final(self).text()==old(self).text() && old(self).text().len()+n<=MAX,
            Ok(true)=>n<=MAX && old(self).text().len()+n>MAX,
            Err(e)=>e==EOVERFLOW && n>MAX && final(self).text()==old(self).text(),
        },
    {
        if self.admits(n).is_ok() {return Ok(false);}
        if n>0x7fff_ffff {return Err(EOVERFLOW);}
        if self.target.is_stream() {
            proof {use_type_invariant(&*self);}
            clear(&mut self.len,&mut self.text);
        }
        Ok(true)
    }
    #[inline(always)]
    pub(super) fn failed(&self)->bool {
        match &self.target {Target::Stream(f)=>broken(f),_=>false}
    }
    /// No directive starts after an output error.
    #[inline(always)]
    pub(super) fn check(&self)->Result<(),i32> {
        if self.failed() {Err(last_error())} else {Ok(())}
    }
    /// The array with what fits, and how long the output is.
    #[inline(always)]
    pub(super) fn release(self)->(r:Option<(Array<'a,u8>,usize)>)
        ensures r matches Some((a,len)) ==> len==self.text().len() && a.all().len()==kept(len as int,a.most()),
    {
        proof {use_type_invariant(&self);}
        let len=self.len;
        match self.target {Target::Buffer(a)=>Some((a,len)),_=>None}
    }
    /// Puts the zero behind the output, or behind the part of it that fits.
    #[inline(always)]
    pub(super) fn terminate(self)->(r:usize)
        ensures r==self.text().len(),r<=MAX,
    {
        proof {use_type_invariant(&self);}
        let len=self.len;
        let ghost text=self.text@;
        match self.target {
            Target::Buffer(mut a)=>{
                if let Some(i)=nul_at(len,a.cap()) {
                    a.push(i,0);
                    assert(a.all()==narrowed(text.take(kept(len as int,a.most()))).push(0u8));
                }
            }
            Target::Wide(mut a)=>{
                if let Some(i)=nul_at(len,a.cap()) {
                    a.push(i,0);
                    assert(a.all()==text.take(kept(len as int,a.most())).push(0i32));
                }
            }
            Target::Stream(_)=>{}
        }
        len
    }
}
// The verifier adds an impl to each enum. Behind the others it changes no symbol.
pub(super) enum Target<'a> {
    Buffer(Array<'a,u8>),
    Wide(Array<'a,i32>),
    Stream(Stream<'a>),
}
/// What is stored next: these elements, or so many that equal this one.
#[allow(dead_code)] // Only the proof reads them.
enum Piece<'a,T> {All(&'a [T]),Same(&'a T,usize)}
spec fn many<T>(piece:Piece<'_,T>)->int {match piece {Piece::All(s)=>s.len() as int,Piece::Same(_,n)=>n as int}}
}
