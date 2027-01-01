//! Native, C-locale floating conversion via bounded integer rationals.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::manual_range_contains)]
use core::ffi::{CStr, c_char};
#[allow(unused_imports)]
use vstd::arithmetic::{power::*, power2::*};
use vstd::prelude::*;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn feraiseexcept(flags: i32) -> i32;
}
mod binary80;
mod wide_source;
const HEX: usize = 300;
const MUSL_COMPAT: bool = !cfg!(velc_fp_exact_ieee);
verus! {
// The words of a number and the decimal digits that are kept: see numbers_fit.
const LIMBS: usize = 72;
const DEC: usize = 1200;
#[inline(always)]
fn space(x:u8)->(r:bool) ensures r==(9<=x<=13||x==32)
{x>=9&&x<=13||x==32}
#[inline(always)]
pub(crate) fn digit(x:u8)->(r:u32)
    ensures r==if 48<=x<=57 {(x-48) as u32}else if 65<=x<=70 {(x-55) as u32}
      else if 97<=x<=102 {(x-87) as u32}else{16u32}
{
    if x>=48&&x<=57 {(x-48) as u32}else if x>=65&&x<=70 {(x-55) as u32}
      else if x>=97&&x<=102 {(x-87) as u32}else{16}
}
#[inline(always)]
fn limb(a:u64,base:u64,carry:u64)->(r:u128)
    ensures r==(a as int)*(base as int)+carry
{
    assert((a as int)*(base as int)<= (u64::MAX as int)*(u64::MAX as int))
       by(nonlinear_arith) requires 0<=a<=u64::MAX,0<=base<=u64::MAX;
    (a as u128)*(base as u128)+(carry as u128)
}
#[inline(always)]
fn up(mode:u32,negative:bool,inexact:bool,comparison:i32,sticky:bool,odd:bool)->(r:bool)
    requires mode<=3,-1<=comparison<=1,sticky ==> inexact
    ensures r==(inexact&&(if mode==0 {comparison>0 || comparison==0&&(sticky||odd)}
       else if mode==1{negative}else if mode==2{!negative}else{false}))
{inexact&&(match mode{0=>comparison>0||comparison==0&&(sticky||odd),1=>negative,2=>!negative,_=>false})}
#[inline(always)]
fn observed(s:&[u8],i:usize)->(r:u8)
    requires i<s@.len()
    ensures r==s@[i as int]
{match s.get(i){Some(x)=>*x,None=>0}}
pub open spec fn dec_byte(c:u8)->bool {48<=c<=57}
spec fn mag_value(a:Seq<u8>,start:int,end:int)->int
    decreases end-start
{ if end<=start{0}else{mag_value(a,start,end-1)*10+a[end-1] as int-48} }
#[inline(always)]
fn exponent_digits(s:&[u8],start:usize)->(r:(i64,usize))
    requires start<=s@.len()
    ensures start<=r.1<=s@.len(), r.1<s@.len() ==> !dec_byte(s@[r.1 as int]),
        forall|i:int|start<=i<r.1 ==> dec_byte(#[trigger] s@[i]),
        r.0 == if mag_value(s@,start as int,r.1 as int)>0x1_0000_0000int
                       {0x1_0000_0000int}else{mag_value(s@,start as int,r.1 as int)}
{
    let mut p=start;
    let mut v=0i64;
    while p<s.len()
        invariant start<=p<=s@.len(),
            forall|i:int|start<=i<p ==> dec_byte(#[trigger] s@[i]),
            mag_value(s@,start as int,p as int)>=0,
            0<=v<=0x1_0000_0000i64,
            v==if mag_value(s@,start as int,p as int)>0x1_0000_0000int
                       {0x1_0000_0000int}else{mag_value(s@,start as int,p as int)}
        decreases s@.len()-p
    {
        let c=observed(s,p);
        let d=digit(c);
        if d>=10 {assert(!dec_byte(c));return (v,p);}
        assert(dec_byte(c));
        let ghost mag=mag_value(s@,start as int,p as int);
        let ghost next=mag_value(s@,start as int,p+1);
        assert(next==mag*10+d);
        let x=10*v+d as i64;
        v=if x>0x1_0000_0000i64{0x1_0000_0000i64}else{x};
        p+=1;
    }
    (v,p)
}

pub open spec fn ascii_lower(c:u8)->u8 {if 65<=c<=90 {(c+32) as u8}else{c}}
#[inline(always)]
fn lower(c:u8)->(r:u8) ensures r==ascii_lower(c)
{if c>=65&&c<=90{c+32}else{c}}
#[inline(never)]
fn prefix(s:&[u8],at:usize,w:&[u8])->(r:usize)
    requires at<=s@.len()
    ensures r<=w@.len(), at+r<=s@.len(),
        forall|j:int|0<=j<r ==> ascii_lower(#[trigger] s@[at+j])==w@[j],
        r<w@.len() && at+r<s@.len() ==> ascii_lower(s@[at+r])!=w@[r as int]
{
    let mut p=0;
    while p<w.len() && p<s.len()-at
        invariant at<=s@.len(),p<=w@.len(),at+p<=s@.len(),
            forall|j:int|0<=j<p ==> ascii_lower(#[trigger] s@[at+j])==w@[j]
        decreases w@.len()-p
    {
        let c=lower(observed(s,at+p));
        if c!=observed(w,p){return p;}
        p+=1;
    }
    p
}
#[inline(always)]
fn strict_exp(strict:bool,marker:usize,next:usize)->(r:bool)
    ensures r==(strict && marker==next)
{strict&&marker==next}
#[inline(always)]
fn strict_infinity(strict:bool,prefix:usize)->(r:bool)
    ensures r==(strict && 3<prefix<8)
{strict&&prefix>3&&prefix<8}

// After a run of decimal digits, all syntax that could extend the
// slow parser's numeric token must go to that parser unchanged.
pub open spec fn plain_terminator(c:u8)->bool {
    !dec_byte(c)&&c!=46&&c!=69&&c!=101&&c!=88&&c!=120
}
#[inline(always)]
fn plain_end(c:u8)->(r:bool)
    ensures r==plain_terminator(c)
{!(c>=48&&c<=57)&&c!=46&&c!=69&&c!=101&&c!=88&&c!=120}

pub open spec fn leading_space(c:u8)->bool {9<=c<=13||c==32}
#[inline(always)]
fn fast_start(s:&[u8])->(r:(usize,bool))
    ensures r.0<=s@.len(),
      exists|i:int| 0<=i<=s@.len() &&
          (forall |j:int| 0<=j<i ==> leading_space(#[trigger] s@[j])) &&
          (i==s@.len() || !leading_space(#[trigger] s@[i])) &&
          r.0==i+if i<s@.len()&&(s@[i]==43||s@[i]==45){1int}else{0int} &&
          r.1==(i<s@.len()&&s@[i]==45)
{
    let mut i=0;
    while i<s.len() && space(observed(s,i))
        invariant i<=s@.len(),forall|j:int|0<=j<i ==> leading_space(#[trigger] s@[j])
        decreases s@.len()-i
    {
        assert(leading_space(s@[i as int]));
        i+=1;
    }
    let c=if i<s.len(){observed(s,i)}else{0};
    let r=(if c==43||c==45 {i+1}else{i},c==45);
    assert(exists|ii:int| 0<=ii<=s@.len() &&
        (forall |j:int| 0<=j<ii ==> leading_space(#[trigger] s@[j])) &&
        (ii==s@.len() || !leading_space(#[trigger] s@[ii])) &&
        r.0==ii+if ii<s@.len()&&(s@[ii]==43||s@[ii]==45){1int}else{0int} &&
        r.1==(ii<s@.len()&&s@[ii]==45)) by {let _=i as int;}
    r
}

#[inline(always)]
fn small_decimal(s:&[u8],start:usize)->(r:Option<(u32,usize)>)
    requires start<=s@.len()
    ensures r.is_some() ==> {
        let (value,end)=r.unwrap();
        start<end<=s@.len() && end-start<=8 &&
        forall |i:int| start<=i<end ==> dec_byte(#[trigger] s@[i])
    },
    r.is_some() ==> {
        let (value,end)=r.unwrap();
        value<=16777216 &&
        value==mag_value(s@,start as int,end as int) &&
        (end==s@.len() || plain_terminator(s@[end as int]))
    }
{
    let mut i=start;
    let mut value=0u32;
    while i<s.len() && i-start<8
        invariant start<=i<=s@.len(),i-start<=8,
            forall|j:int|start<=j<i ==> dec_byte(#[trigger] s@[j]),
            value==mag_value(s@,start as int,i as int),
            value<=16777216,
        decreases s@.len()-i
    {
        let c=observed(s,i);
        let d=digit(c);
        if d>=10 {break;}
        assert(dec_byte(c));
        let next=10*value+d;
        assert(mag_value(s@,start as int,i+1)==next);
        if next>16777216{return None;}
        value=next;
        i+=1;
    }
    if i>start && (i==s.len() || plain_end(observed(s,i))) {Some((value,i))}else{None}
}

proof fn scale_exact(v:int,n:u32,k:nat,f:nat,m:u32)
    requires n==v*pow2(k), m==pow2(f)
    ensures (n as int)*m==v*pow2(k+f)
{
    lemma_pow2_adds(k,f);
    assert((n as int)*m==v*(pow2(k)*pow2(f)) as int) by(nonlinear_arith)
        requires n==v*pow2(k),m==pow2(f);
}

#[inline(always)]
fn norm_int(v:u32)->(r:(u32,u32))
    requires 0<v<=16777216
    ensures 16777216<=r.0<33554432,r.1<=24,r.0%2==0,r.0==v*pow2(r.1 as nat)
{
    let mut n=v;
    let mut k=0u32;
    proof{reveal_with_fuel(vstd::arithmetic::power::pow,26); assert(pow2(0)==1);assert(pow2(1)==2);assert(pow2(2)==4);assert(pow2(4)==16);assert(pow2(8)==256);assert(pow2(16)==65536);assert(pow2(25)==33554432);}
    if n<512 {
        proof{assert(pow2(16)==65536);scale_exact(v as int,n,0,16,65536);}
        n*=65536;k+=16;
    }
    assert(n==v*pow2(k as nat));
    assert(n>=512);
    assert(k==0||n%2==0);
    if n<131072 {
        proof{assert(pow2(8)==256);scale_exact(v as int,n,k as nat,8,256);}
        n*=256;k+=8;
    }
    assert(n==v*pow2(k as nat));
    assert(n>=131072);
    assert(k==0||n%2==0);
    if n<2097152 {
        proof{assert(pow2(4)==16);scale_exact(v as int,n,k as nat,4,16);}
        n*=16;k+=4;
    }
    assert(n==v*pow2(k as nat));
    assert(n>=2097152);
    assert(k==0||n%2==0);
    if n<8388608 {
        proof{assert(pow2(2)==4);scale_exact(v as int,n,k as nat,2,4);}
        n*=4;k+=2;
    }
    assert(n==v*pow2(k as nat));
    assert(n>=8388608);
    assert(k==0||n%2==0);
    if n<16777216 {
        proof{assert(pow2(1)==2);scale_exact(v as int,n,k as nat,1,2);}
        n*=2;k+=1;
    }
    if k>24 {
        proof{
            if k>25{lemma_pow2_strictly_increases(25,k as nat);}
            assert(pow2(25)==33554432);
        }
        assert(v*pow2(k as nat)>=pow2(k as nat)) by(nonlinear_arith) requires v>=1;
        assert(false);
    }
    if k==0 {assert(n==v);}
    (n,k)
}

pub open spec fn bias(double:bool)->int {if double{1023}else{127}}
pub open spec fn denominator(double:bool)->int {if double{4503599627370496}else{8388608}}
pub open spec fn sign_part(negative:bool,double:bool)->int {
    if !negative{0}else if double{0x8000000000000000}else{0x80000000}
}
pub open spec fn binary_decomposition(v:u32,negative:bool,double:bool,r:u64,norm:int,shift:nat,frac:int)->bool {
       shift<=24 && 0<=frac<denominator(double) &&
       16777216<=norm<33554432 && norm==v*pow2(shift) &&
       norm*denominator(double)==(denominator(double)+frac)*16777216 &&
       r==sign_part(negative,double)+(bias(double)+24-shift)*denominator(double)+frac
}
#[inline(always)]
fn small_bits(v:u32,negative:bool,double:bool)->(r:u64)
    requires v<=16777216
    ensures v==0 ==> r==sign_part(negative,double),
      v>0 ==> exists |norm:int,shift:nat,frac:int|
          #[trigger] binary_decomposition(v,negative,double,r,norm,shift,frac)
{
    let sign=if negative{if double{0x8000000000000000u64}else{0x80000000u64}}else{0u64};
    if v==0{return sign;}
    let (n,k)=norm_int(v);
    let frac=n-16777216;
    let e=24-k;
    let frac_bits=if double{(frac as u64)*268435456}else{(frac/2) as u64};
    let encoded=if double{(1023+e as u64)*4503599627370496}else{(127+e as u64)*8388608};
    let r=sign+encoded+frac_bits;
    assert(binary_decomposition(v,negative,double,r,n as int,k as nat,frac_bits as int));
    r
}

#[inline(always)]
fn zero_negative(negative:bool,mode:u32,inexact_zero:bool,early:bool)->(r:bool)
    ensures r==if inexact_zero&&!early&&mode!=0{mode==1}else{negative}
{if inexact_zero&&!early&&mode!=0{mode==1}else{negative}}
#[inline(always)]
fn exception_policy(inexact:bool,underflow:bool,overflow:bool)->(r:i32)
    ensures r==if overflow{40i32}else if inexact&&underflow{48i32}else if inexact{32i32}else{0i32}
{if overflow{0x28}else if inexact&&underflow{0x30}else if inexact{0x20}else{0}}

#[inline(always)]
fn divide_digit(rest:u64,word:u64,d:u64)->(r:(u64,u64))
    requires rest<d<=u32::MAX,word<=u32::MAX
    ensures r.0<=u32::MAX,r.1<d,
        (r.0 as int)*d+r.1==(rest as int)*0x1_0000_0000int+word
{
    let t=(rest<<32)|word;
    assert(t==rest*0x1_0000_0000+word) by(bit_vector)
        requires rest<=u32::MAX,word<=u32::MAX,t==(rest<<32)|word;
    let q=t/d;
    let r=t%d;
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(t as int,d as int);
        vstd::arithmetic::mul::lemma_mul_is_commutative(d as int,q as int);
        assert(q<=u32::MAX) by(nonlinear_arith) requires
            t as int==(q as int)*d+r, (t as int)<(d as int)*0x1_0000_0000int,d>0,r>=0;
    }
    (q,r)
}
// A suppressed scanf conversion still executes the intermediate rounding,
// but must not raise the exception from a binary32/binary64 destination store.
#[inline(always)]
fn scan_flags(flags:i32,narrow:bool,early:bool)->(r:i32)
    ensures r==if narrow||early{flags}else{flags&32}
{if narrow||early{flags}else{flags&32}}

#[inline(always)]
fn half_carry_policy(negative:bool,mode:u32,q:u64,upper:bool,lower:bool,x87_tie:bool)->(r:u8)
    ensures r==if negative&&mode==0&&q<=1&&upper&&x87_tie {1u8}
       else if !negative&&mode!=0&&q==0&&lower&&x87_tie {2u8}else{0u8}
{
    if negative&&mode==0&&q<=1&&upper&&x87_tie {1}
    else if !negative&&mode!=0&&q==0&&lower&&x87_tie {2}else{0}
}

#[inline(always)]
fn guard_shape(negative:bool,mode:u32,q:u64,comparison:i32)->(r:(u32,bool))
    requires q<=1
    ensures 1<=r.0<=3,
       r.0==if negative&&mode==0&&comparison>=0 {3-q as int}else{1int},
       r.1==(negative&&mode==0&&q==0)
{
    let width=if negative&&mode==0&&comparison>=0{3-q as u32}else{1};
    (width,negative&&mode==0&&q==0)
}

pub(super) open spec fn cut_word(d:Seq<u64>,whole:int)->u64 {
    if 0<=whole<d.len() {d[whole]} else {0}
}

pub(super) open spec fn below_word(d:Seq<u64>,whole:int)->bool {
    exists|i:int| 0<=i<whole && i<d.len() && #[trigger] d[i]!=0
}

spec fn cut_mask(off:u32)->u64
    recommends off<64
{ ((1u64<<off)-1) as u64 }

// The position of the lowest set bit, or zero for a zero coefficient.
#[inline(never)]
fn low_bit(d:&[u64],used:usize)->(r:u32)
    requires used<=d@.len(),used<=u32::MAX as int/64
    ensures r<=64*(used as int),
        (!below_word(d@,used as int) && r==0) ||
        (exists|j:int| 0<=j<used && !below_word(d@,j) && #[trigger] d@[j]!=0 &&
            r==64*j+d@[j].trailing_zeros() as int)
{
    let mut i=0;
    while i<used && i<d.len()
        invariant i<=used<=d@.len(),used<=u32::MAX as int/64,
            forall|j:int|0<=j<i ==> #[trigger] d@[j]==0,
        decreases used-i
    {
        let word=d[i];
        if word!=0 {
            proof {vstd::std_specs::bits::axiom_u64_trailing_zeros(word);}
            assert(!below_word(d@,i as int));
            return 64*(i as u32)+word.trailing_zeros();
        }
        assert forall|j:int|0<=j<i as int+1 implies #[trigger] d@[j]==0 by {};
        i+=1;
    }
    assert(!below_word(d@,used as int));
    0
}

// The first 17 hex digits start at most 60 bits into a word: 60+68 fits in two.
#[inline(always)]
fn hex_window(d:&[u64],bits:usize)->(r:(u128,usize,usize))
    requires 0<bits<=1200
    ensures 1<=r.1<=4, r.1==1+(bits as int-1)%4,
        r.2==if bits>64+r.1 {bits as int-64-r.1}else{0int},
        r.2%4==0, r.2 as int%64<=60,
        ({
            let i=r.2 as int/64;
            let end=bits as int-64*i;
            let pair=cut_word(d@,i) as u128 | ((cut_word(d@,i+1) as u128)<<64);
            1<=end<=128 && r.0==(((pair<<(128-end)) as u128)>>(64-r.1))
        })
{
    let width=1+(bits-1)%4;
    let cut=bits.saturating_sub(64+width);
    let i=cut/64;
    assert(cut%4==0);
    assert(cut%64<=60);
    let lo=match d.get(i){Some(x)=>*x,None=>0};
    let hi=match d.get(i+1){Some(x)=>*x,None=>0};
    assert(lo==cut_word(d@,i as int) && hi==cut_word(d@,i as int+1));
    let pair=lo as u128 | ((hi as u128)<<64);
    let end=bits-64*i;
    assert(1<=end<=128);
    let head=(pair<<(128-end))>>(64-width);
    (head,width,cut)
}

#[inline(always)]
fn cut_words(d:&[u64],k:usize)->(r:(bool,bool))
    ensures
        r.0==((cut_word(d@,k as int/64)>>(k as int%64) as u32)&1!=0),
        r.1==(cut_word(d@,k as int/64)&cut_mask((k as int%64) as u32)!=0
            || below_word(d@,k as int/64))
{
    let whole=k/64;
    let off=(k%64) as u32;
    let lower=match d.get(whole){Some(x)=>*x,None=>0};
    assert(lower==cut_word(d@,whole as int));
    let odd=(lower>>off)&1!=0;
    let one=1u64<<off;
    assert(one>0) by(bit_vector) requires one==1u64<<off, off<64;
    let mask=one-1;
    assert(mask==cut_mask(off));
    if lower&mask!=0 {return (odd,true);}
    let mut i=0;
    while i<whole && i<d.len()
        invariant i<=whole,i<=d@.len(),
            whole==k as int/64, off==k as int%64,
            lower==cut_word(d@,whole as int),
            mask==cut_mask(off),lower&mask==0,
            odd==((lower>>off)&1!=0),
            forall|j:int|0<=j<i ==> #[trigger] d@[j]==0,
        decreases whole-i
    {
        if d[i]!=0 {
            assert(below_word(d@,whole as int)) by {let j=i as int;};
            return (odd,true);
        }
        assert forall|j:int| 0<=j<i as int+1 implies #[trigger] d@[j]==0 by {};
        i+=1;
    }
    assert(!below_word(d@,whole as int));
    (odd,false)
}


spec fn word_place(i:nat)->int {pow2(64*i) as int}

spec fn words_value(w:Seq<u64>)->int
    decreases w.len()
{
    if w.len()==0 {0}
    else {words_value(w.take(w.len() as int-1))+word_place((w.len()-1) as nat)*w.last() as int}
}

proof fn place_step(i:nat)
    ensures word_place(i+1)==word_place(i)*0x10000000000000000int
{
    lemma_pow2_adds(64*i,64);
    assert(pow2(64)==0x10000000000000000nat) by(compute);
}

fn append_split(v:u128)->(r:(u64,u64))
    ensures v as int==(r.1 as int)*0x10000000000000000int+r.0
{
    let low=(v%0x10000000000000000u128) as u64;
    let high=(v/0x10000000000000000u128) as u64;
    proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod(v as int,0x10000000000000000int);}
    (low,high)
}

#[inline(always)]
fn hex_word(word:u64,digit:u32)->(r:u64)
    requires word<0x1000_0000_0000_0000u64,digit<16
    ensures r as int==16*word+digit
{
    word*16+digit as u64
}

#[inline(always)]
fn append_words<const N:usize>(words:&mut [u64;N],used:usize,base:u64,digit:u64)->(r:(usize,u64))
    requires used<=N
    ensures
        used<=r.0<=N,r.0<=used as int+1,
        r.0==used || r.1==0,
        r.0>used ==> final(words)@[r.0 as int-1]!=0,
        used<N ==> r.1==0,
        words_value(old(words)@.take(used as int))*base as int+digit as int==
            words_value(final(words)@.take(r.0 as int))+word_place(r.0 as nat)*r.1 as int,
        forall|j:int|r.0<=j<N ==> #[trigger] final(words)@[j]==old(words)@[j],
{
    let ghost original=words@;
    let mut carry=digit;
    let mut i=0usize;
    assert(words_value(original.take(0))==0);
    assert(word_place(0)==1) by(compute);
    while i<used && i<N
        invariant i<=used<=N,original.len()==N,
            words_value(original.take(i as int))*base as int+digit as int==
              words_value(words@.take(i as int))+word_place(i as nat)*carry as int,
            forall|j:int|i<=j<N ==> #[trigger] words@[j]==original[j],
        decreases used-i
    {
        let ghost prior=words@;
        let ghost prev=carry;
        let input=words[i];
        assert(input==original[i as int]);
        let v=limb(input,base,carry);
        let (low,high)=append_split(v);
        words[i]=low;
        carry=high;
        proof {
            assert(words@.take(i as int)=~=prior.take(i as int));
            assert(words@.take(i as int+1).take(i as int)=~=words@.take(i as int));
            assert(original.take(i as int+1).take(i as int)=~=original.take(i as int));
            assert(words_value(words@.take(i as int+1))==words_value(prior.take(i as int))+word_place(i as nat)*low as int);
            assert(words_value(original.take(i as int+1))==words_value(original.take(i as int))+word_place(i as nat)*input as int);
            place_step(i as nat);
            assert(words_value(original.take(i as int+1))*base as int+digit as int==
              words_value(words@.take(i as int+1))+word_place((i+1) as nat)*carry as int)
              by(nonlinear_arith)
              requires
                words_value(original.take(i as int+1))==words_value(original.take(i as int))+word_place(i as nat)*input as int,
                words_value(original.take(i as int))*base as int+digit as int==
                    words_value(prior.take(i as int))+word_place(i as nat)*prev as int,
                words_value(words@.take(i as int+1))==words_value(prior.take(i as int))+word_place(i as nat)*low as int,
                v as int==input as int*base as int+prev as int,
                v as int==0x10000000000000000int*carry as int+low as int,
                word_place((i+1) as nat)==word_place(i as nat)*0x10000000000000000int;
        }
        i+=1;
    }
    if carry!=0 && used<N {
        let ghost prior=words@;
        words[used]=carry;
        proof {
            assert(words@.take(used as int)=~=prior.take(used as int));
            assert(words@.take(used as int+1).take(used as int)=~=words@.take(used as int));
            assert(words_value(words@.take(used as int+1))==words_value(prior.take(used as int))+word_place(used as nat)*carry as int);
        }
        (used+1,0)
    }else{(used,carry)}
}


proof fn prepend_word(w:Seq<u64>,lo:u64)
    ensures words_value(seq![lo]+w)==lo as int+0x10000000000000000int*words_value(w)
    decreases w.len()
{
    let x=seq![lo]+w;
    assert(x.len()==w.len()+1);
    if w.len()==0 {
        assert(x.take(0)=~=Seq::<u64>::empty());
        assert(x.last()==lo);
        assert(word_place(0)==1) by(compute);
        assert(words_value(x)==lo) by {reveal_with_fuel(words_value,2);}
    } else {
        let at=w.len() as int-1;
        let high=w.take(at);
        assert(x.take(w.len() as int)=~=seq![lo]+high);
        assert(x.last()==w.last());
        assert(words_value(x)==words_value(x.take(w.len() as int))+word_place(w.len())*w.last() as int);
        assert(words_value(w)==words_value(high)+word_place(at as nat)*w.last() as int);
        prepend_word(high,lo);
        place_step(at as nat);
        assert(words_value(x)==lo as int+0x10000000000000000int*words_value(w)) by(nonlinear_arith)
          requires
            words_value(x)==words_value(x.take(w.len() as int))+word_place(w.len())*w.last() as int,
            words_value(w)==words_value(high)+word_place(at as nat)*w.last() as int,
            words_value(x.take(w.len() as int))==lo as int+0x10000000000000000int*words_value(high),
            word_place(w.len())==word_place(at as nat)*0x10000000000000000int;
    }
}

#[inline(always)]
fn divide_pair(rem:u64,a:u64,d:u64)->(r:(u64,u64))
    requires rem<d<=u32::MAX
    ensures r.1<d,
      0x10000000000000000int*rem as int+a as int==(d as int)*r.0+r.1
{
    let top=a>>32;
    let low=a&0xffffffff;
    assert(top<=0xffffffff && low<=0xffffffff && a==top*0x100000000u64+low)
      by(bit_vector) requires top==a>>32,low==a&0xffffffff;
    let (hi,mid)=divide_digit(rem,top,d);
    let (lo,r)=divide_digit(mid,low,d);
    let word=(hi<<32)|lo;
    assert(word==hi*0x100000000u64+lo) by(bit_vector)
      requires hi<=u32::MAX,lo<=u32::MAX,word==(hi<<32)|lo;
    assert(0x10000000000000000int*rem+a==(d as int)*word+r) by(nonlinear_arith)
      requires (hi as int)*d+mid==(rem as int)*0x100000000int+top,
        (lo as int)*d+r==(mid as int)*0x100000000int+low,
        a as int==(top as int)*0x100000000int+low,
        word as int==(hi as int)*0x100000000int+lo;
    (word,r)
}

#[inline(always)]
fn divide_words_five<const N:usize>(d:&mut [u64;N],n:usize)->(rem:u64)
    requires n<=N
    ensures rem<5,
      words_value(old(d)@.take(n as int)) == 5*words_value(final(d)@.take(n as int))+rem as int,
      forall|j:int|n<=j<N ==> #[trigger] final(d)@[j]==old(d)@[j]
{
    let ghost input=d@;
    let mut i=n;
    let mut rem=0;
    assert(input.subrange(n as int,n as int)=~=Seq::<u64>::empty());
    assert(d@.subrange(n as int,n as int)=~=Seq::<u64>::empty());
    while i>0 && i<=N
      invariant i<=n<=N,input.len()==N,rem<5,
        words_value(input.subrange(i as int,n as int)) ==
          5*words_value(d@.subrange(i as int,n as int))+rem as int,
        forall|k:int|0<=k<i || n<=k<N ==> #[trigger] d@[k]==input[k],
      decreases i
    {
        let j=i-1;
        let a=d[j];
        let ghost prev=d@;
        let ghost old_rem=rem;
        let (q,r)=divide_pair(rem,a,5);
        d[j]=q;
        rem=r;
        proof {
            assert(a==input[j as int]);
            let higher=prev.subrange(i as int,n as int);
            let old_higher=input.subrange(i as int,n as int);
            assert(d@.subrange(i as int,n as int)=~=higher);
            assert(d@.subrange(j as int,n as int)=~=seq![q]+higher);
            assert(input.subrange(j as int,n as int)=~=seq![a]+old_higher);
            prepend_word(higher,q);
            prepend_word(old_higher,a);
            assert(words_value(input.subrange(j as int,n as int))==
              5*words_value(d@.subrange(j as int,n as int))+rem as int);
        }
        i=j;
    }
    assert(input.take(n as int)=~=input.subrange(0,n as int));
    assert(d@.take(n as int)=~=d@.subrange(0,n as int));
    rem
}

#[inline(always)]
fn tight_words<const N:usize>(d:&[u64;N],old_n:usize)->(new_n:usize)
    requires old_n<=N
    ensures new_n<=old_n,
      new_n>0 ==> d@[new_n as int-1]!=0,
      forall|j:int| new_n<=j<old_n ==> #[trigger] d@[j]==0,
      words_value(d@.take(old_n as int))==words_value(d@.take(new_n as int))
{
    let mut n=old_n;
    while n>0 && n<=N && d[n-1]==0
      invariant n<=old_n<=N,words_value(d@.take(old_n as int))==words_value(d@.take(n as int)),
        forall|j:int| n<=j<old_n ==> #[trigger] d@[j]==0,
      decreases n
    {
        proof {
            assert(d@.take(n as int).take(n as int-1)=~=d@.take(n as int-1));
            let x=d@.take(n as int);
            assert(x.len()==n && x.last()==d@[n as int-1]);
            assert(x.last()==0);
            assert(x.take(n as int-1)==d@.take(n as int-1));
            let p=word_place((n-1) as nat);
            let m=x.last() as int;
            assert(m==0);
            assert(p*m==0) by(nonlinear_arith) requires m==0;
            assert(words_value(x)==words_value(x.take(n as int-1))+word_place((n-1) as nat)*x.last() as int);
            assert(words_value(d@.take(n as int))==words_value(d@.take(n as int-1)));
        }
        n-=1;
    }
    n
}

#[inline(always)]
fn divide_and_trim_five<const N:usize>(d:&mut [u64;N],n:usize)->(r:(usize,u64))
    requires n<=N
    ensures r.0<=n,r.1<5,
       r.0>0 ==> final(d)@[r.0 as int-1]!=0,
       words_value(old(d)@.take(n as int))/5 == words_value(final(d)@.take(r.0 as int)),
       words_value(old(d)@.take(n as int))%5 == r.1,
       forall|j:int|n<=j<N ==> #[trigger] final(d)@[j]==old(d)@[j]
{
    let ghost initial=d@;
    let rem=divide_words_five(d,n);
    let count=tight_words(d,n);
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            words_value(initial.take(n as int)),5,words_value(d@.take(count as int)),rem as int);
    }
    (count,rem)
}

fn subtract_word(a:u64,b:u64,borrow:bool)->(r:(u64,bool))
    ensures a as int-b as int-(borrow as int)==
       r.0 as int-0x10000000000000000int*(r.1 as int)
{
    let (v,c)=(a.wrapping_sub(b),a<b);
    let (w,d)=(v.wrapping_sub(borrow as u64),v<(borrow as u64));
    assert(a as u128 + (if c {0x10000000000000000u128}else{0}) == b as u128+v as u128)
        by(bit_vector) requires v==a.wrapping_sub(b),c==(a<b);
    assert(v as u128 + (if d {0x10000000000000000u128}else{0}) == borrow as u128+w as u128)
        by(bit_vector) requires w==v.wrapping_sub(borrow as u64),d==(v<(borrow as u64));
    assert(c ==> v!=0) by(bit_vector) requires v==a.wrapping_sub(b),c==(a<b);
    assert(!(c && d));
    (w,c||d)
}

#[inline(never)]
fn subtract_and_trim<const N:usize>(words:&mut [u64;N], rhs:&[u64;N],used:usize)->(r:(usize,bool))
    requires used<=N
    ensures r.0<=used,
      r.0>0 ==> final(words)@[r.0 as int-1]!=0,
      forall|j:int|r.0<=j<used ==> #[trigger] final(words)@[j]==0,
      words_value(old(words)@.take(used as int))-words_value(rhs@.take(used as int))==
        words_value(final(words)@.take(r.0 as int))-word_place(used as nat)*(r.1 as int),
      forall|j:int|used<=j<N ==> #[trigger] final(words)@[j]==old(words)@[j]
{
    let ghost original=words@;
    let mut i=0usize;
    let mut borrow=false;
    assert(words_value(original.take(0))==0);
    assert(words_value(rhs@.take(0))==0);
    while i<used && i<N
      invariant i<=used<=N, original.len()==N,
        words_value(original.take(i as int))-words_value(rhs@.take(i as int))==
          words_value(words@.take(i as int))-word_place(i as nat)*(borrow as int),
        forall|j:int|i<=j<N ==> #[trigger] words@[j]==original[j],
      decreases used-i
    {
        let ghost prior=words@;
        let ghost previous=borrow;
        let a=words[i];
        let b=rhs[i];
        assert(a==original[i as int]);
        let (w,next)=subtract_word(a,b,borrow);
        words[i]=w;
        borrow=next;
        proof {
            assert(words@.take(i as int)=~=prior.take(i as int));
            assert(words@.take(i as int+1).take(i as int)=~=words@.take(i as int));
            assert(original.take(i as int+1).take(i as int)=~=original.take(i as int));
            assert(rhs@.take(i as int+1).take(i as int)=~=rhs@.take(i as int));
            assert(words_value(words@.take(i as int+1))==words_value(prior.take(i as int))+word_place(i as nat)*w as int);
            assert(words_value(original.take(i as int+1))==words_value(original.take(i as int))+word_place(i as nat)*a as int);
            assert(words_value(rhs@.take(i as int+1))==words_value(rhs@.take(i as int))+word_place(i as nat)*b as int);
            place_step(i as nat);
            assert(words_value(original.take(i as int+1))-words_value(rhs@.take(i as int+1))==
               words_value(words@.take(i as int+1))-word_place((i+1) as nat)*(borrow as int)) by(nonlinear_arith)
                 requires
                    words_value(original.take(i as int+1))==words_value(original.take(i as int))+word_place(i as nat)*a as int,
                    words_value(rhs@.take(i as int+1))==words_value(rhs@.take(i as int))+word_place(i as nat)*b as int,
                    words_value(words@.take(i as int+1))==words_value(prior.take(i as int))+word_place(i as nat)*w as int,
                    words_value(original.take(i as int))-words_value(rhs@.take(i as int))==
                      words_value(prior.take(i as int))-word_place(i as nat)*(previous as int),
                    a as int-b as int-(previous as int)== w as int-0x10000000000000000int*(borrow as int),
                    word_place((i+1) as nat)==word_place(i as nat)*0x10000000000000000int;
        }
        i+=1;
    }
    (tight_words(words,used),borrow)
}

proof fn value_range(w:Seq<u64>)
    ensures 0<=words_value(w)<word_place(w.len()),
      w.len()>0 && w.last()>0 ==> words_value(w)>=word_place((w.len()-1) as nat),
    decreases w.len()
{
    if w.len()==0 {
        assert(word_place(0)==1) by(compute);
    } else {
        let p=(w.len()-1) as nat;
        let low=w.take(p as int);
        value_range(low);
        place_step(p);
        let a=words_value(low);
        let b=word_place(p);
        let h=w.last() as int;
        assert(words_value(w)==a+b*h);
        assert(0<=a+b*h<b*0x10000000000000000int) by(nonlinear_arith)
            requires 0<=a<b,0<=h<0x10000000000000000int;
        if h>0 {
            assert(a+b*h>=b) by(nonlinear_arith) requires 0<=a<b,h>=1;
        }
    }
}

proof fn place_mono(a:nat,b:nat)
   requires a<=b
   ensures word_place(a)<=word_place(b)
{
    if a<b {
        lemma_pow2_strictly_increases(64*a,64*b);
    }
}

proof fn differing_top(a:Seq<u64>,b:Seq<u64>)
   requires 0<a.len()==b.len(),a.last()>b.last()
   ensures words_value(a)>words_value(b)
{
    let i=(a.len()-1) as nat;
    let p=word_place(i);
    let x=words_value(a.take(i as int));
    let y=words_value(b.take(i as int));
    let u=a.last() as int;
    let v=b.last() as int;
    value_range(a.take(i as int));
    value_range(b.take(i as int));
    assert(words_value(a)==x+p*u && words_value(b)==y+p*v);
    assert(x+p*u>y+p*v) by(nonlinear_arith) requires 0<=x<p,0<=y<p,u>=v+1;
}

#[inline(never)]
fn compare_words<const N:usize>(a:&[u64;N],initial_a:usize,b:&[u64;N],initial_b:usize)->(r:i32)
    requires initial_a<=N,initial_b<=N
    ensures
      r==(if words_value(a@.take(initial_a as int))>words_value(b@.take(initial_b as int)) {1}
        else if words_value(a@.take(initial_a as int))<words_value(b@.take(initial_b as int)) {-1}
        else {0})
{
    // Common equal-width comparisons need no normalization: leading
    // zero words cancel by the same invariant as any other equal word.
    let (alen,blen)=if initial_a==initial_b {
        (initial_a,initial_b)
    }else{
        (tight_words(a,initial_a),tight_words(b,initial_b))
    };
    let ghost aa=a@.take(alen as int);
    let ghost bb=b@.take(blen as int);
    if alen!=blen {
        proof {
            value_range(aa);
            value_range(bb);
            if alen>blen {place_mono(blen as nat,(alen-1) as nat);}
            else {place_mono(alen as nat,(blen-1) as nat);}
        }
        return if alen>blen {1}else{-1};
    }
    let mut n=alen;
    while n>0 && n<=N
      invariant n<=alen==blen<=N,aa==a@.take(alen as int),bb==b@.take(blen as int),
        words_value(aa)==words_value(a@.take(initial_a as int)),
        words_value(bb)==words_value(b@.take(initial_b as int)),
        words_value(aa)-words_value(bb)==
          words_value(a@.take(n as int))-words_value(b@.take(n as int)),
      decreases n
    {
        let j=n-1;
        let x=a[j];
        let y=b[j];
        let ghost ap=a@.take(n as int);
        let ghost bp=b@.take(n as int);
        assert(ap.last()==x && bp.last()==y);
        if x!=y {
            proof {
                if x>y {
                    differing_top(ap,bp);
                    assert(words_value(aa)>words_value(bb));
                }else{
                    differing_top(bp,ap);
                    assert(words_value(aa)<words_value(bb));
                }
            }
            return if x>y {1}else{-1};
        }
        proof {
            assert(ap.take(j as int)=~=a@.take(j as int));
            assert(bp.take(j as int)=~=b@.take(j as int));
            assert(words_value(ap)==words_value(ap.take(j as int))+word_place(j as nat)*x as int);
            assert(words_value(bp)==words_value(bp.take(j as int))+word_place(j as nat)*y as int);
        }
        n=j;
    }
    assert(a@.take(0)=~=b@.take(0));
    0
}

spec fn shift_src(words:Seq<u64>,used:usize,j:int)->u64 {
    if 0<=j<used {words[j]} else {0}
}

spec fn shift_lo(x:u64,l:u32)->u64 {
    ((x as u128)<<l) as u64
}

spec fn shift_hi(x:u64,l:u32)->u64 {
    (((x as u128)<<l)>>64) as u64
}

spec fn shift_at(words:Seq<u64>,used:usize,k:int,l:u32,j:int)->u64 {
    if j<k {0} else {
        shift_lo(shift_src(words,used,j-k),l)|shift_hi(shift_src(words,used,j-k-1),l)
    }
}

proof fn shift_zero(l:u32)
    requires l<64
    ensures shift_lo(0,l)==0,shift_hi(0,l)==0
{
    assert(shift_lo(0,l)==0) by(bit_vector) requires l<64;
    assert(shift_hi(0,l)==0) by(bit_vector) requires l<64;
}

spec fn shift_fits(words:Seq<u64>,used:usize,s:u32,capacity:nat)->bool {
    let extent=s as int/64+used as int;
    used==0 || extent<capacity ||
      (extent==capacity && shift_hi(words[used as int-1],s%64)==0)
}

proof fn shift_join(k:nat,i:nat)
    ensures word_place(k+i)==word_place(k)*word_place(i)
{
    lemma_pow2_adds(64*k,64*i);
}

proof fn shift_merge(x:u64,y:u64,l:u32)
    requires l<64
    ensures (shift_lo(x,l)|shift_hi(y,l)) as int==
         shift_lo(x,l) as int+shift_hi(y,l) as int
{
    let lo=shift_lo(x,l);
    let hi=shift_hi(y,l);
    assert((lo|hi) as u128==lo as u128+hi as u128)
      by(bit_vector) requires l<64,
        lo==((x as u128)<<l) as u64,
        hi==(((y as u128)<<l)>>64) as u64;
}

proof fn shift_word_value(x:u64,l:u32)
    requires l<64
    ensures (x as int)*(pow2(l as nat) as int)==
       shift_lo(x,l) as int+0x10000000000000000int*(shift_hi(x,l) as int)
{
    let z=x as u128;
    let j=l as u128;
    assert(z<=u128::MAX>>j) by(bit_vector)
        requires z<=u64::MAX as u128,j<64;
    vstd::bits::lemma_u128_mul_pow2_le_max_iff_max_shr(z,j,u128::MAX);
    vstd::bits::lemma_u128_shl_is_mul(z,j);
    let whole=z<<j;
    let lo=shift_lo(x,l);
    let hi=shift_hi(x,l);
    assert(whole==(lo as u128)+0x10000000000000000u128*(hi as u128))
        by(bit_vector) requires
            whole==z<<j,lo==((z as u128)<<j) as u64,hi==(((z as u128)<<j)>>64) as u64;
}

proof fn shift_bound_implies_fit(w:Seq<u64>,used:usize,s:u32,cap:nat)
    requires used<=w.len(),used<=cap,
       used>0 ==> w[used as int-1]!=0,
       words_value(w.take(used as int))*(pow2(s as nat) as int)<word_place(cap)
    ensures shift_fits(w,used,s,cap)
{
    if used>0 {
        let k=(s as int/64) as nat;
        let l=s%64;
        let j=(used-1) as nat;
        let src=w.take(used as int);
        let z=src.last();
        let accum=words_value(src);
        let prefix=words_value(src.take(j as int));
        let p=word_place(j);
        let front=word_place(k);
        let factor=pow2(s as nat) as int;
        let scalar=pow2(l as nat) as int;
        value_range(src.take(j as int));
        assert(0<=prefix<p);
        assert(accum==prefix+p*z as int);
        assert(z==w[used as int-1] && z>0);
        lemma_pow2_adds(64*k,l as nat);
        assert(factor==front*scalar);
        shift_join(k,j);
        if l>0 {lemma_pow2_strictly_increases(0,l as nat);}
        assert(pow2(0)==1) by(compute);
        assert(scalar>=1);
        assert(word_place(0)==1) by(compute);
        place_mono(0,k);
        assert(front>=1);
        let head=word_place(k+j);
        assert(head==p*front) by(nonlinear_arith) requires head==front*p;
        assert(accum*factor>=head*z as int*scalar) by(nonlinear_arith)
           requires accum==prefix+p*z as int, prefix>=0,
             factor==front*scalar, front>=1, scalar>=1, head==p*front;
        if k+used>cap {
            place_mono(cap,k+j);
            assert(accum*factor>=head) by(nonlinear_arith)
              requires accum*factor>=head*z as int*scalar, head>=word_place(cap),
                0<p,head==p*front,front>=1,z>0,scalar>=1;
            assert(false);
        }else if k+used==cap && shift_hi(z,l)!=0 {
            shift_word_value(z,l);
            let hi=shift_hi(z,l);
            assert(z as int*scalar>=0x10000000000000000int);
            place_step(k+j);
            assert(word_place(cap)==head*0x10000000000000000int);
            assert(accum*factor>=word_place(cap)) by(nonlinear_arith)
                requires accum*factor>=head*z as int*scalar, z as int*scalar>=0x10000000000000000int,
                  head==p*front, 0<p, front>=1,word_place(cap)==head*0x10000000000000000int;
            assert(false);
        }
    }
}

#[inline(always)]
fn shift_pair(x:u64,l:u32)->(r:(u64,u64))
    requires l<64
    ensures r.0==shift_lo(x,l),r.1==shift_hi(x,l),
       (x as int)*(pow2(l as nat) as int)==
          (r.0 as int)+0x10000000000000000int*(r.1 as int)
{
    let lo=x<<l;
    let rshift=64-l;
    let hi=if l==0 {0}else{x>>rshift};
    assert(lo==((x as u128)<<l) as u64)
        by(bit_vector) requires l<64,lo==x<<l;
    assert(hi==(((x as u128)<<l)>>64) as u64)
        by(bit_vector) requires l<64,rshift==64u32.wrapping_sub(l),hi==(if l==0 {0}else{x>>rshift});
    proof {shift_word_value(x,l);}
    (lo,hi)
}

#[inline(never)]
fn shift_words<const N:usize>(src:&[u64;N],used:usize,dst:&mut [u64;N],s:u32)->(n:usize)
    requires used<=N,
      forall|j:int|0<=j<N ==> #[trigger] old(dst)@[j]==0
    ensures n<=N,
      n>0 ==> final(dst)@[n as int-1]!=0,
      forall|j:int|n<=j<N ==> #[trigger] final(dst)@[j]==0,
      forall|j:int|0<=j<N ==> #[trigger] final(dst)@[j]==shift_at(src@,used,s as int/64,(s%64) as u32,j),
      shift_fits(src@,used,s,N as nat) ==> words_value(final(dst)@.take(n as int))==
          words_value(src@.take(used as int))*(pow2(s as nat) as int)
{
    let k=(s/64) as usize;
    let l=s%64;
    if k>=N {
        proof {
            if shift_fits(src@,used,s,N as nat) {
                if used>0 {assert(k as int+used as int>N);}
                assert(used==0);
                assert(src@.take(0)=~=dst@.take(0));
                assert(words_value(src@.take(0))==0);
            }
        }
        return 0;
    }
    let span=if used < N-k {used}else{N-k};
    let mut i=0usize;
    let mut carry=0u64;
    let ghost scale=pow2(s as nat) as int;
    let ghost scalar=pow2(l as nat) as int;
    proof {
        shift_zero(l);
        lemma_pow2_adds(64*(k as nat),l as nat);
        assert(scale==word_place(k as nat)*scalar);
        let p=dst@.take(k as int);
        assert forall|j:int|0<=j<p.len() implies #[trigger] p[j]==0 by {};
        zero_suffix_value(p,0);
        assert(words_value(p)==0);
        assert(words_value(src@.take(0))==0);
    }
    while i<span
      invariant i<=span<=N-k,k<N,used<=N,span<=used,
         span==used || span==N-k, k==s as int/64,l==s%64,l<64,
         carry==shift_hi(shift_src(src@,used,i as int-1),l),
         scalar==pow2(l as nat) as int, scale==word_place(k as nat)*scalar,
         words_value(src@.take(i as int))*scale==
           words_value(dst@.take(k as int+i as int))+word_place((k as nat)+(i as nat))*carry as int,
         forall|j:int|k<=j<k+i ==> #[trigger] dst@[j]==shift_at(src@,used,k as int,l,j),
         forall|j:int|0<=j<k || k+i<=j<N ==> #[trigger] dst@[j]==0,
      decreases span-i
    {
        let ghost prior=dst@;
        let ghost old_carry=carry;
        let w=src[i];
        let (lo,hi)=shift_pair(w,l);
        assert(lo==shift_lo(shift_src(src@,used,i as int),l));
        assert(lo|carry==shift_at(src@,used,k as int,l,(i+k) as int));
        let emitted=lo|carry;
        dst[k+i]=emitted;
        carry=hi;
        proof {
            shift_merge(w,shift_src(src@,used,i as int-1),l);
            assert(emitted as int==lo as int+old_carry as int);
            let idx=k as int+i as int;
            let old_out=words_value(prior.take(idx));
            let new_out=words_value(dst@.take(idx+1));
            let old_in=words_value(src@.take(i as int));
            let new_in=words_value(src@.take(i as int+1));
            assert(dst@.take(idx)=~=prior.take(idx));
            assert(dst@.take(idx+1).take(idx)=~=dst@.take(idx));
            assert(src@.take(i as int+1).take(i as int)=~=src@.take(i as int));
            assert(new_out==old_out+word_place(idx as nat)*emitted as int);
            assert(new_in==old_in+word_place(i as nat)*w as int);
            shift_join(k as nat,i as nat);
            place_step(idx as nat);
            assert(new_in*scale==new_out+word_place((idx+1) as nat)*(carry as int))
                by(nonlinear_arith) requires
                  new_out==old_out+word_place(idx as nat)*emitted as int,
                  new_in==old_in+word_place(i as nat)*w as int,
                  word_place(idx as nat)==word_place(k as nat)*word_place(i as nat),
                  word_place((idx+1) as nat)==word_place(idx as nat)*0x10000000000000000int,
                  scale==word_place(k as nat)*scalar,
                  (w as int)*scalar==(lo as int)+0x10000000000000000int*(carry as int),
                  emitted as int==lo as int+old_carry as int,
                  old_in*scale==old_out+word_place(idx as nat)*(old_carry as int);
        }
        i+=1;
    }
    assert(i==span);
    let mut end=k+span;
    let ghost prefix_end=end;
    let ghost prior=dst@;
    proof {shift_zero(l);}
    if end<N {
        assert(span==used);
        assert((end as int)-(k as int)==used);
        assert(shift_src(src@,used,end as int-k)==0);
        assert(carry==shift_hi(shift_src(src@,used,end as int-k-1),l));
        assert(0u64|carry==carry) by(bit_vector);
        assert(carry==shift_at(src@,used,k as int,l,end as int));
        dst[end]=carry;
        end+=1;
    }
    proof {
        assert forall|j:int|0<=j<N implies #[trigger] dst@[j]==shift_at(src@,used,k as int,l,j) by {
            if j<k {
                assert(prior[j]==0);
                assert(dst@[j]==prior[j]);
                assert(shift_at(src@,used,k as int,l,j)==0);
            }else if j<prefix_end {
                assert(prior[j]==shift_at(src@,used,k as int,l,j));
                assert(dst@[j]==prior[j]);
            }else if prefix_end as int<=j<end {
                assert(j==prefix_end);
                assert(dst@[j]==carry);
                assert(carry==shift_at(src@,used,k as int,l,prefix_end as int));
            }else {
                assert(end==prefix_end+1);
                assert(span==used);
                assert(j-k>used as int);
                assert(shift_src(src@,used,j-k)==0 && shift_src(src@,used,j-k-1)==0);
                assert(shift_at(src@,used,k as int,l,j)==0u64|0u64);
                assert(0u64|0u64==0) by(compute);
                assert(prior[j]==0);
                assert(dst@[j]==prior[j]);
            }
        }
        assert forall|j:int|end<=j<N implies #[trigger] dst@[j]==0 by {
            assert(prior[j]==0 && dst@[j]==prior[j]);
        }
    }
    proof {
        if shift_fits(src@,used,s,N as nat) {
            assert(span==used);
            let initial=words_value(src@.take(used as int));
            let prefix=words_value(prior.take(prefix_end as int));
            let pos=word_place(prefix_end as nat);
            assert(initial*scale==prefix+pos*(carry as int));
            if prefix_end<N {
                assert(end==prefix_end+1);
                assert(dst@.take(end as int).take(prefix_end as int)=~=prior.take(prefix_end as int));
                assert(dst@.take(end as int).last()==carry);
                assert(words_value(dst@.take(end as int))==prefix+pos*(carry as int));
            }else{
                if used==0 {
                    assert(shift_src(src@,used,used as int-1)==0);
                }else{
                    assert(shift_hi(src@[used as int-1],l)==0);
                }
                assert(carry==0);
                assert(pos*(carry as int)==0) by(nonlinear_arith) requires carry==0;
                assert(dst@.take(end as int)=~=prior.take(prefix_end as int));
            }
            assert(words_value(dst@.take(end as int))==initial*scale);
        }
    }
    tight_words(dst,end)
}

#[inline(always)]
fn align_quotient<const N:usize>(src:&[u64;N],used:usize,dst:&mut [u64;N],s:u32)->(n:usize)
    requires used<=N,
      forall|j:int|0<=j<N ==> #[trigger] old(dst)@[j]==0
    ensures n<=N,n>0 ==> final(dst)@[n as int-1]!=0,
      forall|j:int|n<=j<N ==> #[trigger] final(dst)@[j]==0,
      shift_fits(src@,used,s,N as nat) ==> words_value(final(dst)@.take(n as int))==
        words_value(src@.take(used as int))*(pow2(s as nat) as int),
      (used==0 || src@[used as int-1]!=0) &&
        words_value(src@.take(used as int))*(pow2(s as nat) as int)<word_place(N as nat)
        ==> words_value(final(dst)@.take(n as int))==
            words_value(src@.take(used as int))*(pow2(s as nat) as int)
{
    proof {
        if (used==0 || src@[used as int-1]!=0) &&
            words_value(src@.take(used as int))*(pow2(s as nat) as int)<word_place(N as nat)
        {
            shift_bound_implies_fit(src@,used,s,N as nat);
        }
    }
    shift_words(src,used,dst,s)
}


#[inline(always)]
fn halve_word(rem:u64,a:u64)->(r:(u64,u64))
    requires rem<2
    ensures r.1<2,
      0x10000000000000000int*rem as int+a as int==2*r.0 as int+r.1 as int
{
    let q=(a>>1)|(rem<<63);
    let low=a&1;
    assert(low<2 &&
        0x10000000000000000u128*(rem as u128)+a as u128==2*(q as u128)+low as u128)
        by(bit_vector) requires rem<2, q==(a>>1)|(rem<<63), low==a&1;
    (q,low)
}

#[inline(always)]
fn halve_words<const N:usize>(d:&mut [u64;N],n:usize)->(rem:u64)
    requires n<=N
    ensures rem<2,
      words_value(old(d)@.take(n as int)) == 2*words_value(final(d)@.take(n as int))+rem as int,
      forall|j:int|n<=j<N ==> #[trigger] final(d)@[j]==old(d)@[j]
{
    let ghost input=d@;
    let mut i=n;
    let mut rem=0;
    assert(input.subrange(n as int,n as int)=~=Seq::<u64>::empty());
    assert(d@.subrange(n as int,n as int)=~=Seq::<u64>::empty());
    while i>0 && i<=N
      invariant i<=n<=N,input.len()==N,rem<2,
        words_value(input.subrange(i as int,n as int)) ==
          2*words_value(d@.subrange(i as int,n as int))+rem as int,
        forall|k:int|0<=k<i || n<=k<N ==> #[trigger] d@[k]==input[k],
      decreases i
    {
        let j=i-1;
        let a=d[j];
        let ghost prev=d@;
        let ghost old_rem=rem;
        let (q,r)=halve_word(rem,a);
        d[j]=q;
        rem=r;
        proof {
            assert(a==input[j as int]);
            let higher=prev.subrange(i as int,n as int);
            let old_higher=input.subrange(i as int,n as int);
            assert(d@.subrange(i as int,n as int)=~=higher);
            assert(d@.subrange(j as int,n as int)=~=seq![q]+higher);
            assert(input.subrange(j as int,n as int)=~=seq![a]+old_higher);
            prepend_word(higher,q);
            prepend_word(old_higher,a);
            assert(words_value(input.subrange(j as int,n as int))==
              2*words_value(d@.subrange(j as int,n as int))+rem as int);
        }
        i=j;
    }
    assert(input.take(n as int)=~=input.subrange(0,n as int));
    assert(d@.take(n as int)=~=d@.subrange(0,n as int));
    rem
}

#[inline(always)]
fn halve_and_trim<const N:usize>(d:&mut [u64;N],n:usize)->(r:(usize,u64))
    requires n<=N
    ensures r.0<=n,r.1<2,
       r.0>0 ==> final(d)@[r.0 as int-1]!=0,
       forall|j:int|r.0<=j<n ==> #[trigger] final(d)@[j]==0,
       words_value(old(d)@.take(n as int))/2 == words_value(final(d)@.take(r.0 as int)),
       words_value(old(d)@.take(n as int))%2 == r.1,
       forall|j:int|n<=j<N ==> #[trigger] final(d)@[j]==old(d)@[j]
{
    let ghost initial=d@;
    let rem=halve_words(d,n);
    let count=tight_words(d,n);
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            words_value(initial.take(n as int)),2,words_value(d@.take(count as int)),rem as int);
    }
    (count,rem)
}


proof fn zero_suffix_value(w:Seq<u64>,prefix:nat)
    requires prefix<=w.len(),
      forall|j:int|prefix<=j<w.len() ==> #[trigger] w[j]==0
    ensures words_value(w)==words_value(w.take(prefix as int))
    decreases w.len()
{
    if prefix==w.len() {
        assert(w.take(prefix as int)=~=w);
    }else{
        let j=w.len() as int-1;
        let prev=w.take(j);
        assert(prev.take(prefix as int)=~=w.take(prefix as int));
        assert forall|i:int|prefix<=i<prev.len() implies #[trigger] prev[i]==0 by {};
        zero_suffix_value(prev,prefix);
        assert(w.last()==0);
        assert(word_place(j as nat)*w.last() as int==0) by(nonlinear_arith)
            requires w.last()==0;
        assert(words_value(w)==words_value(prev)+word_place(j as nat)*w.last() as int);
    }
}

#[inline(always)]
fn quotient_take<const N:usize>(a:&mut [u64;N],n:usize,b:&[u64;N],bn:usize)->(r:(usize,bool))
    requires n<=N,bn<=N,
       bn>0 ==> b@[bn as int-1]!=0,
       forall|j:int|bn<=j<N ==> #[trigger] b@[j]==0
    ensures r.0<=n,
        r.1==(words_value(old(a)@.take(n as int))>=words_value(b@.take(bn as int))),
        r.1 ==> words_value(final(a)@.take(r.0 as int))==
             words_value(old(a)@.take(n as int))-words_value(b@.take(bn as int)),
        r.1 && r.0>0 ==> final(a)@[r.0 as int-1]!=0,
        r.1 ==> (forall|j:int|r.0<=j<n ==> #[trigger] final(a)@[j]==0),
        !r.1 ==> r.0==n && final(a)@==old(a)@,
        forall|j:int|n<=j<N ==> #[trigger] final(a)@[j]==old(a)@[j]
{
    let ghost original=a@;
    let ghost av=original.take(n as int);
    let ghost bv=b@.take(bn as int);
    // Once both prefixes fit in a word, avoid two limb walks per quotient bit.
    if n==1 && bn==1 {
        let x=a[0];
        let y=b[0];
        let ghost empty=Seq::<u64>::empty();
        proof {
            assert(av=~=seq![x]+empty);
            assert(bv=~=seq![y]+empty);
            prepend_word(empty,x);
            prepend_word(empty,y);
        }
        if x<y {return (1,false);}
        let rest=x-y;
        a[0]=rest;
        proof {
            assert(a@.take(1)=~=seq![rest]+empty);
            prepend_word(empty,rest);
        }
        return (if rest==0 {0}else{1},true);
    }
    if compare_words(a,n,b,bn)<0 {
        return (n,false);
    }
    proof {
        if n<bn {
            value_range(av);
            value_range(bv);
            place_mono(n as nat,(bn-1) as nat);
            assert(bv.last()==b@[bn as int-1]);
            assert(words_value(av)<words_value(bv));
            assert(false);
        }
        let p=b@.take(n as int);
        assert forall|j:int|bn<=j<p.len() implies #[trigger] p[j]==0 by {};
        zero_suffix_value(p,bn as nat);
        assert(p.take(bn as int)=~=bv);
        assert(words_value(p)==words_value(bv));
    }
    let (nn,_borrow)=subtract_and_trim(a,b,n);
    proof {
        let out=a@.take(nn as int);
        value_range(out);
        place_mono(nn as nat,n as nat);
        if _borrow {
            assert(words_value(av)-words_value(bv)<0);
            assert(false);
        }
    }
    (nn,true)
}

#[inline(always)]
fn quotient_iteration<const N:usize>(a:&mut [u64;N],n:usize,b:&mut [u64;N],bn:usize,q:u64,j:u32)
    ->(r:(usize,usize,u64))
    requires n<=N,bn<=N,
       bn>0 ==> old(b)@[bn as int-1]!=0,
       forall|i:int|bn<=i<N ==> #[trigger] old(b)@[i]==0
    ensures r.0<=n,r.1<=bn,
       canonical(old(a)@,n) ==> canonical(final(a)@,r.0),
       r.1>0 ==> final(b)@[r.1 as int-1]!=0,
       forall|i:int|r.1<=i<N ==> #[trigger] final(b)@[i]==0,
       words_value(final(b)@.take(r.1 as int))==words_value(old(b)@.take(bn as int))/2,
       ({
           let av=words_value(old(a)@.take(n as int));
           let bv=words_value(old(b)@.take(bn as int));
           let take=av>=bv;
           let residual=words_value(final(a)@.take(r.0 as int));
           residual==(if take {av-bv}else{av}) &&
                 (0<bv && av<2*bv ==> 0<=residual<bv)
       }),
       ({
           let take=words_value(old(a)@.take(n as int))>=words_value(old(b)@.take(bn as int));
           r.2==if take {q|(1u64<<(j%64))}else{q}
       })
{
    let ghost original=b@;
    let ghost incoming=a@.take(n as int);
    let (used,take)=quotient_take(a,n,b,bn);
    proof {value_range(incoming);}
    let (den_used,_rem)=halve_and_trim(b,bn);
    assert forall|i:int|den_used<=i<N implies #[trigger] b@[i]==0 by {
        if i>=bn {assert(b@[i]==original[i]);}
    }
    (used,den_used,if take {q|(1u64<<(j%64))}else{q})
}

spec fn quotient_mask(j:u32)->u64 {(((1u128<<j).wrapping_sub(1)) as u64)}

proof fn quotient_bit(q:u64,bit:u64,j:u32,count:u32)
    requires j<64,count==j+1,
       q & quotient_mask(count)==0,
       bit==0 || bit==(1u64<<j)
    ensures (q|bit)&quotient_mask(j)==0,
       (q|bit) as int==q as int+bit as int
{
    let old_mask=quotient_mask(count);
    let new_mask=quotient_mask(j);
    assert((q|bit)&new_mask==0 && (q|bit) as u128==q as u128+bit as u128)
        by(bit_vector) requires
          j<64,count==j.wrapping_add(1),
          old_mask==((1u128<<count).wrapping_sub(1)) as u64,
          new_mask==((1u128<<j).wrapping_sub(1)) as u64,
          q&old_mask==0,bit==0 || bit==(1u64<<j);
}

spec fn quotient_aligned(av:int,bv:int,top:u32)->bool {
    bv>0 && bv%(pow2(top as nat) as int)==0 && av<2*bv
}

#[inline(always)]
fn quotient_loop<const N:usize>(a:&mut [u64;N],n:usize,b:&mut [u64;N],bn:usize,top:u32)
    ->(r:(usize,usize,u64))
    requires n<=N,bn<=N,top<u32::MAX,
       bn>0 ==> old(b)@[bn as int-1]!=0,
       forall|i:int|bn<=i<N ==> #[trigger] old(b)@[i]==0
    ensures r.0<=n,r.1<=bn,canonical(old(a)@,n) ==> canonical(final(a)@,r.0),
      ({
          let av=words_value(old(a)@.take(n as int));
          let bv=words_value(old(b)@.take(bn as int));
          let base=bv/(pow2(top as nat) as int);
          let remaining=words_value(final(a)@.take(r.0 as int));
          (top<64 || top==64 && av<bv) && quotient_aligned(av,bv,top) ==> base>0 &&
            0<=remaining<base && av==remaining+r.2 as int*base &&
            av/base==r.2 && av%base==remaining
      })
{
    let ghost initial_num=a@;
    let ghost base_a=words_value(a@.take(n as int));
    let ghost base_b=words_value(b@.take(bn as int));
    let ghost p=pow2(top as nat) as int;
    let ghost divisor=base_b/p;
    let ghost good=(top<64 || top==64 && base_a<base_b) && quotient_aligned(base_a,base_b,top);
    let mut used=n;
    let mut aligned=bn;
    let mut q=0u64;
    let mut count=top+1;
    proof {
        if top>0 {lemma_pow2_strictly_increases(0,top as nat);}
        assert(pow2(0)==1) by(compute);
        if good {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(base_b,p);
            assert(base_b==divisor*p);
            assert(divisor>0) by(nonlinear_arith) requires base_b>0, p>0, base_b==divisor*p;
        }
        let empty=quotient_mask(count);
        assert(0u64 & empty==0) by(bit_vector);
    }
    while count>0
      invariant count<=top as int+1,top<u32::MAX,used<=n<=N,aligned<=bn<=N,
        aligned>0 ==> b@[aligned as int-1]!=0,
        forall|i:int|aligned<=i<N ==> #[trigger] b@[i]==0,
        canonical(initial_num,n) ==> canonical(a@,used),
        good ==> top<=64,
        good && count==65 ==> q==0 && words_value(a@.take(used as int))<words_value(b@.take(aligned as int)),
        (top<64 || good) && count<=64 ==> q& quotient_mask(count)==0,
        good ==> divisor>0 && base_a==words_value(a@.take(used as int))+q as int*divisor,
        good && count>0 ==> (
          words_value(b@.take(aligned as int))==divisor*(pow2((count-1) as nat) as int) &&
          words_value(a@.take(used as int))<2*words_value(b@.take(aligned as int))
        ),
        good && count==0 ==> 0<=words_value(a@.take(used as int))<divisor,
      decreases count
    {
        let j=count-1;
        let ghost current_q=q;
        let ghost current_a=words_value(a@.take(used as int));
        let ghost current_b=words_value(b@.take(aligned as int));
        let (next_a,next_b,bit)=quotient_iteration(a,used,b,aligned,0,j);
        let ghost residual=words_value(a@.take(next_a as int));
        let ghost halved=words_value(b@.take(next_b as int));
        let ghost pow=pow2(j as nat) as int;
        proof {
            if j<64 && (top<64 || good) {
            assert(j%64==j);
            let shift=j as u64;
            assert((u64::MAX>>shift)>=1) by(bit_vector) requires shift<64;
            vstd::bits::lemma_u64_mul_pow2_le_max_iff_max_shr(1,shift,u64::MAX);
            vstd::bits::lemma_u64_shl_is_mul(1,shift);
            let flag=1u64<<j;
            assert(flag as int==pow);
            assert(0u64|flag==flag) by(bit_vector);
            assert(bit==0 || bit==flag);
            assert(bit as int==(if current_a>=current_b {pow}else{0}));
            quotient_bit(q,bit,j,count);
            }else if good {
                // A possible 65th trial is known to be above A, so it
                // does not set any bit and the ordinary 64 steps follow.
                assert(count==65 && q==0 && current_a<current_b);
                assert(bit==0);
                let mask=quotient_mask(j);
                assert((q|bit)&mask==0 && (q|bit) as int==q as int+bit as int)
                    by(bit_vector) requires q==0,bit==0;
            }
        }
        q|=bit;
        used=next_a;
        aligned=next_b;
        proof {
            if good {
                if j>0 {lemma_pow2_strictly_increases(0,j as nat);}
                assert(pow2(0)==1) by(compute);
                assert(pow>0);
                assert(current_b>0) by(nonlinear_arith)
                    requires current_b==divisor*pow, divisor>0,pow>0;
                assert(0<=residual<current_b);
                assert(base_a==residual+q as int*divisor) by(nonlinear_arith)
                    requires
                      base_a==current_a+current_q as int*divisor,
                      (q as int)==current_q as int+bit as int,
                      bit as int==(if current_a>=current_b {pow}else{0}),
                      residual==(if current_a>=current_b {current_a-current_b}else{current_a}),
                      current_b==divisor*pow;
                if j>0 {
                    let halfpow=pow2((j-1) as nat) as int;
                    lemma_pow2_adds((j-1) as nat,1);
                    assert(pow2(1)==2) by(compute);
                    assert(pow==2*halfpow);
                    assert(current_b==2*(divisor*halfpow)) by(nonlinear_arith)
                      requires current_b==divisor*pow,pow==2*halfpow;
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(current_b,2,divisor*halfpow,0);
                    assert(halved==divisor*halfpow);
                }else{
                    assert(pow==1);
                    assert(current_b==divisor) by(nonlinear_arith)
                        requires current_b==divisor*pow,pow==1;
                    assert(0<=residual<divisor);
                }
            }
        }
        count=j;
    }
    proof {
        if good {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                base_a,divisor,q as int,words_value(a@.take(used as int)));
        }
    }
    (used,aligned,q)
}

spec fn canonical(words:Seq<u64>,n:usize)->bool {
    n==0 || words[n as int-1]!=0
}

proof fn width_power_nonzero(i:nat)
    ensures pow2(i)>0
{
    assert(pow2(0)==1) by(compute);
    if i>0 {lemma_pow2_strictly_increases(0,i);}
}

#[inline(always)]
fn word_width(x:u64)->(width:u32)
    ensures width<=64,width==0 <==> x==0,
      x>0 ==> (pow2((width-1) as nat) as int)<=(x as int) < pow2(width as nat) as int
{
    let zeros=x.leading_zeros();
    proof {
        vstd::std_specs::bits::axiom_u64_leading_zeros(x);
        if x>0 {
            let low=(63int-zeros as int) as u64;
            let high=(64int-zeros as int) as u64;
            assert((x>>low)&1!=0);
            assert(x>>high==0);
            assert(x>>low!=0) by(bit_vector)
                requires (x>>low)&1!=0;
            vstd::bits::lemma_u64_shr_is_div(x,low);
            width_power_nonzero(low as nat);
            let p=pow2(low as nat) as int;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x as int,p);
            let z=x as int;
            let q=z/p;
            let r=z%p;
            assert(q==(x>>low) as int);
            assert(q>=1);
            assert(z==p*q+r && r>=0);
            assert(z>=p) by(nonlinear_arith) requires p>0,q>=1,z==p*q+r,r>=0;
            if high<64 {
                vstd::bits::lemma_u64_shr_is_div(x,high);
                width_power_nonzero(high as nat);
                let h=pow2(high as nat) as int;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x as int,h);
                assert((x as int)<h);
            }else{
                assert(pow2(64)==0x10000000000000000nat) by(compute);
            }
        }
    }
    64-zeros
}

// Keep the leading 128 bits and whether anything was cut. With a third
// word the leading bit is set, so the scaled reader's tail bound applies.
#[inline(always)]
fn scale_window(low:u128,high:u64)->(r:(u128,u32,bool))
    ensures r.1<=64, r.1==0 <==> high==0,
        high==0 ==> r==(low,0u32,false),
        high!=0 ==> r.0>=0x80000000000000000000000000000000u128,
        (r.0<<r.1) as u128 == ((low>>r.1)<<r.1) as u128,
        high!=0 ==> (r.0>>(128-r.1))==high as u128,
        r.2 == (low!=((low>>r.1)<<r.1) as u128)
{
    if high==0 {
        assert(low>>0==low && low<<0==low) by(bit_vector);
        return (low,0,false);
    }
    let zeros=high.leading_zeros();
    proof {vstd::std_specs::bits::axiom_u64_leading_zeros(high);}
    let shift=64-zeros;
    let left=128-shift;
    let w=((high as u128)<<left) | (low>>shift);
    let more=(low as u64)<<zeros!=0;
    proof {
        let top=(shift-1) as u32;
        assert((high>>top)&1!=0);
        assert(high>>shift==0);
        assert(w>=0x80000000000000000000000000000000u128 &&
               (w<<shift) as u128==((low>>shift)<<shift) as u128 &&
               (w>>left)==high as u128 && more==(low!=((low>>shift)<<shift) as u128)) by(bit_vector)
            requires 1<=shift<=64,top==shift.wrapping_sub(1),
                (high>>top)&1!=0,high>>shift==0,
                left==128u32.wrapping_sub(shift),zeros==64u32.wrapping_sub(shift),
                w==((high as u128)<<left) | (low>>shift),more==((low as u64)<<zeros!=0);
    }
    (w,shift,more)
}

// The same three-word cut works at the top of a longer coefficient.
#[inline(never)]
fn scale_coefficient(d:&[u64],used:usize)->(r:(u128,u32,bool))
    requires used<=d@.len(),3<=d@.len()<=72
    ensures ({
        let i=if used>3 {used as int-3}else{0int};
        let low=d@[i] as u128 | ((d@[i+1] as u128)<<64);
        let high=d@[i+2];
        let shift=(r.1 as int-64*i) as u32;
        64*i<=r.1<=64*i+64 && (shift==0 <==> high==0) &&
        (high==0 ==> r.0==low) &&
        (high!=0 ==> r.0>=0x80000000000000000000000000000000u128 && (r.0>>(128-shift))==high as u128) &&
        (r.0<<shift) as u128==((low>>shift)<<shift) as u128 &&
        r.2==(below_word(d@,i) || low!=((low>>shift)<<shift) as u128)
    })
{
    if d.len()<3 || used>d.len() {return (0,0,false);}
    let i=used.saturating_sub(3);
    let low=d[i] as u128 | ((d[i+1] as u128)<<64);
    let (head,shift,more)=scale_window(low,d[i+2]);
    let skipped=64*i;
    let sticky=more || (i!=0 && cut_words(d,skipped).1);
    proof {
        assert(skipped as int/64==i && skipped as int%64==0);
        assert(cut_mask(0)==0) by(compute);
        let word=cut_word(d@,i as int);
        assert(word&0u64==0) by(bit_vector);
        assert(sticky==(more || below_word(d@,i as int)));
    }
    (head,shift+skipped as u32,sticky)
}

#[inline(never)]
fn width_words<const N:usize>(words:&[u64;N],used:usize)->(width:i32)
    requires used<=N,N<=i32::MAX as int/64
    ensures 0<=width<=64*(used as int),
       canonical(words@,used) ==> (
         (width==0 <==> words_value(words@.take(used as int))==0) &&
         (width>0 ==> (pow2((width-1) as nat) as int)<=words_value(words@.take(used as int))<
          pow2(width as nat) as int))
{
    if used==0 || used>N {
        assert(words_value(words@.take(0))==0);
        return 0;
    }
    let i=used-1;
    let x=words[i];
    let high=word_width(x);
    let width=64*(i as i32)+high as i32;
    proof {
        if canonical(words@,used) {
            assert(x>0);
            let prefix=words@.take(i as int);
            let total=words@.take(used as int);
            assert(total.last()==x && total.take(i as int)=~=prefix);
            value_range(prefix);
            let p=word_place(i as nat);
            let tail=words_value(prefix);
            let lo=pow2((high-1) as nat) as int;
            let hi=pow2(high as nat) as int;
            width_power_nonzero((high-1) as nat);
            assert(words_value(total)==tail+p*x as int);
            lemma_pow2_adds(64*(i as nat),(high-1) as nat);
            lemma_pow2_adds(64*(i as nat),high as nat);
            assert(p*lo<=tail+p*(x as int)<p*hi) by(nonlinear_arith)
                requires 0<=tail<p,lo<=(x as int)<hi;
            assert(0<p*lo) by(nonlinear_arith) requires p>0,lo>0;
        }
    }
    width
}

proof fn quotient_geometry(a:int,b:int,aw:nat,bw:nat,capacity:nat)
    requires bw>0,aw<=capacity,
      (if aw==0 {a==0}else{pow2((aw-1) as nat) as int<=a<pow2(aw) as int}),
      pow2((bw-1) as nat) as int<=b<pow2(bw) as int
    ensures b>0,
      aw<bw ==> a<b,
      aw>=bw ==> ({
        let k=(aw-bw) as nat;
        let aligned=b*(pow2(k) as int);
        0<aligned<pow2(capacity) as int && a<2*aligned &&
          (a<b*(pow2(64) as int) ==> k<=64)
      })
{
    let low=pow2((bw-1) as nat) as int;
    let high=pow2(bw) as int;
    lemma_pow2_adds((bw-1) as nat,1);
    assert(pow2(1)==2) by(compute);
    assert(pow2(0)==1) by(compute);
    if bw>1 {lemma_pow2_strictly_increases(0,(bw-1) as nat);}
    assert(1<=low);
    if aw<bw {
        if aw>0 {
            if aw<bw-1 {lemma_pow2_strictly_increases(aw,(bw-1) as nat);}
            assert(pow2(aw) as int<=low);
        }
        return;
    }
    let k=(aw-bw) as nat;
    let p=pow2(k) as int;
    let aligned=b*p;
    if k>0 {lemma_pow2_strictly_increases(0,k);}
    assert(p>0);
    lemma_pow2_adds(bw,k);
    assert(high*p==pow2(aw) as int);
    if aw<capacity {lemma_pow2_strictly_increases(aw,capacity);}
    assert(pow2(aw)<=pow2(capacity));
    assert(0<aligned<high*p && a<2*aligned) by(nonlinear_arith)
        requires aligned==b*p, p>0, 0<low<=b<high,high==2*low,a<high*p;
    if k>64 {
        let lower=pow2((aw-1) as nat) as int;
        let pprev=pow2((k-1) as nat) as int;
        lemma_pow2_adds(bw,(k-1) as nat);
        if k>65 {lemma_pow2_strictly_increases(64,(k-1) as nat);}
        width_power_nonzero(64);
        assert(pprev>=(pow2(64) as int)>0);
        assert(lower==high*pprev);
        assert(a>b*(pow2(64) as int)) by(nonlinear_arith)
          requires a>=lower,lower==high*pprev,pprev>=(pow2(64) as int)>0,high>b>0;
    }
}

#[inline(always)]
fn divide_small_words<const N:usize>(a:&mut [u64;N],an:usize,b:&[u64;N],bn:usize)->(r:(usize,u64))
    requires an<=N,bn<=N,N<=i32::MAX as int/64
    ensures r.0<=an,
       ({
           let av=words_value(old(a)@.take(an as int));
           let bv=words_value(b@.take(bn as int));
           canonical(old(a)@,an) && canonical(b@,bn) && bn>0 && av<bv*(pow2(64) as int)
           ==> 0<bv && r.1==av/bv && canonical(final(a)@,r.0) &&
              words_value(final(a)@.take(r.0 as int))==av%bv
       })
{
    let ghost av=words_value(a@.take(an as int));
    let ghost bv=words_value(b@.take(bn as int));
    let ghost normal=canonical(a@,an) && canonical(b@,bn) && bn>0;
    // Short compact decimals often need two numerator words but only a 32-bit divisor.
    if N==16 && an==2 && bn==1 && a[1]<b[0] && b[0]<=u32::MAX as u64 {
        let low=a[0];
        let high=a[1];
        let d=b[0];
        let (q,r)=divide_pair(high,low,d);
        proof {
            let empty=Seq::<u64>::empty();
            let top=seq![high]+empty;
            assert(a@.take(2)=~=seq![low]+top);
            assert(b@.take(1)=~=seq![d]+empty);
            prepend_word(empty,high);
            prepend_word(top,low);
            prepend_word(empty,d);
            assert(av==(d as int)*q+r && bv==d);
            vstd::arithmetic::mul::lemma_mul_is_commutative(bv,q as int);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(av,bv,q as int,r as int);
        }
        a[0]=r;
        a[1]=0;
        if r==0 {
            assert(words_value(a@.take(0))==0);
            return (0,q);
        }
        proof {
            let empty=Seq::<u64>::empty();
            assert(a@.take(1)=~=seq![r]+empty);
            prepend_word(empty,r);
        }
        return (1,q);
    }
    let aw=width_words(a,an);
    let bw=width_words(b,bn);
    proof {
        if normal {
            value_range(b@.take(bn as int));
            assert(b@.take(bn as int).last()==b@[bn as int-1]);
            width_power_nonzero(64*((bn-1) as nat));
            assert(bv>0);
            assert(bw>0);
            quotient_geometry(av,bv,aw as nat,bw as nat,(64*(N as nat)) as nat);
        }
    }
    let k=aw-bw;
    if k<0 {
        proof {
           if normal {
             value_range(a@.take(an as int));
             vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(av,bv,0,av);
           }
        }
        return (an,0);
    }
    let mut dst=[0u64;N];
    let introduced=align_quotient(b,bn,&mut dst,k as u32);
    let ghost aligned=words_value(dst@.take(introduced as int));
    let ghost p=pow2(k as nat) as int;
    proof {
        if normal {
            assert(aligned==bv*p);
            if av<bv*(pow2(64) as int) {
                assert(k<=64);
                assert(k==64 ==> av<aligned);
            }
            if k>0 {lemma_pow2_strictly_increases(0,k as nat);}
            assert(pow2(0)==1) by(compute);
            assert(p>0);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(aligned,p,bv,0);
        }
    }
    let (used,_,q)=quotient_loop(a,an,&mut dst,introduced,k as u32);
    (used,q)
}

spec fn ratio_ge(a:int,d:int,e:int)->bool {
    if e>=0 {a>=d*(pow2(e as nat) as int)}
    else {a*(pow2((-e) as nat) as int)>=d}
}

proof fn ratio_crossing(a:int,d:int,w:int,below:bool)
    requires a>0,d>0,
      w>=0 ==> ({
          let r=d*(pow2(w as nat) as int);
          below==(a<r) && a<2*r && r<2*a
      }),
      w<0 ==> ({
          let l=a*(pow2((-w) as nat) as int);
          below==(l<d) && l<2*d && d<2*l
      })
    ensures ratio_ge(a,d,if below {w-1}else{w}),
      !ratio_ge(a,d,if below {w}else{w+1})
{
    assert(pow2(0)==1 && pow2(1)==2) by(compute);
    if w>=0 {
        let p=pow2(w as nat) as int;
        if below {
            if w>0 {
                let half=pow2((w-1) as nat) as int;
                lemma_pow2_adds((w-1) as nat,1);
                assert(p==2*half);
                assert(a>=d*half) by(nonlinear_arith) requires p==2*half,d*p<2*a;
            }else{
                assert(w==0 && p==1);
                assert(d*p<2*a);
                assert(d<=a*(pow2(1) as int)) by(nonlinear_arith)
                    requires d*p<2*a,p==1,pow2(1)==2;
            }
            assert(ratio_ge(a,d,w-1));
            assert(!ratio_ge(a,d,w));
        }else{
            lemma_pow2_adds(w as nat,1);
            let up=pow2((w+1) as nat) as int;
            assert(up==2*p);
            assert(a<d*up) by(nonlinear_arith) requires up==2*p,a<2*(d*p);
            assert(ratio_ge(a,d,w));
            assert(!ratio_ge(a,d,w+1));
        }
    }else{
        let p=pow2((-w) as nat) as int;
        if below {
            lemma_pow2_adds((-w) as nat,1);
            let up=pow2((1-w) as nat) as int;
            assert(up==2*p);
            assert(a*up>=d) by(nonlinear_arith) requires up==2*p,d<2*(a*p);
            assert(ratio_ge(a,d,w-1));
            assert(!ratio_ge(a,d,w));
        }else{
            let half=pow2((-w-1) as nat) as int;
            lemma_pow2_adds((-w-1) as nat,1);
            assert(p==2*half);
            assert(a*half<d) by(nonlinear_arith) requires p==2*half,a*p<2*d;
            if w== -1 {
                assert(half==1);
                assert(a<d*(pow2(0) as int)) by(nonlinear_arith)
                    requires a*half<d,half==1,pow2(0)==1;
            }
            assert(ratio_ge(a,d,w));
            assert(!ratio_ge(a,d,w+1));
        }
    }
}

proof fn ratio_alignment(a:int,d:int,aw:nat,dw:nat,cap:nat)
    requires 0<dw<=aw<=cap,
      pow2((aw-1) as nat) as int<=a<pow2(aw) as int,
      pow2((dw-1) as nat) as int<=d<pow2(dw) as int
    ensures
      ({
        let aligned=d*(pow2((aw-dw) as nat) as int);
        aligned<pow2(cap) as int && a<2*aligned && aligned<2*a
      })
{
    quotient_geometry(a,d,aw,dw,cap);
    let p=pow2((aw-dw) as nat) as int;
    let high=pow2(dw) as int;
    let alimit=pow2((aw-1) as nat) as int;
    width_power_nonzero((aw-dw) as nat);
    lemma_pow2_adds(dw,(aw-dw) as nat);
    lemma_pow2_adds((aw-1) as nat,1);
    assert(pow2(1)==2) by(compute);
    assert(high*p==2*alimit);
    assert(d*p<2*a) by(nonlinear_arith)
        requires d<high,p>0,high*p==2*alimit,alimit<=a;
}

#[inline(always)]
fn ratio_floor_words<const N:usize>(n:&[u64;N],nn:usize,d:&[u64;N],dn:usize)->(e:i32)
    requires nn<=N,dn<=N,N<(i32::MAX as int/64)
    ensures -64*(N as int)-1<=e<=64*(N as int),
      ({
        let a=words_value(n@.take(nn as int));
        let b=words_value(d@.take(dn as int));
        nn>0 && dn>0 && canonical(n@,nn) && canonical(d@,dn)
            ==> ratio_ge(a,b,e as int) && !ratio_ge(a,b,e as int+1)
      })
{
    let na=width_words(n,nn);
    let nb=width_words(d,dn);
    let w=na-nb;
    let ghost a=words_value(n@.take(nn as int));
    let ghost b=words_value(d@.take(dn as int));
    let ghost good=nn>0 && dn>0 && canonical(n@,nn) && canonical(d@,dn);
    proof {
        if good {
            value_range(n@.take(nn as int));
            value_range(d@.take(dn as int));
            assert(n@.take(nn as int).last()==n@[nn as int-1]);
            assert(d@.take(dn as int).last()==d@[dn as int-1]);
            width_power_nonzero(64*((nn-1) as nat));
            width_power_nonzero(64*((dn-1) as nat));
            assert(a>0 && b>0 && na>0 && nb>0);
        }
    }
    let mut tmp=[0u64;N];
    let below=if w>=0 {
        proof {
            if good {ratio_alignment(a,b,na as nat,nb as nat,64*(N as nat));}
        }
        let sz=align_quotient(d,dn,&mut tmp,w as u32);
        let below=compare_words(n,nn,&tmp,sz)<0;
        proof {
            if good {
                assert(words_value(tmp@.take(sz as int))==b*(pow2(w as nat) as int));
                ratio_crossing(a,b,w as int,below);
            }
        }
        below
    }else{
        proof {
            if good {ratio_alignment(b,a,nb as nat,na as nat,64*(N as nat));}
        }
        let sz=align_quotient(n,nn,&mut tmp,(-w) as u32);
        let below=compare_words(&tmp,sz,d,dn)<0;
        proof {
            if good {
                assert(words_value(tmp@.take(sz as int))==a*(pow2((-w) as nat) as int));
                ratio_crossing(a,b,w as int,below);
            }
        }
        below
    };
    w-(below as i32)
}

spec fn sig63_a(a:int,e:int)->int {
    a*(pow2(if e<=63 {(63-e) as nat}else{0}) as int)
}
spec fn sig63_d(d:int,e:int)->int {
    d*(pow2(if e>63 {(e-63) as nat}else{0}) as int)
}
spec fn residual_cell(r:int,d:int,sticky:bool)->u64 {
    if r==0 && !sticky {0}
    else if 2*r<d {1}
    else if 2*r==d && !sticky {2}
    else {3}
}

proof fn sig63_bounds(a:int,d:int,e:int,cap:nat)
    requires a>0,d>0,cap>=64,ratio_ge(a,d,e),!ratio_ge(a,d,e+1),
      a<pow2(cap) as int, d<pow2((cap-64) as nat) as int
    ensures
      ({
          let x=sig63_a(a,e);
          let y=sig63_d(d,e);
          0<x<pow2(cap) as int && 0<y && 2*y<pow2(cap) as int &&
            y*(pow2(63) as int)<=x<y*(pow2(64) as int)
      })
{
    let x=sig63_a(a,e);
    let y=sig63_d(d,e);
    let p63=pow2(63) as int;
    let p64=pow2(64) as int;
    assert(pow2(0)==1 && pow2(63)==0x8000000000000000nat &&
      pow2(64)==0x10000000000000000nat) by(compute);
    if e>63 {
        let t=pow2((e-63) as nat) as int;
        let lo=pow2(e as nat) as int;
        let hi=pow2((e+1) as nat) as int;
        lemma_pow2_adds((e-63) as nat,63);
        lemma_pow2_adds((e-63) as nat,64);
        width_power_nonzero((e-63) as nat);
        assert(x==a) by(nonlinear_arith) requires x==a*(pow2(0) as int),pow2(0)==1;
        assert(y==d*t);
        assert(lo==t*p63 && hi==t*p64);
        assert(y*p63<=x<y*p64 && y>0 && 2*y<a) by(nonlinear_arith)
            requires x==a,y==d*t,lo==t*p63,hi==t*p64,
                d*lo<=a<d*hi,d>0,t>0,p63>2;
    }else{
        let t=pow2((63-e) as nat) as int;
        assert(x==a*t);
        assert(y==d) by(nonlinear_arith) requires y==d*(pow2(0) as int),pow2(0)==1;
        if e>=0 {
            let lo=pow2(e as nat) as int;
            let hi=pow2((e+1) as nat) as int;
            lemma_pow2_adds(e as nat,(63-e) as nat);
            lemma_pow2_adds((e+1) as nat,(63-e) as nat);
            width_power_nonzero((63-e) as nat);
            assert(lo*t==p63 && hi*t==p64);
            assert(y*p63<=x<y*p64) by(nonlinear_arith)
                requires x==a*t,y==d,lo*t==p63,hi*t==p64,d*lo<=a<d*hi,t>0;
        }else{
            let lo=pow2((-e) as nat) as int;
            let hi=pow2((-e-1) as nat) as int;
            lemma_pow2_adds((-e) as nat,63);
            lemma_pow2_adds((-e-1) as nat,64);
            assert(t==lo*p63 && t==hi*p64);
            if e== -1 {
                assert(hi==1);
                assert(a*hi<d) by(nonlinear_arith)
                    requires a<d*(pow2(0) as int),hi==1,pow2(0)==1;
            }else{
                assert(a*hi<d);
            }
            assert(y*p63<=x<y*p64) by(nonlinear_arith)
                requires x==a*t,y==d,t==lo*p63,t==hi*p64,a*lo>=d,a*hi<d,p63>0,p64>0;
        }
        lemma_pow2_adds((cap-64) as nat,64);
        assert(x<pow2(cap) as int && 2*y<pow2(cap) as int) by(nonlinear_arith)
            requires x<y*p64,y==d,d>0,d<pow2((cap-64) as nat) as int,
              pow2(cap) as int==(pow2((cap-64) as nat) as int)*p64,p64>2;
    }
    assert(0<x) by(nonlinear_arith) requires x>=y*p63,y>0,p63>0;
}

#[inline(always)]
fn reference80_cells<const N:usize>(n:&[u64;N],nn:usize,d:&[u64;N],dn:usize,
    scale:i32,ceiling:i32,sticky:bool)->(r:(i32,i32,Option<(u64,u64)>))
    requires nn<=N,dn<=N,N<(i32::MAX as int/64)-2
    ensures -64*(N as int)-1<=r.0<=64*(N as int),
      r.1==r.0.wrapping_add(scale),
      r.2.is_none()==(r.1>ceiling),
      ({
          let a=words_value(n@.take(nn as int));
          let b=words_value(d@.take(dn as int));
          let e=r.0 as int;
          let x=sig63_a(a,e);
          let y=sig63_d(b,e);
          nn>0 && 0<dn<N && canonical(n@,nn) && canonical(d@,dn) && r.2.is_some()
          ==> ratio_ge(a,b,e) && !ratio_ge(a,b,e+1) &&
            r.2.unwrap().0==x/y && r.2.unwrap().0>=0x8000000000000000u64 &&
            r.2.unwrap().1==residual_cell(x%y,y,sticky)
      })
{
    let floor=ratio_floor_words(n,nn,d,dn);
    let e=floor.wrapping_add(scale);
    if e>ceiling {return (floor,e,None);}
    let ghost av=words_value(n@.take(nn as int));
    let ghost bv=words_value(d@.take(dn as int));
    let ghost good=nn>0 && 0<dn<N && canonical(n@,nn) && canonical(d@,dn);
    let ghost x=sig63_a(av,floor as int);
    let ghost y=sig63_d(bv,floor as int);
    proof {
        if good {
            value_range(n@.take(nn as int));
            value_range(d@.take(dn as int));
            assert(n@.take(nn as int).last()==n@[nn as int-1]);
            assert(d@.take(dn as int).last()==d@[dn as int-1]);
            width_power_nonzero(64*((nn-1) as nat));
            width_power_nonzero(64*((dn-1) as nat));
            place_mono(nn as nat,N as nat);
            place_mono(dn as nat,(N-1) as nat);
            sig63_bounds(av,bv,floor as int,64*(N as nat));
        }
    }
    let shift=63-floor;
    let (mut num,na,den,nb)=if shift>=0 {
        let mut tmp=[0u64;N];
        let used=align_quotient(n,nn,&mut tmp,shift as u32);
        proof {
            if good {
                assert(x==av*(pow2(shift as nat) as int));
                assert(pow2(0)==1) by(compute);
                assert(y==bv) by(nonlinear_arith) requires y==bv*(pow2(0) as int),pow2(0)==1;
                assert(words_value(tmp@.take(used as int))==x);
            }
        }
        (tmp,used,*d,dn)
    }else{
        let mut tmp=[0u64;N];
        let used=align_quotient(d,dn,&mut tmp,(-shift) as u32);
        proof {
            if good {
                assert(y==bv*(pow2((-shift) as nat) as int));
                assert(pow2(0)==1) by(compute);
                assert(x==av) by(nonlinear_arith) requires x==av*(pow2(0) as int),pow2(0)==1;
                assert(words_value(tmp@.take(used as int))==y);
            }
        }
        (*n,nn,tmp,used)
    };
    proof {
        assert(pow2(0)==1) by(compute);
        if good {
            assert(words_value(num@.take(na as int))==x);
            assert(words_value(den@.take(nb as int))==y);
            assert(canonical(num@,na) && canonical(den@,nb));
            assert(nb>0);
        }
    }
    let (residual,q)=divide_small_words(&mut num,na,&den,nb);
    let mut twice=[0u64;N];
    proof {
        if good {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x,y);
            assert(0<=x%y<y);
            assert(canonical(num@,residual));
            assert((x%y)*2<pow2(64*(N as nat)) as int);
            let p63=pow2(63) as int;
            assert(pow2(63)==0x8000000000000000nat) by(compute);
            assert(x>=y*p63);
            assert(q as int==x/y);
            assert(x==y*(x/y)+x%y);
            assert(q as int>=p63) by(nonlinear_arith)
                requires x>=y*p63,x==y*(q as int)+x%y,0<=x%y<y;
        }
    }
    let tn=align_quotient(&num,residual,&mut twice,1);
    let order=compare_words(&twice,tn,&den,nb);
    let tail=if residual==0 && !sticky {0}
             else if order<0 {1}
             else if order==0 && !sticky {2}
             else{3};
    proof {
        if good {
            assert(pow2(1)==2) by(compute);
            assert(words_value(twice@.take(tn as int))==(x%y)*2);
            value_range(num@.take(residual as int));
            if residual>0 {
                assert(num@.take(residual as int).last()==num@[residual as int-1]);
                width_power_nonzero(64*((residual-1) as nat));
            }
            assert(residual==0 <==> x%y==0);
        }
    }
    (floor,e,Some((q,tail)))
}

// The compact denominator consumes at most 315 powers of five. Even a
// conservative three bits per power leaves one spare 64-bit word.
#[inline(always)]
fn compact_pow5<const N:usize>(dst:&mut [u64;N],scale:i64)->(n:usize)
    requires N>=16,-315<=scale<=240,
      forall|j:int|0<=j<N ==> #[trigger] old(dst)@[j]==0
    ensures 0<n<N,canonical(final(dst)@,n),
      words_value(final(dst)@.take(n as int))==vstd::arithmetic::power::pow(5,if scale<0 {(-scale) as nat}else{0}),
      0<words_value(final(dst)@.take(n as int))<word_place((N-1) as nat),
      scale<0 ==> words_value(final(dst)@.take(n as int))<pow2((1-3*(scale as int)) as nat) as int,
      forall|j:int|n<=j<N ==> #[trigger] final(dst)@[j]==0
{
    let power=if scale<0 {(-scale) as u32}else{0};
    dst[0]=1;
    let mut count=1usize;
    let mut remaining=power;
    proof {
        let one=dst@.take(1);
        assert(one.take(0)=~=Seq::<u64>::empty() && one.last()==1);
        assert(word_place(0)==1) by(compute);
        assert(words_value(one)==1) by {reveal_with_fuel(words_value,2);}
        assert(pow2(1)==2) by(compute);
        vstd::arithmetic::power::lemma_pow0(5);
    }
    while remaining>0
        invariant remaining<=power<=315,N>=16,0<count<N,canonical(dst@,count),
          words_value(dst@.take(count as int))==vstd::arithmetic::power::pow(5,(power-remaining) as nat),
          0<words_value(dst@.take(count as int))<pow2((3*(power-remaining)+1) as nat) as int,
          forall|j:int|count<=j<N ==> #[trigger] dst@[j]==0,
        decreases remaining
    {
        let step=if remaining>=27 {27u32}else{1u32};
        let factor=if remaining>=27 {binary80::FIVE27}else{5u64};
        let ghost done=(power-remaining) as nat;
        let ghost v=words_value(dst@.take(count as int));
        let ghost prior=dst@;
        let ghost old_count=count;
        let (next,_carry)=append_words(dst,count,factor,0);
        proof {
            let old_cap=pow2(3*done+1) as int;
            let chunk_cap=pow2(3*(step as nat)) as int;
            let cap=pow2(3*(done+step as nat)+1) as int;
            let product=v*(factor as int);
            let occupied=dst@.take(next as int);
            binary80::decimal_capacity();
            if step==1 {
                assert(vstd::arithmetic::power::pow(5,1)==5) by(compute);
                assert(pow2(3)==8) by(compute);
            }else{
                assert(pow2(81)==0x200000000000000000000nat) by(compute);
            }
            assert(factor as int==vstd::arithmetic::power::pow(5,step as nat));
            assert(0<(factor as int)<chunk_cap);
            vstd::arithmetic::power::lemma_pow_adds(5,done,step as nat);
            assert(product==vstd::arithmetic::power::pow(5,done+step as nat));
            lemma_pow2_adds(3*done+1,3*(step as nat));
            assert(cap==old_cap*chunk_cap);
            assert(0<product<cap) by(nonlinear_arith)
                requires 0<v<old_cap,0<(factor as int)<chunk_cap,cap==old_cap*chunk_cap,product==v*(factor as int);
            assert(_carry==0);
            assert(words_value(occupied)==product);
            value_range(occupied);
            if next==old_count && dst@[next as int-1]==0 {
                let top=(next-1) as nat;
                let saved=prior.take(old_count as int);
                assert(saved.last()==prior[old_count as int-1]);
                assert(saved.last()!=0);
                value_range(saved);
                assert(v>=word_place(top));
                assert(product>=v) by(nonlinear_arith)
                  requires product==v*(factor as int),v>0,factor>=1;
                assert(occupied.last()==0);
                value_range(occupied.take(top as int));
                let p=word_place(top);
                assert(p*occupied.last() as int==0) by(nonlinear_arith) requires occupied.last()==0;
                assert(words_value(occupied)==words_value(occupied.take(top as int))+p*occupied.last() as int);
                assert(false);
            }
            assert(dst@[next as int-1]!=0);
            assert forall|j:int|next<=j<N implies #[trigger] dst@[j]==0 by {
                assert(j>=old_count && prior[j]==0 && dst@[j]==prior[j]);
            }
        }
        count=next;
        remaining-=step;
        proof {
            assert(count>0);
            if count==N {
                let occupied=dst@.take(count as int);
                value_range(occupied);
                assert(occupied.last()==dst@[count as int-1]);
                lemma_pow2_strictly_increases((3*(power-remaining)+1) as nat,64*((N-1) as nat));
                assert(false);
            }
        }
    }
    proof {
        lemma_pow2_strictly_increases((3*power+1) as nat,64*((N-1) as nat));
    }
    count
}

#[derive(Clone, Copy)]
pub(crate) enum CompactSource<'a> {
    Bytes(&'a [u8]),
    Wide(&'a [i32]),
}

impl<'a> CompactSource<'a> {
    pub(crate) closed spec fn decimal_view(&self)->Seq<u8> {
        match self {
            Self::Bytes(s)=>s@,
            Self::Wide(s)=>Seq::new(s@.len(),|i:int|wide_source::projected(s@[i]))
        }
    }

    #[inline(always)]
    pub(crate) fn decimal_len(&self)->(n:usize) ensures n==self.decimal_view().len()
    {
        match self {Self::Bytes(s)=>s.len(),Self::Wide(s)=>s.len()}
    }

    #[inline(always)]
    pub(crate) fn decimal_at(&self,i:usize)->(c:u8)
        requires i<self.decimal_view().len()
        ensures c==self.decimal_view()[i as int]
    {
        match self {
            Self::Bytes(s)=>match s.get(i) {Some(c)=>*c,None=>0},
            Self::Wide(s)=>match s.get(i) {
                Some(c)=>if *c<128 {*c as u8}else{b'@'},
                None=>0
            }
        }
    }
}

spec fn dec_prefix_value(s:Seq<u8>,start:int,end:int)->int
    decreases end-start
{
    if end<=start {0}
    else if s[end-1]==b'.' {dec_prefix_value(s,start,end-1)}
    else {10*dec_prefix_value(s,start,end-1)+s[end-1] as int-48}
}


spec fn compact_span(s:Seq<u8>,start:int,end:int,point:int,fraction:int,got:bool)->bool {
    (point < 0 || start<=point<end) &&
    fraction==(if point<0 {0}else{end-point-1}) &&
    got==(end-start>(if point<0 {0int}else{1int})) &&
    (forall|j:int| start<=j<end ==> {
      if j==point { (#[trigger] s[j])==b'.'}else{dec_byte(s[j])}
    })
}

spec fn compact_significant(view:Seq<u8>,start:int,end:int)->Seq<u8>
    decreases end-start
{
    if end<=start {Seq::empty()}
    else {
        let prev=compact_significant(view,start,end-1);
        let c=view[end-1];
        if c==b'.' || (c==b'0' && prev.len()==0) {prev}
        else {prev.push((c-48) as u8)}
    }
}

spec fn digit_cell(s:Seq<u8>)->int
    decreases s.len()
{
    if s.len()==0 {0}
    else {10*digit_cell(s.take(s.len() as int-1))+s.last() as int}
}

spec fn cell_len(s:Seq<u8>)->nat {if s.len()<9 {s.len()}else{9}}

spec fn tracked_cell(s:Seq<u8>,digits:usize,head:u32,nz:usize)->bool {
    s.len()==digits &&
      head==digit_cell(s.take(cell_len(s) as int)) &&
      (head as int)<vstd::arithmetic::power::pow(10,cell_len(s)) &&
      nz<=digits && (nz==0 <==> digits==0) &&
      (digits>0 ==> head>0) &&
      (nz>0 ==> s[nz as int-1]!=0) &&
      forall|i:int|nz<=i<digits ==> #[trigger] s[i]==0
}

#[inline(always)]
fn pow10_cell(exp:u32)->(p:u32)
    requires exp<=9
    ensures p==vstd::arithmetic::power::pow(10,exp as nat)
{
    proof {
        assert(vstd::arithmetic::power::pow(10,0)==1 &&
          vstd::arithmetic::power::pow(10,1)==10 &&
          vstd::arithmetic::power::pow(10,2)==100 &&
          vstd::arithmetic::power::pow(10,3)==1000 &&
          vstd::arithmetic::power::pow(10,4)==10000 &&
          vstd::arithmetic::power::pow(10,5)==100000 &&
          vstd::arithmetic::power::pow(10,6)==1000000 &&
          vstd::arithmetic::power::pow(10,7)==10000000 &&
          vstd::arithmetic::power::pow(10,8)==100000000 &&
          vstd::arithmetic::power::pow(10,9)==1000000000) by(compute);
    }
    match exp {
        0=>1,1=>10,2=>100,3=>1000,4=>10000,5=>100000,6=>1000000,
        7=>10000000,8=>100000000,_=>1000000000
    }
}

proof fn cell_append(prev:Seq<u8>,v:u8,head:u32,nz:usize,new_head:u32,new_nz:usize)
   requires v<=9,prev.len()<usize::MAX,tracked_cell(prev,prev.len() as usize,head,nz),
      new_head==(if prev.len()<9 {10*(head as int)+v as int}else{head as int}),
      new_nz==(if v!=0 {prev.len()+1}else{nz as nat}),
      prev.len()==0 ==> v!=0
   ensures tracked_cell(prev.push(v),(prev.len()+1) as usize,new_head,new_nz)
{
    let all=prev.push(v);
    assert(all.len()==prev.len()+1);
    let prev_len=cell_len(prev);
    let now_len=cell_len(all);
    if prev.len()<9 {
        assert(all.take(now_len as int)=~=all);
        assert(all.take(prev_len as int)=~=prev);
        assert(prev.take(prev_len as int)=~=prev);
        assert(digit_cell(all)==10*digit_cell(prev)+v as int);
        vstd::arithmetic::power::lemma_pow_adds(10,prev_len,1);
        assert(vstd::arithmetic::power::pow(10,1)==10) by(compute);
        let p=vstd::arithmetic::power::pow(10,prev_len);
        let next=vstd::arithmetic::power::pow(10,now_len);
        assert(next==10*p);
        assert((new_head as int)<next) by(nonlinear_arith)
           requires new_head==10*(head as int)+v as int,(head as int)<p,0<=v<=9,next==10*p;
    }else{
        assert(all.take(now_len as int)=~=prev.take(prev_len as int));
    }
    assert forall|i:int|new_nz<=i<all.len() implies #[trigger] all[i]==0 by {
        if i==prev.len() {assert(all[i]==v && v==0);}
    }
    if v!=0 {assert(all[new_nz as int-1]==v);}
    else if new_nz>0 {assert(all[new_nz as int-1]==prev[nz as int-1]);}
}

// Advance the lexical fraction count on accepted digits only. In
// particular, a leading fractional zero is counted even though it need
// not be retained in the significand. The compact scanner proves the
// exact radix position through this same step on its whole prefix.
#[inline(always)]
fn lexer_fraction_digit(fraction:i64,after_radix:bool)->(r:i64)
    ensures
        !after_radix ==> r==fraction,
        after_radix && fraction<i64::MAX ==> r as int==fraction as int+1,
        after_radix && fraction==i64::MAX ==> r==i64::MIN,
{
    if after_radix { fraction.wrapping_add(1) } else { fraction }
}

// Both mantissa paths select the current cursor at the first retained
// nonzero digit. This is a transition contract, not a proof about raw
// input reads or the generic mantissa loop as a whole.
#[inline(always)]
fn lexer_first_nonzero(cursor:usize,_kept:usize,_digit:u32)->(first:usize)
    requires _kept==0,_digit!=0
    ensures first==cursor
{ cursor }

// The caller takes this branch only while the retained window has room.
// Starting at zero, successive keeps cannot exceed the window.
#[inline(always)]
fn lexer_keep_digit(kept:usize,_limit:usize)->(next:usize)
    requires kept<_limit
    ensures next as int==kept as int+1,next<=_limit
{ kept+1 }

spec fn lexer_significant_ordinal(kept:usize,removed:i64)->int {
    kept as int + removed as int
}

// Compact keeps use the existing increment and prefix invariant directly.
// The generic keep branch additionally has an unchanged discarded count.
#[inline(always)]
fn lexer_generic_keep(kept:usize,limit:usize,_removed:i64)->(next:usize)
    requires kept<limit
    ensures kept<next<=limit,
        lexer_significant_ordinal(next,_removed)==lexer_significant_ordinal(kept,_removed)+1
{
    lexer_keep_digit(kept,limit)
}

// On a discarded significant digit, advance the removed count and retain
// any information that the discarded tail contains a nonzero. Valid C
// input spans cannot contain i64::MAX bytes of discarded digits; retain a
// total machine-word contract for this local transition nevertheless.
#[inline(always)]
fn lexer_drop_digit(removed:i64,sticky:bool,digit:u32,_kept:usize,_limit:usize,_cursor:usize)->(next:(i64,bool))
    requires _limit<=_kept
    ensures
        removed<i64::MAX ==> next.0 as int==removed as int+1,
        removed==i64::MAX ==> next.0==i64::MIN,
        0<=removed as int<=_cursor<i64::MAX as int ==> 0<next.0 as int<=_cursor as int+1,
        removed<i64::MAX ==> lexer_significant_ordinal(_kept,next.0)==lexer_significant_ordinal(_kept,removed)+1,
        next.1==(sticky || digit!=0),
        digit==0 ==> next.1==sticky,
{
    (removed.wrapping_add(1),sticky | (digit!=0))
}

struct CompactDigits {
    used:usize,
    p:usize,
    got:bool,
    kept:usize,
    fraction:i64,
    first:usize,
    last:usize,
    head:u32,
    nz:usize,
}

#[inline(never)]
fn compact_prefix<const N:usize>(s:CompactSource<'_>,start:usize,dst:&mut [u64;N],track:bool)->(r:CompactDigits)
    requires N>=16,start<=s.decimal_view().len(),s.decimal_view().len()<=100,
      forall|j:int|0<=j<N ==> #[trigger] old(dst)@[j]==0
    ensures start<=r.p<=s.decimal_view().len(),0<=r.fraction<=r.p-start,
      r.kept<=r.p-start,r.p-start<=100,
      track ==> tracked_cell(compact_significant(s.decimal_view(),start as int,r.p as int),r.kept,r.head,r.nz),
      r.used<N,canonical(final(dst)@,r.used),
      (r.used==0 <==> r.kept==0),
      r.kept>0 ==> r.got && start<=r.first<r.last<=r.p &&
        dec_byte(s.decimal_view()[r.first as int]) && s.decimal_view()[r.first as int]!=b'0',
      exists|point:int| #[trigger] compact_span(s.decimal_view(), start as int,r.p as int,point,r.fraction as int,r.got) &&
        (r.p==s.decimal_view().len() ||
          !dec_byte(s.decimal_view()[r.p as int]) && (s.decimal_view()[r.p as int]!=b'.' || point>=0)),
      forall|j:int|r.used<=j<N ==> #[trigger] final(dst)@[j]==0,
      ({
        let val=words_value(final(dst)@.take(r.used as int));
        val==dec_prefix_value(s.decimal_view(),start as int,r.p as int) &&
        0<=val<pow2(4*(r.kept as nat)) as int &&
        (val==0 <==> r.kept==0)
      })
{
    let mut r=CompactDigits{used:0,p:start,got:false,kept:0,fraction:0,first:0,last:0,head:0,nz:0};
    let mut point=usize::MAX;
    let size=s.decimal_len();
    let ghost sw=s.decimal_view();
    proof {
        assert(words_value(dst@.take(0))==0);
        assert(pow2(0)==1) by(compute);
        if track {
            vstd::arithmetic::power::lemma_pow0(10);
            assert(compact_significant(sw,start as int,start as int)=~=Seq::<u8>::empty());
            assert(digit_cell(Seq::<u8>::empty())==0);
        }
    }
    while r.p<size
      invariant size==s.decimal_view().len()<=100,sw==s.decimal_view(),start<=r.p<=size,N>=16,
        0<=r.fraction<=r.p-start,r.kept<=r.p-start,
        track ==> tracked_cell(compact_significant(sw,start as int,r.p as int),r.kept,r.head,r.nz),
        r.used<N,canonical(dst@,r.used),
        (r.used==0 <==> r.kept==0),
        r.kept>0 ==> r.got && start<=r.first<r.last<=r.p &&
          dec_byte(sw[r.first as int]) && sw[r.first as int]!=b'0',
        compact_span(sw,start as int,r.p as int,if point==usize::MAX {-1}else{point as int},r.fraction as int,r.got),
        forall|j:int|r.used<=j<N ==> #[trigger] dst@[j]==0,
        ({
            let val=words_value(dst@.take(r.used as int));
            val==dec_prefix_value(sw,start as int,r.p as int) &&
            0<=val<pow2(4*(r.kept as nat)) as int &&
            (val==0 <==> r.kept==0)
        }),
      decreases size-r.p
    {
        let c=s.decimal_at(r.p);
        if c==b'.' && point==usize::MAX {
            let ghost end=r.p;
            point=r.p;
            assert forall|j:int|start<=j<end as int+1 implies
              if j==point { (#[trigger] sw[j])==b'.'}else{dec_byte(sw[j])} by {
                if j==end {assert(sw[j]==c);}
            }

            assert(dec_prefix_value(sw,start as int,r.p as int+1)==dec_prefix_value(sw,start as int,r.p as int));
            if track {
                assert(compact_significant(sw,start as int,r.p as int+1)==compact_significant(sw,start as int,r.p as int));
            }
            r.p+=1;
            continue;
        }
        let v=digit(c);
        if v>=10 {
            proof {
                let p=if point==usize::MAX {-1int}else{point as int};
                assert(!dec_byte(c));
                assert(c!=b'.' || p>=0);
            }
            return r;
        }
        r.got=true;
        r.fraction=lexer_fraction_digit(r.fraction,point!=usize::MAX);
        assert(dec_byte(c));
        assert forall|j:int|start<=j<r.p as int+1 implies
          if point!=usize::MAX && j==point { (#[trigger] sw[j])==b'.'}else{dec_byte(sw[j])} by {
            if j==r.p {assert(sw[j]==c);}
        }
        let ghost old_val=words_value(dst@.take(r.used as int));
        let ghost old_count=r.used;
        let ghost old_words=dst@;
        let ghost old_kept=r.kept;
        assert(v==(c as int)-48);
        assert(dec_prefix_value(sw,start as int,r.p as int+1)==10*old_val+v as int);
        if r.kept!=0 || v!=0 {
            let ghost prior_first=r.first;
            if r.kept==0 {
                r.first=lexer_first_nonzero(r.p,r.kept,v);
                assert(r.first==r.p);
            } else {
                assert(r.first==prior_first);
            }
            r.last=r.p+1;
            if track {
                let ghost prev=compact_significant(sw,start as int,r.p as int);
                let ghost old_head=r.head;
                let ghost old_nz=r.nz;
                if r.kept<9 {
                    proof {
                        assert(cell_len(prev)==r.kept);
                        vstd::arithmetic::power::lemma_pow_increases(10,r.kept as nat,8);
                        assert(vstd::arithmetic::power::pow(10,8)==100000000) by(compute);
                        assert(r.head<100000000);
                    }
                    r.head=r.head*10+v;
                }
                if v!=0 {r.nz=r.kept+1;}
                proof {
                    cell_append(prev,v as u8,old_head,old_nz,r.head,r.nz);
                    assert(compact_significant(sw,start as int,r.p as int+1)==prev.push(v as u8));
                }
            }
            let (new,_carry)=append_words(dst,r.used,10,v as u64);
            r.used=new;
            r.kept=lexer_keep_digit(r.kept,100);
            proof {
                let result=dst@.take(new as int);
                let val=words_value(result);
                let bound=pow2(4*(old_kept as nat)) as int;
                assert(_carry==0);
                assert(val==10*old_val+v as int);
                assert(val>0);
                lemma_pow2_adds(4*(old_kept as nat),4);
                assert(pow2(4)==16) by(compute);
                assert(val<16*bound) by(nonlinear_arith)
                    requires 0<=old_val<bound,0<=v<=9,val==10*old_val+v as int;
                if new==old_count && dst@[new as int-1]==0 {
                    let before=old_words.take(old_count as int);
                    let j=(new-1) as nat;
                    let p=word_place(j);
                    assert(before.last()==old_words[old_count as int-1]);
                    value_range(before);
                    assert(old_val>=p);
                    assert(result.last()==0);
                    value_range(result.take(j as int));
                    assert(p*result.last() as int==0) by(nonlinear_arith) requires result.last()==0;
                    assert(val==words_value(result.take(j as int))+p*result.last() as int);
                    assert(false);
                }
                assert(new>0 && canonical(dst@,new));
                if new==N {
                    assert(result.last()==dst@[new as int-1]);
                    value_range(result);
                    lemma_pow2_strictly_increases(4*(r.kept as nat),64*((N-1) as nat));
                    assert(false);
                }
                assert forall|j:int|new<=j<N implies #[trigger] dst@[j]==0 by {
                    assert(j>=old_count && old_words[j]==0 && dst@[j]==old_words[j]);
                }
            }
        }else if track {
            assert(r.kept==0 && c==b'0');
            assert(compact_significant(sw,start as int,r.p as int+1)==compact_significant(sw,start as int,r.p as int));
        }
        r.p+=1;
    }
    r
}

#[inline(always)]
fn compact_scale_numerator<const N:usize>(dst:&mut [u64;N],initial:usize,digits:usize,scale:i64)->(r:Option<usize>)
    requires 16<=N<=i32::MAX as int/64
    ensures
      r.is_none() ==> final(dst)@==old(dst)@,
      r.is_some() ==> ({
        let used=r.unwrap();
        0<used<=N && canonical(final(dst)@,used) &&
          0<words_value(final(dst)@.take(used as int)) &&
          words_value(final(dst)@.take(used as int))==
            words_value(old(dst)@.take(initial as int))*vstd::arithmetic::power::pow(5,scale as nat)
      }),
      ({
        let input=words_value(old(dst)@.take(initial as int));
        0<initial<=N && 0<digits<=100 && 0<scale<=240 &&
          canonical(old(dst)@,initial) && 0<input<pow2(4*(digits as nat)) as int
          ==> r.is_some()
      })
{
    if initial==0 || initial>N || digits==0 || digits>100 || scale<=0 || scale>240 {
        return None;
    }
    if dst[initial-1]==0 {return None;}
    let ghost initial_value=words_value(dst@.take(initial as int));
    let bits=width_words(dst,initial);
    let budget=4*digits;
    proof {
        value_range(dst@.take(initial as int));
        assert(dst@.take(initial as int).last()==dst@[initial as int-1]);
        width_power_nonzero(64*((initial-1) as nat));
        assert(initial_value>0 && bits>0);
    }
    if bits as usize>budget {
        proof {
            if (bits-1) as int>budget {lemma_pow2_strictly_increases(budget as nat,(bits-1) as nat);}
            assert(initial_value>=pow2(budget as nat) as int);
        }
        return None;
    }
    let p=scale as u32;
    let blocks=p/27;
    let singles=p%27;
    let mut b=0u32;
    let mut s=0u32;
    let mut used=initial;
    proof {
        if (bits as usize)<budget {lemma_pow2_strictly_increases(bits as nat,budget as nat);}
        vstd::arithmetic::power::lemma_pow0(5);
        assert(initial_value<pow2(budget as nat) as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(p as int,27);
        assert(27*(blocks as int)+singles as int==p);
    }
    while b<blocks || s<singles
      invariant
        b<=blocks<=8,s<=singles<27,27*(blocks as int)+singles as int==p,
        p==scale,0<p<=240,0<budget<=400,N>=16,0<used<=N,canonical(dst@,used),
        ({
          let v=words_value(dst@.take(used as int));
          v==initial_value*vstd::arithmetic::power::pow(5,(27*b+s) as nat) &&
            0<v<pow2((budget+63*b+3*s) as nat) as int
        }),
      decreases (blocks-b)+(singles-s)
    {
        let block=b<blocks;
        let factor=if block {binary80::FIVE27}else{5u64};
        let ghost old_b=b;
        let ghost old_s=s;
        let ghost original=dst@.take(used as int);
        let ghost old_used=used;
        let ghost old_v=words_value(original);
        let (nn,_carry)=append_words(dst,used,factor,0);
        if block {b+=1;}else{s+=1;}
        used=nn;
        proof {
            let step=if block {27nat}else{1nat};
            let added=if block {63nat}else{3nat};
            let old_cap=pow2((budget+63*old_b+3*old_s) as nat) as int;
            let new_cap=pow2((budget+63*b+3*s) as nat) as int;
            let fcap=pow2(added) as int;
            let product=old_v*(factor as int);
            let value=words_value(dst@.take(used as int));
            binary80::decimal_capacity();
            assert(pow2(63)==0x8000000000000000nat && pow2(3)==8) by(compute);
            assert(vstd::arithmetic::power::pow(5,1)==5) by(compute);
            assert(0<(factor as int)<fcap);
            assert((factor as int)==vstd::arithmetic::power::pow(5,step));
            vstd::arithmetic::power::lemma_pow_adds(5,(27*old_b+old_s) as nat,step);
            let next_power=vstd::arithmetic::power::pow(5,(27*b+s) as nat);
            let prev_power=vstd::arithmetic::power::pow(5,(27*old_b+old_s) as nat);
            assert(product==initial_value*next_power) by(nonlinear_arith)
              requires product==old_v*(factor as int),old_v==initial_value*prev_power,next_power==prev_power*(factor as int);
            lemma_pow2_adds((budget+63*old_b+3*old_s) as nat,added);
            assert(new_cap==old_cap*fcap);
            assert(0<product<new_cap) by(nonlinear_arith)
              requires 0<old_v<old_cap,0<(factor as int)<fcap,new_cap==old_cap*fcap,product==old_v*(factor as int);
            lemma_pow2_strictly_increases((budget+63*b+3*s) as nat,64*(N as nat));
            let out=dst@.take(used as int);
            value_range(out);
            if _carry!=0 {
                assert(used==N);
                width_power_nonzero(64*(N as nat));
                assert(product>=word_place(N as nat)) by(nonlinear_arith)
                    requires product==value+word_place(N as nat)*(_carry as int),value>=0,
                       word_place(N as nat)>0,_carry>0;
                assert(false);
            }
            assert(value==product);
            if used==old_used && dst@[used as int-1]==0 {
                let top=(used-1) as nat;
                let place=word_place(top);
                assert(original.last()!=0);
                value_range(original);
                assert(old_v>=place);
                assert(product>=old_v) by(nonlinear_arith)
                    requires product==old_v*(factor as int),old_v>0,factor>=1;
                assert(out.last()==0);
                value_range(out.take(top as int));
                assert(place*out.last() as int==0) by(nonlinear_arith) requires out.last()==0;
                assert(value==words_value(out.take(top as int))+place*out.last() as int);
                assert(false);
            }
            assert(canonical(dst@,used));
        }
    }
    Some(used)
}

spec fn compact_head_model(s:Seq<u8>,start:usize,neg:bool)->bool {
    exists|i:int|0<=i<=s.len() &&
      (forall|j:int|0<=j<i ==> leading_space(#[trigger] s[j])) &&
      (i==s.len() || !leading_space(#[trigger] s[i])) &&
      start==i+(if i<s.len() && (s[i]==b'+' || s[i]==b'-') {1int}else{0int}) &&
      neg==(i<s.len() && s[i]==b'-')
}

#[inline(always)]
fn compact_decimal_head(s:&CompactSource<'_>)->(r:(usize,bool))
    ensures r.0<=s.decimal_view().len(),compact_head_model(s.decimal_view(),r.0,r.1)
{
    let len=s.decimal_len();
    let mut i=0usize;
    while i<len && space(s.decimal_at(i))
      invariant i<=len==s.decimal_view().len(),
        forall|j:int|0<=j<i ==> leading_space(#[trigger] s.decimal_view()[j]),
      decreases len-i
    {
        assert(leading_space(s.decimal_view()[i as int]));
        i+=1;
    }
    let c=if i<len {s.decimal_at(i)}else{0};
    let first=if c==b'-' || c==b'+' {i+1}else{i};
    let neg=c==b'-';
    proof {
        assert(exists|j:int|0<=j<=s.decimal_view().len() &&
          (forall|k:int|0<=k<j ==> leading_space(#[trigger] s.decimal_view()[k])) &&
          (j==s.decimal_view().len() || !leading_space(#[trigger] s.decimal_view()[j])) &&
          first==j+(if j<s.decimal_view().len()&&(s.decimal_view()[j]==b'+'||s.decimal_view()[j]==b'-'){1int}else{0int}) &&
          neg==(j<s.decimal_view().len()&&s.decimal_view()[j]==b'-')) by {let j=i as int;};
    }
    (first,neg)
}

spec fn compact_exp_model(s:Seq<u8>,mark:usize,k:usize,e:i64,ok:bool,strict:bool)->bool {
    if mark>=s.len() || ascii_lower(s[mark as int])!=b'e' {
        k==mark && e==0 && ok
    }else{
        let sign=mark as int+1;
        let minus=sign<s.len() && s[sign]==b'-';
        let first=sign+(if minus || sign<s.len() && s[sign]==b'+' {1int}else{0int});
        if k==mark {
            e==0 && ok==!strict && (first==s.len() || !dec_byte(s[first]))
        }else{
            let full=mag_value(s,first,k as int);
            let capped=if full>0x100000000int {0x100000000int}else{full};
            first<k<=s.len() && ok &&
              (forall|i:int|first<=i<k ==> dec_byte(#[trigger] s[i])) &&
              (k==s.len() || !dec_byte(s[k as int])) &&
              e==(if minus {-capped}else{capped})
        }
    }
}

#[inline(never)]
fn compact_exp_digits(s:&CompactSource<'_>,start:usize)->(r:(i64,usize))
    requires start<=s.decimal_view().len()
    ensures start<=r.1<=s.decimal_view().len(),0<=r.0<=0x100000000i64,
      r.1<s.decimal_view().len() ==> !dec_byte(s.decimal_view()[r.1 as int]),
      forall|i:int|start<=i<r.1 ==> dec_byte(#[trigger] s.decimal_view()[i]),
      r.0==if mag_value(s.decimal_view(),start as int,r.1 as int)>0x100000000int
         {0x100000000int}else{mag_value(s.decimal_view(),start as int,r.1 as int)}
{
    let len=s.decimal_len();
    let mut i=start;
    let mut value=0i64;
    while i<len
      invariant start<=i<=len==s.decimal_view().len(),0<=value<=0x100000000i64,
        forall|j:int|start<=j<i ==> dec_byte(#[trigger] s.decimal_view()[j]),
        mag_value(s.decimal_view(),start as int,i as int)>=0,
        value==if mag_value(s.decimal_view(),start as int,i as int)>0x100000000int
           {0x100000000int}else{mag_value(s.decimal_view(),start as int,i as int)},
      decreases len-i
    {
        let c=s.decimal_at(i);
        let d=digit(c);
        if d>=10 {return (value,i);}
        assert(dec_byte(c));
        let ghost prev=mag_value(s.decimal_view(),start as int,i as int);
        assert(mag_value(s.decimal_view(),start as int,i as int+1)==10*prev+d);
        let next=10*value+d as i64;
        value=if next>0x100000000i64 {0x100000000i64}else{next};
        i+=1;
    }
    (value,i)
}

#[inline(always)]
fn compact_signed_exp(s:&CompactSource<'_>,mark:usize,strict:bool)->(r:(usize,i64,bool))
    requires mark<=s.decimal_view().len(),s.decimal_view().len()<=100
    ensures mark<=r.0<=s.decimal_view().len(),-0x100000000i64<=r.1<=0x100000000i64,
       compact_exp_model(s.decimal_view(),mark,r.0,r.1,r.2,strict)
{
    let len=s.decimal_len();
    if mark>=len || lower(s.decimal_at(mark))!=b'e' {return (mark,0,true);}
    let sign=mark+1;
    let c=if sign<len {s.decimal_at(sign)}else{0};
    let minus=c==b'-';
    let first=if minus || c==b'+' {sign+1}else{sign};
    let (v,end)=compact_exp_digits(s,first);
    if end==first {(mark,0,!strict)}
    else {(end,if minus {-v}else{v},true)}
}


/// The one-word decimal front shares the lexical model with the compact ratio path.
#[cfg(not(velc_fp_exact_ieee))]
#[inline(always)]
fn compact_word80(src: &CompactSource<'_>, strict: bool) -> (r: Option<(u64, i64, usize, bool)>)
    requires src.decimal_view().len() <= 100,
    ensures r.is_some() ==> {
        let (word, scale, end, negative) = r.unwrap();
        let s = src.decimal_view();
        exists|start: usize, stop: usize, dot: int, frac: int, exp: i64|
            start < stop <= end <= s.len() &&
            #[trigger] compact_head_model(s, start, negative) &&
            #[trigger] compact_span(s, start as int, stop as int, dot, frac, true) &&
            #[trigger] compact_exp_model(s, stop, end, exp, true, strict) &&
            word == dec_prefix_value(s, start as int, stop as int) && scale == exp as int-frac
    },
{
    let size = src.decimal_len();
    let (start, negative) = compact_decimal_head(src);
    if start < size && src.decimal_at(start) == b'0' && start + 1 < size
        && lower(src.decimal_at(start + 1)) == b'x' { return None; }
    let ghost s = src.decimal_view();
    let mut i = start;
    let mut word = 0u64;
    let mut kept = 0u32;
    let mut frac = 0i64;
    let mut point = false;
    let ghost mut dot = -1int;
    let mut got = false;
    proof { lemma_pow0(10); assert(pow(10,19) == 10000000000000000000) by(compute); }
    while i < size
        invariant start <= i <= size == s.len() <= 100, s == src.decimal_view(),
            compact_head_model(s, start, negative),
            compact_span(s, start as int, i as int, dot, frac as int, got),
            point == (dot >= 0), 0 <= frac <= i-start,
            word == dec_prefix_value(s, start as int, i as int),
            kept <= 19, (kept == 0) == (word == 0), word < pow(10,kept as nat),
            pow(10,19) == 10000000000000000000,
        decreases size-i,
    {
        let c = src.decimal_at(i);
        if c == b'.' && !point {
            point = true;
            proof { dot = i as int; }
            assert forall|j:int| start <= j <= i implies
                if j == dot { (#[trigger] s[j]) == b'.' } else { dec_byte(s[j]) } by {
                if j == i { assert(s[j] == c); }
            };
            assert(dec_prefix_value(s,start as int,i as int+1) == dec_prefix_value(s,start as int,i as int));
        } else {
            let d = digit(c);
            if d >= 10 { break; }
            got = true;
            frac = lexer_fraction_digit(frac, point);
            assert forall|j:int| start <= j <= i implies
                if j == dot { (#[trigger] s[j]) == b'.' } else { dec_byte(s[j]) } by {
                if j == i { assert(dec_byte(s[j])); }
            };
            let ghost prior = word as int;
            if word != 0 || d != 0 {
                if kept == 19 { return None; }
                proof {
                    let p = pow(10, kept as nat);
                    lemma_pow1(10);
                    lemma_pow_adds(10, kept as nat, 1);
                    if kept+1 < 19 { lemma_pow_increases(10, kept as nat+1, 19); }
                    assert(word*10+d < 10*p) by(nonlinear_arith) requires word < p, d < 10;
                }
                word = word * 10 + d as u64;
                kept += 1;
            }
            assert(dec_prefix_value(s, start as int, i as int+1) == 10*prior+d);
        }
        i += 1;
    }
    let (end, exp, ok) = compact_signed_exp(src, i, strict);
    if !got || !ok { return None; }
    let scale = exp-frac;
    proof {
        assert(exists|a: usize, b: usize, p: int, f: int, e: i64|
            a < b <= end <= s.len() &&
            #[trigger] compact_head_model(s, a, negative) &&
            #[trigger] compact_span(s, a as int, b as int, p, f, true) &&
            #[trigger] compact_exp_model(s, b, end, e, true, strict) &&
            word == dec_prefix_value(s, a as int, b as int) && scale == e as int-f) by {
            let (a,b,p,f,e)=(start,i,dot,frac as int,exp);
        };
    }
    Some((word, scale, end, negative))
}

struct CompactShortcut {
    word:u32,
    factor:u32,
    operation:u32,
}

spec fn compact_shortcut_selected(kept:usize,nz:usize,scale:i64)->bool {
    (scale==0 && kept<10) ||
        (nz<9 && nz<=kept as int+scale as int && kept as int+(scale as int)<18)
}

spec fn compact_shortcut_matches(r:CompactShortcut,kept:usize,nz:usize,head:u32,scale:i64)->bool {
    0<r.word<1000000000 && 0<r.factor<=100000000 && r.operation<=2 &&
    compact_shortcut_selected(kept,nz,scale) &&
    if scale==0 && kept<10 {r.word==head && r.factor==1 && r.operation==0}
    else {
        let rp=kept as int+scale as int;
        let delta=rp-9;
        r.word as int==(head as int)*vstd::arithmetic::power::pow(10,if kept<9 {(9-kept) as nat}else{0}) &&
          r.factor==vstd::arithmetic::power::pow(10,if delta<0 {(-delta) as nat}else{delta as nat}) &&
          r.operation==(if delta<0 {1u32}else if delta>0 {2u32}else{0u32})
    }
}

#[inline(always)]
fn compact_shortcut(kept:usize,nz:usize,head:u32,scale:i64)->(r:Option<CompactShortcut>)
    requires 0<nz<=kept<=100,-240<=scale<=240,
        0<(head as int)<vstd::arithmetic::power::pow(10,if kept<9 {kept as nat}else{9})
    ensures r.is_some()==compact_shortcut_selected(kept,nz,scale),
        r.is_some() ==> compact_shortcut_matches(r.unwrap(),kept,nz,head,scale)
{
    assert(vstd::arithmetic::power::pow(10,0)==1 && vstd::arithmetic::power::pow(10,9)==1000000000) by(compute);
    proof {
        let k=if kept<9 {kept as nat}else{9nat};
        if k<9 {vstd::arithmetic::power::lemma_pow_increases(10,k,9);}
    }
    if scale==0 && kept<10 {
        return Some(CompactShortcut{word:head,factor:1,operation:0});
    }
    let rp=kept as i64+scale;
    if nz>=9 || nz as i64>rp || rp>=18 {return None;}
    let pad=if kept<9 {pow10_cell((9-kept) as u32)}else{1};
    proof {
        if kept<9 {
            vstd::arithmetic::power::lemma_pow_adds(10,kept as nat,(9-kept) as nat);
            vstd::arithmetic::power::lemma_pow_positive(10,(9-kept) as nat);
        }
        let cap=vstd::arithmetic::power::pow(10,if kept<9 {kept as nat}else{9nat});
        assert(cap*(pad as int)==1000000000);
        assert(0<(head as int)*(pad as int)<1000000000) by(nonlinear_arith)
            requires 0<(head as int)<cap,pad>0,cap*(pad as int)==1000000000;
    }
    let delta=rp-9;
    let power=if delta<0 {(-delta) as u32}else{delta as u32};
    let factor=pow10_cell(power);
    proof {
        if power<8 {vstd::arithmetic::power::lemma_pow_increases(10,power as nat,8);}
        vstd::arithmetic::power::lemma_pow_positive(10,power as nat);
        assert(vstd::arithmetic::power::pow(10,8)==100000000) by(compute);
    }
    Some(CompactShortcut{word:head*pad,factor,operation:if delta<0{1}else if delta>0{2}else{0}})
}

type CompactShortWitness=(usize,usize,i64,i64,i64,usize,u32,usize);
enum Compact80Plan {
    Other,
    Fallback,
    Invalid(i32),
    Zero{negative:bool,end:usize,_witness:Ghost<(usize,usize,i64,i64,i64)>},
    Short{negative:bool,end:usize,cell:CompactShortcut,
        _cell_witness:Ghost<CompactShortWitness>},
    Ready{
        negative:bool,end:usize,e:i32,q:u64,tail:u64,
        _witness:Ghost<(usize,usize,i64,i64,i64)>
    }
}

#[inline(never)]
fn compact_binary80_plan(src:CompactSource<'_>,strict:bool,track:bool,min_scale:i64)->(r:Compact80Plan)
    requires src.decimal_view().len()<=100,-315<=min_scale<=-240
    ensures match r {
        Compact80Plan::Ready{negative,end,e,q,tail,_witness} => {
            let (start,mantissa_end,fraction,exp,scale)=_witness@;
            let image=src.decimal_view();
            let v=dec_prefix_value(image,start as int,mantissa_end as int);
            let a=v*vstd::arithmetic::power::pow(5,if scale>0 {scale as nat}else{0});
            let d=vstd::arithmetic::power::pow(5,if scale<0 {(-scale) as nat}else{0});
            let floor=e as int-scale as int;
            let x=sig63_a(a,floor);
            let y=sig63_d(d,floor);
            v>0 && d>0 && min_scale<=scale<=240 && scale==exp as int-fraction as int &&
              -1265<=e<=1264 && tail<=3 &&
              start<mantissa_end<=end<=image.len() && compact_head_model(image,start,negative) &&
              compact_exp_model(image,mantissa_end,end,exp,true,strict) &&
              (exists|dot:int| #[trigger] compact_span(image,start as int,mantissa_end as int,dot,fraction as int,true)) &&
              ratio_ge(a,d,floor) && !ratio_ge(a,d,floor+1) &&
              q==x/y && q>=0x8000000000000000u64 && tail==residual_cell(x%y,y,false)
        },
        Compact80Plan::Zero{negative,end,_witness} => {
            let (start,mantissa_end,fraction,exp,scale)=_witness@;
            let image=src.decimal_view();
            dec_prefix_value(image,start as int,mantissa_end as int)==0 &&
              min_scale<=scale<=240 && scale==exp as int-fraction as int &&
              start<mantissa_end<=end<=image.len() && compact_head_model(image,start,negative) &&
              compact_exp_model(image,mantissa_end,end,exp,true,strict) &&
              (exists|dot:int| #[trigger] compact_span(image,start as int,mantissa_end as int,dot,fraction as int,true))
        },
        Compact80Plan::Short{negative,end,cell,_cell_witness} => {
            let (start,mantissa_end,fraction,exp,scale,kept,head,nz)=_cell_witness@;
            let image=src.decimal_view();
            track && start<mantissa_end<=end<=image.len() &&
              compact_head_model(image,start,negative) &&
              compact_exp_model(image,mantissa_end,end,exp,true,strict) &&
              scale==exp as int-fraction as int && -240<=scale<=240 &&
              tracked_cell(compact_significant(image,start as int,mantissa_end as int),kept,head,nz) &&
              compact_shortcut_matches(cell,kept,nz,head,scale)
        },
        Compact80Plan::Invalid(e) => e==0 || e==22,
        _ => true
    }
{
    let (start,negative)=compact_decimal_head(&src);
    let len=src.decimal_len();
    if start==len {return Compact80Plan::Other;}
    let c=src.decimal_at(start);
    if digit(c)>=10 && c!=b'.' {return Compact80Plan::Other;}
    if c==b'0' && start+1<len && lower(src.decimal_at(start+1))==b'x' {
        return Compact80Plan::Other;
    }
    let mut n=[0u64;16];
    let digits=compact_prefix(src,start,&mut n,track);
    if !digits.got {return Compact80Plan::Invalid(22);}
    let (end,exp,ok)=compact_signed_exp(&src,digits.p,strict);
    if !ok {return Compact80Plan::Invalid(0);}
    let scale=exp-digits.fraction;
    if !(min_scale<=scale && scale<=240) {return Compact80Plan::Fallback;}
    if digits.used==0 {
        proof {
            let image=src.decimal_view();
            assert(words_value(n@.take(0))==0);
            assert(start<digits.p<=end<=image.len());
            assert(compact_exp_model(image,digits.p,end,exp,true,strict));
            assert(exists|dot:int| #[trigger] compact_span(image,start as int,digits.p as int,dot,digits.fraction as int,true));
        }
        return Compact80Plan::Zero{negative,end,_witness:Ghost((start,digits.p,digits.fraction,exp,scale))};
    }
    let short=if track && scale>=-240 {compact_shortcut(digits.kept,digits.nz,digits.head,scale)}else{None};
    if let Some(cell)=short {
        return Compact80Plan::Short{negative,end,cell,_cell_witness:Ghost((
            start,digits.p,digits.fraction,exp,scale,digits.kept,digits.head,digits.nz))};
    }
    let ghost v=words_value(n@.take(digits.used as int));
    let used=if scale>0 {
        match compact_scale_numerator(&mut n,digits.used,digits.kept,scale) {
            Some(used)=>{
                assert(words_value(n@.take(used as int))==v*vstd::arithmetic::power::pow(5,scale as nat));
                used
            }
            None=>{assert(false);return Compact80Plan::Fallback;}
        }
    }else{
        proof {vstd::arithmetic::power::lemma_pow0(5);}
        digits.used
    };
    let mut den=[0u64;16];
    let dn=compact_pow5(&mut den,scale);
    let (_floor,e,cells)=reference80_cells(&n,used,&den,dn,scale as i32,16383,false);
    proof {
        vstd::arithmetic::power::lemma_pow0(5);
        let a=v*vstd::arithmetic::power::pow(5,if scale>0 {scale as nat}else{0});
        let d=vstd::arithmetic::power::pow(5,if scale<0 {(-scale) as nat}else{0});
        assert(words_value(n@.take(used as int))==a) by {
            if scale>0 {
                assert(a==v*vstd::arithmetic::power::pow(5,scale as nat));
                assert(words_value(n@.take(used as int))==v*vstd::arithmetic::power::pow(5,scale as nat));
            }else{
                assert(used==digits.used && words_value(n@.take(used as int))==v);
                let one=vstd::arithmetic::power::pow(5,0);
                vstd::arithmetic::power::lemma_pow0(5);
                assert(a==v*one);
                assert(a==v) by(nonlinear_arith) requires a==v*one,one==1;
            }
        }
        assert(words_value(den@.take(dn as int))==d);
        assert(e as int==_floor as int+scale as int);
        assert(cells.is_some());
    }
    if let Some((q,tail))=cells {
        proof {
            let image=src.decimal_view();
            assert(scale==exp as int-digits.fraction as int);
            assert(e as int-scale as int==_floor);
            let num=v*vstd::arithmetic::power::pow(5,if scale>0 {scale as nat}else{0});
            let deno=vstd::arithmetic::power::pow(5,if scale<0 {(-scale) as nat}else{0});
            let x=sig63_a(num,_floor as int);
            let y=sig63_d(deno,_floor as int);
            assert(v==dec_prefix_value(image,start as int,digits.p as int));
            assert(v>0 && deno>0);
            assert(start<digits.p<=end<=image.len());
            assert(compact_head_model(image,start,negative));
            assert(compact_exp_model(image,digits.p,end,exp,true,strict));
            assert(exists|dot:int| #[trigger] compact_span(image,start as int,digits.p as int,dot,digits.fraction as int,true));
            assert(ratio_ge(num,deno,_floor as int) && !ratio_ge(num,deno,_floor as int+1));
            // For the extra negative scales, use the denominator's actual bit bound.
            if scale < -240 && _floor < -950 {
                let cap=(1-3*(scale as int)) as nat;
                let k=(-(_floor as int)-1) as nat;
                assert(deno<pow2(cap) as int);
                lemma_pow2_strictly_increases(cap,k);
                let p=pow2(k) as int;
                assert(num==v && num>0);
                assert(num*p>=deno) by(nonlinear_arith) requires num>0,0<deno<p;
                assert(false);
            }
            assert(-1265<=e<=1264);
            assert(q==x/y && q>=0x8000000000000000u64 && tail==residual_cell(x%y,y,false));
            assert(tail<=3);
        }
        let ghost w=(start,digits.p,digits.fraction,exp,scale);
        // The contract in its own terms. Without this the proof depends on what else is in the file.
        proof {
            let image=src.decimal_view();
            let a=dec_prefix_value(image,start as int,digits.p as int)*vstd::arithmetic::power::pow(5,if scale>0 {scale as nat}else{0});
            let d=vstd::arithmetic::power::pow(5,if scale<0 {(-scale) as nat}else{0});
            let floor=e as int-scale as int;
            let x=sig63_a(a,floor);
            let y=sig63_d(d,floor);
            assert(floor==_floor as int);
            assert(ratio_ge(a,d,floor) && !ratio_ge(a,d,floor+1));
            assert(q==x/y);
            assert(tail==residual_cell(x%y,y,false));
            assert(w.0==start && w.1==digits.p && w.2==digits.fraction && w.3==exp && w.4==scale);
        }
        Compact80Plan::Ready{negative,end,e,q,tail,_witness:Ghost(w)}
    }else{
        Compact80Plan::Fallback
    }
}

}
#[derive(Clone)]
struct Big<const N: usize = LIMBS> {
    d: [u64; N],
    n: usize,
}
impl<const N: usize> Big<N> {
    const fn zero() -> Self {
        Self { d: [0; N], n: 0 }
    }
    fn word(&self, i: usize) -> u64 {
        self.d.get(i).copied().unwrap_or(0)
    }
    fn set(&mut self, i: usize, x: u64) {
        if let Some(d) = self.d.get_mut(i) {
            *d = x;
        }
    }
    // Share repeated limb loops in the fallback instead of duplicating them at each cut.
    #[inline(never)]
    fn append(&mut self, base: u64, d: u64) {
        self.n = append_words(&mut self.d, self.n, base, d).0;
    }
    fn cut_bits(&self, k: usize) -> (bool, bool) {
        cut_words(&self.d, k)
    }
    fn significant(&self) -> u32 {
        self.bits() as u32 - low_bit(&self.d, self.n)
    }
    #[inline(never)]
    fn divide_five(&mut self) -> u64 {
        let (n, rem) = divide_and_trim_five(&mut self.d, self.n);
        self.n = n;
        rem
    }
    fn power_of_two(&self) -> bool {
        self.significant() == 1
    }
    fn bits(&self) -> i32 {
        width_words(&self.d, self.n)
    }
    fn ratio_floor(&self, b: &Self) -> i32 {
        ratio_floor_words(&self.d, self.n, &b.d, b.n)
    }
    #[inline(never)]
    fn cmp(&self, b: &Self) -> i32 {
        compare_words(&self.d, self.n, &b.d, b.n)
    }
    #[inline(never)]
    fn shift(&self, s: i32) -> Self {
        let mut z = Self::zero();
        if self.n != 0 && s >= 0 {
            z.n = shift_words(&self.d, self.n, &mut z.d, s as u32);
        }
        z
    }
    #[inline(never)]
    fn sub(&mut self, b: &Self) {
        self.n = subtract_and_trim(&mut self.d, &b.d, self.n).0;
    }
    fn div_small_quot(&mut self, b: &Self) -> u64 {
        let (used, q) = divide_small_words(&mut self.d, self.n, &b.d, b.n);
        self.n = used;
        q
    }
}
trait Units {
    fn compact_source(&self) -> CompactSource<'_>;
    fn len_units(&self) -> usize;
    fn get_byte(&self, i: usize) -> u8;
    fn match_prefix(&self, start: usize, word: &[u8]) -> usize;
    fn exponent_of(&self, start: usize) -> (i64, usize);
    fn section(&self, start: usize, end: usize) -> &Self;
}
impl Units for [u8] {
    #[inline(always)]
    fn compact_source(&self) -> CompactSource<'_> {
        CompactSource::Bytes(self)
    }
    #[inline(always)]
    fn len_units(&self) -> usize {
        self.len()
    }
    #[inline(always)]
    fn get_byte(&self, i: usize) -> u8 {
        self.get(i).copied().unwrap_or(0)
    }
    #[inline(always)]
    fn match_prefix(&self, start: usize, word: &[u8]) -> usize {
        prefix(self, start, word)
    }
    #[inline(always)]
    fn exponent_of(&self, start: usize) -> (i64, usize) {
        exponent_digits(self, start)
    }
    #[inline(always)]
    fn section(&self, start: usize, end: usize) -> &Self {
        self.get(start..end).unwrap_or(&[])
    }
}
#[inline(always)]
fn at(a: &(impl Units + ?Sized), i: usize) -> u8 {
    a.get_byte(i)
}
verus! {
// Sharing `lower` with this scanner grows the x86-64 object.
#[inline(always)]
fn lc(a: u8) -> (r: u8)
    ensures r == ascii_lower(a),
{
    a.to_ascii_lowercase()
}
}
#[inline(never)]
fn exp(s: &(impl Units + ?Sized), i: usize) -> (i64, usize) {
    let mut j = i + 1;
    let negative = at(s, j) == b'-';
    if matches!(at(s, j), b'-' | b'+') {
        j += 1;
    }
    let start = j;
    let (x, end) = s.exponent_of(start);
    if end == start {
        (0, i)
    } else {
        (if negative { -x } else { x }, end)
    }
}
#[allow(clippy::large_enum_variant)] // Bounded stack storage; no allocator dependency.
enum Parsed<const N: usize = LIMBS> {
    Invalid(i32),
    Inf(bool, usize),
    Nan(usize),
    Num(Num<N>),
}
verus! {

// The two numbers of `numeric` fit into its LIMBS words.
proof fn powers_under(m:nat)
    ensures pow(5,3*m)<=pow2(7*m), pow(10,3*m)<=pow2(10*m)
    decreases m
{
    if m==0 {
        assert(pow(5,0)==1 && pow(10,0)==1) by {reveal(pow);}
        assert(pow2(0)==1) by(compute);
    } else {
        let k=(m-1) as nat;
        powers_under(k);
        lemma_pow_adds(5,3*k,3);
        lemma_pow_adds(10,3*k,3);
        assert(pow(5,3)==125 && pow(10,3)==1000) by {reveal_with_fuel(pow,4);}
        lemma_pow2_adds(7*k,7);
        lemma_pow2_adds(10*k,10);
        assert(pow2(7)==128 && pow2(10)==1024) by(compute);
        let (a,b,c,d)=(pow(5,3*k),pow2(7*k) as int,pow(10,3*k),pow2(10*k) as int);
        lemma_pow_positive(5,3*k);
        lemma_pow_positive(10,3*k);
        assert(a*125<=b*128) by(nonlinear_arith) requires 0<a<=b;
        assert(c*1000<=d*1024) by(nonlinear_arith) requires 0<c<=d;
        assert(3*k+3==3*m && 7*k+7==7*m && 10*k+10==10*m);
    }
}
proof fn doubled(x:int,i:nat,j:nat,cap:nat)
    requires 0<=x<=pow2(i), i+j<cap
    ensures x*pow2(j)<pow2(cap)
{
    lemma_pow2_adds(i,j);
    lemma_pow2_strictly_increases(i+j,cap);
    width_power_nonzero(j);
    assert(x*pow2(j)<=pow2(i)*pow2(j)) by(nonlinear_arith) requires 0<=x<=pow2(i),pow2(j)>0;
}
/// `n` is what the scanner keeps of a decimal number, whose first digit is before 10^`place`,
/// `a`/`d` its value without 2^`scale`, `e` its binary exponent and `sub` the exponent of the
/// lowest bit of the format. Then `a` and `d`, moved by `shift` as `numeric` does it, and the
/// second one with the 64 bits of the guard behind it stay below 2^4608. Without
/// `e>=sub-2` the second one does not.
proof fn numbers_fit(n:int,digits:nat,scale:int,e:int,sub:int,frac:int)
    requires
        0<n<pow(10,digits), digits<=DEC, -349<=digits+scale<=311,
        0<frac<=52,
        e>=sub-2,
        ({
            let a=n*pow(5,if scale>0 {scale as nat} else {0});
            let d=pow(5,if scale<0 {(-scale) as nat} else {0});
            ratio_ge(a,d,e-scale) && !ratio_ge(a,d,e-scale+1)
        }),
    ensures ({
        let a=n*pow(5,if scale>0 {scale as nat} else {0});
        let d=pow(5,if scale<0 {(-scale) as nat} else {0});
        let quant=if e-frac>sub {e-frac} else {sub};
        let shift=scale-quant;
        &&& a*2<word_place(LIMBS as nat)
        &&& shift>=0 ==> a*pow2(shift as nat)<word_place(LIMBS as nat)
        &&& shift>=0 ==> d*pow2(64)<word_place(LIMBS as nat)
        &&& shift<0 ==> d*pow2((-shift) as nat)*pow2(64)<word_place(LIMBS as nat)
    })
{
    let up=if scale>0 {scale as nat} else {0};
    let down=if scale<0 {(-scale) as nat} else {0};
    let (a,d)=(n*pow(5,up),pow(5,down));
    let cap=4608nat;
    assert(word_place(LIMBS as nat)==pow2(cap));
    // The numerator is below 10^1200 and the denominator at most 5^1549.
    lemma_pow_positive(5,up);
    lemma_pow_positive(5,down);
    lemma_pow_positive(10,up);
    let ten=pow(10,digits);
    assert(pow(5,up)<=pow(10,up)) by {
        assert(pow(10,up)==pow(5,up)*pow(2,up)) by {lemma_pow_distributes(5,2,up);}
        lemma_pow_positive(2,up);
        let (x,y)=(pow(5,up),pow(2,up));
        assert(x<=x*y) by(nonlinear_arith) requires x>0,y>0;
    }
    lemma_pow_adds(10,digits,up);
    let (f,t)=(pow(5,up),pow(10,up));
    assert(0<n*f<=ten*t) by(nonlinear_arith) requires 0<n<ten,0<f<=t;
    lemma_pow_increases(10,digits+up,1200);
    powers_under(400);
    assert(0<a<=pow2(4000));
    lemma_pow_increases(5,down,1551);
    powers_under(517);
    assert(0<d<=pow2(3619));
    doubled(a,4000,1,cap);
    assert(pow2(1)==2) by(compute);
    doubled(d,3619,64,cap);
    let quant=if e-frac>sub {e-frac} else {sub};
    let shift=scale-quant;
    let k=e-scale;
    if shift>=0 {
        // The quotient is below 2^(frac+1), so the numerator is below the denominator times that.
        assert(shift<=frac-k);
        let top=(frac+1) as nat;
        let s=pow2(shift as nat) as int;
        width_power_nonzero(shift as nat);
        doubled(d,3619,top,cap);
        if k+1>=0 {
            let r=pow2((k+1) as nat) as int;
            assert(a<d*r);
            assert(a*s<d*r*s) by(nonlinear_arith) requires a<d*r,s>0;
            lemma_pow2_adds((k+1) as nat,shift as nat);
            power_order((k+1+shift) as nat,top);
            let z=pow2(top) as int;
            assert(d*r*s<=d*z) by(nonlinear_arith) requires d>0,r*s<=z;
        } else {
            let r=pow2((-k-1) as nat) as int;
            assert(a*r<d);
            assert(shift<=frac+1+(-k-1));
            lemma_pow2_adds((-k-1) as nat,top);
            power_order(shift as nat,((-k-1)+top) as nat);
            let z=pow2(top) as int;
            assert(a*s<=a*(r*z)) by(nonlinear_arith) requires a>0,s<=r*z;
            assert(a*(r*z)<=d*z) by(nonlinear_arith) requires a*r<d,z>=0;
        }
    } else {
        // The quotient is at least a quarter.
        let m=(-shift) as nat;
        let s=pow2(m) as int;
        assert(m<=k+2);
        assert(pow2(2)==4) by(compute);
        lemma_pow2_adds(4000,2);
        lemma_pow2_adds(3619,1);
        lemma_pow2_adds(4002,64);
        lemma_pow2_strictly_increases(4066,cap);
        lemma_pow2_strictly_increases(3620,4002);
        assert(d*s<=pow2(4002)) by {
            if k>=0 {
                let r=pow2(k as nat) as int;
                assert(d*r<=a);
                lemma_pow2_adds(k as nat,2);
                power_order(m,(k+2) as nat);
                assert(d*s<=4*(d*r)) by(nonlinear_arith) requires d>0,s<=r*4;
            } else {
                power_order(m,1);
                assert(d*s<=d*2) by(nonlinear_arith) requires d>0,s<=2;
            }
        }
        let g=pow2(64) as int;
        width_power_nonzero(64);
        let w=pow2(4002) as int;
        assert(d*s*g<=w*g) by(nonlinear_arith) requires d*s<=w,g>0;
    }
}
proof fn power_order(i:nat,j:nat)
    requires i<=j
    ensures pow2(i)<=pow2(j)
{
    if i<j {lemma_pow2_strictly_increases(i,j);}
}
// Whether a number with the binary exponent e is below a quarter of the lowest bit.
#[inline(always)]
fn below_quarter(e:i32,sub:i64)->(r:bool)
    ensures r==(e<sub-2)
{e as i64+2<sub}

// These are the live scanner's hex counters. After it skips insignificant
// leading zeroes, retained + removed counts every remaining nibble, and
// fraction counts all fraction nibbles (even leading zeroes). Their
// difference is the signed distance from the first significant nibble to the
// radix point. This tests the exponent *before* first-word normalization.
#[cfg(not(velc_fp_exact_ieee))]
#[inline(always)]
fn hex_early_underflow(p:i64,kept:usize,removed:i64,fraction:i64,end:usize,complete:bool,sticky:bool)
    ->(selected:bool)
    ensures selected <==> complete && !sticky && end<=4096 &&
        -1000000<=p<=1000000 && 0<kept<=64 && 0<=removed<=64 &&
        kept as int+removed<=64 && 0<=fraction<=4096 &&
        p as int+4*(kept as int+removed-fraction)-32 < -16573
{
    if !complete || sticky || end>4096 || p < -1000000 || p>1000000
        || kept==0 || kept>64 || removed<0 || removed>64
        || fraction<0 || fraction>4096 {
        return false;
    }
    let significant=kept as i64+removed;
    if significant>64 { return false; }
    let rp=significant-fraction;
    p+4*rp-32 < -16573
}

}

struct Num<const N: usize = LIMBS> {
    n: Big<N>,
    negative: bool,
    end: usize,
    scale: i64,
    sticky: bool,
    hex: bool,
    /// For `scanf`, where errno is that of musl: M105, M106 and M107 are not repaired.
    scan: bool,
    #[cfg(not(velc_fp_exact_ieee))]
    hex_early: bool,
    digits: usize,
    first: usize,
    last: usize,
}
fn parse<const N: usize, const DEC_LIMIT: usize, const BUILD_DECIMAL: bool>(
    s: &(impl Units + ?Sized),
    strict: bool,
) -> Parsed<N> {
    let mut p = 0;
    while space(at(s, p)) {
        p += 1;
    }
    let negative = at(s, p) == b'-';
    if matches!(at(s, p), b'+' | b'-') {
        p += 1;
    }
    let inf = s.match_prefix(p, b"infinity");
    if strict_infinity(strict, inf) {
        return Parsed::Invalid(22);
    }
    if inf >= 3 {
        return Parsed::Inf(negative, p + if inf == 8 { 8 } else { 3 });
    }
    if s.match_prefix(p, b"nan") == 3 {
        let mut end = p + 3;
        if at(s, end) == b'(' {
            let mut j = end + 1;
            while at(s, j).is_ascii_alphanumeric() || at(s, j) == b'_' {
                j += 1;
            }
            if at(s, j) == b')' {
                end = j + 1;
            } else if strict {
                return Parsed::Invalid(22);
            }
        }
        return Parsed::Nan(end);
    }
    let hex = at(s, p) == b'0' && lc(at(s, p + 1)) == b'x';
    let start = p;
    let base = if hex { 16 } else { 10 };
    let max = if hex { HEX } else { DEC_LIMIT };
    if hex {
        p += 2;
    }
    let mut n = Big::zero();
    let mut decimal = false;
    let mut got = false;
    let mut fraction = 0i64;
    let mut kept = 0;
    let mut removed = 0i64;
    let mut sticky = false;
    let mut first = 0usize;
    let mut last = 0usize;
    if N >= 16 && DEC_LIMIT == 100 && !hex && s.len_units() <= 100 && p <= s.len_units() {
        let compact = compact_prefix(s.compact_source(), p, &mut n.d, false);
        n.n = compact.used;
        p = compact.p;
        got = compact.got;
        kept = compact.kept;
        first = compact.first;
        last = compact.last;
        fraction = compact.fraction;
    } else {
        loop {
            let c = at(s, p);
            let d = digit(c);
            if c == b'.' && !decimal {
                decimal = true;
                p += 1;
                continue;
            }
            if d >= base {
                break;
            }
            got = true;
            fraction = lexer_fraction_digit(fraction, decimal);
            if kept != 0 || d != 0 {
                if kept < max {
                    if kept == 0 {
                        first = lexer_first_nonzero(p, kept, d);
                    }
                    last = p + 1;
                    if !BUILD_DECIMAL && hex {
                        // Before the sixteenth significant hex digit at most 60 bits are occupied.
                        if kept < 16 {
                            n.set(0, hex_word(n.word(0), d));
                            n.n = 1;
                        } else {
                            n.append(16, d as u64);
                        }
                    } else if BUILD_DECIMAL {
                        if n.n <= 1 {
                            n.n = append_words(&mut n.d, n.n, u64::from(base), d as u64).0;
                        } else {
                            n.append(u64::from(base), d as u64);
                        }
                    }
                    kept = lexer_generic_keep(kept, max, removed);
                } else {
                    (removed, sticky) = lexer_drop_digit(removed, sticky, d, kept, max, p);
                }
            }
            p += 1;
        }
    }
    if !got {
        if !hex {
            return Parsed::Invalid(22);
        }
        if strict {
            return Parsed::Invalid(0);
        }
        return Parsed::Num(Num {
            n,
            negative,
            end: start + 1,
            scale: 0,
            sticky: false,
            hex: true,
            scan: strict,
            #[cfg(not(velc_fp_exact_ieee))]
            hex_early: false,
            digits: 0,
            first,
            last,
        });
    }
    #[cfg(not(velc_fp_exact_ieee))]
    let mut complete = false;
    let expected = if hex { b'p' } else { b'e' };
    let e = if lc(at(s, p)) == expected {
        let (v, end) = exp(s, p);
        if strict_exp(strict, p, end) {
            return Parsed::Invalid(0);
        }
        #[cfg(not(velc_fp_exact_ieee))]
        {
            complete = end > p;
        }
        p = end;
        v
    } else {
        0
    };
    let scale = e.saturating_add((if hex { 4i64 } else { 1 }).saturating_mul(removed - fraction));
    Parsed::Num(Num {
        n,
        negative,
        end: p,
        scale,
        sticky,
        hex,
        scan: strict,
        #[cfg(not(velc_fp_exact_ieee))]
        hex_early: (N == 16 || N == 24)
            && hex
            && hex_early_underflow(e, kept, removed, fraction, p, complete, sticky),
        digits: kept,
        first,
        last,
    })
}
#[derive(Clone, Copy)]
struct F {
    frac: u32,
    emin: i32,
    emax: i32,
    ebits: u32,
}
impl F {
    fn inf(self) -> u64 {
        ((1u64 << self.ebits) - 1) << self.frac
    }
    fn sign(self, negative: bool) -> u64 {
        (negative as u64) << (self.frac + self.ebits)
    }
}
const F32: F = F {
    frac: 23,
    emin: -126,
    emax: 127,
    ebits: 8,
};
const F64: F = F {
    frac: 52,
    emin: -1022,
    emax: 1023,
    ebits: 11,
};
fn rounding() -> u32 {
    let mut ctl = 0u16;
    unsafe {
        core::arch::asm!("fnstcw word ptr [{p}]",p=in(reg)&mut ctl,options(nostack));
    }
    (ctl as u32 >> 10) & 3
}
fn out_of_range(f: F, mode: u32, neg: bool, overflow: bool) -> u64 {
    if overflow {
        if mode == 0 || mode == 1 && neg || mode == 2 && !neg {
            f.inf()
        } else {
            f.inf() - 1
        }
    } else if mode == 1 && neg || mode == 2 && !neg {
        1
    } else {
        0
    }
}
// Overflow of the destination does not itself make the intermediate
// x87 rounding inexact. Remove decimal factors of five, and ignore
// powers of two when counting significant bits.
#[inline(never)]
fn exact_overflow(a: &Num, precision: u32) -> bool {
    if a.sticky {
        return false;
    }
    if a.hex || a.scale == 0 {
        return a.n.significant() <= precision;
    }
    let mut significand = a.n.clone();
    if a.scale > 0 {
        // Each odd factor of five increases bit length by at least two.
        if a.scale > i64::from(precision / 2) {
            return false;
        }
        for _ in 0..a.scale {
            if significand.significant() > precision {
                return false;
            }
            significand.append(5, 0);
        }
    } else {
        if -a.scale >= i64::from(significand.bits() / 2 + 1) {
            return false;
        }
        for _ in 0..-a.scale {
            if significand.divide_five() != 0 {
                return false;
            }
        }
    }
    significand.significant() <= precision
}
// For scanf without a destination. musl gives a whole number of at most eight
// digits and at most nine places back as it is, not rounded to the 24 bits of
// float; the zeros at the end are no digits. For double it is exact anyway.
fn whole_and_short(a: &Num) -> bool {
    let places = a.scale.saturating_add(a.digits as i64);
    if a.hex || a.sticky || !(1..=9).contains(&places) {
        return false;
    }
    // Ten divides it as often as two and five do.
    let fraction = (-a.scale).max(0);
    let mut n = a.n.clone();
    let twos = i64::from(low_bit(&n.d, n.n));
    if twos < fraction || (0..fraction).any(|_| n.divide_five() != 0) {
        return false;
    }
    places < 9 || a.scale > 0 || twos > fraction && n.divide_five() == 0
}
#[cold]
fn wide_result(
    f: F,
    mode: u32,
    a: &Num,
    overflow: bool,
    early: bool,
    narrow: bool,
    exact: bool,
) -> (u64, i32, i32) {
    let v = out_of_range(f, mode, a.negative, overflow);
    let bias_cancel = MUSL_COMPAT
        && !overflow
        && !early
        && mode == 0
        && v == 0
        && a.hex
        && a.n.power_of_two()
        && !a.sticky;
    let sign = if bias_cancel {
        0
    } else {
        f.sign(zero_negative(
            a.negative,
            mode,
            MUSL_COMPAT && !overflow && v == 0,
            early,
        ))
    };
    let near_tiny_nonzero = v != 0;
    let hex_bias_nonzero =
        a.hex && !early && (near_tiny_nonzero || mode == 0 && (!a.n.power_of_two() || a.sticky));
    // musl says nothing of a hexadecimal number that is only a little too large (M105)
    // or too small (M106).
    let err = if MUSL_COMPAT && a.scan && a.hex && !early && (overflow || hex_bias_nonzero) {
        0
    } else {
        34
    };
    let flags = exception_policy(
        true,
        !MUSL_COMPAT || early || (mode == 0 && (!a.hex || hex_bias_nonzero)) || near_tiny_nonzero,
        overflow,
    );
    (
        sign | v,
        err,
        if !narrow && !early && overflow && exact {
            0
        } else {
            scan_flags(flags, narrow, early)
        },
    )
}
// Keep the extra limb workspace off the ordinary path. Distance is in half
// guard quanta; the negative 0.5/1.5 cancellation windows have distinct widths.
#[cold]
#[inline(never)]
fn decimal_guard(two: &mut Big, d: &Big, negative: bool, mode: u32, q: u64, cmp: i32) -> bool {
    let guard = if cmp >= 0 {
        two.sub(d);
        two.shift(64)
    } else {
        let mut delta = d.clone();
        delta.sub(two);
        delta.shift(64)
    };
    let (guard_width, exclude_boundary) = guard_shape(negative, mode, q, cmp);
    let mut envelope = d.clone();
    if guard_width != 1 {
        envelope.append(u64::from(guard_width), 0);
    }
    let exact_guard_boundary = exclude_boundary && guard.cmp(&d.shift(1)) == 0;
    guard.cmp(&envelope) < 0 && !exact_guard_boundary
}

fn numeric(a: &mut Num, f: F, mode: u32, narrow: bool) -> (u64, i32, i32) {
    let sign = f.sign(a.negative);
    if a.n.n == 0 {
        return (sign, 0, 0);
    }
    let min_sub = (f.emin - f.frac as i32) as i64;
    // Suppressed conversions have their own policy for exact integers and flags.
    if narrow && !a.hex && !a.sticky {
        let w = if a.n.n <= 2 {
            let low = u128::from(a.n.d[0]) | (u128::from(a.n.d[1]) << 64);
            scale_window(low, 0)
        } else {
            scale_coefficient(&a.n.d, a.n.n)
        };
        let to = super::scaled::Format {
            bits: f.frac as i32 + 1,
            emin: min_sub as i32,
        };
        if let Some((magnitude, inexact)) = super::scaled::normal(w, a.scale, a.negative, to, mode)
        {
            return (sign | magnitude, 0, exception_policy(inexact, false, false));
        }
    }
    let dpos = a.scale.saturating_add(a.digits as i64);
    let hscale = a
        .scale
        .saturating_add(4 * a.digits as i64)
        .saturating_sub(32);
    let early_under = if a.hex {
        hscale < min_sub - 128
    } else {
        dpos < min_sub - 128
    };
    let early_over = if a.hex {
        hscale > -min_sub
    } else {
        dpos > -min_sub / 2
    };
    if !a.hex && (dpos > 311 || dpos < -349) {
        return wide_result(
            f,
            mode,
            a,
            dpos > 311,
            if dpos > 311 { early_over } else { early_under },
            narrow,
            !narrow && dpos > 311 && exact_overflow(a, f.frac + 1),
        );
    }
    if a.hex {
        let e = a.scale.saturating_add(a.n.bits() as i64 - 1);
        if e > f.emax as i64 + 1 || e < min_sub - 2 {
            return wide_result(
                f,
                mode,
                a,
                e > f.emax as i64,
                if e > f.emax as i64 {
                    early_over
                } else {
                    early_under
                },
                narrow,
                !narrow && e > f.emax as i64 && exact_overflow(a, f.frac + 1),
            );
        }
    }
    let unrounded = MUSL_COMPAT && !narrow && f.frac == 23 && whole_and_short(a);
    let exact = !narrow
        && (a.hex || dpos > if f.frac == 23 { 38 } else { 308 })
        && exact_overflow(a, f.frac + 1);
    let mut d = Big::zero();
    d.append(1, 1);
    if !a.hex {
        // The same bounded product on either side of the ratio. As in
        // compact_pow5, a whole block of 27 fives fits in one word.
        let side = if a.scale >= 0 { &mut a.n } else { &mut d };
        let mut power = a.scale.unsigned_abs();
        while power != 0 {
            let (step, factor) = if power >= 27 {
                (27, binary80::FIVE27)
            } else {
                (1, 5)
            };
            side.append(factor, 0);
            power -= step;
        }
    }
    let floor = a.n.ratio_floor(&d);
    let e = floor + a.scale as i32;
    if e > f.emax {
        return wide_result(f, mode, a, true, early_over, narrow, exact);
    }
    // Far below the lowest bit nothing is left to divide, and the numbers would not fit
    // (`numbers_fit`): the quotient is 0 and the rest below half of a bit.
    let (mut q, inexact, cmp, x87_tie) = if below_quarter(e, min_sub) {
        (0, true, -1, false)
    } else {
        let quant = e.max(f.emin) - f.frac as i32;
        let shift = a.scale as i32 - quant;
        let mut rem = if shift >= 0 {
            a.n.shift(shift)
        } else {
            a.n.clone()
        };
        if shift < 0 {
            d = d.shift(-shift);
        }
        let q = rem.div_small_quot(&d);
        let inexact = rem.n != 0 || a.sticky;
        let mut two = rem.shift(1);
        let cmp = two.cmp(&d);
        let x87_tie = MUSL_COMPAT
            && !a.hex
            && q <= 1
            && decimal_guard(&mut two, &d, a.negative, mode, q, cmp);
        (q, inexact, cmp, x87_tie)
    };
    let half = half_carry_policy(
        a.negative,
        mode,
        q,
        cmp > 0 || cmp == 0 && a.sticky,
        cmp < 0,
        x87_tie,
    );
    let ieee_up = half != 1 && up(mode, a.negative, inexact, cmp, a.sticky, q & 1 != 0);
    if ieee_up {
        q += 1;
    }
    let mut en = e.max(f.emin);
    if q >= (2u64 << f.frac) {
        q >>= 1;
        en += 1;
    }
    if en > f.emax {
        return wide_result(f, mode, a, true, early_over, narrow, false);
    }
    let mant = 1u64 << f.frac;
    if q < mant {
        let tiny_away = q == 1
            && cmp < 0
            && ((mode == 1 && a.negative) || (mode == 2 && !a.negative))
            && (e as i64) < min_sub;
        let tiny_nearest = mode == 0 && q == 0 && cmp < 0;
        let hex_bias_zero =
            a.hex && (e as i64) < min_sub - 1 && mode == 0 && a.n.power_of_two() && !a.sticky;
        let hex_narrow_zero = a.hex && (e as i64) < min_sub - 1 && tiny_nearest && !hex_bias_zero;
        let renormalized = !a.hex && ieee_up && q.is_power_of_two() && (e as i64) >= min_sub - 1;
        let range = if if MUSL_COMPAT {
            // Of a hexadecimal number musl only sees a result of zero (M106), and of others
            // not those that it rounds up to a power of two (M107).
            let silent = if a.hex {
                q != 0 || hex_narrow_zero
            } else {
                renormalized
            };
            inexact && !(a.scan && silent)
        } else {
            inexact
        } {
            34
        } else {
            0
        };
        let flags = exception_policy(
            inexact,
            if half == 2 {
                q == 0
            } else {
                !MUSL_COMPAT || early_under || tiny_away || tiny_nearest && !hex_bias_zero
            },
            false,
        );
        let zero_sign =
            if MUSL_COMPAT && q == 0 && (half != 0 || mode == 0 && (cmp == 0 || hex_bias_zero)) {
                0
            } else {
                f.sign(zero_negative(
                    a.negative,
                    mode,
                    MUSL_COMPAT && q == 0 && inexact,
                    early_under,
                ))
            };
        return (zero_sign | q, range, scan_flags(flags, narrow, early_under));
    }
    let exponent = (en - f.emin + 1) as u64;
    (
        sign | (exponent << f.frac) | (q - mant),
        0,
        exception_policy(inexact && !unrounded, false, false),
    )
}
fn conversion(bytes: &(impl Units + ?Sized), f: F, strict: bool, narrow: bool) -> (u64, usize) {
    let (bits, err, used, flags) = match parse::<LIMBS, DEC, true>(bytes, strict) {
        Parsed::Invalid(err) => (0, err, 0, 0),
        Parsed::Inf(n, k) => (f.sign(n) | f.inf(), 0, k, 0),
        Parsed::Nan(k) => (f.inf() | (1u64 << (f.frac - 1)), 0, k, 0),
        Parsed::Num(ref mut a) => {
            let k = a.end;
            let (v, e, flags) = numeric(a, f, rounding(), narrow);
            (v, e, k, flags)
        }
    };
    if flags != 0 {
        unsafe {
            feraiseexcept(flags);
        }
    }
    if err != 0 {
        unsafe {
            __errno_location().write(err);
        }
    }
    (bits, used)
}
#[inline(always)]
fn fast(s: &[u8], f: F) -> Option<(u64, usize)> {
    let (i, negative) = fast_start(s);
    small_decimal(s, i).map(|(value, end)| (small_bits(value, negative, f.frac == 52), end))
}
unsafe fn convert(s: *const c_char, end: *mut *mut c_char, f: F) -> u64 {
    let bytes = unsafe { CStr::from_ptr(s) }.to_bytes();
    if let Some((bits, used)) = fast(bytes, f) {
        if !end.is_null() {
            unsafe {
                end.write(s.wrapping_add(used).cast_mut());
            }
        }
        return bits;
    }
    let (bits, used) = conversion(bytes, f, false, true);
    if !end.is_null() {
        unsafe {
            end.write(s.wrapping_add(used).cast_mut());
        }
    }
    bits
}
// Private archive interface. The scanner passes a nonempty valid byte window.
#[cfg(not(test))]
core::arch::global_asm!(".hidden __velc_scan_float");
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_scan_float(
    s: *const u8,
    len: usize,
    double: bool,
    narrow: bool,
    out: *mut u64,
) -> usize {
    let bytes = unsafe { core::slice::from_raw_parts(s, len) };
    let (bits, used) = conversion(bytes, if double { F64 } else { F32 }, true, narrow);
    unsafe {
        out.write(bits);
    }
    used
}
/// # Safety
/// Valid C string; optional endptr points to aligned writable storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strtod(s: *const c_char, p: *mut *mut c_char) -> f64 {
    f64::from_bits(unsafe { convert(s, p, F64) })
}
/// # Safety
/// Valid readable NUL-terminated C string. No end-pointer is stored.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn atof(s: *const c_char) -> f64 {
    f64::from_bits(unsafe { convert(s, core::ptr::null_mut(), F64) })
}
/// # Safety
/// Valid C string; optional endptr points to aligned writable storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strtof(s: *const c_char, p: *mut *mut c_char) -> f32 {
    f32::from_bits(unsafe { convert(s, p, F32) } as u32)
}

/// # Safety
/// Valid C numeric string, optional aligned output pointer and a valid
/// explicit locale object. Built-in C, POSIX, C.UTF-8 all use decimal ".".
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strtod_l(
    s: *const c_char,
    p: *mut *mut c_char,
    _locale: *mut core::ffi::c_void,
) -> f64 {
    unsafe { strtod(s, p) }
}
/// # Safety
/// See strtod_l.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strtof_l(
    s: *const c_char,
    p: *mut *mut c_char,
    _locale: *mut core::ffi::c_void,
) -> f32 {
    unsafe { strtof(s, p) }
}
#[cfg(not(test))]
core::arch::global_asm!(
    ".weak __strtod_l",
    ".set __strtod_l,strtod_l",
    ".weak __strtof_l",
    ".set __strtof_l,strtof_l",
);
