//! Linux x86_64 musl-style libgen ABI.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::cmp_null)] // Verus supports raw equality here.
#[path = "../../velc-bytes/src/scans.rs"]
mod scans;
#[cfg(verus_keep_ghost)]
use crate::caller::layouts;
use crate::caller::{own_string, Cells};
#[cfg(target_arch = "aarch64")]
use crate::strings::length;
use vstd::prelude::*;
verus! {
/// Bytes at a pointer obtained from an immutable static pair, not a write permission.
uninterp spec fn static_pair(p: *mut u8) -> Seq<u8>;
spec fn literal_at(slash: bool, p: *mut u8) -> bool {
    static_pair(p) == if slash { seq![b'/', 0u8] } else { seq![b'.', 0u8] }
}
#[verifier::external_body]
#[inline(always)]
fn literal_ptr(bytes: &'static [u8; 2]) -> (p: *mut u8)
    ensures static_pair(p) == bytes@,
    opens_invariants none
    no_unwind
{
    bytes.as_ptr().cast_mut()
}
#[inline(always)]
fn literal(slash: bool) -> (p: *mut u8)
    ensures literal_at(slash, p),
{
    let bytes: &'static [u8; 2] = if slash { &[b'/', 0] } else { &[b'.', 0] };
    proof { assert(bytes@ =~= seq![bytes@[0], bytes@[1]]); }
    literal_ptr(bytes)
}
#[cfg_attr(not(verus_keep_ghost), allow(dead_code))] // Fields of the proof.
struct PathResult { p:*mut u8, image:Ghost<Seq<Option<u8>>>, cells:Tracked<Cells<u8>> }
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
    (literal_at(false,p) && dir_dot(a,n)) || (literal_at(true,p) && dir_root(a,n)) ||
    (p==s && exists |cut:int,sep:int,last:int| #[trigger] dir_keep(a,n,cut,sep,last))
}
#[inline(always)]
fn base_nonempty(s:*mut u8,n:usize,Ghost(a):Ghost<Seq<u8>>,Tracked(cells):Tracked<Cells<u8>>)->(r:PathResult)
    requires scans::text(cells,s as *const u8,a),0<n<a.len(),
    ensures scans::shows(r.cells@,s,r.image@), base_out(s,a,n as int,r.p),
        exists |lo:int,last:int| #[trigger] base_span(a,n as int,lo,last) && alias_at(s,r.p,lo)
            && r.image@==scans::painted(scans::present(a),last+1,n as int),
{
    let p=s as *const u8;
    let last=scans::reverse::<true>(p,n-1,Ghost(a),Tracked(&cells));
    // Find basename start before mutating the recorded slash suffix.
    let before=if last==0 {0}else{scans::reverse::<false>(p,last-1,Ghost(a),Tracked(&cells))};
    let start=if last>0 && scans::read(p,before,Ghost(a),Tracked(&cells))==b'/'{before+1}else{0};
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
    proof{scans::unchanged(cells,s,a);}
    let mut view=scans::Edit{base:s,limit:n,image:Ghost(scans::present(a)),cells:Tracked(cells)};
    scans::clear_tail(&mut view,last+1);
    let result=scans::offset(s,start,n);
    proof{assert(alias_at(s,result,start as int));}
    PathResult{p:result,image:view.image,cells:view.cells}
}
#[inline(always)]
fn dir_nonempty(s:*mut u8,n:usize,Ghost(a):Ghost<Seq<u8>>,Tracked(cells):Tracked<Cells<u8>>)->(r:PathResult)
    requires scans::text(cells,s as *const u8,a),0<n<a.len(),
    ensures scans::shows(r.cells@,s,r.image@), dir_out(s,a,n as int,r.p),
      (r.image@==scans::present(a) && ((literal_at(false,r.p) && dir_dot(a,n as int)) || (literal_at(true,r.p) && dir_root(a,n as int)))) ||
      (r.p==s && exists |cut:int,sep:int,last:int| #[trigger] dir_keep(a,n as int,cut,sep,last)
           && r.image@==scans::present(a).update(cut,Some(0u8))),
{
    let p=s as *const u8;
    let last=scans::reverse::<true>(p,n-1,Ghost(a),Tracked(&cells));
    if last==0 && scans::read(p,0,Ghost(a),Tracked(&cells))==b'/'{assert(run(a,0,n as int,true));proof{scans::unchanged(cells,s,a);}return PathResult{p:literal(true),image:Ghost(scans::present(a)),cells:Tracked(cells)};}
    // On Arm skip the byte already classified by each reverse scan, except at zero.
    // On x86-64 the extra branches cost more than the repeated reads.
    let skip=cfg!(target_arch = "aarch64");
    let start=if skip && last>0 {last-1}else{last};
    let slash=scans::reverse::<false>(p,start,Ghost(a),Tracked(&cells));
    if (!skip || slash==0) && scans::read(p,slash,Ghost(a),Tracked(&cells))!=b'/'{
        assert(slash==0);assert(run(a,0,last+1,false));assert(dir_dot(a,n as int));
        proof{scans::unchanged(cells,s,a);}
        return PathResult{p:literal(false),image:Ghost(scans::present(a)),cells:Tracked(cells)};
    }
    let start=if skip && slash>0 {slash-1}else{slash};
    let prefix=scans::reverse::<true>(p,start,Ghost(a),Tracked(&cells));
    if prefix==0 && scans::read(p,0,Ghost(a),Tracked(&cells))==b'/'{assert(run(a,0,slash+1,true));assert(run(a,slash+1,last+1,false));assert(dir_root(a,n as int));proof{scans::unchanged(cells,s,a);}return PathResult{p:literal(true),image:Ghost(scans::present(a)),cells:Tracked(cells)};}
    assert(slash<last);
    proof {
        assert(a[prefix as int]!=47);
        assert(forall |j:int| prefix<j<=slash ==> #[trigger] a[j]==47);
        assert(forall |j:int| slash<j<=last ==> #[trigger] a[j]!=47);
        assert(forall |j:int| last<j<n ==> #[trigger] a[j]==47);
    }
    proof{assert(dir_keep(a,n as int,prefix+1,slash as int,last as int));}
    proof{scans::unchanged(cells,s,a);}
    let mut view=scans::Edit{base:s,limit:n,image:Ghost(scans::present(a)),cells:Tracked(cells)};
    scans::fill_byte(&mut view,prefix+1,0);
    PathResult{p:s,image:view.image,cells:view.cells}
}
/// `r` is right for the string `a`, which ends with its first zero.
spec fn basename_result(s:*mut u8,a:Seq<u8>,r:*mut u8)->bool{
    exists |n:int| 0<=n<a.len() && #[trigger] scans::initial(a,n) && a[n]==0 &&
        (if n==0 {literal_at(false,r)} else {base_out(s,a,n,r)})
}
#[inline(always)]
fn basename_of(s:*mut u8,Ghost(a):Ghost<Seq<u8>>,Tracked(cells):Tracked<Cells<u8>>)->(r:*mut u8)
    requires scans::text(cells,s as *const u8,a),a.len()<=isize::MAX,scans::terminated(a),
    ensures basename_result(s,a,r),
{
    let n=scans::width(s as *const u8,usize::MAX,Ghost(a),Tracked(&cells));
    assert(n<usize::MAX);if n==0{return literal(false);}
    base_nonempty(s,n,Ghost(a),Tracked(cells)).p
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Nonnull inputs are writable C strings; literal results are read-only.
pub unsafe extern "C" fn basename(s:*mut u8)->(r:*mut u8)
    requires s@.addr<usize::MAX,
{
    if s==core::ptr::null_mut(){return literal(false);}
    proof{layouts();}
    // SAFETY: the contract.
    let (Ghost(n),Tracked(cells))=unsafe{own_string(s)};
    let ghost a=scans::characters(cells,n+1);
    proof{assert(a[n]==cells.map[n].value());}
    basename_of(s,Ghost(a),Tracked(cells))
}
/// `r` is right for the string `a`, which ends with its first zero.
spec fn dirname_result(s:*mut u8,a:Seq<u8>,r:*mut u8)->bool{
    exists |n:int| 0<=n<a.len() && #[trigger] scans::initial(a,n) && a[n]==0 &&
        (if n==0 {literal_at(false,r)} else {dir_out(s,a,n,r)})
}
#[inline(always)]
fn dirname_of(s:*mut u8,Ghost(a):Ghost<Seq<u8>>,Tracked(cells):Tracked<Cells<u8>>)->(r:*mut u8)
    requires scans::text(cells,s as *const u8,a),a.len()<=isize::MAX,scans::terminated(a),
        crate::caller::in_allocation(s, a.len() as int),
    ensures dirname_result(s,a,r),
{
    #[cfg(target_arch = "aarch64")]
    let n = {
        let p = s as *const u8;
        proof {
            layouts();
            assert(a.len() * crate::caller::width::<u8>() == a.len()) by (nonlinear_arith)
                requires crate::caller::width::<u8>() == 1;
            assert forall|i: int| 0 <= i < a.len() implies cells.map.dom().contains(i) &&
                cells.map[i].ptr() == crate::caller::place(s, i) && cells.map[i].is_init() &&
                cells.map[i].value() == #[trigger] a[i] by {
                assert(cells.map.dom().contains(i));
            }
            assert(length::scan_lanes(cells.map, p, a, 0));
            assert(a[a.len()-1] == 0);
        }
        // SAFETY: borrow the same readable cells through the terminator before editing.
        unsafe { length::skip_quiet::<false>(p, 0, usize::MAX, 0, Tracked(&cells.map), Ghost(a)) }
    };
    #[cfg(target_arch = "x86_64")]
    let n=scans::width(s as *const u8,usize::MAX,Ghost(a),Tracked(&cells));
    assert(n<usize::MAX);
    assert(n<a.len() && a[n as int]==0);
    assert(scans::initial(a,n as int));
    if n==0{return literal(false);}
    dir_nonempty(s,n,Ghost(a),Tracked(cells)).p
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Nonnull inputs are writable C strings; literal results are read-only.
pub unsafe extern "C" fn dirname(s:*mut u8)->(r:*mut u8)
    requires s@.addr<usize::MAX,
{
    if s==core::ptr::null_mut(){return literal(false);}
    proof{layouts();}
    // SAFETY: the contract.
    let (Ghost(n),Tracked(cells))=unsafe{own_string(s)};
    let ghost a=scans::characters(cells,n+1);
    proof{assert(a[n]==cells.map[n].value());}
    proof {
        crate::caller::layouts();
        assert((n + 1) * crate::caller::width::<u8>() == n + 1) by (nonlinear_arith)
            requires crate::caller::width::<u8>() == 1;
    }
    dirname_of(s,Ghost(a),Tracked(cells))
}
}
#[cfg(not(test))]
core::arch::global_asm!(".weak __xpg_basename", ".set __xpg_basename, basename");
