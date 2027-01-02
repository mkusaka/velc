//! The narrow printf grammar: a format string of a C caller, which is promised
//! once, and the steps that read it. None of them can leave the string.
use super::caller::Text;
#[cfg(verus_keep_ghost)]
use super::caller::pointing;
use super::output_bounds::decimal_scan;
#[cfg(verus_keep_ghost)]
use super::output_bounds::{MAX, decimal_byte, decimal_value};
use vstd::prelude::*;

verus! {

pub const LEFT:u8=1;
pub const PLUS:u8=2;
pub const SPACE:u8=4;
pub const ALT:u8=8;
pub const ZERO:u8=16;
/// The flag `'`. No locale groups digits, so nothing looks at it.
pub const GROUP:u8=32;

pub open spec fn bit_of(b:u8)->u8 {
    if b==b'-'{LEFT}
    else if b==b'+'{PLUS}
    else if b==b' '{SPACE}
    else if b==b'#'{ALT}
    else if b==b'0'{ZERO}
    else if b==b'\''{GROUP}
    else{0}
}

pub open spec fn seen_flags(data:Seq<u8>,i:nat)->u8
    decreases i,
{
    if i==0 {0} else {seen_flags(data,(i-1) as nat) | bit_of(data[i-1])}
}

#[inline(always)]
fn scan_flags(text:&Text<'_,u8>)->(r:(usize,u8))
    ensures
        r.0<text.whole().len(),bit_of(text.whole()[r.0 as int])==0,
        forall |k:int|0<=k<r.0 ==> bit_of(#[trigger] text.whole()[k])!=0,
        r.1==seen_flags(text.whole(),r.0 as nat),
{
    let ghost data=text.whole();
    let mut i=0;
    let mut flags=0u8;
    loop
        invariant data==text.whole(),data.len()>0,data.last()==0,i<=data.len(),
            forall |k:int| 0<=k<i ==> bit_of(#[trigger] data[k])!=0,
            flags==seen_flags(data,i as nat),
        decreases data.len()-i,
    {
        proof { if i==data.len() { assert(bit_of(data[data.len()-1])!=0); } }
        let b=text.look(i);
        let bit=match b{b'-'=>LEFT,b'+'=>PLUS,b' '=>SPACE,b'#'=>ALT,b'0'=>ZERO,b'\''=>GROUP,_=>return(i,flags)};
        proof {
            assert(bit_of(data[i as int])==bit);
            assert forall |k:int| 0<=k<i+1 implies bit_of(#[trigger] data[k])!=0
                by { if k==i as int{assert(data[k]==b);} }
        }
        flags|=bit;
        i+=1;
    }
}

// Inlined, the loop would count a second place for the escapes behind it.
#[inline(never)]
fn scan_literal(text:&Text<'_,u8>)->(r:(usize,u8))
    ensures
        r.0<text.whole().len()<=usize::MAX,r.1==text.whole()[r.0 as int],r.1==0||r.1==b'%',
        forall |k:int|0<=k<r.0 ==> #[trigger] text.whole()[k]!=0 && text.whole()[k]!=b'%',
{
    let ghost data=text.whole();
    let mut i=0;
    loop
        invariant data==text.whole(),data.len()>0,data.last()==0,i<=data.len(),
            forall |k:int|0<=k<i ==> #[trigger] data[k]!=0 && data[k]!=b'%',
        decreases data.len()-i,
    {
        proof { if i==data.len() { assert(data[data.len()-1]!=0); } }
        let b=text.look(i);
        if b==0 || b==b'%' {return (i,b)}
        proof {
            assert forall |k:int| 0<=k<i+1 implies #[trigger] data[k]!=0 && data[k]!=b'%'
                by { if k==i as int{assert(data[k]==b);} }
        }
        i+=1;
    }
}

// Keep the run of escaped percents shared; ordinary directives need no call.
#[inline(never)]
fn percent_pairs(text:&Text<'_,u8>, n:usize)->(pairs:usize)
    requires n+1<text.whole().len()<=usize::MAX,
        text.whole()[n as int]==b'%',text.whole()[n+1]==b'%',
    ensures n+2*pairs<text.whole().len(),
        forall |k:int|n<=k<n+2*pairs ==> #[trigger] text.whole()[k]==b'%',
{
    let ghost data=text.whole();
    let mut pairs=1usize;
    proof {
        assert(data.last()==0);
        assert(n+2<data.len());
        assert forall |k:int| n<=k<n+2 implies #[trigger] data[k]==b'%' by {}
    }
    while text.look(n+2*pairs)==b'%' && text.look(n+2*pairs+1)==b'%'
        invariant data==text.whole(),n+2*pairs<data.len(),data.len()<=usize::MAX,data.last()==0,
            forall |k:int|n<=k<n+2*pairs ==> #[trigger] data[k]==b'%',
        decreases data.len()-pairs,
    {
        pairs+=1;
    }
    pairs
}

pub const PLAIN:u8=0;
pub const HH:u8=1;
pub const H:u8=2;
pub const L:u8=3;
pub const LL:u8=4;
pub const J:u8=5;
pub const Z:u8=6;
pub const T:u8=7;
pub const BIG_L:u8=8;

pub open spec fn length_of(a:u8,b:u8)->(usize,u8) {
    if a==b'h' {if b==b'h'{(2,HH)}else{(1,H)}}
    else if a==b'l' {if b==b'l'{(2,LL)}else{(1,L)}}
    else if a==b'j'{(1,J)}
    else if a==b'z'{(1,Z)}
    else if a==b't'{(1,T)}
    else if a==b'L'{(1,BIG_L)}
    else{(0,PLAIN)}
}

#[inline(always)]
fn scan_length(text:&Text<'_,u8>)->(r:(usize,u8))
    ensures
        r.0<text.whole().len(),
        r==length_of(text.whole()[0],if text.whole().len()>1{text.whole()[1]}else{0}),
{
    let a=text.look(0);
    if a==b'h'||a==b'l' {
        let b=text.look(1);
        if a==b'h' {
            if b==b'h' {(2,HH)} else {(1,H)}
        } else if b==b'l' {(2,LL)} else {(1,L)}
    } else if a==b'j'||a==b'z'||a==b't'||a==b'L' {
        (1,if a==b'j'{J}else if a==b'z'{Z}else if a==b't'{T}else{BIG_L})
    } else {(0,PLAIN)}
}

/// `out` is what a format prints before the next conversion: `n` characters and
/// one for each of the `pairs` of percent signs behind them. The reader is behind
/// those then.
pub open spec fn printed(format:Seq<u8>,after:Seq<u8>,n:int,pairs:int,out:Seq<u8>,delimiter:u8)->bool {
    &&& 0<=n && 0<=pairs && n+2*pairs<=format.len()
    &&& forall |k:int|0<=k<n ==> #[trigger] format[k]!=b'%'
    &&& out==format.take(n)+Seq::new(pairs as nat,|k:int|b'%')
    &&& after==format.skip(n+2*pairs)
    &&& delimiter==format.push(0u8)[n]
}

/// A reader went `n` characters on.
pub open spec fn went(before:Seq<u8>,after:Seq<u8>,n:nat)->bool {
    n<=before.len() && after==before.skip(n as int)
}

/// The rest of a format string.
pub(crate) struct Input<'a>(Text<'a,u8>);

impl<'a> Input<'a> {
    pub(crate) closed spec fn rest(self)->Seq<u8> {self.0.rest()}

    /// The format of a C caller.
    ///
    /// # Safety
    /// It is a string that ends, and nobody changes it during `'a`.
    #[inline(always)]
    pub(crate) unsafe fn new(format:*const u8)->Self
        requires pointing(format as *mut u8),
    {
        Self(unsafe{Text::bytes(format)})
    }
    /// Another reader at the same place.
    #[inline(always)]
    pub(crate) fn again(&self)->(r:Self)
        ensures r.rest()==self.rest(),
    {Self(self.0.again())}
    /// Where the rest is, for a function of C.
    #[inline(always)]
    pub(crate) fn place(&self)->*const u8 {self.0.place()}
    /// The next byte, zero at the end.
    #[inline(always)]
    pub(crate) fn peek(&self)->(r:u8)
        ensures r==self.rest().push(0u8)[0],
    { *self.0.peek() }
    /// The next byte, and goes past it unless it is the end.
    #[inline(always)]
    pub(crate) fn pop(&mut self)->(r:u8)
        ensures r==old(self).rest().push(0u8)[0],
            final(self).rest()==if r==0 {old(self).rest()} else {old(self).rest().skip(1)},
    {
        let b= *self.0.peek();
        if b!=0 {self.0.skip();}
        b
    }
    /// The digits here and their value. None, and no step, if that is above
    /// `INT_MAX`.
    #[inline(always)]
    pub(crate) fn number(&mut self)->(r:Option<usize>)
        ensures match r {
            Some(value)=>exists |n:nat| #[trigger] decimal_value(old(self).rest().push(0u8),n)==value
                && n<=old(self).rest().len() && value<=MAX
                && !decimal_byte(old(self).rest().push(0u8)[n as int])
                && went(old(self).rest(),final(self).rest(),n),
            None=>final(self).rest()==old(self).rest(),
        },
    {
        let (n,value)=match decimal_scan(&self.0) {Some(r)=>r,None=>{return None;}};
        let ghost k=n as nat;
        self.0.pass(n);
        proof {
            let data=old(self).rest().push(0u8);
            assert(data==old(self).0.whole());
            assert(decimal_value(data,k)==value);
            assert(k as int==n as int);
            assert(went(old(self).rest(),self.rest(),k));
        }
        Some(value)
    }
    /// Goes past the digits here.
    #[allow(clippy::manual_range_contains)]
    pub(crate) fn digits(&mut self)
        ensures final(self).rest().len()<=old(self).rest().len(),
            !decimal_byte(final(self).rest().push(0u8)[0]),
    {
        loop
            invariant self.rest().len()<=old(self).rest().len(),
            decreases self.rest().len(),
        {
            let b= *self.0.peek();
            if b<b'0' || b>b'9' {return;}
            self.0.skip();
        }
    }
    /// The flags here.
    #[inline(always)]
    pub(crate) fn flags(&mut self)->(r:u8)
        ensures exists |n:nat| n<=old(self).rest().len()
            && r==#[trigger] seen_flags(old(self).rest().push(0u8),n)
            && went(old(self).rest(),final(self).rest(),n),
    {
        let (n,flags)=scan_flags(&self.0);
        let ghost k=n as nat;
        self.0.pass(n);
        proof {
            assert(old(self).rest().push(0u8)==old(self).0.whole());
            assert(seen_flags(old(self).rest().push(0u8),k)==flags);
            assert(went(old(self).rest(),self.rest(),k));
        }
        flags
    }
    /// The length modifier here.
    #[inline(always)]
    pub(crate) fn length(&mut self)->(r:u8)
        ensures ({
            let data=old(self).rest().push(0u8);
            let (n,len)=length_of(data[0],if data.len()>1{data[1]}else{0});
            r==len && final(self).rest()==old(self).rest().skip(n as int)
        }),
    {
        let (n,len)=scan_length(&self.0);
        self.0.pass(n);
        len
    }
    /// What is printed as it stands, as one piece, and the byte that ended the
    /// search for it: zero at the end of the format.
    #[inline(always)]
    pub(crate) fn literal(&mut self)->(r:(&'a [u8],u8))
        ensures
            r.1==0||r.1==b'%',
            exists |n:int,pairs:int| printed(old(self).rest(),final(self).rest(),n,pairs,r.0@,r.1),
    {
        let ghost data=self.0.whole();
        let first=self.0.look(0);
        let (n,delimiter)=if first==0||first==b'%' {(0,first)} else {scan_literal(&self.0)};
        let pairs=if delimiter==b'%' && self.0.look(n+1)==b'%' {
            percent_pairs(&self.0,n)
        } else { 0 };
        // The first half of the pairs looks like one percent sign for each.
        let text=self.0.first(n+pairs);
        self.0.pass(n+2*pairs);
        proof {
            let rest=old(self).rest();
            assert forall |k:int|0<=k<n+2*pairs implies #[trigger] rest[k]==data[k] by {}
            assert(text@=~=rest.take(n as int)+Seq::new(pairs as nat,|k:int|b'%'));
            let (one,two)=(n as int,pairs as int);
            assert forall |k:int|0<=k<one implies #[trigger] rest[k]!=b'%' by {assert(data[k]!=b'%');}
            assert(rest.push(0u8)==data);
            assert(printed(rest,self.rest(),one,two,text@,delimiter));
            assert(exists |n:int,pairs:int| printed(rest,self.rest(),n,pairs,text@,delimiter));
            assert(rest==old(self).rest());
            assert(exists |n:int,pairs:int| printed(old(self).rest(),self.rest(),n,pairs,text@,delimiter));
        }
        let out=(text,delimiter);
        assert(out.0@==text@);
        assert(out.1==delimiter);
        out
    }
}

pub const INTEGER:u8=1;
pub const POINTER:u8=2;
pub const CHARACTER:u8=3;
pub const STRING:u8=4;

#[inline(always)]
pub fn conversion(c:u8,len:u8)->(r:u8)
    ensures (r==INTEGER)==(c==b'd'||c==b'i'||c==b'u'||c==b'o'||c==b'x'||c==b'X'),
            (r==POINTER)==(len==PLAIN && c==b'p'),
            (r==CHARACTER)==(len==PLAIN && c==b'c'),
            (r==STRING)==(len==PLAIN && c==b's'),
            r<=STRING,
{
    match c {
        b'd'|b'i'|b'u'|b'o'|b'x'|b'X'=>INTEGER,
        b'p' if len==PLAIN=>POINTER,
        b'c' if len==PLAIN=>CHARACTER,
        b's' if len==PLAIN=>STRING,
        _=>0,
    }
}

}
