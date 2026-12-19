//! LP64 wide concatenation, set spans and reentrant tokenization.
//! C ownership/extent adapters are explicit; no byte interpretation of
//! wchar_t data and no locale-dependent or implicit tokenizer state.
#[cfg(verus_keep_ghost)]
use super::{ceiling, input, prefix, z};
use super::{read, view, width};
use vstd::prelude::*;

verus! {
type Image=Seq<Option<i32>>;
struct Destination { raw:*mut i32, image:Ghost<Image> }

#[verifier::external_body]
#[inline(always)]
unsafe fn capture(_p:*mut i32,Ghost(n):Ghost<usize>)->(r:Ghost<Image>)
    requires n<=ceiling(),
    ensures r@.len()==n,
{
    // C specifies the valid destination extent; uninitialized cells need
    // not be read. An opaque image is sufficient to model untouched cells.
    Ghost::assume_new()
}

#[verifier::external_body]
#[inline(always)]
unsafe fn put(dst:&mut Destination,i:usize,value:i32)
    requires i<old(dst).image@.len(),old(dst).image@.len()<=ceiling(),
    ensures final(dst).raw==old(dst).raw,
        final(dst).image@==old(dst).image@.update(i as int,Some(value)),
{
    unsafe {dst.raw.add(i).write(value);}
}

#[inline(always)]
unsafe fn pointer(base:*const i32,offset:usize,Ghost(a):Ghost<Seq<i32>>)->(r:*mut i32)
    requires a==input(base),offset<a.len(),a.len()<=ceiling(),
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
unsafe fn append_at(d:*mut i32,s:*const i32,at:usize,n:usize,
    Ghost(src):Ghost<Seq<i32>>,Ghost(old):Ghost<Image>)->(r:Ghost<Image>)
    requires src==input(s),n<=src.len(),at+n<old.len(),old.len()<=ceiling(),
    ensures placed(old,r@,src,at as int,n as int),
{
    let mut dst=Destination {raw:d,image:Ghost(old)};
    let mut k=0;
    while k<n
        invariant src==input(s),k<=n<=src.len(),at+n<old.len(),old.len()<=ceiling(),
            dst.raw==d,dst.image@.len()==old.len(),
            forall|i:int|0<=i<old.len() ==> #[trigger] dst.image@[i]==
                if at<=i<at+k {Some(src[i-at])}else{old[i]},
        decreases n-k,
    {
        let v=unsafe {read(s,k,Ghost(src))};
        let ghost before=dst.image@;
        unsafe {put(&mut dst,at+k,v);}
        proof {
            assert forall|i:int|0<=i<old.len() implies #[trigger] dst.image@[i]==
                if at<=i<at+k+1 {Some(src[i-at])}else{old[i]} by {
                if i==at+k {assert(dst.image@[i]==Some(src[k as int]));}
                else {assert(dst.image@[i]==before[i]);}
            }
        }
        k+=1;
    }
    let ghost before=dst.image@;
    unsafe {put(&mut dst,at+n,0);}
    proof {
        assert forall|j:int|0<=j<old.len() implies #[trigger] dst.image@[j]==
            if j<at||j>at+n {old[j]}
            else if j==at+n {Some(0i32)}
            else {Some(src[j-at])} by {
                if j!=at+n {assert(dst.image@[j]==before[j]);}
            }
    }
    dst.image
}

#[inline(always)]
unsafe fn concatenate(d:*mut i32,s:*const i32,n:usize)->(r:*mut i32)
    ensures r==d,
{
    let Ghost(old)=unsafe {view(d,usize::MAX)};
    let Ghost(src)=unsafe {view(s,n)};
    let at=unsafe {width(d,usize::MAX,Ghost(old))};
    let take=unsafe {width(s,n,Ghost(src))};
    if let Some(_required)=c_extent(at,take) {
        let dst=unsafe {capture(d,Ghost(_required))};
        let _=unsafe {append_at(d,s,at,take,Ghost(src),dst)};
    }
    d
}

spec fn member(set:Seq<i32>,end:int,c:i32)->bool {
    exists|j:int|0<=j<end && #[trigger] set[j]==c
}

#[inline(always)]
unsafe fn has(set:*const i32,n:usize,c:i32,Ghost(a):Ghost<Seq<i32>>)->(r:bool)
    requires a==input(set),n<=a.len(),
    ensures r==member(a,n as int,c),
{
    let mut i=0;
    while i<n
        invariant a==input(set),i<=n<=a.len(),
            forall|j:int|0<=j<i ==> #[trigger] a[j]!=c,
        decreases n-i,
    {
        if unsafe {read(set,i,Ghost(a))}==c {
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
    Ghost(a):Ghost<Seq<i32>>,Ghost(c):Ghost<Seq<i32>>)->(r:usize)
    requires a==input(p),c==input(set),z(a,usize::MAX),n<=c.len(),
        start<=a.len(),prefix(a,start as int),
    ensures maximal(a,c,n as int,start as int,r as int,accept),
{
    let mut i=start;
    loop
        invariant a==input(p),c==input(set),z(a,usize::MAX),n<=c.len(),
            start<=i<=a.len(),prefix(a,i as int),
            forall|j:int| start<=j<i ==> #[trigger] member(c,n as int,a[j])==accept,
        decreases a.len()-i,
    {
        proof{
            if i==a.len() {assert(a[a.len()-1]!=0);assert(false);}
        }
        let x=unsafe {read(p,i,Ghost(a))};
        if x==0 || unsafe {has(set,n,x,Ghost(c))}!=accept {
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
unsafe fn span_entry(p:*const i32,set:*const i32,accept:bool)->(r:usize)
    ensures exists|n:int|0<=n<input(set).len() && input(set)[n]==0
         && #[trigger] maximal(input(p),input(set),n,0,r as int,accept),
{
    let Ghost(a)=unsafe {view(p,usize::MAX)};
    let Ghost(c)=unsafe {view(set,usize::MAX)};
    let n=unsafe {width(set,usize::MAX,Ghost(c))};
    let r=unsafe {span(p,set,n,0,accept,Ghost(a),Ghost(c))};
    proof {let _=n as int;}
    r
}

#[inline(always)]
unsafe fn pbrk(p:*const i32,set:*const i32)->(r:*mut i32)
    ensures exists|n:int,end:usize|0<=n<input(set).len() && input(set)[n]==0
         && #[trigger] maximal(input(p),input(set),n,0,end as int,false)
         && selected(p as *mut i32,if input(p)[end as int]==0{None}else{Some(end)},r),
{
    let Ghost(a)=unsafe {view(p,usize::MAX)};
    let Ghost(c)=unsafe {view(set,usize::MAX)};
    let n=unsafe {width(set,usize::MAX,Ghost(c))};
    let end=unsafe {span(p,set,n,0,false,Ghost(a),Ghost(c))};
    let r=if unsafe {read(p,end,Ghost(a))}==0 {core::ptr::null_mut()}
    else {unsafe {pointer(p,end,Ghost(a))}};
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
    Ghost(a):Ghost<Seq<i32>>,Ghost(c):Ghost<Seq<i32>>)->(r:TokenPlan)
    requires a==input(p as *const i32),c==input(set),z(a,usize::MAX),n<=c.len(),
    ensures token_plan(a,c,n as int,r),
{
    let start=unsafe {span(p,set,n,0,true,Ghost(a),Ghost(c))};
    if unsafe {read(p,start,Ghost(a))}==0 {
        return TokenPlan {start,end:start,found:false,split:false};
    }
    let end=unsafe {span(p,set,n,start,false,Ghost(a),Ghost(c))};
    let split=unsafe {read(p,end,Ghost(a))}!=0;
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
    image:Ghost<Image>,
}
#[inline(always)]
unsafe fn materialize(p:*mut i32,search:TokenPlan,Ghost(a):Ghost<Seq<i32>>,Ghost(old):Ghost<Image>)
    ->(r:TokenEffect)
    requires a==input(p as *const i32),z(a,usize::MAX),a.len()<=old.len()<=ceiling(),
        search.start<=search.end<a.len(),search.split ==> search.found&&search.end+1<a.len(),
    ensures
        selected(p,if search.found{Some(search.start)}else{None}, r.token),
        selected(p,if search.split{Some((search.end+1) as usize)}else{None},r.next),
        r.plan@==search,
        r.image@==if search.split {old.update(search.end as int,Some(0i32))}else{old},
{
    let token=if search.found{unsafe {pointer(p,search.start,Ghost(a))}}else{core::ptr::null_mut()};
    let mut dst=Destination {raw:p,image:Ghost(old)};
    let next=if search.split {
        let next=unsafe {pointer(p,search.end+1,Ghost(a))};
        unsafe {put(&mut dst,search.end,0);}
        next
    }else{core::ptr::null_mut()};
    TokenEffect {token,next,plan:Ghost(search),image:dst.image}
}

#[inline(always)]
unsafe fn apply_token(p:*mut i32,set:*const i32,
    Ghost(a):Ghost<Seq<i32>>,Ghost(c):Ghost<Seq<i32>>,Ghost(old):Ghost<Image>)->(r:TokenEffect)
    requires a==input(p as *const i32),c==input(set),z(a,usize::MAX),z(c,usize::MAX),
        a.len()<=old.len()<=ceiling(),
    ensures exists|n:int|0<=n<c.len() && c[n]==0 && #[trigger] token_plan(a,c,n,r.plan@)
        && selected(p,if r.plan@.found{Some(r.plan@.start)}else{None},r.token)
        && selected(p,if r.plan@.split{Some((r.plan@.end+1) as usize)}else{None},r.next)
        && r.image@==if r.plan@.split {old.update(r.plan@.end as int,Some(0i32))}else{old},
{
    let n=unsafe {width(set,usize::MAX,Ghost(c))};
    let phase=unsafe {plan(p,set,n,Ghost(a),Ghost(c))};
    let out=unsafe {materialize(p,phase,Ghost(a),Ghost(old))};
    proof {let _=n as int;}
    out
}

struct Slot {
    raw:*mut *mut i32,
    value:Ghost<Option<*mut i32>>,
}
uninterp spec fn initialized(slot:*mut *mut i32)->*mut i32;

#[verifier::external_body]
#[inline(always)]
unsafe fn slot_get(raw:&Slot)->(r:*mut i32)
    requires raw.value@ is Some,
    ensures raw.value@==Some(r),
{unsafe {raw.raw.read()}}

#[verifier::external_body]
#[inline(always)]
unsafe fn slot_put(raw:&mut Slot,next:*mut i32)
    ensures final(raw).raw==old(raw).raw,final(raw).value@==Some(next),
{unsafe {raw.raw.write(next);}}

#[allow(dead_code)]
struct SlotEffect {
    token:*mut i32,
    initial:Ghost<*mut i32>,
    state:Ghost<Option<*mut i32>>,
    effect:Ghost<Option<TokenEffect>>,
}

#[inline(always)]
unsafe fn token_entry(given:*mut i32,set:*const i32,raw:*mut *mut i32,
    Ghost(old):Ghost<Option<*mut i32>>)->(r:SlotEffect)
    requires given as usize==0 ==> old is Some,
    ensures
        r.initial@==if given as usize==0{old.unwrap()}else{given},
        if r.initial@ as usize==0 {
            r.token as usize==0 && r.state@==old && r.effect@ is None
        } else {
            r.effect@ is Some && r.token==r.effect@.unwrap().token
             && r.state@==Some(r.effect@.unwrap().next)
        },
{
    let mut raw=Slot {raw,value:Ghost(old)};
    let p=if given as usize==0{unsafe{slot_get(&raw)}}else{given};
    if p as usize==0 {
        return SlotEffect {token:p,initial:Ghost(p),state:raw.value,effect:Ghost(None)};
    }
    let Ghost(a)=unsafe {view(p,usize::MAX)};
    let Ghost(c)=unsafe {view(set,usize::MAX)};
    // A C-terminated string's readable extent can be abstractly larger
    // than the part written by wcstok; capture exactly the live model
    // at this call boundary without a second runtime length scan.
    let old_image=unsafe {capture(p,Ghost(a.len() as usize))};
    let effect=unsafe {apply_token(p,set,Ghost(a),Ghost(c),old_image)};
    unsafe {slot_put(&mut raw,effect.next);}
    SlotEffect {token:effect.token,initial:Ghost(p),state:raw.value,effect:Ghost(Some(effect))}
}

#[inline(always)]
unsafe fn token(p:*mut i32,set:*const i32,raw:*mut *mut i32)->*mut i32 {
    let ghost old=if p as usize==0 {Some(initialized(raw))}else{None};
    unsafe {token_entry(p,set,raw,Ghost(old)).token}
}
}

/// # Safety
/// d is terminated and has space for the appended source including its wide
/// NUL; s is readable and terminated, and the accessed regions do not overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcscat(d: *mut i32, s: *const i32) -> *mut i32 {
    unsafe { concatenate(d, s, usize::MAX) }
}
/// # Safety
/// As wcscat, but only the first n non-NUL source elements are appended.
/// A zero n requires no source reads. d still supplies its terminator.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsncat(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    unsafe { concatenate(d, s, n) }
}
/// # Safety
/// Both pointers are readable NUL-terminated wide strings.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsspn(s: *const i32, set: *const i32) -> usize {
    unsafe { span_entry(s, set, true) }
}
/// # Safety
/// Both pointers are readable NUL-terminated wide strings.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcscspn(s: *const i32, set: *const i32) -> usize {
    unsafe { span_entry(s, set, false) }
}
/// # Safety
/// Both pointers are readable NUL-terminated wide strings.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcspbrk(s: *const i32, set: *const i32) -> *mut i32 {
    unsafe { pbrk(s, set) }
}
/// # Safety
/// Initial or continued input is writable and NUL-terminated, delimiters
/// are readable and terminated, and slot is writable, non-aliasing and
/// initialized on continuation. No conflicting accesses to these regions.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcstok(s: *mut i32, set: *const i32, slot: *mut *mut i32) -> *mut i32 {
    unsafe { token(s, set, slot) }
}
