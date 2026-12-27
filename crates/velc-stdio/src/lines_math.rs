//! Delimiter searches and the storage of growing lines.
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::std_specs::bits::axiom_u64_trailing_zeros;

verus! {
/// Bytes of the unread window `at..end` that fit in a line with `i` of `room`
/// bytes used, leaving one byte for the terminator.
pub fn line_window(at:usize,end:usize,i:usize,room:usize)->(r:usize)
 requires at<=end
 ensures r<=end-at, r>0 ==> i as int+r<room,
         r==0 <==> at==end || i as int+1>=room,
         r==end-at || i as int+r+1>=room
{
    if i>=room {return 0;}
    let budget=room-i-1;
    let avail=end-at;
    if avail<budget {avail} else {budget}
}
/// The byte `d` in every place of a word.
#[inline(always)]
fn spread(d:u8)->(r:u64)
 ensures r==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56)
{
    let two=d as u64|((d as u64)<<8);
    let four=two|(two<<16);
    let r=four|(four<<32);
    assert(r==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56)) by(bit_vector)
        requires two==(d as u64|((d as u64)<<8)), four==two|(two<<16), r==four|(four<<32);
    r
}
/// The high bits of the bytes that equal `d`, with `pattern` from `spread`.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn equal_bytes(b0:u8,b1:u8,b2:u8,b3:u8,b4:u8,b5:u8,b6:u8,b7:u8,pattern:u64,Ghost(d):Ghost<u8>)->(t:u64)
 requires pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56)
 ensures t&0x7f7f_7f7f_7f7f_7f7f==0,
         (t&0x80!=0)==(b0==d),
         (t&0x8000!=0)==(b1==d),
         (t&0x800000!=0)==(b2==d),
         (t&0x80000000!=0)==(b3==d),
         (t&0x8000000000!=0)==(b4==d),
         (t&0x800000000000!=0)==(b5==d),
         (t&0x80000000000000!=0)==(b6==d),
         (t&0x8000000000000000!=0)==(b7==d)
{
    let w=b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56);
    let x=w^pattern;
    assert((x&0x7f7f_7f7f_7f7f_7f7fu64)<=0x7f7f_7f7f_7f7f_7f7fu64) by(bit_vector);
    let sum=(x&0x7f7f_7f7f_7f7f_7f7f)+0x7f7f_7f7f_7f7f_7f7f;
    let t=!(sum|x|0x7f7f_7f7f_7f7f_7f7f);
    assert(t&0x7f7f_7f7f_7f7f_7f7f==0) by(bit_vector)
        requires t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    assert((t&0x80!=0)==(b0==d)) by(bit_vector)
        requires w==b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56),pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56),x==w^pattern,
            sum==add(x&0x7f7f_7f7f_7f7f_7f7fu64,0x7f7f_7f7f_7f7f_7f7fu64),t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    assert((t&0x8000!=0)==(b1==d)) by(bit_vector)
        requires w==b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56),pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56),x==w^pattern,
            sum==add(x&0x7f7f_7f7f_7f7f_7f7fu64,0x7f7f_7f7f_7f7f_7f7fu64),t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    assert((t&0x800000!=0)==(b2==d)) by(bit_vector)
        requires w==b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56),pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56),x==w^pattern,
            sum==add(x&0x7f7f_7f7f_7f7f_7f7fu64,0x7f7f_7f7f_7f7f_7f7fu64),t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    assert((t&0x80000000!=0)==(b3==d)) by(bit_vector)
        requires w==b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56),pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56),x==w^pattern,
            sum==add(x&0x7f7f_7f7f_7f7f_7f7fu64,0x7f7f_7f7f_7f7f_7f7fu64),t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    assert((t&0x8000000000!=0)==(b4==d)) by(bit_vector)
        requires w==b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56),pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56),x==w^pattern,
            sum==add(x&0x7f7f_7f7f_7f7f_7f7fu64,0x7f7f_7f7f_7f7f_7f7fu64),t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    assert((t&0x800000000000!=0)==(b5==d)) by(bit_vector)
        requires w==b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56),pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56),x==w^pattern,
            sum==add(x&0x7f7f_7f7f_7f7f_7f7fu64,0x7f7f_7f7f_7f7f_7f7fu64),t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    assert((t&0x80000000000000!=0)==(b6==d)) by(bit_vector)
        requires w==b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56),pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56),x==w^pattern,
            sum==add(x&0x7f7f_7f7f_7f7f_7f7fu64,0x7f7f_7f7f_7f7f_7f7fu64),t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    assert((t&0x8000000000000000!=0)==(b7==d)) by(bit_vector)
        requires w==b0 as u64|((b1 as u64)<<8)|((b2 as u64)<<16)|((b3 as u64)<<24)|((b4 as u64)<<32)|((b5 as u64)<<40)|((b6 as u64)<<48)|((b7 as u64)<<56),pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56),x==w^pattern,
            sum==add(x&0x7f7f_7f7f_7f7f_7f7fu64,0x7f7f_7f7f_7f7f_7f7fu64),t==!(sum|x|0x7f7f_7f7f_7f7f_7f7fu64);
    t
}
/// Place of the first of the eight bytes from `at` that is `d`, or 8.
#[inline(always)]
fn first_equal(bytes:&[u8],at:usize,pattern:u64,Ghost(d):Ghost<u8>)->(r:usize)
 requires at as int+8<=bytes.len(), pattern==(d as u64)|((d as u64)<<8)|((d as u64)<<16)|((d as u64)<<24)|((d as u64)<<32)|((d as u64)<<40)|((d as u64)<<48)|((d as u64)<<56)
 ensures r<=8, r<8 ==> bytes[at+r]==d, forall |j:int| at<=j<at+r ==> bytes[j]!=d
{
    let t=equal_bytes(bytes[at],bytes[at+1],bytes[at+2],bytes[at+3],bytes[at+4],bytes[at+5],bytes[at+6],bytes[at+7],pattern,Ghost(d));
    if t==0 {
        assert(0u64&0x80==0 && 0u64&0x8000==0 && 0u64&0x800000==0 && 0u64&0x80000000==0
            && 0u64&0x8000000000==0 && 0u64&0x800000000000==0 && 0u64&0x80000000000000==0
            && 0u64&0x8000000000000000==0) by(bit_vector);
        return 8;
    }
    let n=t.trailing_zeros();
    proof {
        axiom_u64_trailing_zeros(t);
        let m=n as u64;
        let k=m/8;
        assert(m==8*k+7) by(bit_vector)
            requires m<64,k==m/8,(t>>m)&1==1,t&0x7f7f_7f7f_7f7f_7f7fu64==0;
        assert((0<k ==> t&0x80==0) && (0==k ==> t&0x80!=0)) by(bit_vector)
            requires m<64,m==8*k+7,k<8,(t>>m)&1==1,t<<sub(64,m)==0;
        assert((1<k ==> t&0x8000==0) && (1==k ==> t&0x8000!=0)) by(bit_vector)
            requires m<64,m==8*k+7,k<8,(t>>m)&1==1,t<<sub(64,m)==0;
        assert((2<k ==> t&0x800000==0) && (2==k ==> t&0x800000!=0)) by(bit_vector)
            requires m<64,m==8*k+7,k<8,(t>>m)&1==1,t<<sub(64,m)==0;
        assert((3<k ==> t&0x80000000==0) && (3==k ==> t&0x80000000!=0)) by(bit_vector)
            requires m<64,m==8*k+7,k<8,(t>>m)&1==1,t<<sub(64,m)==0;
        assert((4<k ==> t&0x8000000000==0) && (4==k ==> t&0x8000000000!=0)) by(bit_vector)
            requires m<64,m==8*k+7,k<8,(t>>m)&1==1,t<<sub(64,m)==0;
        assert((5<k ==> t&0x800000000000==0) && (5==k ==> t&0x800000000000!=0)) by(bit_vector)
            requires m<64,m==8*k+7,k<8,(t>>m)&1==1,t<<sub(64,m)==0;
        assert((6<k ==> t&0x80000000000000==0) && (6==k ==> t&0x80000000000000!=0)) by(bit_vector)
            requires m<64,m==8*k+7,k<8,(t>>m)&1==1,t<<sub(64,m)==0;
        assert((7<k ==> t&0x8000000000000000==0) && (7==k ==> t&0x8000000000000000!=0)) by(bit_vector)
            requires m<64,m==8*k+7,k<8,(t>>m)&1==1,t<<sub(64,m)==0;
    }
    (n/8) as usize
}
/// Bytes through the first delimiter, or all of them if there is none.
pub fn delimiter_span(bytes:&[u8], delim:u8)->(r:(usize,bool))
 ensures r.0<=bytes.len(),
         r.1 ==> 0<r.0 && bytes[r.0-1]==delim,
         !r.1 ==> r.0==bytes.len(),
         forall |j:int| 0<=j<(if r.1{r.0-1}else{r.0 as int}) ==> bytes[j]!=delim
{
    let mut i=0;
    let pattern=spread(delim);
    let n=bytes.len();
    // Both bounds let the compiler drop the checks of the places in a word.
    if n>=8 && n<=isize::MAX as usize {
        let last=n-8;
        while i<=last
            invariant i<=n, last+8==n, n==bytes.len(), n<=isize::MAX,
                forall |j:int| 0<=j<i ==> bytes[j]!=delim,
                pattern==(delim as u64)|((delim as u64)<<8)|((delim as u64)<<16)|((delim as u64)<<24)|((delim as u64)<<32)|((delim as u64)<<40)|((delim as u64)<<48)|((delim as u64)<<56)
            decreases n-i
        {
            let k=first_equal(bytes,i,pattern,Ghost(delim));
            if k<8 {return (i+k+1,true);}
            i+=8;
        }
    }
    while i<n
        invariant n==bytes.len(), i<=n, forall |j:int| 0<=j<i ==> bytes[j]!=delim
        decreases n-i
    {
        if bytes[i]==delim {return (i+1,true);}
        i+=1;
    }
    (i,false)
}
/// Bytes through the last newline, zero if there is none.
pub fn whole_lines(bytes:&[u8])->(r:usize)
 ensures r<=bytes.len(), r>0 ==> bytes[r-1]==10u8,
         forall |j:int| r<=j<bytes.len() ==> bytes[j]!=10u8
 opens_invariants none
 no_unwind
{
    let mut i=bytes.len();
    while i>0
        invariant i<=bytes.len(), forall |j:int| i<=j<bytes.len() ==> bytes[j]!=10u8
        decreases i
    {
        if bytes[i-1]==b'\n' {return i;}
        i-=1;
    }
    0
}
/// Growth of a line with `i` bytes that takes `k` more: the least and the
/// preferred new size, both zero if nothing has to grow.
pub fn line_growth(i:usize,k:usize,room:usize,found:bool)->(r:Option<(usize,usize)>)
    ensures r.is_some() <==> (i as int+k<=isize::MAX && (i as int+k<room || i as int+k+2<=isize::MAX)),
      r.is_some() ==> {
        let (min, wanted)=r.unwrap();
        if i as int+k<room {min==0 && wanted==0} else {
          min==i as int+k+2 && min<=wanted<=isize::MAX &&
          wanted==if !found && min < usize::MAX/4 {min as int+min as int/2} else {min as int}
        }
      }
{
    let max=isize::MAX as usize;
    if i>max || k>max-i {return None}
    let used=i+k;
    if used<room {return Some((0,0))}
    if used>max-2 {return None}
    let min=used+2;
    let wanted=if !found && min<usize::MAX/4 {min+min/2} else {min};
    Some((min,wanted))
}
/// Whether one more byte and the terminator fit.
pub fn line_admits(i:usize,room:usize)->(r:bool)
    ensures r <==> i as int+1<room,
{ i<room && room-i>1 }
/// With a signed char, a delimiter above 127 is never found. Only the builds
/// with musl's delimiter have this function; tools/package_sdk.py looks for it.
#[cfg(velc_getdelim_musl126)]
fn signed_equal(c:u8,delim:i32)->(r:bool)
    ensures 0<=delim<=255 ==> r==(c==delim && c<128)
{
    let signed=c as i8 as i32;
    assert(signed==(if c<128 {c as i32} else {(c as i32-256) as i32})) by(bit_vector)
        requires signed==(c as i8 as i32);
    signed==delim
}
/// All other builds have this one.
#[cfg(not(velc_getdelim_musl126))]
fn unsigned_equal(c:u8,delim:i32)->(r:bool)
    ensures r==(c as int==delim)
{c as i32==delim}
/// getdelim's comparison of a byte that did not come from the buffer.
#[cfg(velc_getdelim_musl126)]
pub fn fresh_equal(c:u8,delim:i32)->(r:bool)
    ensures 0<=delim<=255 ==> r==(c==delim && c<128)
{signed_equal(c,delim)}
#[cfg(not(velc_getdelim_musl126))]
pub fn fresh_equal(c:u8,delim:i32)->(r:bool)
    ensures r==(c as int==delim)
{unsigned_equal(c,delim)}
}
