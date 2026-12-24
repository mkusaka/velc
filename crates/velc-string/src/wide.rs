//! Linux wchar_t word-string functions. The unit is i32 everywhere, but the C
//! type is signed on x86_64 and unsigned on AArch64, which decides the order.
#![cfg_attr(test, allow(dead_code))]
use vstd::prelude::*;
verus! {
pub open spec fn ceiling()->int {isize::MAX as int / 4}
uninterp spec fn input(p:*const i32)->Seq<i32>;
spec fn z(a:Seq<i32>,n:usize)->bool {
    a.len()<=ceiling() && (n<=a.len() || 0<a.len()&&a[a.len()-1]==0)
}
spec fn prefix(a:Seq<i32>,n:int)->bool{forall|i:int|0<=i<n ==> #[trigger] a[i]!=0}
#[verifier::external_body]
#[inline(always)]
unsafe fn view(_p:*const i32,_n:usize)->(r:Ghost<Seq<i32>>)
   ensures r@==input(_p),z(r@,_n),
     r@.len()>0 ==> _p as usize != 0 && _p as usize as int + 4*(r@.len()-1) <= usize::MAX
{Ghost(input(_p))}
#[verifier::external_body]
#[inline(always)]
unsafe fn read(p:*const i32,i:usize,Ghost(a):Ghost<Seq<i32>>)->(r:i32)
    requires a==input(p),i<a.len()
    ensures r==a[i as int]
{unsafe{p.add(i).read()}}
#[verifier::external_body]
#[inline(always)]
unsafe fn write(p:*mut i32,i:usize,v:i32,_bound:usize)
    requires i<_bound
{unsafe{p.add(i).write(v);}}
#[inline(always)]
unsafe fn ptr(p:*const i32,i:usize)->(r:*mut i32)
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
// See skip_quiet in verified_scan.rs: a skip claims nothing about its result.
#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
unsafe fn skip_words(p:*const i32,n:usize,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires a==input(p),z(a,n)
    ensures r<=a.len(),r<=n,prefix(a,r as int)
{
    let _=(p,n);
    0
}
/// Observe the words from index i to the end of their 16-byte block.
///
/// Trusted: the mask gives the earliest zero word, so the result stays within
/// the array: z() ends it with a zero unless n is inside. Other words of the
/// block are loaded but do not influence the result; they are in the same page
/// as the readable word i.
#[cfg(target_arch="aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn words_in_block(p:*const i32,i:usize,n:usize,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires a==input(p),z(a,n),i<n,i<a.len(),prefix(a,i as int),p as usize%4==0
    ensures 4*r<=16-(p as usize+4*i)%16,i+r<=n,i+r<=a.len(),prefix(a,i+r)
{
    let at=p.wrapping_add(i);
    let left=(at as usize%16)/4;
    // SAFETY: the aligned block holds the readable word i.
    let mask=unsafe{super::block::zero_words(at.wrapping_sub(left))}>>(16*left);
    let r=if mask==0{4-left}else{(mask.trailing_zeros()/16) as usize};
    if r<n-i{r}else{n-i}
}
/// As words_in_block for a whole aligned block before the bound.
#[cfg(target_arch="aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn words4(p:*const i32,i:usize,_n:usize,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires a==input(p),z(a,_n),i+4<=_n,i<a.len(),prefix(a,i as int),(p as usize+4*i)%16==0
    ensures r<=4,i+r<=a.len(),prefix(a,i+r)
{
    // SAFETY: the aligned block holds the readable word i.
    let mask=unsafe{super::block::zero_words(p.wrapping_add(i))};
    if mask==0{4}else{(mask.trailing_zeros()/16) as usize}
}
#[cfg(target_arch="aarch64")]
#[inline(always)]
unsafe fn skip_words(p:*const i32,n:usize,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires a==input(p),z(a,n)
    ensures r<=a.len(),r<=n,prefix(a,r as int)
{
    // C aligns the array; other callers get the loop over single words.
    if n==0||!(p as usize).is_multiple_of(4){return 0;}
    let whole=(16-p as usize%16)/4;
    // SAFETY: word 0 is in the array.
    let r=unsafe{words_in_block(p,0,n,Ghost(a))};
    if r<whole{return r;}
    let mut i=whole;
    while n-i>=4
        invariant a==input(p),z(a,n),i<=a.len(),i<=n,prefix(a,i as int),(p as usize+4*i)%16==0
        decreases n-i
    {
        proof{if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}}
        // SAFETY: word i is in the array and starts an aligned block.
        let r=unsafe{words4(p,i,n,Ghost(a))};
        if r<4{return i+r;}
        i+=4;
    }
    i
}
#[inline(always)]
unsafe fn width(p:*const i32,n:usize,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires a==input(p),z(a,n)
    ensures r<=a.len(),r<=n,prefix(a,r as int),r<n ==> r<a.len()&&a[r as int]==0
{
    // SAFETY: the same readable array.
    let mut i=unsafe{skip_words(p,n,Ghost(a))};
    while i<n
        invariant a==input(p),z(a,n),i<=a.len(),i<=n,prefix(a,i as int)
        decreases n-i
    {
        proof{if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}}
        if unsafe{read(p,i,Ghost(a))}==0{return i;}
        proof{assert(prefix(a,i+1));}
        i+=1;
    }
    i
}
#[inline(always)]
unsafe fn length(p:*const i32,n:usize)->(r:usize)
    ensures r<=ceiling(),r<=n
{
    let Ghost(a)=unsafe{view(p,n)};
    unsafe{width(p,n,Ghost(a))}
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
spec fn at_stop(a:Seq<i32>,b:Seq<i32>,n:usize,i:int)->i32 {
  if i==n {0i32} else if below(a[i],b[i]) {-1i32} else if below(b[i],a[i]) {1i32} else {0i32}
}
spec fn lex_answer(a:Seq<i32>,b:Seq<i32>,n:usize,r:i32)->bool {
   &&& exists|i:int| #[trigger] stop(a,b,n,i) && at_stop(a,b,n,i)==r
   &&& forall|i:int,j:int| #[trigger] stop(a,b,n,i) && #[trigger] stop(a,b,n,j) ==> i==j
}
pub closed spec fn returned_order(a:*const i32,b:*const i32,n:usize,r:i32)->bool { lex_answer(input(a),input(b),n,r) }
proof fn no_earlier_stop(a:Seq<i32>,b:Seq<i32>,n:usize,i:int,j:int)
 requires stop(a,b,n,i),stop(a,b,n,j),i<j
 ensures false
{
 assert(a[i]==b[i] && a[i]!=0);
}
#[inline(always)]
unsafe fn cmp(p:*const i32,q:*const i32,n:usize,Ghost(a):Ghost<Seq<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:i32)
    requires a==input(p),b==input(q),z(a,n),z(b,n)
    ensures exists |i:int| 0<=i<=n && i<=a.len() && i<=b.len() && #[trigger] equal_prefix(a,b,i)
        && (i==n && r==0 || i<n && i<a.len() && i<b.len() &&
              (a[i]!=b[i] || a[i]==0) && r==if below(a[i],b[i]) {-1i32}else if below(b[i],a[i]){1i32}else{0i32})
{
    let mut i=0;
    while i<n
        invariant a==input(p),b==input(q),z(a,n),z(b,n),i<=a.len(),i<=b.len(),i<=n,
              equal_prefix(a,b,i as int),prefix(a,i as int),prefix(b,i as int)
        decreases n-i
    {
        proof{
            if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}
            if i==b.len(){assert(b[b.len()-1]!=0);assert(false);}
        }
        let x=unsafe{read(p,i,Ghost(a))};
        let y=unsafe{read(q,i,Ghost(b))};
        if x!=y||x==0{return order(x,y);}
        proof{assert(equal_prefix(a,b,i+1));assert(prefix(a,i+1));assert(prefix(b,i+1));}
        i+=1;
    }
    0
}
#[inline(always)]
unsafe fn compare(p:*const i32,q:*const i32,n:usize)->(r:i32)
    ensures lex_answer(input(p),input(q),n,r)
{
    let Ghost(a)=unsafe{view(p,n)};
    let Ghost(b)=unsafe{view(q,n)};
    let r=unsafe{cmp(p,q,n,Ghost(a),Ghost(b))};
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

#[inline(always)]
unsafe fn search<const REVERSE:bool>(p:*const i32,key:i32,Ghost(a):Ghost<Seq<i32>>)->(r:Option<usize>)
    requires a==input(p),z(a,usize::MAX)
    ensures match r {
        Some(j)=>j<a.len()&&a[j as int]==key&&prefix(a,j as int)
            && (!REVERSE ==> forall|i:int|0<=i<j ==> #[trigger] a[i]!=key)
            && (REVERSE ==> exists|k:int|j<=k<a.len()&&a[k]==0&&#[trigger] prefix(a,k)
                && forall|i:int| j<i<=k ==> #[trigger] a[i]!=key),
        None=>exists|i:int| 0<=i<a.len()&&a[i]==0&&#[trigger] prefix(a,i)
               && forall|j:int|0<=j<=i ==> #[trigger] a[j]!=key
    }
{
    let mut i=0;
    let mut last=None::<usize>;
    loop
        invariant a==input(p),z(a,usize::MAX),i<=a.len(),prefix(a,i as int),
            match last {
                Some(j)=> REVERSE&&j<i&&a[j as int]==key&&prefix(a,j as int)
                    && forall|k:int| j<k<i ==> #[trigger] a[k]!=key,
                None=>forall|j:int|0<=j<i ==> #[trigger] a[j]!=key,
            }
        decreases a.len()-i
    {
        proof{if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}}
        let c=unsafe{read(p,i,Ghost(a))};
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
#[inline(always)]
unsafe fn find<const REVERSE:bool>(p:*const i32,key:i32)->*mut i32{
    let Ghost(a)=unsafe{view(p,usize::MAX)};
    match unsafe{search::<REVERSE>(p,key,Ghost(a))}{
        Some(i)=>unsafe{ptr(p,i)},None=>core::ptr::null_mut()
    }
}

#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
unsafe fn skip_move(d:*mut i32,p:*const i32,len:usize,_limit:usize,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires a==input(p),len<=a.len(),len<=_limit
    ensures r<=len
{
    let _=(d,p,len);
    0
}
/// Trusted: four words are read inside the source and written below the bound.
#[cfg(target_arch="aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn move4(d:*mut i32,p:*const i32,i:usize,_limit:usize,Ghost(a):Ghost<Seq<i32>>)
    requires a==input(p),i+4<=a.len(),i+4<=_limit
{unsafe{super::block::copy_words(d.add(i),p.add(i))}}
/// Copy whole groups of the first len words; the caller copies the rest.
#[cfg(target_arch="aarch64")]
#[inline(always)]
unsafe fn skip_move(d:*mut i32,p:*const i32,len:usize,_limit:usize,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires a==input(p),len<=a.len(),len<=_limit
    ensures r<=len
{
    let mut i=0;
    while len-i>=4
        invariant i<=len<=a.len(),a==input(p),len<=_limit
        decreases len-i
    {
        // SAFETY: four words remain in both arrays.
        unsafe{move4(d,p,i,_limit,Ghost(a));}
        i+=4;
    }
    i
}
#[inline(always)]
unsafe fn copying<const PAD:bool>(d:*mut i32,p:*const i32,n:usize)->(r:usize)
    ensures r<=n,r<=ceiling()
{
    let Ghost(a)=unsafe{view(p,n)};
    let len=unsafe{width(p,n,Ghost(a))};
    let limit=if PAD{n}else{len+1};
    // SAFETY: the array has len words before its end, and limit bounds the destination.
    let mut i=unsafe{skip_move(d,p,len,limit,Ghost(a))};
    while i<len
        invariant i<=len<=a.len(),a==input(p),len<=limit
        decreases len-i
    {
        let v=unsafe{read(p,i,Ghost(a))};
        unsafe{write(d,i,v,limit);}
        i+=1;
    }
    while i<limit
        invariant len<=i<=limit
        decreases limit-i
    {unsafe{write(d,i,0,limit);}i+=1;}
    len
}

spec fn segment(a:Seq<i32>,b:Seq<i32>,base:int,n:int)->bool {
    forall|j:int|0<=j<n ==> #[trigger] a[base+j]==b[j]
}
#[inline(always)]
unsafe fn window(p:*const i32,q:*const i32,base:usize,n:usize,Ghost(a):Ghost<Seq<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:bool)
    requires a==input(p),b==input(q),base+n<=a.len(),base+n<=usize::MAX,n<=b.len()
    ensures r==segment(a,b,base as int,n as int)
{
    let mut i=0;
    while i<n
        invariant a==input(p),b==input(q),base+n<=a.len(),base+n<=usize::MAX,n<=b.len(),i<=n,
            segment(a,b,base as int,i as int)
        decreases n-i
    {
        if unsafe{read(p,base+i,Ghost(a))}!=unsafe{read(q,i,Ghost(b))}{
            proof{assert(a[base+i]!=b[i as int]);}
            return false;
        }
        proof{assert(segment(a,b,base as int,i+1));}
        i+=1;
    }
    true
}
#[inline(always)]
unsafe fn first_substring(p:*const i32,q:*const i32,n:usize,m:usize,Ghost(a):Ghost<Seq<i32>>,Ghost(b):Ghost<Seq<i32>>)
    ->(r:Option<usize>)
    requires a==input(p),b==input(q), n<=a.len(),m<=b.len(),n<=ceiling()
    ensures match r{
        Some(j)=>j+m<=n&&segment(a,b,j as int,m as int)
            && forall|i:int|0<=i<j ==> !#[trigger] segment(a,b,i,m as int),
        None=>forall|i:int|0<=i&&i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
    }
{
    if m>n{return None;}
    let top=n-m;
    let mut j=0;
    while j<=top
        invariant a==input(p),b==input(q), n<=a.len(),m<=b.len(), m<=n,n<=ceiling(),
            top==n-m,j<=top+1,
            forall|i:int|0<=i<j ==> !#[trigger] segment(a,b,i,m as int)
        decreases top+1-j
    {
        if unsafe{window(p,q,j,m,Ghost(a),Ghost(b))}{return Some(j);}
        proof{assert(!segment(a,b,j as int,m as int));}
        j+=1;
    }
    None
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
        Ghost(n):Ghost<int>,Ghost(a):Ghost<Seq<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:bool)
    requires a==input(p),b==input(q), z(a,usize::MAX), first_nul(a,n),
        first_nul(b,m as int),j+1<=n,1<=m,segment(a,b,j as int,1)
    ensures r == (j+m<=n && segment(a,b,j as int,m as int))
{
    let mut k=1;
    while k<m
        invariant a==input(p),b==input(q),z(a,usize::MAX),first_nul(a,n),first_nul(b,m as int),
            1<=k<=m,j+k<=n,segment(a,b,j as int,k as int)
        decreases m-k
    {
        let word=unsafe{read(p,j+k,Ghost(a))};
        let wanted=unsafe{read(q,k,Ghost(b))};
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
unsafe fn first_short(p:*const i32,q:*const i32,m:usize,
        Ghost(n):Ghost<int>,Ghost(a):Ghost<Seq<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:Option<usize>)
    requires a==input(p),b==input(q),z(a,usize::MAX),first_nul(a,n),first_nul(b,m as int),2<=m<=8
    ensures match r{
        Some(j)=>j+m<=n&&segment(a,b,j as int,m as int)
            && forall|i:int|0<=i<j ==> !#[trigger] segment(a,b,i,m as int),
        None=>forall|i:int|0<=i&&i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
    }
{
    let head=unsafe{read(q,0,Ghost(b))};
    let mut j=0;
    loop
        invariant a==input(p),b==input(q),z(a,usize::MAX),first_nul(a,n),first_nul(b,m as int),
            head==b[0],head!=0,2<=m<=8,j<=n,
            forall|i:int|0<=i<j && i+m<=n ==> !#[trigger] segment(a,b,i,m as int)
        decreases n-j
    {
        let word=unsafe{read(p,j,Ghost(a))};
        if word==0 {
            proof{assert(j==n);}
            return None;
        }
        proof{assert(j<n);}
        if word==head {
            proof{assert(segment(a,b,j as int,1));}
            if unsafe{suffix_until_nul(p,q,j,m,Ghost(n),Ghost(a),Ghost(b))}{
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
pub closed spec fn substring_answer(p:*const i32,q:*const i32,r:*mut i32)->bool {
    let a=input(p);
    let b=input(q);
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
unsafe fn in_source(p:*const i32,i:usize,Ghost(a):Ghost<Seq<i32>>)->(r:*mut i32)
    requires a==input(p),i<a.len(),a.len()<=ceiling(),
        p as usize>0 && p as usize as int+4*(a.len()-1)<=usize::MAX
    ensures r as usize!=0,source_pos(p,r,i as int)
{
    proof { assert(p as usize as int + 4*i as int <= usize::MAX); }
    unsafe{ptr(p,i)}
}
#[inline(always)]
unsafe fn substring(p:*const i32,q:*const i32)->(r:*mut i32)
    ensures substring_answer(p,q,r)
{
    let Ghost(a)=unsafe{view(p,usize::MAX)};
    let Ghost(b)=unsafe{view(q,usize::MAX)};
    let m=unsafe{width(q,usize::MAX,Ghost(b))};
    proof{assert(first_nul(b,m as int));}
    if m==0{
        let r=p as *mut i32;
        proof{assert(source_pos(p,r,0));}
        return r;
    }
    if m==1{
        let key=unsafe{read(q,0,Ghost(b))};
        let result=unsafe{search::<false>(p,key,Ghost(a))};
        return match result {
            Some(i)=>{
                let r=unsafe{in_source(p,i,Ghost(a))};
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
    if m<=8 {
        let ghost n:int;
        proof{n=known_end(a,0);}
        return match unsafe{first_short(p,q,m,Ghost(n),Ghost(a),Ghost(b))}{
            Some(j)=>{
                let r=unsafe{in_source(p,j,Ghost(a))};
                proof{
                    assert(exists|i:int|0<=i&&i+m<=n&&#[trigger] source_pos(p,r,i)
                        &&segment(a,b,i,m as int)
                        &&forall|k:int|0<=k<i ==> !#[trigger] segment(a,b,k,m as int));
                }
                r
            },
            None=>core::ptr::null_mut()
        };
    }
    let n=unsafe{width(p,usize::MAX,Ghost(a))};
    proof{assert(first_nul(a,n as int));}
    match unsafe{first_substring(p,q,n,m,Ghost(a),Ghost(b))}{
        Some(j)=>{
            let r=unsafe{in_source(p,j,Ghost(a))};
            proof{
                assert(exists|i:int|0<=i&&i+m<=n&&#[trigger] source_pos(p,r,i)
                    &&segment(a,b,i,m as int)
                    &&forall|k:int|0<=k<i ==> !#[trigger] segment(a,b,k,m as int));
            }
            r
        },
        None=>core::ptr::null_mut()
    }
}

#[inline(always)]
fn key_plan(len:usize,cap:usize)->(p:Option<usize>)
    ensures p.is_some() == (cap!=0),
        p.is_some() ==> p.unwrap()<=len && p.unwrap()<cap &&
          p.unwrap() as int==if len<cap {len as int}else{cap as int-1},
{
    if cap==0 {None} else if len<cap {Some(len)} else {Some(cap-1)}
}

unsafe fn transform(d:*mut i32,s:*const i32,cap:usize)->(r:usize)
    ensures r<=ceiling(),
{
    let Ghost(a)=unsafe{view(s,usize::MAX)};
    let len=unsafe{width(s,usize::MAX,Ghost(a))};
    if let Some(payload)=key_plan(len,cap) {
        let mut i=0;
        while i<payload
            invariant i<=payload<=len<=a.len(),payload<cap,a==input(s),
            decreases payload-i,
        {
            let v=unsafe{read(s,i,Ghost(a))};
            unsafe{write(d,i,v,cap)};
            i+=1;
        }
        unsafe{write(d,payload,0,cap)};
    }
    len
}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcslen(s:*const i32)->usize
{unsafe{length(s,usize::MAX)}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsnlen(s:*const i32,n:usize)->usize
{unsafe{length(s,n)}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcscmp(s:*const i32,t:*const i32)->(r:i32)
    ensures returned_order(s,t,usize::MAX,r)
{unsafe{compare(s,t,usize::MAX)}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsncmp(s:*const i32,t:*const i32,n:usize)->(r:i32)
    ensures returned_order(s,t,n,r)
{unsafe{compare(s,t,n)}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcschr(s:*const i32,c:i32)->*mut i32
{unsafe{find::<false>(s,c)}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsrchr(s:*const i32,c:i32)->*mut i32
{unsafe{find::<true>(s,c)}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcscpy(d:*mut i32,s:*const i32)->*mut i32
{unsafe{{copying::<false>(d,s,usize::MAX);d}}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsncpy(d:*mut i32,s:*const i32,n:usize)->*mut i32
{unsafe{{copying::<true>(d,s,n);d}}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcpcpy(d:*mut i32,s:*const i32)->*mut i32
{unsafe{{let n=copying::<false>(d,s,usize::MAX);ptr(d,n)}}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcpncpy(d:*mut i32,s:*const i32,n:usize)->*mut i32
{unsafe{{let k=copying::<true>(d,s,n);ptr(d,k)}}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
// Keep the hot wcsstr implementation in its own public entry; wcswcs jumps to it.
#[inline(never)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.wcsstr")]
pub unsafe extern "C" fn wcsstr(s:*const i32,t:*const i32)->(r:*mut i32)
    ensures substring_answer(s,t,r)
{unsafe{substring(s,t)}}

/// # Safety
/// Pointers are valid per the corresponding C wide-string API, including restrict and bounds.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.wcswcs")]
pub unsafe extern "C" fn wcswcs(s:*const i32,t:*const i32)->(r:*mut i32)
    ensures substring_answer(s,t,r)
{unsafe{wcsstr(s,t)}}
}

verus! {
/// # Safety
/// Both pointers designate live NUL-terminated wide strings.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.wcscoll")]
pub unsafe extern "C" fn wcscoll(a:*const i32,b:*const i32)->(r:i32)
    ensures returned_order(a,b,usize::MAX,r)
{unsafe{wcscmp(a,b)}}

/// # Safety
/// As wcscoll, with a valid explicit built-in locale handle.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __wcscoll_l(a:*const i32,b:*const i32,_locale:*mut core::ffi::c_void)->(r:i32)
    ensures returned_order(a,b,usize::MAX,r)
{unsafe{wcscmp(a,b)}}
}

/// # Safety
/// Source is NUL terminated; nonzero cap means a disjoint destination
/// writable for cap wide characters. At cap zero no destination is read.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsxfrm(d: *mut i32, s: *const i32, cap: usize) -> usize {
    unsafe { transform(d, s, cap) }
}

/// # Safety
/// As wcsxfrm, with a valid explicit locale handle.
#[cfg_attr(not(test), unsafe(export_name = "__wcsxfrm_l"))]
pub unsafe extern "C" fn wcsxfrm_l(
    d: *mut i32,
    s: *const i32,
    cap: usize,
    _locale: *mut core::ffi::c_void,
) -> usize {
    unsafe { transform(d, s, cap) }
}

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
