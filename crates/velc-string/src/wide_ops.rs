//! LP64 wide concatenation, set spans and reentrant tokenization.
//! What a C caller promises of its arrays is stated by the entries below; no byte
//! interpretation of wchar_t data and no locale-dependent or implicit tokenizer state.
use super::width;
#[cfg(verus_keep_ghost)]
use super::{ceiling, first_nul, prefix, z};
use crate::extent::{load as read, store as put, Extent};
use vstd::prelude::*;

verus! {
#[allow(dead_code)] // Only specifications use it.
type Image=Seq<Option<i32>>;
#[inline(always)]
unsafe fn pointer(base:*const i32,offset:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(base,a),offset<a.len(),a.len()<=ceiling(),
    ensures r as usize==(base as usize).wrapping_add((offset*4) as usize),
        r@.provenance==base@.provenance,
{
    let delta=((offset as u128)*4u128) as usize;
    (base as *mut i32).with_addr((base as usize).wrapping_add(delta))
}

#[inline(always)]
fn c_extent(at:usize,n:usize)->(size:Option<usize>)
    requires at<=ceiling(),n<=ceiling(),
    ensures size.is_some()==(at as int+n+1<=ceiling()),
        size.is_some() ==> size.unwrap() as int==at as int+n+1,
{
    let limit=(isize::MAX as usize)/4;
    if n>=limit-at {None}else{Some(at+n+1)}
}

spec fn placed(old:Image,new:Image,src:Seq<i32>,at:int,n:int)->bool {
    new.len()==old.len() &&
    forall|j:int|0<=j<old.len() ==> #[trigger] new[j]==
        if j<at||j>at+n {old[j]}
        else if j==at+n {Some(0i32)}
        else {Some(src[j-at])}
}

#[inline(always)]
unsafe fn append_at(d:*mut i32,s:*const i32,at:usize,n:usize,Tracked(md):Tracked<&mut Extent<i32>>,
    Tracked(ms):Tracked<&Extent<i32>>,Ghost(src):Ghost<Seq<i32>>)
    requires ms.shows(s,src),n<=src.len(),old(md).start()==d,at+n<old(md).image().len()<=ceiling(),
    ensures final(md).start()==d,placed(old(md).image(),final(md).image(),src,at as int,n as int),
{
    let ghost old=md.image();
    let mut k=0;
    while k<n
        invariant ms.shows(s,src),k<=n<=src.len(),at+n<old.len(),old.len()<=ceiling(),
            md.start()==d,md.image().len()==old.len(),
            forall|i:int|0<=i<old.len() ==> #[trigger] md.image()[i]==
                if at<=i<at+k {Some(src[i-at])}else{old[i]},
        decreases n-k,
    {
        let v=read(s,k,Tracked(ms),Ghost(src));
        let ghost before=md.image();
        put(d,at+k,v,Tracked(&mut *md));
        proof {
            assert forall|i:int|0<=i<old.len() implies #[trigger] md.image()[i]==
                if at<=i<at+k+1 {Some(src[i-at])}else{old[i]} by {
                if i==at+k {assert(md.image()[i]==Some(src[k as int]));}
                else {assert(md.image()[i]==before[i]);}
            }
        }
        k+=1;
    }
    let ghost before=md.image();
    put(d,at+n,0,Tracked(&mut *md));
    proof {
        assert forall|j:int|0<=j<old.len() implies #[trigger] md.image()[j]==
            if j<at||j>at+n {old[j]}
            else if j==at+n {Some(0i32)}
            else {Some(src[j-at])} by {
                if j!=at+n {assert(md.image()[j]==before[j]);}
            }
    }
}

/// The first n characters of the string, or all of it.
spec fn taken(src:Seq<i32>,n:usize,take:int)->bool {
    0<=take<=n && take<=src.len() && prefix(src,take) && (take<n ==> first_nul(src,take))
}
#[inline(always)]
unsafe fn concatenate(d:*mut i32,s:*const i32,n:usize,Tracked(md):Tracked<&mut Extent<i32>>,Ghost(dst):Ghost<Seq<i32>>,
    Tracked(ms):Tracked<&Extent<i32>>,Ghost(src):Ghost<Seq<i32>>)->(r:*mut i32)
    requires old(md).shows(d as *const i32,dst),z(dst,usize::MAX),ms.shows(s,src),z(src,n),old(md).image().len()<=ceiling(),
        forall|at:int,take:int| #[trigger] first_nul(dst,at) && #[trigger] taken(src,n,take) ==> at+take<old(md).image().len(),
    ensures r==d,exists|at:int,take:int| #[trigger] first_nul(dst,at) && #[trigger] taken(src,n,take)
        && placed(old(md).image(),final(md).image(),src,at,take),
{
    let at=unsafe {width(d,usize::MAX,Tracked(&*md),Ghost(dst))};
    let take=unsafe {width(s,n,Tracked(ms),Ghost(src))};
    proof {assert(first_nul(dst,at as int));assert(taken(src,n,take as int));}
    if let Some(_required)=c_extent(at,take) {
        unsafe {append_at(d,s,at,take,Tracked(&mut *md),Tracked(ms),Ghost(src));}
    }
    d
}

spec fn member(set:Seq<i32>,end:int,c:i32)->bool {
    exists|j:int|0<=j<end && #[trigger] set[j]==c
}

#[inline(always)]
unsafe fn has(set:*const i32,n:usize,c:i32,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:bool)
    requires ma.shows(set,a),n<=a.len(),
    ensures r==member(a,n as int,c),
{
    let mut i=0;
    while i<n
        invariant ma.shows(set,a),i<=n<=a.len(),
            forall|j:int|0<=j<i ==> #[trigger] a[j]!=c,
        decreases n-i,
    {
        if read(set,i,Tracked(ma),Ghost(a))==c {
            proof {let _=i as int;}
            return true;
        }
        i+=1;
    }
    false
}

spec fn maximal(a:Seq<i32>,set:Seq<i32>,n:int,start:int,end:int,accept:bool)->bool {
    0<=start<=end<a.len() && prefix(a,end) &&
    (forall|i:int|start<=i<end ==> #[trigger] member(set,n,a[i])==accept) &&
    (a[end]==0 || member(set,n,a[end])!=accept)
}

#[inline(always)]
unsafe fn span(p:*const i32,set:*const i32,n:usize,start:usize,accept:bool,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mc):Tracked<&Extent<i32>>,Ghost(c):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),mc.shows(set,c),z(a,usize::MAX),n<=c.len(),
        start<=a.len(),prefix(a,start as int),
    ensures maximal(a,c,n as int,start as int,r as int,accept),
{
    let mut i=start;
    loop
        invariant ma.shows(p,a),mc.shows(set,c),z(a,usize::MAX),n<=c.len(),
            start<=i<=a.len(),prefix(a,i as int),
            forall|j:int| start<=j<i ==> #[trigger] member(c,n as int,a[j])==accept,
        decreases a.len()-i,
    {
        proof{
            if i==a.len() {assert(a[a.len()-1]!=0);assert(false);}
        }
        let x=read(p,i,Tracked(ma),Ghost(a));
        if x==0 || unsafe {has(set,n,x,Tracked(mc),Ghost(c))}!=accept {
            return i;
        }
        proof {
            assert(member(c,n as int,a[i as int])==accept);
            assert(prefix(a,i+1));
        }
        i+=1;
    }
}

#[inline(always)]
unsafe fn span_entry(p:*const i32,set:*const i32,accept:bool,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mc):Tracked<&Extent<i32>>,Ghost(c):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),mc.shows(set,c),z(a,usize::MAX),z(c,usize::MAX),
    ensures exists|n:int|first_nul(c,n) && #[trigger] maximal(a,c,n,0,r as int,accept),
{
    let n=unsafe {width(set,usize::MAX,Tracked(mc),Ghost(c))};
    let r=unsafe {span(p,set,n,0,accept,Tracked(ma),Ghost(a),Tracked(mc),Ghost(c))};
    proof {let _=n as int;}
    r
}

#[inline(always)]
unsafe fn pbrk(p:*const i32,set:*const i32,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mc):Tracked<&Extent<i32>>,Ghost(c):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(p,a),mc.shows(set,c),z(a,usize::MAX),z(c,usize::MAX),
    ensures exists|n:int,end:usize|first_nul(c,n) && #[trigger] maximal(a,c,n,0,end as int,false)
         && selected(p as *mut i32,if a[end as int]==0{None}else{Some(end)},r),
{
    let n=unsafe {width(set,usize::MAX,Tracked(mc),Ghost(c))};
    let end=unsafe {span(p,set,n,0,false,Tracked(ma),Ghost(a),Tracked(mc),Ghost(c))};
    let r=if read(p,end,Tracked(ma),Ghost(a))==0 {core::ptr::null_mut()}
    else {unsafe {pointer(p,end,Tracked(ma),Ghost(a))}};
    proof {let _=(n as int,end);}
    r
}

struct TokenPlan {
    start:usize,
    end:usize,
    found:bool,
    split:bool,
}
spec fn token_plan(a:Seq<i32>,c:Seq<i32>,n:int,p:TokenPlan)->bool {
    maximal(a,c,n,0,p.start as int,true) &&
    p.found==(a[p.start as int]!=0) &&
    if p.found {
        maximal(a,c,n,p.start as int,p.end as int,false) &&
        p.split==(a[p.end as int]!=0) &&
        (p.split ==> p.end+1<a.len())
    } else {p.end==p.start && !p.split}
}

#[inline(always)]
unsafe fn plan(p:*mut i32,set:*const i32,n:usize,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mc):Tracked<&Extent<i32>>,Ghost(c):Ghost<Seq<i32>>)->(r:TokenPlan)
    requires ma.shows(p as *const i32,a),mc.shows(set,c),z(a,usize::MAX),n<=c.len(),
    ensures token_plan(a,c,n as int,r),
{
    let start=unsafe {span(p,set,n,0,true,Tracked(ma),Ghost(a),Tracked(mc),Ghost(c))};
    if read(p,start,Tracked(ma),Ghost(a))==0 {
        return TokenPlan {start,end:start,found:false,split:false};
    }
    let end=unsafe {span(p,set,n,start,false,Tracked(ma),Ghost(a),Tracked(mc),Ghost(c))};
    let split=read(p,end,Tracked(ma),Ghost(a))!=0;
    proof {if split {assert(end as int!=a.len()-1);}}
    TokenPlan {start,end,found:true,split}
}

spec fn selected(base:*mut i32,index:Option<usize>,p:*mut i32)->bool {
    match index {
        None=>p as usize==0,
        Some(i)=>p as usize==(base as usize).wrapping_add((i*4) as usize)
            && p@.provenance==base@.provenance,
    }
}
#[allow(dead_code)]
struct TokenEffect {
    token:*mut i32,
    next:*mut i32,
    plan:Ghost<TokenPlan>,
}
spec fn token_effect(p:*mut i32,old:Image,new:Image,r:TokenEffect)->bool {
    &&& selected(p,if r.plan@.found{Some(r.plan@.start)}else{None},r.token)
    &&& selected(p,if r.plan@.split{Some((r.plan@.end+1) as usize)}else{None},r.next)
    &&& new==if r.plan@.split {old.update(r.plan@.end as int,Some(0i32))}else{old}
}
#[inline(always)]
unsafe fn materialize(p:*mut i32,search:TokenPlan,Tracked(md):Tracked<&mut Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)
    ->(r:TokenEffect)
    requires old(md).shows(p as *const i32,a),z(a,usize::MAX),
        search.start<=search.end<a.len(),search.split ==> search.found&&search.end+1<a.len(),
    ensures r.plan@==search,final(md).start()==p,token_effect(p,old(md).image(),final(md).image(),r),
{
    let token=if search.found{unsafe {pointer(p,search.start,Tracked(&*md),Ghost(a))}}else{core::ptr::null_mut()};
    let next=if search.split {
        let next=unsafe {pointer(p,search.end+1,Tracked(&*md),Ghost(a))};
        put(p,search.end,0,Tracked(&mut *md));
        next
    }else{core::ptr::null_mut()};
    TokenEffect {token,next,plan:Ghost(search)}
}

/// The next token of the string a, whose end is overwritten if more follows.
spec fn applied(p:*mut i32,a:Seq<i32>,c:Seq<i32>,old:Image,new:Image,r:TokenEffect)->bool {
    token_effect(p,old,new,r) && exists|n:int| first_nul(c,n) && #[trigger] token_plan(a,c,n,r.plan@)
}
#[inline(always)]
unsafe fn apply_token(p:*mut i32,set:*const i32,Tracked(md):Tracked<&mut Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,
    Tracked(mc):Tracked<&Extent<i32>>,Ghost(c):Ghost<Seq<i32>>)->(r:TokenEffect)
    requires old(md).shows(p as *const i32,a),mc.shows(set,c),z(a,usize::MAX),z(c,usize::MAX),
    ensures final(md).start()==p,applied(p,a,c,old(md).image(),final(md).image(),r),
{
    let n=unsafe {width(set,usize::MAX,Tracked(mc),Ghost(c))};
    proof {assert(first_nul(c,n as int));}
    let phase=unsafe {plan(p,set,n,Tracked(&*md),Ghost(a),Tracked(mc),Ghost(c))};
    unsafe {materialize(p,phase,Tracked(&mut *md),Ghost(a))}
}

spec fn chosen(given:*mut i32,slot:Seq<Option<*mut i32>>)->*mut i32 {
    if given as usize==0 {slot[0].unwrap()} else {given}
}
/// The slot is read only if no string is given. If neither leads to a string, nothing
/// else is used and nothing changes.
#[inline(always)]
unsafe fn token(given:*mut i32,set:*const i32,raw:*mut *mut i32,Tracked(slot):Tracked<&mut Extent<*mut i32>>,
    Tracked(md):Tracked<&mut Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,
    Tracked(mc):Tracked<&Extent<i32>>,Ghost(c):Ghost<Seq<i32>>)->(r:*mut i32)
    requires old(slot).start()==raw,old(slot).image().len()==1,
        given as usize==0 ==> old(slot).image()[0] is Some,
        chosen(given,old(slot).image()) as usize!=0 ==> mc.shows(set,c) && z(c,usize::MAX)
            && old(md).shows(chosen(given,old(slot).image()) as *const i32,a) && z(a,usize::MAX),
    ensures final(slot).start()==raw,
        ({
            let p=chosen(given,old(slot).image());
            if p as usize==0 {
                r as usize==0 && final(slot).image()==old(slot).image() && final(md).image()==old(md).image()
            } else {
                exists|e:TokenEffect| #[trigger] applied(p,a,c,old(md).image(),final(md).image(),e)
                    && r==e.token && final(slot).image()==seq![Some(e.next)]
            }
        }),
{
    let ghost held=if slot.image()[0] is Some {seq![slot.image()[0].unwrap()]} else {Seq::empty()};
    let p=if given as usize==0{read(raw as *const *mut i32,0,Tracked(&*slot),Ghost(held))}else{given};
    if p as usize==0 {
        return p;
    }
    let effect=unsafe {apply_token(p,set,Tracked(&mut *md),Ghost(a),Tracked(mc),Ghost(c))};
    put(raw,0,effect.next,Tracked(&mut *slot));
    proof {assert(slot.image()=~=seq![Some(effect.next)]);}
    effect.token
}
}

// As in wide.rs, the entries make the rights to the arrays out of what the caller promises.

/// # Safety
/// `s` is a wide string. `d` is one as well, with room for the characters of `s` and the
/// zero, and does not overlap `s`. Nobody else uses it during the call.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcscat(d: *mut i32, s: *const i32) -> *mut i32 {
    unsafe {
        concatenate(
            d,
            s,
            usize::MAX,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}
/// # Safety
/// As wcscat, but only the first n characters of `s` are needed, and only they need room.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsncat(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    unsafe {
        concatenate(
            d,
            s,
            n,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}
/// # Safety
/// `s` and `set` are wide strings. They may overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsspn(s: *const i32, set: *const i32) -> usize {
    unsafe {
        span_entry(
            s,
            set,
            true,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}
/// # Safety
/// `s` and `set` are wide strings. They may overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcscspn(s: *const i32, set: *const i32) -> usize {
    unsafe {
        span_entry(
            s,
            set,
            false,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}
/// # Safety
/// `s` and `set` are wide strings. They may overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcspbrk(s: *const i32, set: *const i32) -> *mut i32 {
    unsafe {
        pbrk(
            s,
            set,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}
/// # Safety
/// `slot` is writable, and if `s` is null it is as the last call left it. `s`, or else what
/// the slot says, is null or a writable wide string, and `set` is a wide string. None of
/// the three overlap, and nobody else uses them during the call.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcstok(s: *mut i32, set: *const i32, slot: *mut *mut i32) -> *mut i32 {
    unsafe {
        token(
            s,
            set,
            slot,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}
