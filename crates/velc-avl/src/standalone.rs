#![no_std]
//! Native x86-64 musl-compatible tsearch family; see LICENSE-MIT and README.
use core::{
    ffi::{c_int, c_void},
    ptr,
};
use vstd::prelude::*;
type Key = *const c_void;
type Cmp = unsafe extern "C" fn(Key, Key) -> c_int;
type Visit = unsafe extern "C" fn(Key, c_int, c_int);
type Reclaim = unsafe extern "C" fn(*mut c_void);
#[repr(C)]
struct Node {
    key: Key,
    child: [*mut Node; 2],
    height: i32,
}
type N = *mut Node;
type Slot = *mut N;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}
const _: () = {
    assert!(core::mem::size_of::<Node>() == 32);
    assert!(core::mem::offset_of!(Node, key) == 0);
};
// Fibonacci lower bound for valid AVL height. N(0)=0,N(1)=1;
// N(h)=1+N(h-1)+N(h-2), so no tree with 96 levels fits LP64 memory.
const fn min_nodes(h: u32) -> u128 {
    let (mut a, mut b, mut i) = (0, 1, 0);
    while i < h {
        let n = 1 + a + b;
        a = b;
        b = n;
        i += 1;
    }
    a
}
const _: () = assert!(min_nodes(96) > u64::MAX as u128);
verus! {
#[inline(always)]
fn side(c:i32)->(r:usize) ensures r==if c>0{1int}else{0int}
{if c>0{1}else{0}}
fn depth(d:usize)->(r:Option<usize>)
    ensures r.is_some()==(d<96),r.is_some() ==> r.unwrap() as int==d+1 && r.unwrap()<=96
{if d<96{Some(d+1)}else{None}}
fn balanced(l:i32,r:i32)->(p:bool)
    ensures p==(l as int<=r as int+1 && r as int<=l as int+1)
{(l as i64)-(r as i64)>=-1 && (l as i64)-(r as i64)<=1}
fn node_height(l:i32,r:i32)->(v:Option<i32>)
    ensures v.is_some()==(0<=l<96 && 0<=r<96),
            v.is_some() ==> v.unwrap() as int==1+if l>=r{l as int}else{r as int}
{if l<0||r<0||l>=96||r>=96{None}else{Some(if l>=r{l+1}else{r+1})}}
spec fn hh(a:int,b:int)->int { 1+if a>=b{a}else{b} }
spec fn near(a:int,b:int)->bool {a<=b+1 && b<=a+1}
spec fn valid_children(m:int,o:int,short:int,a:int,b:int)->bool {
    &&& 0<=m && 0<=o && 0<=short && near(m,o)
    &&& hh(m,o)==short+2
    &&& m>o ==> (0<=a && 0<=b && near(a,b) && hh(a,b)==m)
}
spec fn repaired(twice:bool,x:int,y:int,root:int,m:int,o:int,short:int,a:int,b:int)->bool {
    if twice {
        &&& near(short,a) && x==hh(short,a)
        &&& near(b,o) && y==hh(b,o)
        &&& near(x,y) && root==hh(x,y)
    } else {
        &&& near(short,m) && x==hh(short,m)
        &&& near(x,o) && y==hh(x,o)
        &&& root==y
    }
}
proof fn local_rotation(m:int,o:int,short:int,a:int,b:int)
    requires valid_children(m,o,short,a,b)
    ensures repaired(m>o,if m>o{m}else{m+1},if m>o{m}else{m+2},
                     if m>o{m+1}else{m+2},m,o,short,a,b)
{
   if m>o {
      assert(m==o+1 && short==o);
      if a>=b {assert(a==m-1 && m-2<=b<=m-1);}
      else {assert(b==m-1 && m-2<=a<=m-1);}
   } else {
      assert(o==m || o==m+1);
      assert(short==o-1);
   }
}
// The same decision feeds the executable pointer rewrite below. The resulting
// tuple gives X, Y and replacement-root heights in the reference rotation.
#[allow(clippy::manual_range_contains)]
fn rotate_plan(m:i32,o:i32)->(p:Option<(bool,i32,i32,i32)>)
    ensures p.is_some()==(0<=m<=94 && 0<=o<=94),
        p.is_some() ==> {
            let (double,x,y,root)=p.unwrap();
            &&& double==(m>o)
            &&& forall|short:int,a:int,b:int| #[trigger] valid_children(m as int,o as int,short,a,b)
                   ==> repaired(double,x as int,y as int,root as int,m as int,o as int,short,a,b)
            &&& x as int==if double{m as int}else{m as int+1}
            &&& y as int==if double{m as int}else{m as int+2}
            &&& root as int==if double{m as int+1}else{m as int+2}
        }
{
 proof {
    assert forall|short:int,a:int,b:int| #[trigger] valid_children(m as int,o as int,short,a,b)
        implies repaired(m>o,if m>o{m as int}else{m as int+1},if m>o{m as int}else{m as int+2},if m>o{m as int+1}else{m as int+2},
                      m as int,o as int,short,a,b) by {local_rotation(m as int,o as int,short,a,b);}
 }
 if m<0||m>94||o<0||o>94{None}else if m>o{Some((true,m,m,m+1))}else{Some((false,m+1,m+2,m+2))}}
}
#[inline(always)]
unsafe fn ht(x: N) -> i32 {
    if x.is_null() {
        0
    } else {
        unsafe { (*x).height }
    }
}
#[inline(always)]
unsafe fn link(x: N, k: usize) -> Slot {
    unsafe { ptr::addr_of_mut!((*x).child).cast::<N>().add(k) }
}
unsafe fn repair(root: Slot) -> bool {
    let x = unsafe { *root };
    let l = unsafe { ht(*link(x, 0)) };
    let r = unsafe { ht(*link(x, 1)) };
    let prior = unsafe { (*x).height };
    if balanced(l, r) {
        let Some(h) = node_height(l, r) else {
            return false;
        };
        unsafe { (*x).height = h };
        return h != prior;
    }
    let d = usize::from(r > l);
    let o = 1 ^ d;
    let y = unsafe { *link(x, d) };
    if y.is_null() {
        return false;
    }
    let z = unsafe { *link(y, o) };
    let hz = unsafe { ht(z) };
    let Some((twice, nx, ny, nr)) = rotate_plan(hz, unsafe { ht(*link(y, d)) }) else {
        return false;
    };
    unsafe {
        if twice {
            if z.is_null() {
                return false;
            }
            *link(x, d) = *link(z, o);
            *link(y, o) = *link(z, d);
            *link(z, o) = x;
            *link(z, d) = y;
            (*z).height = nr;
            *root = z;
        } else {
            *link(x, d) = z;
            *link(y, o) = x;
            *root = y;
        }
        (*x).height = nx;
        (*y).height = ny;
    }
    nr != prior
}
unsafe fn insert(key: Key, slot: Slot, comp: Cmp, d: usize) -> (N, bool) {
    let x = unsafe { *slot };
    if x.is_null() {
        let p = unsafe { malloc(core::mem::size_of::<Node>()) }.cast::<Node>();
        if p.is_null() {
            return (p, false);
        }
        unsafe {
            p.write(Node {
                key,
                child: [ptr::null_mut(); 2],
                height: 1,
            });
            *slot = p;
        }
        return (p, true);
    }
    let c = unsafe { comp(key, (*x).key) };
    if c == 0 {
        return (x, false);
    }
    let Some(next) = depth(d) else {
        return (ptr::null_mut(), false);
    };
    let (p, changed) = unsafe { insert(key, link(x, side(c)), comp, next) };
    (p, changed && unsafe { repair(slot) })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tsearch(key: Key, slot: Slot, comp: Cmp) -> N {
    if slot.is_null() {
        ptr::null_mut()
    } else {
        unsafe { insert(key, slot, comp, 0) }.0
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tfind(key: Key, slot: *const N, comp: Cmp) -> N {
    if slot.is_null() {
        return ptr::null_mut();
    }
    let mut x = unsafe { *slot };
    while !x.is_null() {
        let c = unsafe { comp(key, (*x).key) };
        if c == 0 {
            break;
        }
        x = unsafe { *link(x, side(c)) };
    }
    x
}
unsafe fn detach_max(slot: Slot, d: usize) -> Option<(Key, bool)> {
    let x = unsafe { *slot };
    let right = unsafe { link(x, 1) };
    if unsafe { *right }.is_null() {
        let k = unsafe { (*x).key };
        unsafe {
            *slot = *link(x, 0);
            free(x.cast())
        };
        return Some((k, true));
    }
    let (k, changed) = unsafe { detach_max(right, depth(d)?) }?;
    Some((k, changed && unsafe { repair(slot) }))
}
unsafe fn erase(key: Key, slot: Slot, parent: N, comp: Cmp, d: usize) -> (N, bool) {
    let x = unsafe { *slot };
    if x.is_null() {
        return (x, false);
    }
    let c = unsafe { comp(key, (*x).key) };
    if c != 0 {
        let Some(next) = depth(d) else {
            return (ptr::null_mut(), false);
        };
        let (p, changed) = unsafe { erase(key, link(x, side(c)), x, comp, next) };
        return (p, changed && unsafe { repair(slot) });
    }
    let left = unsafe { link(x, 0) };
    if unsafe { *left }.is_null() {
        unsafe {
            *slot = *link(x, 1);
            free(x.cast())
        };
        return (parent, true);
    }
    let Some(next) = depth(d) else {
        return (ptr::null_mut(), false);
    };
    let Some((k, changed)) = (unsafe { detach_max(left, next) }) else {
        return (ptr::null_mut(), false);
    };
    unsafe {
        (*x).key = k;
    }
    (parent, changed && unsafe { repair(slot) })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tdelete(key: Key, slot: Slot, comp: Cmp) -> N {
    if slot.is_null() {
        ptr::null_mut()
    } else {
        unsafe { erase(key, slot, *slot, comp, 0) }.0
    }
}
unsafe fn walk(x: N, act: Visit, d: usize) {
    if x.is_null() {
        return;
    }
    let n = x.cast_const().cast();
    if unsafe { (*x).height } == 1 {
        unsafe { act(n, 3, d as i32) };
        return;
    }
    let Some(next) = depth(d) else {
        return;
    };
    unsafe {
        act(n, 0, d as i32);
        walk(*link(x, 0), act, next);
        act(n, 1, d as i32);
        walk(*link(x, 1), act, next);
        act(n, 2, d as i32);
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn twalk(root: N, act: Visit) {
    unsafe { walk(root, act, 0) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tdestroy(root: N, reclaim: Option<Reclaim>) {
    if root.is_null() {
        return;
    }
    unsafe {
        tdestroy(*link(root, 0), reclaim);
        tdestroy(*link(root, 1), reclaim);
        if let Some(f) = reclaim {
            f((*root).key.cast_mut());
        }
        free(root.cast());
    }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/avl.rs"]
mod bounded;
