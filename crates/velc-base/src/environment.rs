//! getenv control for the native, unprivileged process. A C owner may replace
//! environ, so each lookup binds a fresh stable view of its pointer vector.
use crate::auxv::SECURE;
use core::ffi::c_char;
use core::ptr;
use vstd::prelude::*;

#[cfg_attr(not(test), unsafe(no_mangle))]
pub static mut __environ: *mut *mut c_char = ptr::null_mut();

#[cfg(not(test))]
core::arch::global_asm!(
    ".weak environ",
    ".set environ, __environ",
    ".weak ___environ",
    ".set ___environ, __environ",
    ".weak _environ",
    ".set _environ, __environ",
);

/// # Safety
/// The name and the live environ vector must contain stable, terminated C
/// strings. As in C, replacement of environ must be serialized with lookup.
#[inline]
pub unsafe fn getenv(name: *const c_char) -> *mut c_char {
    // SAFETY: the contract.
    unsafe {
        let (name, all) = (name.cast(), __environ.cast());
        search(name, all, string(name), environ(all)).cast()
    }
}

/// # Safety
/// Same C contract as getenv. Startup decides whether the process runs with
/// AT_SECURE or changed credentials.
#[inline]
pub unsafe fn secure_getenv(name: *const c_char) -> *mut c_char {
    if SECURE.get() {
        return ptr::null_mut();
    }
    unsafe { getenv(name) }
}

verus! {
#[cfg(verus_keep_ghost)]
pub type Bytes = Seq<u8>;
#[cfg(verus_keep_ghost)]
pub type Env = Seq<(*mut u8,Bytes)>;

#[inline(always)]
pub open spec fn c_string(s:Bytes)->bool {
    &&& 0<s.len()<=isize::MAX
    &&& s[s.len()-1]==0
    &&& forall |i:int| 0<=i<s.len()-1 ==> #[trigger] s[i]!=0
}

#[inline(always)]
pub open spec fn key_ok(k:Bytes)->bool {
    &&& k.len()>1
    &&& forall |i:int| 0<=i<k.len()-1 ==> #[trigger] k[i]!=b'='
}

#[inline(always)]
pub open spec fn valid(env:Env)->bool {
    &&& (env.len()+1)*8<=isize::MAX
    &&& forall |i:int| 0<=i<env.len() ==>
        (#[trigger] env[i]).0 as usize!=0 && c_string(env[i].1)
}

#[inline(always)]
pub open spec fn matching(k:Bytes,s:Bytes)->bool {
    &&& s.len()>=k.len()
    &&& s[k.len()-1]==b'='
    &&& forall |j:int| 0<=j<k.len()-1 ==> #[trigger] s[j]==k[j]
}

#[inline(always)]
pub open spec fn no_match(k:Bytes,env:Env,end:int)->bool {
    forall |i:int| 0<=i<end ==> !matching(k,(#[trigger] env[i]).1)
}

/// The right to read the string at one address, and what it is.
#[verifier::external_body]
pub tracked struct Text {}
impl Text {
    #[inline(always)]
    pub uninterp spec fn at(self)->*const u8;
    #[inline(always)]
    pub uninterp spec fn bytes(self)->Bytes;
}

/// The right to read the vector `environ` at one address, and its pointers.
#[verifier::external_body]
pub tracked struct Vector {}
impl Vector {
    #[inline(always)]
    pub uninterp spec fn at(self)->*const *mut u8;
    #[inline(always)]
    pub uninterp spec fn env(self)->Env;
}

/// `environ` with the strings to which it points.
#[cfg(verus_keep_ghost)]
pub tracked struct Environ {
    tracked vector:Vector,
    tracked texts:Map<int,Text>,
}
#[cfg(not(verus_keep_ghost))]
pub struct Environ;

#[cfg(verus_keep_ghost)]
impl Environ {
    #[inline(always)]
    pub closed spec fn env(self)->Env {self.vector.env()}
    /// This is the environment at `base`.
    #[inline(always)]
    pub closed spec fn lives(self,base:*const *mut u8)->bool {
        &&& self.vector.at()==base && valid(self.env())
        &&& forall |i:int| 0<=i<self.env().len() ==> #[trigger] self.texts.dom().contains(i)
            && self.texts[i].at()==self.env()[i].0 as *const u8 && self.texts[i].bytes()==self.env()[i].1
    }
}

/// A string of the C caller.
///
/// # Safety
/// It ends with a zero and does not change during `'a`.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn string<'a>(p:*const u8)->(r:Tracked<&'a Text>)
    ensures r@.at()==p,c_string(r@.bytes())
{
    let _=p;
    Tracked::assume_new()
}

/// The environment of the program.
///
/// # Safety
/// `base` is null, or a vector of strings that ends with a null pointer. As C
/// asks, nobody changes it during `'a`.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn environ<'a>(base:*const *mut u8)->(r:Tracked<&'a Environ>)
    ensures base as usize!=0 ==> r@.lives(base),base as usize==0 ==> r@.env().len()==0
{
    let _=base;
    Tracked::assume_new()
}

#[verifier::external_body]
#[inline(always)]
unsafe fn read_byte(p:*const u8,idx:usize,Tracked(s):Tracked<&Text>) -> (r:u8)
    requires s.at()==p,idx<s.bytes().len(),s.bytes().len()<=isize::MAX
    ensures r==s.bytes()[idx as int]
{
    unsafe {p.add(idx).read_volatile()}
}

#[verifier::external_body]
#[inline(always)]
unsafe fn record(base:*const *mut u8,idx:usize,Tracked(v):Tracked<&Vector>)->(p:*mut u8)
    requires v.at()==base, valid(v.env()), idx<=v.env().len()
    ensures idx==v.env().len() ==> p as usize==0,
            idx<v.env().len() ==> p==v.env()[idx as int].0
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
unsafe fn name_bytes(p:*const u8,Tracked(name):Tracked<&Text>)->(r:Option<usize>)
    requires name.at()==p,c_string(name.bytes())
    ensures r.is_some()==key_ok(name.bytes()),
            r.is_some() ==> r.unwrap() as int+1==name.bytes().len() && r.unwrap()>0
{
    let ghost k=name.bytes();
    let mut n=0usize;
    loop
        invariant name.at()==p,k==name.bytes(),c_string(k),n<k.len(),
            forall |i:int| 0<=i<n ==> #[trigger] k[i]!=b'='
        decreases k.len()-n
    {
        let b=unsafe{read_byte(p,n,Tracked(name))};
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
    Tracked(name):Tracked<&Text>,Tracked(entry):Tracked<&Text>)->(r:bool)
    requires name.at()==key,entry.at()==s,c_string(name.bytes()),c_string(entry.bytes()),
        n as int+1==name.bytes().len(),key_ok(name.bytes())
    ensures r==matching(name.bytes(),entry.bytes()),r ==> name.bytes().len()<entry.bytes().len()
{
    let ghost k=name.bytes();
    let ghost data=entry.bytes();
    let mut i=0usize;
    loop
        invariant name.at()==key,entry.at()==s,k==name.bytes(),data==entry.bytes(),
            c_string(k),c_string(data),key_ok(k),n as int+1==k.len(),
            i<=n,i<data.len(),
            forall |j:int| 0<=j<i ==> #[trigger] data[j]==k[j]
        decreases n-i
    {
        let b=unsafe {read_byte(s,i,Tracked(entry))};
        if i==n {return b==b'=';}
        let a=unsafe {read_byte(key,i,Tracked(name))};
        if a!=b {
            proof {assert(!matching(k,data));}
            return false;
        }
        i+=1;
    }
}

#[inline(always)]
pub open spec fn answer(k:Bytes,env:Env,p:*mut u8)->bool {
    if !key_ok(k) || no_match(k,env,env.len() as int) {
        p as usize==0
    } else {
        exists |i:int| 0<=i<env.len() && matching(k,(#[trigger] env[i]).1)
            && no_match(k,env,i) && k.len()<env[i].1.len() &&
            p as usize==(env[i].0 as usize).wrapping_add(k.len() as usize)
            && p@.provenance==env[i].0@.provenance
    }
}

/// The value of the first variable with this name, or null.
///
/// # Safety
/// `name` is the right to read the string at `key`, and `all` the one to read the vector at `base`.
#[inline]
pub unsafe fn search(key:*const u8,base:*const *mut u8,
    Tracked(name):Tracked<&Text>,Tracked(all):Tracked<&Environ>)->(r:*mut u8)
    requires name.at()==key,c_string(name.bytes()),
        base as usize!=0 ==> all.lives(base),base as usize==0 ==> all.env().len()==0
    ensures answer(name.bytes(),all.env(),r)
{
    let ghost k=name.bytes();
    let ghost env=all.env();
    if base as usize==0 { return core::ptr::null_mut(); }
    let Some(n)=(unsafe{name_bytes(key,Tracked(name))}) else {return core::ptr::null_mut();};
    let mut i=0usize;
    loop
        invariant name.at()==key,k==name.bytes(),env==all.env(),all.lives(base),
                  c_string(k),key_ok(k),n as int+1==k.len(),valid(env),
                  i<=env.len(),no_match(k,env,i as int)
        decreases env.len()-i
    {
        let p=unsafe{record(base,i,Tracked(&all.vector))};
        if p as usize==0 {
            proof {if i<env.len(){assert(env[i as int].0 as usize!=0);} }
            return core::ptr::null_mut();
        }
        proof {
            assert(i<env.len());
            assert(c_string(env[i as int].1));
            assert(all.texts.dom().contains(i as int));
            assert(all.texts[i as int].bytes()==env[i as int].1);
        }
        if unsafe{compare(key,p,n,Tracked(name),Tracked(all.texts.tracked_borrow(i as int)))} {
            let r=advance(p,n+1);
            proof{
                assert(matching(k,env[i as int].1));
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
