//! Linux wchar_t word-string functions. The unit is i32 everywhere, but the C
//! type is signed on x86_64 and unsigned on AArch64, which decides the order.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::too_many_arguments)] // Rights and ghost views are erased.
#[cfg(verus_keep_ghost)]
use crate::extent::width_of;
use crate::extent::{copy_prefix, load as read, load_at, store as write, Extent};
#[cfg(all(verus_keep_ghost, target_arch = "aarch64"))]
use crate::lanes::word_mark;
#[cfg(target_arch = "aarch64")]
use crate::lanes::{first_word, first_word_from};
#[cfg(verus_keep_ghost)]
use velc_base::caller::place;
use vstd::prelude::*;
verus! {
pub open spec fn ceiling()->int {isize::MAX as int / 4}
spec fn z(a:Seq<i32>,n:usize)->bool {
    a.len()<=ceiling() && (n<=a.len() || 0<a.len()&&a[a.len()-1]==0)
}
spec fn prefix(a:Seq<i32>,n:int)->bool{forall|i:int|0<=i<n ==> #[trigger] a[i]!=0}
/// The bytes of element i do not wrap.
proof fn inside_array(p:*const i32,i:usize,n:int)
    requires i<n,p@.addr+n*width_of::<i32>()<=usize::MAX
    ensures p@.addr+4*i+4<=usize::MAX
{
    broadcast use vstd::layout::layout_of_primitives;
    assert(n*4>=(i+1)*4);
    assert(width_of::<i32>()==4);
}
#[inline(always)]
fn ptr(p:*const i32,i:usize)->(r:*mut i32)
    ensures r@.provenance == p@.provenance,
            p as usize as int + 4*i as int <= usize::MAX
              ==> r as usize as int == p as usize as int + 4*i as int
{
    let delta=(i as u128)*4u128;
    let at=((p as usize as u128)+delta) as usize;
    proof {if (p as usize as int)+delta as int<=usize::MAX {
        assert(at as int==(p as usize as int)+4*(i as int));
    }}
    (p as *mut i32).with_addr(at)
}
// Only the skipped prefix is known to be nonzero, not the word at the result.
#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
unsafe fn skip_words(p:*const i32,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),z(a,n)
    ensures r<=a.len(),r<=n,prefix(a,r as int)
{
    let _=(p,n);
    0
}
/// Which of the four words at `block` are zero.
///
/// The aligned block may reach over both ends of the array, which is not empty. Nothing
/// is said of the words outside; they can be loaded since the block lies in the page of
/// an element.
#[cfg(target_arch="aarch64")]
#[inline(always)]
unsafe fn zero_marks(block:*const i32,Ghost(p):Ghost<*const i32>,Ghost(first):Ghost<int>,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(mask:u64)
    requires ma.shows(p,a),0<a.len(),-4<first<a.len(),block@.addr%16==0,block@.addr==p@.addr+4*first,
        block@.provenance==p@.provenance
    ensures forall|j:int| 0<=j<4&&0<=first+j<a.len() ==> #[trigger] word_mark(mask,j)==(a[first+j]==0)
{
    // SAFETY: an aligned block that holds an element.
    unsafe { super::block::zero_words(block, Ghost(p), Ghost(first), Tracked(ma.read_words(p, a)), Ghost(a)) }
}
/// Pass over words up to the end of the 16-byte block of index i.
#[cfg(target_arch="aarch64")]
#[inline(always)]
unsafe fn words_in_block(p:*const i32,i:usize,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),z(a,n),i<n,i<a.len(),prefix(a,i as int),p as usize%4==0
    ensures 4*r<=16-(p as usize+4*i)%16,i+r<=n,i+r<=a.len(),prefix(a,i+r)
{
    proof{ma.place_of();}
    proof{inside_array(p,i,ma.image().len() as int);}
    let at=p.addr()+4*i;
    let left=(at%16)/4;
    let ghost first=i-left;
    // SAFETY: the aligned block holds word i.
    let mask=unsafe{zero_marks(p.with_addr(at-4*left),Ghost(p),Ghost(first),Tracked(ma),Ghost(a))};
    let r=first_word_from(mask,left);
    let r=if r<n-i{r}else{n-i};
    proof{within_marks(a,n,mask,first,i as int,i+r);}
    r
}
/// Marks of words that are not in the array do not matter, since a zero comes first.
#[cfg(target_arch="aarch64")]
proof fn within_marks(a:Seq<i32>,n:usize,mask:u64,first:int,from:int,to:int)
    requires z(a,n),0<=first+4,first<=from<=to<=first+4,0<=from<a.len(),to<=n,prefix(a,from),
        forall|j:int| 0<=j<4&&0<=first+j<a.len() ==> #[trigger] word_mark(mask,j)==(a[first+j]==0),
        forall|j:int| from-first<=j<to-first ==> !#[trigger] word_mark(mask,j)
    ensures to<=a.len(),prefix(a,to)
{
    if to>a.len(){
        assert(a[a.len()-1]==0);
        assert(word_mark(mask,a.len()-1-first));
    }
    assert forall|k:int|0<=k<to implies #[trigger] a[k]!=0 by{
        if k>=from{assert(!word_mark(mask,k-first));}
    }
}
/// As words_in_block for a whole aligned block before the bound.
#[cfg(target_arch="aarch64")]
#[inline(always)]
unsafe fn words4(p:*const i32,i:usize,_n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),z(a,_n),i+4<=_n,i<a.len(),prefix(a,i as int),(p as usize+4*i)%16==0
    ensures r<=4,i+r<=a.len(),prefix(a,i+r)
{
    proof{
        ma.place_of();
        inside_array(p,i,ma.image().len() as int);
    }
    // SAFETY: the aligned block holds word i.
    let mask=unsafe{zero_marks(p.with_addr(p.addr()+4*i),Ghost(p),Ghost(i as int),Tracked(ma),Ghost(a))};
    let r=first_word(mask);
    proof{within_marks(a,_n,mask,i as int,i as int,i+r);}
    r
}
#[cfg(target_arch="aarch64")]
#[inline(always)]
unsafe fn skip_words(p:*const i32,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),z(a,n)
    ensures r<=a.len(),r<=n,prefix(a,r as int)
{
    // C aligns the array; other callers get the loop over single words.
    if n==0||!(p as usize).is_multiple_of(4){return 0;}
    let whole=(16-p as usize%16)/4;
    // SAFETY: word 0 is in the array.
    let r=unsafe{words_in_block(p,0,n,Tracked(ma),Ghost(a))};
    if r<whole{return r;}
    let mut i=whole;
    while n-i>=4
        invariant ma.shows(p,a),z(a,n),i<=a.len(),i<=n,prefix(a,i as int),(p as usize+4*i)%16==0
        decreases n-i
    {
        proof{if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}}
        // SAFETY: word i is in the array and starts an aligned block.
        let r=unsafe{words4(p,i,n,Tracked(ma),Ghost(a))};
        if r<4{return i+r;}
        i+=4;
    }
    i
}
#[inline(always)]
unsafe fn width(p:*const i32,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),z(a,n)
    ensures r<=a.len(),r<=n,prefix(a,r as int),r<n ==> r<a.len()&&a[r as int]==0
{
    // SAFETY: the same readable array.
    let mut i=unsafe{skip_words(p,n,Tracked(ma),Ghost(a))};
    while i<n
        invariant ma.shows(p,a),z(a,n),i<=a.len(),i<=n,prefix(a,i as int)
        decreases n-i
    {
        proof{if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}}
        if read(p,i,Tracked(ma),Ghost(a))==0{return i;}
        proof{assert(prefix(a,i+1));}
        i+=1;
    }
    i
}
#[inline(always)]
unsafe fn length(p:*const i32,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),z(a,n)
    ensures r<=ceiling(),r<=n,prefix(a,r as int),r<n ==> r<a.len()&&a[r as int]==0
{
    unsafe{width(p,n,Tracked(ma),Ghost(a))}
}

#[cfg(not(target_arch="aarch64"))]
spec fn below(a:i32,b:i32)->bool {a<b}
#[cfg(target_arch="aarch64")]
spec fn below(a:i32,b:i32)->bool {(a as u32)<(b as u32)}
#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
fn less(a:i32,b:i32)->(r:bool)
    ensures r==below(a,b)
{a<b}
#[cfg(target_arch="aarch64")]
#[inline(always)]
fn less(a:i32,b:i32)->(r:bool)
    ensures r==below(a,b)
{(a as u32)<(b as u32)}
#[inline(always)]
fn order(a:i32,b:i32)->(r:i32)
    ensures r==if below(a,b) {-1i32}else if below(b,a) {1i32}else{0i32}
{if less(a,b){-1}else if less(b,a){1}else{0}}
spec fn equal_prefix(a:Seq<i32>,b:Seq<i32>,n:int)->bool {
    forall|j:int|0<=j<n ==> #[trigger] a[j]==b[j]&&a[j]!=0
}
// The comparison stops at exactly one position: the bound, NUL, or first
// unequal pair.  Every earlier code unit must be equal and nonzero.
spec fn stop(a:Seq<i32>,b:Seq<i32>,n:usize,i:int)->bool {
  0<=i<=n && i<=a.len() && i<=b.len() && equal_prefix(a,b,i)
  && (i==n || (i<a.len() && i<b.len() && (a[i]!=b[i] || a[i]==0)))
}
// Lend pairs through the first decision, not two independently terminated strings.
spec fn paired(a:Seq<i32>,b:Seq<i32>,n:usize)->bool {
  a.len()<=ceiling() && b.len()<=ceiling() && (n==0 || exists|i:int| #[trigger] stop(a,b,n,i))
}
spec fn at_stop(a:Seq<i32>,b:Seq<i32>,n:usize,i:int)->i32 {
  if i==n {0i32} else if below(a[i],b[i]) {-1i32} else if below(b[i],a[i]) {1i32} else {0i32}
}
spec fn lex_answer(a:Seq<i32>,b:Seq<i32>,n:usize,r:i32)->bool {
   &&& exists|i:int| #[trigger] stop(a,b,n,i) && at_stop(a,b,n,i)==r
   &&& forall|i:int,j:int| #[trigger] stop(a,b,n,i) && #[trigger] stop(a,b,n,j) ==> i==j
}
proof fn no_earlier_stop(a:Seq<i32>,b:Seq<i32>,n:usize,i:int,j:int)
 requires stop(a,b,n,i),stop(a,b,n,j),i<j
 ensures false
{
 assert(a[i]==b[i] && a[i]!=0);
}
#[inline(always)]
unsafe fn cmp(p:*const i32,q:*const i32,n:usize,step:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows_read(p,a),mb.shows_read(q,b),paired(a,b,n),step>0,step>1 ==> n==usize::MAX
    ensures exists |i:int| 0<=i<=n && i<=a.len() && i<=b.len() && #[trigger] equal_prefix(a,b,i)
        && (i==n && r==0 || i<n && i<a.len() && i<b.len() &&
              (a[i]!=b[i] || a[i]==0) && r==if below(a[i],b[i]) {-1i32}else if below(b[i],a[i]){1i32}else{0i32})
{
    let mut i=0;
    while step>1 || (cfg!(target_arch="aarch64") && n==usize::MAX) || i<n
        invariant ma.shows_read(p,a),mb.shows_read(q,b),paired(a,b,n),i<=a.len(),i<=b.len(),i<=n,
              step>0,step>1 ==> n==usize::MAX,equal_prefix(a,b,i as int)
        decreases n-i
    {
        // A later pair is readable only after equal nonzero words.
        let mut k=0usize;
        while k<step
            invariant ma.shows_read(p,a),mb.shows_read(q,b),paired(a,b,n),i<n,step>0,step>1 ==> n==usize::MAX,
                i+k<=a.len(),i+k<=b.len(),i+k<=n,k<=step,equal_prefix(a,b,i+k)
            decreases step-k
        {
            proof{
                let end=choose|j:int| stop(a,b,n,j);
                if end<i+k {assert(a[end]==b[end] && a[end]!=0);}
            }
            let x=read(p,i+k,Tracked(ma),Ghost(a));
            let y=read(q,i+k,Tracked(mb),Ghost(b));
            if x!=y||x==0{return order(x,y);}
            proof{assert(equal_prefix(a,b,i+k+1));}
            k+=1;
        }
        i+=step;
    }
    0
}
#[inline(always)]
unsafe fn compare(p:*const i32,q:*const i32,n:usize,step:usize,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows_read(p,a),mb.shows_read(q,b),paired(a,b,n),step>0,step>1 ==> n==usize::MAX
    ensures lex_answer(a,b,n,r)
{
    let r=unsafe{cmp(p,q,n,step,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))};
    proof {
      let i=choose |i:int| 0<=i<=n && i<=a.len() && i<=b.len() && #[trigger] equal_prefix(a,b,i)
        && (i==n && r==0 || i<n && i<a.len() && i<b.len() &&
              (a[i]!=b[i] || a[i]==0) && r==if below(a[i],b[i]) {-1i32}else if below(b[i],a[i]){1i32}else{0i32});
      assert(stop(a,b,n,i) && at_stop(a,b,n,i)==r);
      assert forall|i:int,j:int| #[trigger] stop(a,b,n,i) && #[trigger] stop(a,b,n,j) implies i==j by {
         if i<j {no_earlier_stop(a,b,n,i,j);} else if j<i {no_earlier_stop(a,b,n,j,i);}
      }
    }
    r
}

/// The first or the last key of the string, whose end can be one.
spec fn searched(a:Seq<i32>,key:i32,reverse:bool,r:Option<usize>)->bool {
    match r {
        Some(j)=>j<a.len()&&a[j as int]==key&&prefix(a,j as int)
            && (!reverse ==> forall|i:int|0<=i<j ==> #[trigger] a[i]!=key)
            && (reverse ==> exists|k:int|j<=k<a.len()&&a[k]==0&&#[trigger] prefix(a,k)
                && forall|i:int| j<i<=k ==> #[trigger] a[i]!=key),
        None=>exists|i:int| 0<=i<a.len()&&a[i]==0&&#[trigger] prefix(a,i)
               && forall|j:int|0<=j<=i ==> #[trigger] a[j]!=key
    }
}
/// A null pointer, or the address of the element that was found.
spec fn placed_at(p:*const i32,r:*mut i32,found:Option<usize>)->bool {
    match found { Some(i)=>r as usize!=0&&source_pos(p,r,i as int), None=>r as usize==0 }
}
#[inline(always)]
fn read_key(p:*const i32,i:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows(p,a),i<a.len(),
    ensures r==a[i as int],
{
    proof { ma.place_of(); inside_array(p,i,ma.image().len() as int); }
    let q=ptr(p,i);
    proof {
        broadcast use vstd::layout::layout_of_primitives;
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(q == place(p as *mut i32,i as int));
    }
    load_at(q,Ghost(p),Ghost(i as int),Tracked(ma),Ghost(a))
}
// Unroll without loading any word until its predecessor is known to be nonzero.
#[inline(always)]
fn forward<const STEP:usize>(p:*const i32,key:i32,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:Option<usize>)
    requires ma.shows(p,a),z(a,usize::MAX),STEP>0
    ensures searched(a,key,false,r),key==0 ==> r is Some
{
    let mut at=0usize;
    loop
        invariant ma.shows(p,a),z(a,usize::MAX),STEP>0,at<=a.len(),prefix(a,at as int),
            forall|j:int|0<=j<at ==> #[trigger] a[j]!=key
        decreases a.len()-at
    {
        let mut k=0usize;
        while k<STEP
            invariant ma.shows(p,a),z(a,usize::MAX),at+k<=a.len(),prefix(a,at+k),
                forall|j:int|0<=j<at+k ==> #[trigger] a[j]!=key
            decreases STEP-k
        {
            proof{if at+k==a.len(){assert(a[a.len()-1]!=0);assert(false);}}
            let c=read_key(p,at+k,Tracked(ma),Ghost(a));
            if c==0{
                if key==0{return Some(at+k);}
                proof{assert(forall|j:int|0<=j<=at+k ==> #[trigger] a[j]!=key);}
                return None;
            }
            if c==key{return Some(at+k);}
            proof{assert(prefix(a,at+k+1));}
            k+=1;
        }
        at+=k;
    }
}
#[inline(always)]
unsafe fn search<const REVERSE:bool>(p:*const i32,key:i32,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:Option<usize>)
    requires ma.shows(p,a),z(a,usize::MAX)
    ensures searched(a,key,REVERSE,r)
{
    let mut i=0;
    let mut last=None::<usize>;
    loop
        invariant ma.shows(p,a),z(a,usize::MAX),i<=a.len(),prefix(a,i as int),
            match last {
                Some(j)=> REVERSE&&j<i&&a[j as int]==key&&prefix(a,j as int)
                    && forall|k:int| j<k<i ==> #[trigger] a[k]!=key,
                None=>forall|j:int|0<=j<i ==> #[trigger] a[j]!=key,
            }
        decreases a.len()-i
    {
        proof{if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}}
        let c=read(p,i,Tracked(ma),Ghost(a));
        if c==key{
            if !REVERSE||c==0{
                proof{
                    if !REVERSE{assert(last.is_none());}
                    else{assert(prefix(a,i as int));}
                }
                return Some(i);
            }
            last=Some(i);
        }
        if c==0{
            proof{if let Some(j)=last{
                assert(forall|k:int| j<k<=i ==> #[trigger] a[k]!=key);
            }}
            return last;
        }
        proof{
            if let Some(j)=last {assert(forall|k:int| j<k<i+1 ==> #[trigger] a[k]!=key);}
            assert(prefix(a,i+1));
        }
        i+=1;
    }
}
// Keep the last key's address in the loop instead of reconstructing it at exit.
#[inline(always)]
fn search_key<const REVERSE:bool>(p:*const i32,key:i32,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(p,a),z(a,usize::MAX)
    ensures exists|found:Option<usize>| #[trigger] placed_at(p,r,found)&&searched(a,key,REVERSE,found)
{
    broadcast use vstd::layout::layout_of_primitives;
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let mut i=0usize;
    let mut q=p as *mut i32;
    let mut last=core::ptr::null_mut::<i32>();
    let ghost mut index=None::<usize>;
    proof { assert(q == place(p as *mut i32,0)); }
    loop
        invariant ma.shows(p,a),z(a,usize::MAX),i<=a.len(),prefix(a,i as int),
            q==place(p as *mut i32,i as int),placed_at(p,last,index),
            match index {
                Some(j)=>REVERSE&&j<i&&a[j as int]==key&&prefix(a,j as int)
                    && forall|k:int| j<k<i ==> #[trigger] a[k]!=key,
                None=>forall|k:int|0<=k<i ==> #[trigger] a[k]!=key,
            }
        decreases a.len()-i
    {
        proof {
            if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}
            ma.place_of();
            inside_array(p,i,ma.image().len() as int);
            assert(q@.addr==p@.addr+4*i);
            assert(placed_at(p,q,Some(i)));
        }
        let c=load_at(q,Ghost(p),Ghost(i as int),Tracked(ma),Ghost(a));
        if c==key{
            if !REVERSE||c==0 {
                proof { assert(searched(a,key,REVERSE,Some(i))); }
                return q;
            }
            last=q;
            proof { index=Some(i); }
        }
        if c==0{
            proof {
                if let Some(j)=index { assert(forall|k:int| j<k<=i ==> #[trigger] a[k]!=key); }
                else { assert(forall|k:int| 0<=k<=i ==> #[trigger] a[k]!=key); }
                assert(searched(a,key,REVERSE,index));
            }
            return last;
        }
        proof {
            if let Some(j)=index { assert(forall|k:int| j<k<i+1 ==> #[trigger] a[k]!=key); }
            assert(prefix(a,i+1));
        }
        q=q.with_addr(q.addr()+4);
        i+=1;
        proof { assert(q==place(p as *mut i32,i as int)); }
    }
}
#[inline(always)]
unsafe fn find<const REVERSE:bool>(p:*const i32,key:i32,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(p,a),z(a,usize::MAX)
    ensures exists|found:Option<usize>| #[trigger] placed_at(p,r,found)&&searched(a,key,REVERSE,found)
{
    if REVERSE || cfg!(target_arch="aarch64") {
        return search_key::<REVERSE>(p,key,Tracked(ma),Ghost(a));
    }
    proof{ma.place_of();}
    let found=forward::<3>(p,key,Tracked(ma),Ghost(a));
    match found{
        Some(i)=>{
            proof{inside_array(p,i,ma.image().len() as int);}
            let r=ptr(p,i);
            proof{assert(placed_at(p,r,Some(i)));}
            r
        },
        None=>{
            let r=core::ptr::null_mut();
            proof{assert(placed_at(p,r,None));}
            r
        }
    }
}

/// The first len words of the array are those of a.
spec fn moved(a:Seq<i32>,old:Seq<Option<i32>>,new:Seq<Option<i32>>,len:int)->bool {
    new.len()==old.len() && forall|k:int|0<=k<new.len() ==> #[trigger] new[k]==if k<len{Some(a[k])}else{old[k]}
}
#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
unsafe fn skip_move(d:*mut i32,p:*const i32,len:usize,Tracked(md):Tracked<&mut Extent<i32>>,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),len<=a.len(),old(md).start()==d,len<=old(md).image().len()
    ensures r<=len,final(md).start()==d,moved(a,old(md).image(),final(md).image(),r as int)
{
    let _=(d,p,len);
    0
}
/// Trusted: four words of the source are read, then written to the same place of the destination.
#[cfg(target_arch="aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn move4(d:*mut i32,p:*const i32,i:usize,Tracked(md):Tracked<&mut Extent<i32>>,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)
    requires ma.shows(p,a),i+4<=a.len(),old(md).start()==d,i+4<=old(md).image().len()
    ensures final(md).start()==d,final(md).image().len()==old(md).image().len(),
        forall|k:int|0<=k<final(md).image().len() ==>
            #[trigger] final(md).image()[k]==if i<=k<i+4{Some(a[k])}else{old(md).image()[k]}
{unsafe{super::block::copy_words(d.add(i),p.add(i))}}
/// Copy whole groups of the first len words; the caller copies the rest.
#[cfg(target_arch="aarch64")]
#[inline(always)]
unsafe fn skip_move(d:*mut i32,p:*const i32,len:usize,Tracked(md):Tracked<&mut Extent<i32>>,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),len<=a.len(),old(md).start()==d,len<=old(md).image().len()
    ensures r<=len,final(md).start()==d,moved(a,old(md).image(),final(md).image(),r as int)
{
    let mut i=0;
    while len-i>=4
        invariant i<=len<=a.len(),ma.shows(p,a),md.start()==d,len<=md.image().len(),
            moved(a,old(md).image(),md.image(),i as int)
        decreases len-i
    {
        // SAFETY: four words remain in both arrays.
        unsafe{move4(d,p,i,Tracked(&mut *md),Tracked(ma),Ghost(a));}
        i+=4;
    }
    i
}
/// The string without its end, and zeros up to the limit.
spec fn filled(a:Seq<i32>,old:Seq<Option<i32>>,new:Seq<Option<i32>>,len:int,limit:int)->bool {
    new.len()==old.len() && forall|k:int|0<=k<new.len() ==>
        #[trigger] new[k]==if k<len{Some(a[k])}else if k<limit{Some(0i32)}else{old[k]}
}
spec fn copy_limit(pad:bool,n:usize,len:usize)->int {if pad{n as int}else{len+1}}
#[inline(always)]
unsafe fn copying<const PAD:bool>(d:*mut i32,p:*const i32,n:usize,Tracked(md):Tracked<&mut Extent<i32>>,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),z(a,n),old(md).start()==d,PAD ==> n<=old(md).image().len(),
        !PAD ==> n==usize::MAX && forall|k:int| #[trigger] first_nul(a,k) ==> k<old(md).image().len()
    ensures r<=n,r<=ceiling(),r<=a.len(),prefix(a,r as int),r<n ==> first_nul(a,r as int),
        r<=old(md).image().len(),
        final(md).start()==d,filled(a,old(md).image(),final(md).image(),r as int,copy_limit(PAD,n,r))
{
    let len=unsafe{width(p,n,Tracked(ma),Ghost(a))};
    proof{if len<n{assert(first_nul(a,len as int));}}
    let limit=if PAD{n}else{len+1};
    // SAFETY: the array has len words before its end, and limit bounds the destination.
    let mut i=unsafe{skip_move(d,p,len,Tracked(&mut *md),Tracked(ma),Ghost(a))};
    while i<len
        invariant i<=len<=a.len(),ma.shows(p,a),md.start()==d,len<=limit<=md.image().len(),
            moved(a,old(md).image(),md.image(),i as int)
        decreases len-i
    {
        let v=read(p,i,Tracked(ma),Ghost(a));
        write(d,i,v,Tracked(&mut *md));
        i+=1;
    }
    while i<limit
        invariant len<=i<=limit<=md.image().len(),md.start()==d,
            filled(a,old(md).image(),md.image(),len as int,i as int)
        decreases limit-i
    {write(d,i,0,Tracked(&mut *md));i+=1;}
    len
}
/// As copying, with the address behind the last character.
#[inline(always)]
unsafe fn copying_end<const PAD:bool>(d:*mut i32,p:*const i32,n:usize,Tracked(md):Tracked<&mut Extent<i32>>,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(p,a),z(a,n),old(md).start()==d,PAD ==> n<=old(md).image().len(),
        !PAD ==> n==usize::MAX && forall|k:int| #[trigger] first_nul(a,k) ==> k<old(md).image().len()
    ensures exists|len:usize| len<=n&&len<=a.len()&&(len<n ==> first_nul(a,len as int))&&
        #[trigger] source_pos(d as *const i32,r,len as int)&&
        filled(a,old(md).image(),final(md).image(),len as int,copy_limit(PAD,n,len))
{
    proof{md.place_of();}
    let len=unsafe{copying::<PAD>(d,p,n,Tracked(&mut *md),Tracked(ma),Ghost(a))};
    proof{if md.image().len()>0&&len>0{inside_array(d,(len-1) as usize,md.image().len() as int);}}
    let r=ptr(d,len);
    proof{assert(source_pos(d as *const i32,r,len as int));}
    r
}

spec fn segment(a:Seq<i32>,b:Seq<i32>,base:int,n:int)->bool {
    forall|j:int|0<=j<n ==> #[trigger] a[base+j]==b[j]
}
#[inline(always)]
unsafe fn counted_window(p:*const i32,q:*const i32,base:usize,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),mb.shows(q,b),base+n<=a.len(),base+n<=usize::MAX,n<=b.len()
    ensures r<=n,(r==n)==segment(a,b,base as int,n as int)
{
    let mut i=0;
    while i<n
        invariant ma.shows(p,a),mb.shows(q,b),base+n<=a.len(),base+n<=usize::MAX,n<=b.len(),i<=n,
            segment(a,b,base as int,i as int)
        decreases n-i
    {
        if read(p,base+i,Tracked(ma),Ghost(a))!=read(q,i,Tracked(mb),Ghost(b)){
            proof{assert(a[base+i]!=b[i as int]);}
            return i;
        }
        proof{assert(segment(a,b,base as int,i+1));}
        i+=1;
    }
    i
}

#[inline(always)]
unsafe fn window(p:*const i32,q:*const i32,base:usize,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:bool)
    requires ma.shows(p,a),mb.shows(q,b),base+n<=a.len(),base+n<=usize::MAX,n<=b.len()
    ensures r==segment(a,b,base as int,n as int)
{
    let mut i=0;
    while i<n
        invariant ma.shows(p,a),mb.shows(q,b),base+n<=a.len(),base+n<=usize::MAX,n<=b.len(),i<=n,
            segment(a,b,base as int,i as int)
        decreases n-i
    {
        if read(p,base+i,Tracked(ma),Ghost(a))!=read(q,i,Tracked(mb),Ghost(b)){
            proof{assert(a[base+i]!=b[i as int]);}
            return false;
        }
        proof{assert(segment(a,b,base as int,i+1));}
        i+=1;
    }
    true
}

proof fn word_segment(a:Seq<i32>,b:Seq<i32>,n:int,m:int,i:int)
    requires 0<=i,i+m<=n,0<=n<=a.len(),0<=m<=b.len()
    ensures segment(a,b,i,m)==super::verified_find::occurs(
        super::verified_find::words(a,n),super::verified_find::words(b,m),i)
{
    let h=super::verified_find::words(a,n);
    let v=super::verified_find::words(b,m);
    if segment(a,b,i,m) {
        assert forall|j:int|0<=j<m implies #[trigger] h[i+j]==#[trigger] v[j] by {
            assert(a[i+j]==b[j]);
        }
    }
    if super::verified_find::occurs(h,v,i) {
        assert forall|j:int|0<=j<m implies #[trigger] a[i+j]==b[j] by {
            assert(h[i+j]==v[j]);
        }
    }
}

#[inline(never)]
fn resume_words(p:*const i32,q:*const i32,n:usize,m:usize,from:usize,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:Option<usize>)
    requires ma.shows(p,a),mb.shows(q,b),from<=n<=a.len(),0<m<=b.len(),n<=ceiling(),m<=ceiling(),
        forall|i:int|0<=i<from && i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
    ensures match r{
        Some(j)=>j+m<=n&&segment(a,b,j as int,m as int)
            && forall|i:int|0<=i<j && i+m<=n ==> !#[trigger] segment(a,b,i,m as int),
        None=>forall|i:int|0<=i&&i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
    }
{
    let ghost h=super::verified_find::words(a,n as int);
    let ghost v=super::verified_find::words(b,m as int);
    proof{
        assert forall|i:int|0<=i<from implies !#[trigger] super::verified_find::occurs(h,v,i) by {
            if super::verified_find::occurs(h,v,i) {word_segment(a,b,n as int,m as int,i);}
        }
    }
    let (found,_)=super::verified_find::find_words(p,q,n,m,from,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b));
    proof{
        assert forall|i:int|0<=i && i+m<=n && #[trigger] segment(a,b,i,m as int)
            implies super::verified_find::occurs(h,v,i) by {word_segment(a,b,n as int,m as int,i);}
        if let Some(j)=found {word_segment(a,b,n as int,m as int,j as int);}
    }
    found
}

// At most one extra prefix comparison per candidate crossed, with a cap
// so a previously sparse scan cannot fund a long run of expensive failures.
#[inline(always)]
fn debit(left:usize,gap:usize,cap:usize,cost:usize)->(r:Option<usize>)
    requires left<=cap<=2*ceiling(),gap<=ceiling()
    ensures r is Some ==> r.unwrap()+cost == if left+gap<cap {left+gap}else{cap as int}
{
    let earned=left+gap;
    let available=if earned<cap {earned}else{cap};
    if cost>available {None} else {Some(available-cost)}
}

spec fn first_nul(a:Seq<i32>,i:int)->bool {
    0<=i<a.len() && a[i]==0 && prefix(a,i)
}
// Ghost discovery of the first terminator; the executable search deliberately
// does not scan the entire haystack for its length before considering a match.
proof fn known_end(a:Seq<i32>,start:int)->(n:int)
    requires z(a,usize::MAX),0<=start<a.len(),prefix(a,start),
    ensures first_nul(a,n),start<=n
    decreases a.len()-start
{
    if a[start]==0 {
        start
    } else {
        assert(prefix(a,start+1));
        assert(a[a.len()-1]==0);
        assert(start+1<a.len());
        known_end(a,start+1)
    }
}

#[inline(always)]
unsafe fn suffix_until_nul(p:*const i32,q:*const i32,j:usize,m:usize,
        Ghost(n):Ghost<int>,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:bool)
    requires ma.shows(p,a),mb.shows(q,b), z(a,usize::MAX), first_nul(a,n),
        first_nul(b,m as int),j+1<=n,1<=m,segment(a,b,j as int,1)
    ensures r == (j+m<=n && segment(a,b,j as int,m as int))
{
    let mut k=1;
    while k<m
        invariant ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),first_nul(a,n),first_nul(b,m as int),
            1<=k<=m,j+k<=n,segment(a,b,j as int,k as int)
        decreases m-k
    {
        let word=read(p,j+k,Tracked(ma),Ghost(a));
        let wanted=read(q,k,Tracked(mb),Ghost(b));
        if word!=wanted{
            proof{assert(a[j+k]!=b[k as int]);}
            return false;
        }
        proof{
            assert(b[k as int]!=0);
            assert(j+k<n);
            assert(segment(a,b,j as int,k+1));
        }
        k+=1;
    }
    true
}

#[inline(never)]
fn first_tail(p:*const i32,q:*const i32,m:usize,
        Ghost(n):Ghost<int>,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:Option<usize>)
    requires ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),first_nul(a,n),first_nul(b,m as int),2<=m
    ensures match r{
        Some(j)=>j+m<=n&&segment(a,b,j as int,m as int)
            && forall|i:int|0<=i<j ==> !#[trigger] segment(a,b,i,m as int),
        None=>forall|i:int|0<=i&&i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
    }
{
    let end=m-1;
    let mut i=0usize;
    while i<end
        invariant ma.shows(p,a),first_nul(a,n),n<=ceiling(),i<=end,i<=n,end==m-1
        decreases end-i
    {
        if read(p,i,Tracked(ma),Ghost(a))==0 { proof{assert(i==n);} return None; }
        proof{assert(i<n);}
        i+=1;
    }
    let key=read(q,end,Tracked(mb),Ghost(b));
    let head=read(q,0,Tracked(mb),Ghost(b));
    // Confirm both ends before entering the prefix comparison.
    loop
        invariant ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),first_nul(a,n),n<=ceiling(),end<=i<=n,
            end==m-1,first_nul(b,m as int),key==b[end as int],key!=0,head==b[0],
            forall|j:int|0<=j<i-end ==> !#[trigger] segment(a,b,j,m as int)
        decreases n-i
    {
        let word=read(p,i,Tracked(ma),Ghost(a));
        if word==0 { proof{assert(i==n);} return None; }
        proof{assert(i<n);}
        if word==key {
            let j=i-end;
            if read(p,j,Tracked(ma),Ghost(a))==head {
                if unsafe{window(p,q,j,end,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))} {
                    proof{assert(segment(a,b,j as int,m as int));}
                    return Some(j);
                }
                proof{if segment(a,b,j as int,m as int) {assert(segment(a,b,j as int,end as int));}}
            } else {
                proof{if segment(a,b,j as int,m as int) {assert(a[j+0]==b[0]);}}
                // On a short needle, don't keep screening by an unselective tail.
                if m<=8 {
                    return unsafe{first_short(p,q,m,j+1,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))};
                }
            }
        } else {
            proof{if segment(a,b,i-end,m as int) {assert(a[i-end+end]==b[end as int]);}}
        }
        i+=1;
    }
}

#[inline(never)]
fn first_tail_budget(p:*const i32,q:*const i32,m:usize,
        Ghost(n):Ghost<int>,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:Option<usize>)
    requires ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),z(b,usize::MAX),first_nul(a,n),first_nul(b,m as int),2<=m
    ensures match r{
        Some(j)=>j+m<=n&&segment(a,b,j as int,m as int)
            && forall|i:int|0<=i<j ==> !#[trigger] segment(a,b,i,m as int),
        None=>forall|i:int|0<=i&&i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
    }
{
    let end=m-1;
    let mut i=0usize;
    while i<end
        invariant ma.shows(p,a),first_nul(a,n),n<=ceiling(),i<=end,i<=n,end==m-1
        decreases end-i
    {
        if read(p,i,Tracked(ma),Ghost(a))==0 { proof{assert(i==n);} return None; }
        proof{assert(i<n);}
        i+=1;
    }
    let key=read(q,end,Tracked(mb),Ghost(b));
    let head=read(q,0,Tracked(mb),Ghost(b));
    let mut left=2*m;
    let mut charged=0usize;
    let ghost mut spent=0int;
    // Confirm both ends before entering the prefix comparison.
    loop
        invariant ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),first_nul(a,n),n<=ceiling(),end<=i<=n,
            end==m-1,first_nul(b,m as int),m<=ceiling(),key==b[end as int],key!=0,head==b[0],
            charged<=i-end,left<=2*m,0<=spent,left+spent<=2*m+charged,
            forall|j:int|0<=j<i-end ==> !#[trigger] segment(a,b,j,m as int)
        decreases n-i
    {
        let word=read(p,i,Tracked(ma),Ghost(a));
        if word==0 { proof{assert(i==n);} return None; }
        proof{assert(i<n);}
        if word==key {
            let j=i-end;
            if read(p,j,Tracked(ma),Ghost(a))==head {
                let matched=unsafe{counted_window(p,q,j,end,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))};
                if matched==end {
                    proof{assert(segment(a,b,j as int,m as int));}
                    return Some(j);
                }
                proof{if segment(a,b,j as int,m as int) {assert(segment(a,b,j as int,end as int));}}
                if matched>0 {
                    let Some(rest)=debit(left,j-charged,2*m,matched) else {
                        let len=unsafe{width(p,usize::MAX,Tracked(ma),Ghost(a))};
                        proof{assert(first_nul(a,len as int));assert(len==n);}
                        return resume_words(p,q,len,m,j+1,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b));
                    };
                    left=rest;
                    charged=j;
                    proof{spent=spent+matched;}
                }
            } else {
                proof{if segment(a,b,j as int,m as int) {assert(a[j+0]==b[0]);}}
                // Arm keeps its short-needle fallback for an unselective tail.
                if cfg!(target_arch="aarch64")&&m<=8 {
                    return unsafe{first_short(p,q,m,j+1,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))};
                }
            }
        } else {
            proof{if segment(a,b,i-end,m as int) {assert(a[i-end+end]==b[end as int]);}}
        }
        i+=1;
    }
}

#[cfg_attr(target_arch="aarch64", inline(never))]
#[cfg_attr(target_arch="x86_64", inline(always))]
unsafe fn first_short(p:*const i32,q:*const i32,m:usize,from:usize,
        Ghost(n):Ghost<int>,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:Option<usize>)
    requires ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),first_nul(a,n),first_nul(b,m as int),2<=m<=8,from<=n
    ensures match r{
        Some(j)=>from<=j&&j+m<=n&&segment(a,b,j as int,m as int)
            && forall|i:int|from<=i<j ==> !#[trigger] segment(a,b,i,m as int),
        None=>forall|i:int|from<=i&&i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
    }
{
    let head=read(q,0,Tracked(mb),Ghost(b));
    let mut j=from;
    loop
        invariant ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),first_nul(a,n),first_nul(b,m as int),
            head==b[0],head!=0,2<=m<=8,from<=j<=n,
            forall|i:int|from<=i<j && i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
        decreases n-j
    {
        let word=read(p,j,Tracked(ma),Ghost(a));
        if word==0 {
            proof{assert(j==n);}
            return None;
        }
        proof{assert(j<n);}
        if word==head {
            proof{assert(segment(a,b,j as int,1));}
            if unsafe{suffix_until_nul(p,q,j,m,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}{
                return Some(j);
            }
        }
        proof{
            if word!=head{
                assert(a[j as int]!=b[0]);
                assert(!segment(a,b,j as int,m as int)) by {
                    if segment(a,b,j as int,m as int) {
                        assert(0<=0<m);
                        assert(a[j as int+0]==b[0]);
                    }
                }
            }
        }
        j+=1;
    }
}
spec fn source_pos(p:*const i32, r:*mut i32, i:int)->bool {
    r as usize as int==p as usize as int+4*i &&
    r@.provenance==p@.provenance
}
spec fn substring_answer(p:*const i32,a:Seq<i32>,b:Seq<i32>,r:*mut i32)->bool {
    exists|m:int| #[trigger] first_nul(b,m) &&
        (if m==0 {source_pos(p,r,0)}
         else if m==1 {
            if r as usize==0 {
                exists|k:int| #[trigger] first_nul(a,k)
                    && forall|i:int|0<=i<k ==> #[trigger] a[i]!=b[0]
            } else {
                exists|j:int| 0<=j<a.len() && #[trigger] source_pos(p,r,j) &&
                    a[j]==b[0] && prefix(a,j)
                    && forall|i:int|0<=i<j ==> #[trigger] a[i]!=b[0]
            }
         } else {
            exists|n:int| #[trigger] first_nul(a,n) &&
                (if r as usize==0 {
                    forall|i:int|0<=i && i+m<=n ==> !#[trigger] segment(a,b,i,m)
                } else {
                    exists|j:int| 0<=j && j+m<=n && #[trigger] source_pos(p,r,j)
                        && segment(a,b,j,m)
                        && forall|i:int|0<=i<j ==> !#[trigger] segment(a,b,i,m)
                })
         })
}
#[inline(always)]
unsafe fn in_source(p:*const i32,i:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(p,a),i<a.len()
    ensures r as usize!=0,source_pos(p,r,i as int)
{
    proof {
        ma.place_of();
        inside_array(p,i,ma.image().len() as int);
    }
    ptr(p,i)
}
#[inline(always)]
fn substring_pointer(p:*const i32,found:Option<usize>,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Ghost(b):Ghost<Seq<i32>>,Ghost(n):Ghost<int>,Ghost(m):Ghost<int>)->(r:*mut i32)
    requires ma.shows(p,a),first_nul(a,n),first_nul(b,m),m>=2,
        match found {
            Some(j)=>j+m<=n&&segment(a,b,j as int,m)
                && forall|k:int|0<=k<j ==> !#[trigger] segment(a,b,k,m),
            None=>forall|k:int|0<=k&&k+m<=n ==> !#[trigger] segment(a,b,k,m),
        }
    ensures substring_answer(p,a,b,r)
{
    match found{
        Some(j)=>{
            let r=unsafe{in_source(p,j,Tracked(ma),Ghost(a))};
            proof{
                assert(exists|i:int|0<=i&&i+m<=n&&#[trigger] source_pos(p,r,i)
                    &&segment(a,b,i,m)
                    &&forall|k:int|0<=k<i ==> !#[trigger] segment(a,b,k,m));
            }
            r
        },
        None=>core::ptr::null_mut()
    }
}

#[inline(never)]
fn substring_short(p:*const i32,q:*const i32,m:usize,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),z(b,usize::MAX),first_nul(b,m as int),2<=m<8
    ensures substring_answer(p,a,b,r)
{
    let ghost n:int;
    proof{n=known_end(a,0);}
    let found=unsafe{first_short(p,q,m,0,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))};
    substring_pointer(p,found,Tracked(ma),Ghost(a),Ghost(b),Ghost(n),Ghost(m as int))
}

#[cold]
#[inline(never)]
fn substring_long(p:*const i32,q:*const i32,m:usize,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),z(b,usize::MAX),first_nul(b,m as int),m>=8
    ensures substring_answer(p,a,b,r)
{
    let ghost n:int;
    proof{n=known_end(a,0);}
    let found=if m==8&&read(p,0,Tracked(ma),Ghost(a))==0 {
        unsafe{first_short(p,q,m,0,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}
    } else {
        first_tail_budget(p,q,m,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))
    };
    substring_pointer(p,found,Tracked(ma),Ghost(a),Ghost(b),Ghost(n),Ghost(m as int))
}

#[inline(always)]
unsafe fn substring(p:*const i32,q:*const i32,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(p,a),mb.shows(q,b),z(a,usize::MAX),z(b,usize::MAX)
    ensures substring_answer(p,a,b,r)
{
    let m=unsafe{width(q,usize::MAX,Tracked(mb),Ghost(b))};
    proof{assert(first_nul(b,m as int));}
    if m==0{
        let r=p as *mut i32;
        proof{assert(source_pos(p,r,0));}
        return r;
    }
    if m==1{
        let key=read(q,0,Tracked(mb),Ghost(b));
        let result=unsafe{search::<false>(p,key,Tracked(ma),Ghost(a))};
        return match result {
            Some(i)=>{
                let r=unsafe{in_source(p,i,Tracked(ma),Ghost(a))};
                proof{assert(exists|j:int| 0<=j<a.len() && #[trigger] source_pos(p,r,j)
                    && a[j]==b[0] && prefix(a,j)
                    && forall|h:int|0<=h<j ==> #[trigger] a[h]!=b[0]);}
                r
            },
            None=>{
                proof{
                    let k=choose|i:int|0<=i<a.len()&&a[i]==0&&#[trigger] prefix(a,i)
                      && forall|j:int|0<=j<=i ==> #[trigger] a[j]!=key;
                    assert(first_nul(a,k));
                }
                core::ptr::null_mut()
            },
        };
    }
    if cfg!(target_arch="x86_64") {
        return if m>=8 {
            substring_long(p,q,m,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))
        } else {
            substring_short(p,q,m,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))
        };
    }
    let ghost n:int;
    proof{n=known_end(a,0);}
    // The legacy entry returns early for an empty haystack.
    let found=if cfg!(target_arch="aarch64") && (m<=3||read(p,0,Tracked(ma),Ghost(a))==0) {
        let immediate=if read(p,0,Tracked(ma),Ghost(a))==read(q,0,Tracked(mb),Ghost(b)) {
            proof{assert(b[0]!=0);assert(n>0);assert(segment(a,b,0,1));}
            unsafe{suffix_until_nul(p,q,0,m,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}
        } else {false};
        if immediate {Some(0)} else {first_tail(p,q,m,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}
    } else {
        first_tail_budget(p,q,m,Ghost(n),Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))
    };
    substring_pointer(p,found,Tracked(ma),Ghost(a),Ghost(b),Ghost(n),Ghost(m as int))
}

#[inline(always)]
fn key_plan(len:usize,cap:usize)->(p:Option<usize>)
    ensures p.is_some() == (cap!=0),
        p.is_some() ==> p.unwrap()<=len && p.unwrap()<cap &&
          p.unwrap() as int==if len<cap {len as int}else{cap as int-1},
{
    if cap==0 {None} else if len<cap {Some(len)} else {Some(cap-1)}
}

/// The actual output extent, including the terminator when a word is written.
spec fn key_room(a:Seq<i32>,cap:usize,room:nat)->bool {
    forall|len:int| #[trigger] first_nul(a,len) ==>
        (if len<cap {len+1} else {cap as int}) <= room
}

/// The key: as much of the string as fits, and a zero. Nothing is written if cap is zero.
spec fn keyed(a:Seq<i32>,old:Seq<Option<i32>>,new:Seq<Option<i32>>,len:usize,cap:usize)->bool {
    if cap==0 {new==old} else {
        let k=if len<cap{len as int}else{cap-1};
        filled(a,old,new,k,k+1)
    }
}
unsafe fn transform(d:*mut i32,s:*const i32,cap:usize,Tracked(md):Tracked<&mut Option<Extent<i32>>>,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(s,a), z(a,usize::MAX),
        cap>0 ==> *old(md) is Some && old(md)->0.start()==d && key_room(a,cap,old(md)->0.image().len()),
    ensures r<=ceiling(),first_nul(a,r as int),
        cap==0 ==> *final(md)==*old(md),
        cap>0 ==> *final(md) is Some && final(md)->0.start()==d &&
            keyed(a,old(md)->0.image(),final(md)->0.image(),r,cap),
{
    let len=unsafe{width(s,usize::MAX,Tracked(ma),Ghost(a))};
    assert(first_nul(a,len as int));
    if let Some(payload)=key_plan(len,cap) {
        let tracked dest = md.tracked_borrow_mut();
        copy_prefix(d,s,payload,Tracked(&mut *dest),Tracked(ma),Ghost(a));
        write(d,payload,0,Tracked(&mut *dest));
    }
    len
}

/// As wcscmp.
#[inline(always)]
unsafe fn ordered(p:*const i32,q:*const i32,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows_read(p,a),mb.shows_read(q,b),paired(a,b,usize::MAX)
    ensures lex_answer(a,b,usize::MAX,r)
{unsafe{compare(p,q,usize::MAX,1,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}}
/// The C locale is the only one, so the order is the one of the characters.
#[inline(always)]
unsafe fn collate(p:*const i32,q:*const i32,
        Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows_read(p,a),mb.shows_read(q,b),paired(a,b,usize::MAX)
    ensures lex_answer(a,b,usize::MAX,r)
{unsafe{ordered(p,q,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}}

/// # Safety
/// `s` is a wide string: aligned, and readable and unchanged up to its first zero.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn wcslen(s:*const i32,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(s,a),z(a,usize::MAX)
    ensures r<a.len(),prefix(a,r as int),a[r as int]==0
{
    if cfg!(target_arch="x86_64"){return forward::<4>(s,0,Tracked(ma),Ghost(a)).unwrap();}
    unsafe{length(s,usize::MAX,Tracked(ma),Ghost(a))}
}

/// # Safety
/// Both inputs are aligned, readable and unchanged through the first unequal
/// pair or a zero on either side, inclusive. They may overlap.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn wcscmp(s:*const i32,t:*const i32,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,
        Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows_read(s,a),mb.shows_read(t,b),paired(a,b,usize::MAX)
    ensures lex_answer(a,b,usize::MAX,r)
{
    let step=if cfg!(target_arch="x86_64"){4usize}else{1usize};
    unsafe{compare(s,t,usize::MAX,step,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}
}

/// # Safety
/// Both inputs are aligned, readable and unchanged for `n` pairs or through the
/// first unequal pair or zero on either side, inclusive, whichever comes first.
/// They may overlap. No words are required when `n` is zero.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn wcsncmp(s:*const i32,t:*const i32,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,
        Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows_read(s,a),mb.shows_read(t,b),paired(a,b,n)
    ensures lex_answer(a,b,n,r)
{
    unsafe{compare(s,t,n,1,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}
}

/// # Safety
/// `s` is a wide string: aligned, and readable and unchanged up to its first zero.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn wcschr(s:*const i32,c:i32,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:*mut i32)
    requires ma.shows(s,a),z(a,usize::MAX)
    ensures exists|found:Option<usize>| #[trigger] placed_at(s,r,found)&&searched(a,c,false,found)
{
    unsafe{find::<false>(s,c,Tracked(ma),Ghost(a))}
}
}

verus! {
/// # Safety
/// `s` is aligned and readable through the first zero or for `n` words,
/// whichever is shorter. No words are required when `n` is zero.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn wcsnlen(s: *const i32, n: usize, Tracked(ma): Tracked<&Extent<i32>>, Ghost(a): Ghost<Seq<i32>>) -> usize
    requires ma.shows(s, a), z(a, n),
{
    unsafe { length(s, n, Tracked(ma), Ghost(a)) }
}
}

verus! {
/// # Safety
/// `s` is a wide string: aligned, and readable and unchanged up to its first zero.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn wcsrchr(s: *const i32, c: i32, Tracked(ma): Tracked<&Extent<i32>>, Ghost(a): Ghost<Seq<i32>>) -> (r: *mut i32)
    requires ma.shows(s, a), z(a, usize::MAX),
    ensures exists|found:Option<usize>| #[trigger] placed_at(s,r,found)&&searched(a,c,true,found),
{
    unsafe { find::<true>(s, c, Tracked(ma), Ghost(a)) }
}
}

/// # Safety
/// `s` is a wide string. `d` is aligned and writable for as many elements, with the zero,
/// and does not overlap them. Nobody else uses it during the call.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcscpy(d: *mut i32, s: *const i32) -> *mut i32 {
    unsafe {
        copying::<false>(
            d,
            s,
            usize::MAX,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        );
    }
    d
}

/// # Safety
/// `s` is as for wcsnlen. `d` is aligned and writable for n elements, and does not
/// overlap what is read of `s`. Nobody else uses it during the call.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsncpy(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    unsafe {
        copying::<true>(
            d,
            s,
            n,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        );
    }
    d
}

/// # Safety
/// `s` is a wide string. `d` is aligned and writable for as many elements, with the zero,
/// and does not overlap them. Nobody else uses it during the call.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcpcpy(d: *mut i32, s: *const i32) -> *mut i32 {
    unsafe {
        copying_end::<false>(
            d,
            s,
            usize::MAX,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

/// # Safety
/// `s` is as for wcsnlen. `d` is aligned and writable for n elements, and does not
/// overlap what is read of `s`. Nobody else uses it during the call.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcpncpy(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    unsafe {
        copying_end::<true>(
            d,
            s,
            n,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

// Keep the hot wcsstr implementation in its own public entry; wcswcs jumps to it.
/// # Safety
/// `s` and `t` are wide strings as for wcslen. They may overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.wcsstr")]
#[inline(never)]
pub unsafe extern "C" fn wcsstr(s: *const i32, t: *const i32) -> *mut i32 {
    unsafe {
        substring(
            s,
            t,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

/// # Safety
/// `s` and `t` are wide strings as for wcslen. They may overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.wcswcs")]
pub unsafe extern "C" fn wcswcs(s: *const i32, t: *const i32) -> *mut i32 {
    unsafe { wcsstr(s, t) }
}

verus! {
/// # Safety
/// Both inputs are aligned, readable and unchanged through the first unequal
/// pair or a zero on either side, inclusive. They may overlap.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.wcscoll")]
unsafe extern "C" fn wcscoll(s: *const i32, t: *const i32,
    Tracked(ma): Tracked<&Extent<i32>>, Ghost(a): Ghost<Seq<i32>>,
    Tracked(mb): Tracked<&Extent<i32>>, Ghost(b): Ghost<Seq<i32>>) -> (r: i32)
    requires ma.shows_read(s,a), mb.shows_read(t,b), paired(a,b,usize::MAX),
    ensures lex_answer(a,b,usize::MAX,r),
{
    unsafe { collate(s,t,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b)) }
}

/// # Safety
/// As wcscoll, with a valid locale. The built-in ordering does not read the locale.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__wcscoll_l"))]
unsafe extern "C" fn wcscoll_l(s: *const i32, t: *const i32, _locale: *mut u8,
    Tracked(ma): Tracked<&Extent<i32>>, Ghost(a): Ghost<Seq<i32>>,
    Tracked(mb): Tracked<&Extent<i32>>, Ghost(b): Ghost<Seq<i32>>) -> (r: i32)
    requires ma.shows_read(s,a), mb.shows_read(t,b), paired(a,b,usize::MAX),
    ensures lex_answer(a,b,usize::MAX,r),
{
    unsafe { collate(s,t,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b)) }
}

/// Check the actual wide C entries with two starts and only one word owner.
#[cfg(verus_keep_ghost)]
#[allow(dead_code)]
unsafe fn shared_word_caller(p: *const i32, Tracked(m): Tracked<&Extent<i32>>)
    requires m.shows(p, seq![97i32, 98, 99, 0]),
{
    let ghost whole = seq![97i32, 98, 99, 0];
    let ghost suffix = whole.skip(1);
    let q = crate::extent::read_element(p, 1, Tracked(m), Ghost(whole)) as *const i32;
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        broadcast use vstd::layout::layout_of_primitives;
        assert(width_of::<i32>() == 4);
        m.lends_suffix(p, whole, 1);
        assert(m.shows_read(q, suffix));
        assert(stop(whole, suffix, usize::MAX, 0));
    }
    let _ = unsafe { wcscmp(p, q, Tracked(m), Ghost(whole), Tracked(m), Ghost(suffix)) };
    let _ = unsafe { wcsncmp(p, q, usize::MAX, Tracked(m), Ghost(whole), Tracked(m), Ghost(suffix)) };
    let _ = unsafe { wcscoll(p, q, Tracked(m), Ghost(whole), Tracked(m), Ghost(suffix)) };
    let null = core::ptr::null::<i32>();
    let _ = unsafe { wcsncmp(null, null, 0, Tracked(m), Ghost(Seq::empty()), Tracked(m), Ghost(Seq::empty())) };
}
}

const _: () = {
    assert!(core::mem::size_of::<Tracked<&Extent<i32>>>() == 0);
    assert!(core::mem::size_of::<Ghost<Seq<i32>>>() == 0);
};

verus! {
/// # Safety
/// Lend an aligned initialized source through its first zero, unchanged
/// during the call. For positive `cap`, lend an aligned, disjoint exclusive
/// writable destination for `min(cap, length + 1)` words. For zero, `d` is unused.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn wcsxfrm(d: *mut i32, s: *const i32, cap: usize,
    Tracked(md): Tracked<&mut Option<Extent<i32>>>, Tracked(ma): Tracked<&Extent<i32>>,
    Ghost(a): Ghost<Seq<i32>>) -> (r: usize)
    requires ma.shows(s,a), z(a,usize::MAX),
        cap>0 ==> *old(md) is Some && old(md)->0.start()==d && key_room(a,cap,old(md)->0.image().len()),
    ensures r<=ceiling(), first_nul(a,r as int),
        cap==0 ==> *final(md)==*old(md),
        cap>0 ==> *final(md) is Some && final(md)->0.start()==d &&
            keyed(a,old(md)->0.image(),final(md)->0.image(),r,cap),
{
    unsafe { transform(d,s,cap,Tracked(md),Tracked(ma),Ghost(a)) }
}

/// # Safety
/// As wcsxfrm, with a valid locale. The built-in key does not read the locale.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__wcsxfrm_l"))]
unsafe extern "C" fn wcsxfrm_l(d: *mut i32, s: *const i32, cap: usize, _locale: *mut u8,
    Tracked(md): Tracked<&mut Option<Extent<i32>>>, Tracked(ma): Tracked<&Extent<i32>>,
    Ghost(a): Ghost<Seq<i32>>) -> (r: usize)
    requires ma.shows(s,a), z(a,usize::MAX),
        cap>0 ==> *old(md) is Some && old(md)->0.start()==d && key_room(a,cap,old(md)->0.image().len()),
    ensures r<=ceiling(), first_nul(a,r as int),
        cap==0 ==> *final(md)==*old(md),
        cap>0 ==> *final(md) is Some && final(md)->0.start()==d &&
            keyed(a,old(md)->0.image(),final(md)->0.image(),r,cap),
{
    unsafe { transform(d,s,cap,Tracked(md),Tracked(ma),Ghost(a)) }
}
}

const _: () = assert!(core::mem::size_of::<Tracked<&mut Option<Extent<i32>>>>() == 0);

#[cfg(not(test))]
core::arch::global_asm!(
    ".weak wcscoll_l",
    ".set wcscoll_l,__wcscoll_l",
    ".weak wcsxfrm_l",
    ".set wcsxfrm_l,__wcsxfrm_l",
);

#[path = "wide_ops.rs"]
mod wide_ops;

#[path = "width.rs"]
mod column_width;
