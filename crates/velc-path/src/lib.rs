//! Linux x86_64 musl-style libgen ABI.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::cmp_null)] // Verus supports raw equality here.
#[path = "scans.rs"]
mod scans;
use vstd::prelude::*;
verus! {
uninterp spec fn literal_address(slash:bool)->*mut u8;
#[verifier::external_body]
#[inline(always)]
fn literal(slash:bool)->(p:*mut u8)
    ensures p==literal_address(slash),
{
    if slash {c"/".as_ptr().cast_mut().cast()}else{c".".as_ptr().cast_mut().cast()}
}
struct PathResult { p:*mut u8, image:Ghost<Seq<Option<u8>>> }
spec fn run(a:Seq<u8>,lo:int,hi:int,slash:bool)->bool{
    forall |j:int| lo<=j<hi ==> (#[trigger] a[j]==47)==slash
}
spec fn base_span(a:Seq<u8>,n:int,lo:int,last:int)->bool{
    0<=lo<=last<n && run(a,last+1,n,true)
    && ((lo==0 && last==0 && a[0]==47) ||
        (run(a,lo,last+1,false) && (lo==0 || a[lo-1]==47)))
}
spec fn alias_at(s:*mut u8,p:*mut u8,k:int)->bool{
    0<=k<=usize::MAX && p as usize==(s as usize).wrapping_add(k as usize)
    && p@.provenance==s@.provenance
}
spec fn base_out(s:*mut u8,a:Seq<u8>,n:int,p:*mut u8)->bool{
    exists |lo:int,last:int| #[trigger] base_span(a,n,lo,last) && alias_at(s,p,lo)
}
spec fn dir_dot(a:Seq<u8>,n:int)->bool{
    exists |last:int| 0<=last<n && #[trigger] run(a,0,last+1,false) && run(a,last+1,n,true)
}
spec fn dir_root(a:Seq<u8>,n:int)->bool{
    run(a,0,n,true) || exists |first:int,last:int| 0<first<=last<n
        && run(a,0,first,true) && #[trigger] run(a,first,last+1,false) && run(a,last+1,n,true)
}
spec fn dir_keep(a:Seq<u8>,n:int,cut:int,slash:int,last:int)->bool{
    0<cut<=slash<last<n && a[cut-1]!=47 && run(a,cut,slash+1,true) && run(a,slash+1,last+1,false) && run(a,last+1,n,true)
}
spec fn dir_out(s:*mut u8,a:Seq<u8>,n:int,p:*mut u8)->bool{
    (p==literal_address(false) && dir_dot(a,n)) || (p==literal_address(true) && dir_root(a,n)) ||
    (p==s && exists |cut:int,sep:int,last:int| #[trigger] dir_keep(a,n,cut,sep,last))
}
#[inline(always)]
unsafe fn base_nonempty(s:*mut u8,n:usize,Ghost(a):Ghost<Seq<u8>>)->(r:PathResult)
    requires a==scans::input(s as *const u8),0<n<a.len(),
    ensures base_out(s,a,n as int,r.p),
        exists |lo:int,last:int| #[trigger] base_span(a,n as int,lo,last) && alias_at(s,r.p,lo)
            && r.image@==scans::painted(scans::present(a),last+1,n as int),
{
    let p=s as *const u8;
    let last=unsafe{scans::reverse::<true>(p,n-1,Ghost(a))};
    // Find basename start before mutating the recorded slash suffix.
    let before=if last==0 {0}else{unsafe{scans::reverse::<false>(p,last-1,Ghost(a))}};
    let start=if last>0 && unsafe{scans::read(p,before,Ghost(a))}==b'/'{before+1}else{0};
    assert(start<n);
    proof {
        assert(forall |j:int| last<j<n ==> #[trigger] a[j]==47);
        if last>0 {
            assert(a[last as int]!=47);
            assert(forall |j:int| start<=j<=last ==> #[trigger] a[j]!=47);
            assert(start>0 ==> a[start-1]==47);
        }
    }
    proof{assert(base_span(a,n as int,start as int,last as int));}
    let mut view=scans::Edit{base:s,limit:n,image:Ghost(scans::present(a))};
    unsafe{scans::clear_tail(&mut view,last+1);}
    let result=unsafe{scans::offset(s,start,n)};
    proof{assert(alias_at(s,result,start as int));}
    PathResult{p:result,image:view.image}
}
#[inline(always)]
unsafe fn dir_nonempty(s:*mut u8,n:usize,Ghost(a):Ghost<Seq<u8>>)->(r:PathResult)
    requires a==scans::input(s as *const u8),0<n<a.len(),
    ensures dir_out(s,a,n as int,r.p),
      (r.image@==scans::present(a) && ((r.p==literal_address(false) && dir_dot(a,n as int)) || (r.p==literal_address(true) && dir_root(a,n as int)))) ||
      (r.p==s && exists |cut:int,sep:int,last:int| #[trigger] dir_keep(a,n as int,cut,sep,last)
           && r.image@==scans::present(a).update(cut,Some(0u8))),
{
    let p=s as *const u8;
    let last=unsafe{scans::reverse::<true>(p,n-1,Ghost(a))};
    if last==0 && unsafe{scans::read(p,0,Ghost(a))}==b'/'{assert(run(a,0,n as int,true));return PathResult{p:literal(true),image:Ghost(scans::present(a))};}
    let slash=unsafe{scans::reverse::<false>(p,last,Ghost(a))};
    if unsafe{scans::read(p,slash,Ghost(a))}!=b'/'{
        assert(slash==0);assert(run(a,0,last+1,false));assert(dir_dot(a,n as int));
        return PathResult{p:literal(false),image:Ghost(scans::present(a))};
    }
    let prefix=unsafe{scans::reverse::<true>(p,slash,Ghost(a))};
    if prefix==0 && unsafe{scans::read(p,0,Ghost(a))}==b'/'{assert(run(a,0,slash+1,true));assert(run(a,slash+1,last+1,false));assert(dir_root(a,n as int));return PathResult{p:literal(true),image:Ghost(scans::present(a))};}
    assert(slash<last);
    proof {
        assert(a[prefix as int]!=47);
        assert(forall |j:int| prefix<j<=slash ==> #[trigger] a[j]==47);
        assert(forall |j:int| slash<j<=last ==> #[trigger] a[j]!=47);
        assert(forall |j:int| last<j<n ==> #[trigger] a[j]==47);
    }
    proof{assert(dir_keep(a,n as int,prefix+1,slash as int,last as int));}
    let mut view=scans::Edit{base:s,limit:n,image:Ghost(scans::present(a))};
    unsafe{scans::fill_byte(&mut view,prefix+1,0);}
    PathResult{p:s,image:view.image}
}
pub closed spec fn basename_result(s:*mut u8,r:*mut u8)->bool{
    (s as usize==0 ==> r==literal_address(false)) &&
    (s as usize!=0 ==> (exists |n:int| 0<=n<scans::input(s as *const u8).len()
            && #[trigger] scans::initial(scans::input(s as *const u8),n) && scans::input(s as *const u8)[n]==0 &&
            (if n==0 {r==literal_address(false)} else {base_out(s,scans::input(s as *const u8),n,r)})))
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Nonnull inputs are writable C strings; literal results are read-only.
pub unsafe extern "C" fn basename(s:*mut u8)->(r:*mut u8)
    ensures basename_result(s,r),
{
    proof{reveal(basename_result);}
    if s==core::ptr::null_mut(){return literal(false);}
    let p=s as *const u8;
    let Ghost(a)=unsafe{scans::model(p,usize::MAX)};
    let n=unsafe{scans::width(p,usize::MAX,Ghost(a))};
    assert(n<usize::MAX);if n==0{return literal(false);}
    let out=unsafe{base_nonempty(s,n,Ghost(a))};
    let Ghost(_observed_write_image)=out.image;out.p
}
pub closed spec fn dirname_result(s:*mut u8,r:*mut u8)->bool{
    (s as usize==0 ==> r==literal_address(false)) &&
    (s as usize!=0 ==> (exists |n:int| 0<=n<scans::input(s as *const u8).len()
            && #[trigger] scans::initial(scans::input(s as *const u8),n) && scans::input(s as *const u8)[n]==0 &&
            (if n==0 {r==literal_address(false)} else {dir_out(s,scans::input(s as *const u8),n,r)})))
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Nonnull inputs are writable C strings; literal results are read-only.
pub unsafe extern "C" fn dirname(s:*mut u8)->(r:*mut u8)
    ensures dirname_result(s,r),
{
    proof{reveal(dirname_result);}
    if s==core::ptr::null_mut(){return literal(false);}
    let p=s as *const u8;
    let Ghost(a)=unsafe{scans::model(p,usize::MAX)};
    let n=unsafe{scans::width(p,usize::MAX,Ghost(a))};
    assert(n<usize::MAX);if n==0{return literal(false);}
    let out=unsafe{dir_nonempty(s,n,Ghost(a))};
    let Ghost(_observed_write_image)=out.image;out.p
}
}
#[cfg(not(test))]
core::arch::global_asm!(".weak __xpg_basename", ".set __xpg_basename, basename");
