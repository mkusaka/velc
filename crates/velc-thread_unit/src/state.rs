//! Pure decisions executed by the native paths. The transition rules
//! describe observed atomic states; no syscall or scheduling axiom.
use vstd::prelude::*;
verus! {
/// The smallest page. That of the kernel is a multiple.
pub const PAGE:usize=4096;
pub const STACK_MIN:usize=2048;
pub const JOINABLE:i32=2;
pub const DETACHED:i32=3;
pub const EXITING:i32=1;
pub const EXITED:i32=0;
pub const EBUSY:i32=16;
pub const EINVAL:i32=22;
pub const EDEADLK:i32=35;
pub const TIMEOUT:i32=110;

#[inline(always)]
pub fn error(raw:usize)->(e:i32)
    ensures
        raw<usize::MAX-4094 ==> e==0,
        raw>=usize::MAX-4094 ==> 1<=e<=4095 && raw as int+e as int==usize::MAX as int+1
{
    if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32} else {0}
}

#[inline(always)]
pub fn clone_flags()->(r:usize)
    ensures r==0x003d0f00usize
{
    // VM FS FILES SIGHAND THREAD SYSVSEM SETTLS PARENT_SETTID CHILD_CLEARTID.
    0x100+0x200+0x400+0x800+0x10000+0x40000+0x80000+0x100000+0x200000
}

#[derive(Clone,Copy)]
pub struct Plan {pub guard:usize,pub accessible:usize,pub size:usize,pub top:usize}
impl Plan {
    pub open spec fn valid(self)->bool {
        &&& self.accessible>=STACK_MIN
        &&& self.size==0 ==> self.guard==0 && self.top%16==0 && self.top>=self.accessible
        &&& self.size!=0 ==> self.top==0 && self.size as int==self.guard as int+self.accessible &&
                    self.size<=isize::MAX && self.guard%PAGE==0 && self.accessible%PAGE==0
    }
}
pub open spec fn round_page(n:int,unit:int)->int {
    if n%unit==0 {n} else {n-n%unit+unit}
}

#[allow(clippy::manual_is_multiple_of)]
fn page(n:usize,unit:usize)->(r:Option<usize>)
    requires unit>=PAGE,unit%PAGE==0
    ensures
        r.is_some() == (n as int+unit-1<=usize::MAX),
        r.is_some() ==> r.unwrap() as int==round_page(n as int,unit as int) &&
                         n<=r.unwrap() && r.unwrap()%unit==0 && r.unwrap()%PAGE==0 &&
                         (r.unwrap() as int)<n as int+unit,
        r.is_none() ==> n as int+unit>usize::MAX
{
    if n>usize::MAX-(unit-1) {return None;}
    proof {
        vstd::arithmetic::div_mod::lemma_mod_decreases(n as nat,unit as nat);
        vstd::arithmetic::div_mod::lemma_mod_bound(n as int,unit as int);
    }
    let r=if n%unit==0 {n} else {n-n%unit+unit};
    proof {
        let q=n as int/unit as int+if n%unit==0 {0int}else{1};
        let k=unit as int/4096;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(n as int,unit as int);
        assert(r as int==q*unit) by(nonlinear_arith)
            requires n as int==unit as int*(n as int/unit as int)+n as int%unit as int,
                r as int==if n as int%unit as int==0 {n as int}else{n as int-n as int%unit as int+unit},
                q==n as int/unit as int+if n as int%unit as int==0 {0int}else{1};
        assert(r as int==(q*k)*4096) by(nonlinear_arith) requires r as int==q*unit,unit as int==k*4096;
        vstd::arithmetic::div_mod::lemma_mod_multiples_basic(q,unit as int);
        vstd::arithmetic::div_mod::lemma_mod_multiples_basic(q*k,4096);
    }
    Some(r)
}

#[allow(clippy::question_mark)]
pub fn plan(size:usize,guard:usize,top:usize,unit:usize)->(r:Option<Plan>)
    requires unit>=PAGE,unit%PAGE==0
    ensures
        r.is_some() == if top!=0 {
            top>=size && size as int-top as int%16>=STACK_MIN
        } else {
            &&& size>=STACK_MIN
            &&& size as int+unit-1<=usize::MAX
            &&& guard as int+unit-1<=usize::MAX
            &&& round_page(size as int,unit as int)+round_page(guard as int,unit as int)<=isize::MAX
        },
        r.is_some() ==> {
            let p=r.unwrap();
            &&& p.valid() && size>=STACK_MIN
            &&& (p.size==0)==(top!=0)
            &&& top!=0 ==> p.top<=top && (top as int)<p.top as int+16 &&
                    p.top as int-p.accessible==top as int-size
            &&& top==0 ==> size<=p.accessible && (p.accessible as int)<size as int+unit &&
                    guard<=p.guard && (p.guard as int)<guard as int+unit &&
                    p.guard%unit==0 && p.accessible%unit==0
        }
{
    if size<STACK_MIN {return None;}
    if top!=0 {
        let loss=top%16;
        if top<size || size-loss<STACK_MIN {return None;}
        return Some(Plan{guard:0,accessible:size-loss,size:0,top:top-loss});
    }
    let Some(a)=page(size,unit) else {return None;};
    let Some(g)=page(guard,unit) else {return None;};
    if a>isize::MAX as usize || g>isize::MAX as usize-a {return None;}
    Some(Plan{guard:g,accessible:a,size:a+g,top:0})
}

#[allow(clippy::manual_is_multiple_of)]
pub fn placement(p:Plan,base:usize)->(r:Option<(usize,usize)>)
    requires p.valid(),p.size>0
    ensures r.is_some() ==> {
        let (first,top)=r.unwrap();
        &&& base>0 && base<=first<top
        &&& first as int==base as int+p.guard
        &&& top as int==base as int+p.size
        &&& top as int-first==p.accessible
        &&& first%PAGE==0 && top%16==0
    }
{
    if base==0 || base%PAGE!=0 || base>usize::MAX-p.size {return None;}
    proof {
        assert((base as int+p.guard)%4096==0 && (base as int+p.size)%16==0) by(nonlinear_arith)
            requires base as int%4096==0,p.guard as int%4096==0,p.accessible as int%4096==0,
                p.size as int==p.guard as int+p.accessible as int;
    }
    Some((base+p.guard,base+p.size))
}

#[inline(always)]
pub fn instruction(gate:i32)->(r:u8)
    ensures r==if gate==0 || gate==3 {0u8} else if gate==1 {1u8} else {2u8}
{if gate==0 || gate==3 {0} else if gate==1 {1} else {2}}

#[inline(always)]
pub fn join_status(is_self:bool,phase:i32,try_only:bool)->(r:i32)
    ensures r==(if is_self {EDEADLK} else if phase==DETACHED {EINVAL}
                else if try_only && phase==JOINABLE {EBUSY} else {0i32})
{
    if is_self {EDEADLK} else if phase==DETACHED {EINVAL}
    else if try_only && phase==JOINABLE {EBUSY} else {0}
}

#[inline(always)]
pub fn retry_wait(error:i32)->(r:bool)
    ensures r==(error==0 || error==4 || error==11)
{ error==0 || error==4 || error==11 }

#[inline(always)]
#[allow(clippy::manual_range_contains)]
pub fn deadline(sec:i64,nsec:i64)->(r:i32)
    ensures r==(if nsec<0 || nsec>=1000000000 {EINVAL} else if sec<0 {TIMEOUT} else {0i32})
{
    if nsec<0 || nsec>=1000000000 {EINVAL} else if sec<0 {TIMEOUT} else {0}
}

#[inline(always)]
pub fn release_owner(state:i32)->(r:u8)
    ensures (r==1)==(state==JOINABLE),
            (r==2)==(state==DETACHED),
            (r==0)==(state!=JOINABLE&&state!=DETACHED)
{
    if state==JOINABLE {1} else if state==DETACHED {2} else {0}
}

#[inline(always)]
pub fn has_mapping(length:usize)->(r:bool)
    ensures r==(length!=0),
{length!=0}

#[inline(always)]
pub fn cleanup_route(state:i32,unregister_error:i32,mapping_len:usize)->(r:u8)
    ensures (r==1)==(state==JOINABLE),
            (r==2)==(state==DETACHED && unregister_error==0 && mapping_len!=0),
            (r==3)==(state==DETACHED && (unregister_error!=0 || mapping_len==0)),
            (r==0)==(state!=JOINABLE && state!=DETACHED),r<=3
{
    let route=release_owner(state);
    if route==2 && (unregister_error!=0 || !has_mapping(mapping_len)) {3} else {route}
}

#[inline(always)]
pub fn detach_route(state:i32)->(r:u8)
    ensures (r==1)==(state==JOINABLE),
            (r==2)==(state==EXITING||state==EXITED),
            (r==0)==(state!=JOINABLE&&state!=EXITING&&state!=EXITED)
{
    if state==JOINABLE {1} else if state==EXITING||state==EXITED {2} else {0}
}

// The competing CAS operations select exclusive reclamation owners:
// a successful detach grants self-cleanup; an exit which wins the
// transition requires the observing joiner or detacher to reap instead.
proof fn unique_reaper(detached_first:bool,finished:bool)
    ensures {
        let exited_from=if detached_first {DETACHED} else {JOINABLE};
        let detached_from=if detached_first {JOINABLE} else if finished {EXITED} else {EXITING};
        let self_reaps=exited_from==DETACHED;
        let waiter_reaps=detached_from==EXITING || detached_from==EXITED;
        &&& self_reaps != waiter_reaps
        &&& self_reaps==detached_first
    },
{}

#[inline(always)]
pub fn encode(v:i32)->(r:usize)
    ensures r as int==if v>=0 {v as int} else {usize::MAX as int+v as int+1},
{
    if v>=0 {v as usize} else {usize::MAX-(-(v as i64+1)) as usize}
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
pub fn signal_valid(sig:i32)->(r:bool)
    ensures r==(0<=sig<=64)
{
    0<=sig && sig<=64
}
}

verus! {
#[inline(always)]
pub fn needs_wake(previous:i32)->(r:bool)
    ensures r==(previous==3i32)
{previous==3}

#[inline(always)]
pub fn gate_value(success:bool)->(r:i32)
    ensures (r==1)==success, (r==2)==!success
{if success {1} else {2}}
}
