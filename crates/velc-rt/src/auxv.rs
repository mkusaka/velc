//! Native initial-stack scans. The kernel supplies finite terminated vectors;
//! these are not recovery routines for arbitrary, attacker-owned pointers.
use super::startup_checks::{StartupAux, aux_update, empty_aux};
use vstd::prelude::*;
verus! {

#[cfg(verus_keep_ghost)]
pub(super) type Words = Seq<(usize,usize)>;

pub(super) open spec fn valid(v:Words) -> bool {
    &&& 0<v.len()<=isize::MAX/16
    &&& v[v.len()-1].0==0
    &&& forall |i:int| 0<=i<v.len()-1 ==> #[trigger] v[i].0!=0
}

pub(super) open spec fn env_ok(bits:Seq<bool>) -> bool {
    &&& 0<bits.len()<=isize::MAX/8
    &&& !bits[bits.len()-1]
    &&& forall |i:int| 0<=i<bits.len()-1 ==> #[trigger] bits[i]
}

/// The right to read the environment vector at one address. It says which of its
/// entries are not null.
#[verifier::external_body]
pub(super) tracked struct Slots {}
impl Slots {
    pub(super) uninterp spec fn at(self) -> *const *mut core::ffi::c_char;
    pub(super) uninterp spec fn bits(self) -> Seq<bool>;
}

/// The right to read the auxiliary vector at one address, and what is in it.
#[verifier::external_body]
pub(super) tracked struct Pairs {}
impl Pairs {
    pub(super) uninterp spec fn at(self) -> *const usize;
    pub(super) uninterp spec fn words(self) -> Words;
}

/// The environment vector that the kernel gives a program.
///
/// # Safety
/// `p` is this vector, which ends with a null pointer and does not change
/// during `'a`.
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn slots<'a>(p:*const *mut core::ffi::c_char) -> (r:Tracked<&'a Slots>)
    ensures r@.at()==p, env_ok(r@.bits())
{
    let _=p;
    Tracked::assume_new()
}

/// The auxiliary vector that the kernel gives a program.
///
/// # Safety
/// `p` is null or this vector, which ends with the tag zero and does not change
/// during `'a`.
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn pairs<'a>(p:*const usize) -> (r:Tracked<&'a Pairs>)
    ensures r@.at()==p, p as usize!=0 ==> valid(r@.words())
{
    let _=p;
    Tracked::assume_new()
}

#[verifier::external_body]
#[inline(always)]
unsafe fn present(p:*const *mut core::ffi::c_char,i:usize,Tracked(slots):Tracked<&Slots>) -> (b:bool)
    requires slots.at()==p, i<slots.bits().len(), (i+1)*8<=isize::MAX
    ensures b==slots.bits()[i as int]
{
    // The original environment points at a native, aligned pointer vector.
    unsafe { !p.add(i).read().is_null() }
}

#[inline(always)]
pub(super) unsafe fn environment_words(p:*const *mut core::ffi::c_char,Tracked(slots):Tracked<&Slots>) -> (r:usize)
    requires slots.at()==p, env_ok(slots.bits())
    ensures r==slots.bits().len(), r>0, r*8<=isize::MAX
{
    let ghost bits=slots.bits();
    let mut i=0usize;
    loop
        invariant slots.at()==p, bits==slots.bits(), env_ok(bits), i<bits.len()
        decreases bits.len()-i
    {
        let b=unsafe { present(p,i,Tracked(slots)) };
        if !b { return i+1; }
        i+=1;
    }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn read_pair(base:*const usize,i:usize,Tracked(pairs):Tracked<&Pairs>) -> (r:(usize,usize))
    requires pairs.at()==base, i<pairs.words().len(), (i+1)*16<=isize::MAX
    ensures r.0==pairs.words()[i as int].0, r.0!=0 ==> r.1==pairs.words()[i as int].1
{
    // Live Linux Elf64_auxv_t pair. Do not load a value for the AT_NULL tag.
    let at=unsafe { base.add(2*i) };
    let key=unsafe { at.read() };
    let val=if key==0 { 0 } else { unsafe { at.add(1).read() } };
    (key,val)
}

pub(super) open spec fn last(v:Words,end:nat,key:usize) -> usize
    recommends end<=v.len()
    decreases end
{
    if end==0 { 0 }
    else if v[end-1].0==key { v[end-1].1 }
    else { last(v,(end-1) as nat,key) }
}
pub(super) open spec fn privileged(v:Words,end:int) -> bool {
    exists |i:int| 0<=i<end && #[trigger] v[i].0==23 && v[i].1!=0
}

pub(super) open spec fn accumulated(v:Words,end:nat,fields:StartupAux) -> bool {
    &&& fields.phdr==last(v,end,3)
    &&& fields.phent==last(v,end,4)
    &&& fields.phnum==last(v,end,5)
    &&& fields.random==last(v,end,25)
    &&& fields.uid==last(v,end,11)
    &&& fields.euid==last(v,end,12)
    &&& fields.gid==last(v,end,13)
    &&& fields.egid==last(v,end,14)
    &&& fields.secure==privileged(v,end as int)
}

proof fn privilege_step(v:Words,end:int)
    requires 0<=end<v.len()
    ensures privileged(v,end+1)==(privileged(v,end) || (v[end].0==23 && v[end].1!=0))
{
    if privileged(v,end+1) {
        let i=choose |i:int| 0<=i<end+1 && #[trigger] v[i].0==23 && v[i].1!=0;
        if i<end { assert(privileged(v,end)); }
    }
    if privileged(v,end) {
        let i=choose |i:int| 0<=i<end && #[trigger] v[i].0==23 && v[i].1!=0;
        assert(privileged(v,end+1));
    }
}

/// A later duplicate AT_SECURE=0 can never mask a prior privileged entry.
#[inline(always)]
pub(super) unsafe fn startup(base:*const usize,Tracked(pairs):Tracked<&Pairs>) -> (r:StartupAux)
    requires pairs.at()==base, valid(pairs.words())
    ensures accumulated(pairs.words(),(pairs.words().len()-1) as nat,r)
{
    let ghost v=pairs.words();
    let mut fields=empty_aux();
    let mut i=0usize;
    loop
        invariant pairs.at()==base, v==pairs.words(), valid(v), i<v.len(), accumulated(v,i as nat,fields)
        decreases v.len()-i
    {
        let (tag,value)=unsafe { read_pair(base,i,Tracked(pairs)) };
        if tag==0 { return fields; }
        proof { privilege_step(v,i as int); }
        fields=aux_update(fields,tag,value);
        proof {
            reveal_with_fuel(last,2);
            assert(fields.phdr==last(v,(i+1) as nat,3));
            assert(fields.phent==last(v,(i+1) as nat,4));
            assert(fields.phnum==last(v,(i+1) as nat,5));
            assert(fields.random==last(v,(i+1) as nat,25));
            assert(fields.uid==last(v,(i+1) as nat,11));
            assert(fields.euid==last(v,(i+1) as nat,12));
            assert(fields.gid==last(v,(i+1) as nat,13));
            assert(fields.egid==last(v,(i+1) as nat,14));
            assert(fields.secure==privileged(v,i+1));
            assert(accumulated(v,(i+1) as nat,fields));
        }
        i+=1;
    }
}

pub(super) open spec fn no_key(v:Words,key:usize,end:int) -> bool {
    forall |i:int| 0<=i<end ==> #[trigger] v[i].0!=key
}

pub(super) open spec fn lookup_ok(v:Words,nonempty:bool,key:usize,result:(usize,i32)) -> bool {
    if key==23 { result==(0usize,0i32) }
    else if !nonempty || key==0 || no_key(v,key,v.len()-1) {
        result==(0usize,2i32)
    } else {
        exists |i:int| 0<=i<v.len()-1 && #[trigger] v[i].0==key &&
            result==(v[i].1,0i32) && no_key(v,key,i)
    }
}

/// Return both the value and an errno action. A zero action preserves errno
/// even when the first matching value is zero. AT_SECURE can only be queried
/// after startup has already rejected all privileged images.
#[inline(always)]
pub(super) unsafe fn lookup(base:*const usize,key:usize,Tracked(pairs):Tracked<&Pairs>) -> (r:(usize,i32))
    requires pairs.at()==base, base as usize != 0 ==> valid(pairs.words())
    ensures lookup_ok(pairs.words(),base as usize != 0,key,r)
{
    let ghost v=pairs.words();
    if key==23 { return (0,0); }
    if base as usize==0 || key==0 { return (0,2); }
    let mut i=0usize;
    loop
        invariant pairs.at()==base, v==pairs.words(), valid(v), i<v.len(), no_key(v,key,i as int), key!=0, key!=23,
            base as usize!=0
        decreases v.len()-i
    {
        let (tag,value)=unsafe { read_pair(base,i,Tracked(pairs)) };
        if tag==0 { return (0,2); }
        if tag==key {
            proof { assert(!no_key(v,key,v.len()-1)); }
            return (value,0);
        }
        proof { assert(no_key(v,key,i+1)); }
        i+=1;
    }
}
}
