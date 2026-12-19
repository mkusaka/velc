//! getenv control for the native, unprivileged process. A C owner may replace
//! environ, so each lookup binds a fresh stable view of its pointer vector.
use vstd::prelude::*;

verus! {
pub(super) type Bytes = Seq<u8>;
pub(super) type Env = Seq<(*mut u8,Bytes)>;

pub(super) open spec fn c_string(s:Bytes)->bool {
    &&& 0<s.len()<=isize::MAX
    &&& s[s.len()-1]==0
    &&& forall |i:int| 0<=i<s.len()-1 ==> #[trigger] s[i]!=0
}

pub(super) open spec fn key_ok(k:Bytes)->bool {
    &&& k.len()>1
    &&& forall |i:int| 0<=i<k.len()-1 ==> #[trigger] k[i]!=b'='
}

pub(super) open spec fn valid(env:Env)->bool {
    &&& (env.len()+1)*8<=isize::MAX
    &&& forall |i:int| 0<=i<env.len() ==>
        (#[trigger] env[i]).0 as usize!=0 && c_string(env[i].1)
}

pub(super) open spec fn matching(k:Bytes,s:Bytes)->bool {
    &&& s.len()>=k.len()
    &&& s[k.len()-1]==b'='
    &&& forall |j:int| 0<=j<k.len()-1 ==> #[trigger] s[j]==k[j]
}

pub(super) open spec fn no_match(k:Bytes,env:Env,end:int)->bool {
    forall |i:int| 0<=i<end ==> !matching(k,(#[trigger] env[i]).1)
}

#[verifier::external_body]
#[inline(always)]
unsafe fn read_byte(p:*const u8,idx:usize,Ghost(s):Ghost<Bytes>) -> (r:u8)
    requires idx<s.len(),s.len()<=isize::MAX
    ensures r==s[idx as int]
{
    unsafe {p.add(idx).read_volatile()}
}

#[verifier::external_body]
#[inline(always)]
unsafe fn record(base:*const *mut u8,idx:usize,Ghost(v):Ghost<Env>)->(p:*mut u8)
    requires valid(v), idx<=v.len()
    ensures idx==v.len() ==> p as usize==0,
            idx<v.len() ==> p==v[idx as int].0
{
    unsafe { base.add(idx).read() }
}

#[inline(always)]
fn advance(p:*mut u8,n:usize)->(r:*mut u8)
    ensures r as usize==(p as usize).wrapping_add(n),
            r@.provenance==p@.provenance
{
    p.with_addr((p as usize).wrapping_add(n))
}

#[inline(always)]
unsafe fn name_bytes(p:*const u8,Ghost(k):Ghost<Bytes>)->(r:Option<usize>)
    requires c_string(k)
    ensures r.is_some()==key_ok(k),
            r.is_some() ==> r.unwrap() as int+1==k.len() && r.unwrap()>0
{
    let mut n=0usize;
    loop
        invariant c_string(k),n<k.len(),
            forall |i:int| 0<=i<n ==> #[trigger] k[i]!=b'='
        decreases k.len()-n
    {
        let b=unsafe{read_byte(p,n,Ghost(k))};
        if b==0 {
            assert(n as int+1==k.len());
            return if n==0 {None} else {Some(n)};
        }
        if b==b'=' {
            proof {assert(!key_ok(k));}
            return None;
        }
        n+=1;
    }
}

#[inline(always)]
unsafe fn compare(key:*const u8,s:*const u8,n:usize,
    Ghost(k):Ghost<Bytes>,Ghost(data):Ghost<Bytes>)->(r:bool)
    requires c_string(k),c_string(data), n as int+1==k.len(),key_ok(k)
    ensures r==matching(k,data),r ==> k.len()<data.len()
{
    let mut i=0usize;
    loop
        invariant c_string(k),c_string(data),key_ok(k),n as int+1==k.len(),
            i<=n,i<data.len(),
            forall |j:int| 0<=j<i ==> #[trigger] data[j]==k[j]
        decreases n-i
    {
        let b=unsafe {read_byte(s,i,Ghost(data))};
        if i==n {return b==b'=';}
        let a=unsafe {read_byte(key,i,Ghost(k))};
        if a!=b {
            proof {assert(!matching(k,data));}
            return false;
        }
        i+=1;
    }
}

pub(super) open spec fn answer(k:Bytes,env:Env,p:*mut u8)->bool {
    if !key_ok(k) || no_match(k,env,env.len() as int) {
        p as usize==0
    } else {
        exists |i:int| 0<=i<env.len() && matching(k,(#[trigger] env[i]).1)
            && no_match(k,env,i) && k.len()<env[i].1.len() &&
            p as usize==(env[i].0 as usize).wrapping_add(k.len() as usize)
            && p@.provenance==env[i].0@.provenance
    }
}

#[inline]
pub(super) unsafe fn search(key:*const u8,base:*const *mut u8,
    Ghost(k):Ghost<Bytes>,Ghost(env):Ghost<Env>)->(r:*mut u8)
    requires c_string(k),valid(env),base as usize==0 ==> env.len()==0
    ensures answer(k,env,r)
{
    if base as usize==0 { return core::ptr::null_mut(); }
    let Some(n)=(unsafe{name_bytes(key,Ghost(k))}) else {return core::ptr::null_mut();};
    let mut i=0usize;
    loop
        invariant c_string(k),key_ok(k),n as int+1==k.len(),valid(env),
                  i<=env.len(),no_match(k,env,i as int)
        decreases env.len()-i
    {
        let p=unsafe{record(base,i,Ghost(env))};
        if p as usize==0 {
            proof {if i<env.len(){assert(env[i as int].0 as usize!=0);} }
            return core::ptr::null_mut();
        }
        proof { assert(i<env.len()); assert(c_string(env[i as int].1)); }
        if unsafe{compare(key,p,n,Ghost(k),Ghost(env[i as int].1))} {
            let r=advance(p,n+1);
            proof{
                assert(!no_match(k,env,env.len() as int));
                assert(answer(k,env,r));
            }
            return r;
        }
        proof {assert(no_match(k,env,i+1));}
        i+=1;
    }
}
}
