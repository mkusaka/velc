//! What stands in the input of strtod, in the order in which musl 1.2.6
//! src/internal/floatscan.c reads it. Nothing behind the terminator is read, and
//! the position at the end is in the string.
//!
//! Copyright (c) 2005-2020 Rich Felker, et al. MIT license; see
//! crates/velc-quad/LICENSE-MUSL.
#![allow(clippy::manual_range_contains, clippy::while_let_loop)] // as the verifier reads them
use super::caller::Text;
use vstd::prelude::*;

verus! {
/// Input characters. The place behind the last one reads as zero.
pub(super) trait Source:Sized {
    spec fn len(&self)->nat;
    fn at(&self,i:usize)->(r:u8)
        requires i<=self.len()
        ensures r!=0 ==> i<self.len();
    /// The same characters, to read them once more.
    fn twin(&self)->(r:Self)
        ensures r.len()==self.len();
}
/// A string.
pub(super) struct Narrow<'a>(pub(super) Text<'a,u8>);
impl<'a> Source for Narrow<'a> {
    #[inline(always)]
    closed spec fn len(&self)->nat {self.0.rest().len()}
    #[inline(always)]
    fn at(&self,i:usize)->u8 {self.0.char_at(i)}
    #[inline(always)]
    fn twin(&self)->Self {Narrow(self.0.again())}
}
/// A wide string; characters above 127 never match.
pub(super) struct Wide<'a>(pub(super) Text<'a,i32>);
impl<'a> Source for Wide<'a> {
    #[inline(always)]
    closed spec fn len(&self)->nat {self.0.rest().len()}
    #[inline(always)]
    fn at(&self,i:usize)->u8 {
        let c=self.0.char_at(i);
        if c>=0&&c<128 {c as u8} else {64}
    }
    #[inline(always)]
    fn twin(&self)->Self {Wide(self.0.again())}
}
/// The text of the scanner.
pub(super) struct Window<'a>(pub(super) &'a [u8]);
impl<'a> Source for Window<'a> {
    #[inline(always)]
    closed spec fn len(&self)->nat {self.0@.len()}
    #[inline(always)]
    fn at(&self,i:usize)->u8 {if i<self.0.len() {self.0[i]} else {0}}
    #[inline(always)]
    fn twin(&self)->Self {Window(self.0)}
}

pub(super) struct Reader<S> {source:S,pos:usize}
impl<S:Source> Reader<S> {
    pub(super) closed spec fn len(self)->nat {self.source.len()}
    pub(super) closed spec fn pos(self)->int {self.pos as int}
    spec fn wf(self)->bool {self.pos<=self.source.len()<usize::MAX}
    /// `c` was the last character. Behind the terminator nothing is read.
    spec fn after(self,c:u8)->bool {
        1<=self.pos<=self.source.len()+1<=usize::MAX && (c!=0 ==> self.pos<=self.source.len())
    }
    #[inline(always)]
    pub(super) fn new(source:S)->(r:Self)
        requires source.len()<usize::MAX
        ensures r.pos()==0,r.len()==source.len(),r.len()<usize::MAX
    {Self{source,pos:0}}
    /// How many characters the number has.
    #[inline(always)]
    pub(super) fn used(&self)->(r:usize)
        ensures r==self.pos()
    {self.pos}
    #[inline(always)]
    fn get(&mut self)->(c:u8)
        requires old(self).wf()
        ensures final(self).after(c),final(self).pos==old(self).pos+1,final(self).source==old(self).source
    {
        let c=self.source.at(self.pos);
        self.pos+=1;
        c
    }
    #[inline(always)]
    fn unget(&mut self)
        requires 1<=old(self).pos<=old(self).source.len()+1<=usize::MAX
        ensures final(self).wf(),final(self).pos==old(self).pos-1,final(self).source==old(self).source
    {self.pos-=1;}
    /// Nothing was converted.
    #[inline(always)]
    fn reject(&mut self)
        requires old(self).source.len()<usize::MAX
        ensures final(self).wf(),final(self).pos==0,final(self).source==old(self).source
    {self.pos=0;}
}

/// The digits of a number, once more from the first one that is not zero.
pub(super) struct Again<S:Source> {source:S,at:usize}
impl<S:Source> Again<S> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {self.at<=self.source.len()<usize::MAX}
    /// The next character, or zero at the end.
    #[inline(always)]
    pub(super) fn next(&mut self)->u8 {
        proof {use_type_invariant(&*self);}
        let c=self.source.at(self.at);
        if c!=0 {self.at+=1;}
        c
    }
}
/// Decimal digits that always fit in a word.
pub(super) const WORD_DIGITS:u32=19;
/// Digits after the first eight that a hexadecimal number needs. All of them have at
/// least 117 bits, so what is behind them is below the half of a 113-bit result. musl
/// keeps one less, and with a first digit of 1 it takes everything behind for the half.
pub(super) const TAIL:u32=22;
pub(super) open spec fn ten(n:int)->int
    decreases n
{if n<=0{1}else{10*ten(n-1)}}
pub(super) struct Decimal<S:Source> {
    /// The first 38 digits, how many of them there are, and whether another one is
    /// not zero.
    pub(super) words:[u64;2],
    pub(super) used:u32,
    pub(super) more:bool,
    /// Digits from the first one on that is not zero.
    pub(super) count:i64,
    /// Digits in front of the radix point, with the exponent.
    pub(super) point:i64,
    pub(super) digits:Again<S>,
}
pub(super) struct Hexadecimal {
    /// The first eight digits, with zeros if there are fewer.
    pub(super) first:u32,
    /// Up to `TAIL` more, their number, and whether another one is not zero.
    pub(super) next:u128,
    pub(super) used:u32,
    pub(super) more:bool,
    pub(super) exponent:i64,
}
pub(super) enum Number<S:Source> {
    Nothing,
    /// Nothing, and errno says so.
    Invalid,
    Zero,
    Infinity,
    Nan,
    Hexadecimal(Hexadecimal),
    Decimal(Decimal<S>),
}

#[inline(always)]
fn dec(c:u8)->(r:Option<u32>)
    ensures r==if 48<=c<=57 {Some((c-48) as u32)} else {None}
{if c>=48&&c<=57 {Some((c-48) as u32)} else {None}}
/// The same character as this lower case letter.
#[inline(always)]
fn same(c:u8,letter:u8)->(r:bool)
    requires letter!=32
    ensures r ==> c!=0
{
    assert(c|32==letter && letter!=32 ==> c!=0) by(bit_vector);
    c|32==letter
}

/// The exponent, or none if there are no digits. With `pok` a sign before that is
/// put back as well.
#[inline(always)]
fn exponent<S:Source>(f:&mut Reader<S>,pok:bool)->(r:Option<i64>)
    requires old(f).wf()
    ensures final(f).wf(),final(f).pos>=old(f).pos,final(f).source.len()==old(f).source.len(),
        r.is_some() ==> -0x7fff_ffff_ffff_ffff<=r.unwrap()
{
    let mut c=f.get();
    let mut negative=false;
    if c==43||c==45 {
        negative=c==45;
        c=f.get();
        if dec(c).is_none()&&pok {f.unget();}
    }
    if dec(c).is_none() {
        f.unget();
        return None;
    }
    let mut y=0i64;
    loop
        invariant f.after(c),f.pos>old(f).pos,f.source.len()==old(f).source.len(),0<=y
        ensures f.after(c),f.pos>old(f).pos,f.source.len()==old(f).source.len(),0<=y
        decreases f.source.len()+1-f.pos
    {
        let Some(d)=dec(c) else {break;};
        if y<i64::MAX/100 {y=10*y+d as i64;}
        c=f.get();
    }
    f.unget();
    Some(if negative {-y} else {y})
}

/// A decimal number that begins with `c`.
#[inline(always)]
fn decimal<S:Source>(f:&mut Reader<S>,first:u8,pok:bool)->(r:Number<S>)
    requires old(f).after(first)
    ensures final(f).wf(),final(f).source.len()==old(f).source.len()
{
    let mut c=first;
    let mut gotdig=false;
    let mut gotrad=false;
    let mut point=0i64;
    while c==48
        invariant f.after(c),f.source.len()==old(f).source.len()
        decreases f.source.len()+1-f.pos
    {
        gotdig=true;
        c=f.get();
    }
    if c==46 {
        gotrad=true;
        c=f.get();
        while c==48
            invariant f.after(c),f.source.len()==old(f).source.len()
            decreases f.source.len()+1-f.pos
        {
            gotdig=true;
            point=point.wrapping_sub(1);
            c=f.get();
        }
    }
    let at=f.pos-1;
    let mut high=0u64;
    let mut low=0u64;
    let mut used=0u32;
    let mut count=0i64;
    let mut more=false;
    loop
        invariant f.after(c),f.source.len()==old(f).source.len(),used<=2*WORD_DIGITS,
            high<ten(if used<19{used as int}else{19}),low<ten(used-19)
        ensures f.after(c),f.source.len()==old(f).source.len(),used<=2*WORD_DIGITS
        decreases f.source.len()+1-f.pos
    {
        if let Some(d)=dec(c) {
            count=count.wrapping_add(1);
            proof {reveal_with_fuel(ten,20);}
            if used<WORD_DIGITS {
                high=high*10+d as u64;
                used+=1;
            } else if used<2*WORD_DIGITS {
                low=low*10+d as u64;
                used+=1;
            } else {
                more=more || d!=0;
                if gotrad {c=f.get();break;}
            }
        } else if c==46&&!gotrad {
            gotrad=true;
            point=count;
        } else {
            break;
        }
        c=f.get();
    }
    // Only a full coefficient past the radix can leave another digit here.
    while dec(c).is_some()
        invariant f.after(c),f.source.len()==old(f).source.len()
        decreases f.source.len()+1-f.pos
    {
        more=more || c!=48;
        count=count.wrapping_add(1);
        c=f.get();
    }
    if count!=0 {gotdig=true;}
    if !gotrad {point=count;}
    if gotdig&&same(c,101) {
        match exponent(f,pok) {
            Some(e)=>{point=point.wrapping_add(e);}
            None=>{
                if !pok {
                    f.reject();
                    return Number::Nothing;
                }
                f.unget();
            }
        }
    } else {
        f.unget();
    }
    if !gotdig {
        f.reject();
        return Number::Invalid;
    }
    if count==0 {return Number::Zero;}
    let digits=Again{source:f.source.twin(),at};
    Number::Decimal(Decimal{words:[high,low],used,more,count,point,digits})
}

/// The value of a hexadecimal digit.
#[inline(always)]
fn hex(c:u8)->(r:Option<u32>)
    ensures r.is_some() ==> c!=0 && r.unwrap()<16
{
    if c>=48&&c<=57 {Some((c-48) as u32)}
    else if c>=97&&c<=102 {Some((c-87) as u32)}
    else if c>=65&&c<=70 {Some((c-55) as u32)}
    else {None}
}
/// The number behind 0x.
fn hexadecimal<S:Source>(f:&mut Reader<S>,pok:bool)->(r:Number<S>)
    requires old(f).wf(),old(f).pos>=2
    ensures final(f).wf(),final(f).source.len()==old(f).source.len()
{
    let mut first=0u32;
    let mut next=0u128;
    let mut used=0u32;
    let mut more=false;
    let mut gotrad=false;
    let mut gotdig=false;
    let mut point=0i64;
    let mut count=0i64;
    let mut c=f.get();
    while c==48
        invariant f.after(c),f.pos>=3,f.source.len()==old(f).source.len()
        decreases f.source.len()+1-f.pos
    {
        gotdig=true;
        c=f.get();
    }
    if c==46 {
        gotrad=true;
        c=f.get();
        while c==48
            invariant f.after(c),f.pos>=4,f.source.len()==old(f).source.len()
            decreases f.source.len()+1-f.pos
        {
            gotdig=true;
            point=point.wrapping_sub(1);
            c=f.get();
        }
    }
    loop
        invariant f.after(c),f.pos>=3,gotrad ==> f.pos>=4,f.source.len()==old(f).source.len(),used<=TAIL
        ensures f.after(c),f.pos>=3,gotrad ==> f.pos>=4,f.source.len()==old(f).source.len(),used<=TAIL
        decreases f.source.len()+1-f.pos
    {
        if let Some(d)=hex(c) {
            gotdig=true;
            if count<8 {
                first=first.wrapping_mul(16).wrapping_add(d);
            } else if used<TAIL {
                next=next.wrapping_mul(16).wrapping_add(d as u128);
                used+=1;
            } else if d!=0 {
                more=true;
            }
            count=count.wrapping_add(1);
        } else if c==46&&!gotrad {
            point=count;
            gotrad=true;
        } else {
            break;
        }
        c=f.get();
    }
    if !gotdig {
        f.unget();
        if pok {
            f.unget();
            if gotrad {f.unget();}
        } else {
            f.reject();
        }
        return Number::Zero;
    }
    if !gotrad {point=count;}
    while count<8
        decreases 8-count
    {
        first=first.wrapping_mul(16);
        count+=1;
    }
    let mut e=0i64;
    if same(c,112) {
        match exponent(f,pok) {
            Some(x)=>{e=x;}
            None=>{
                if !pok {
                    f.reject();
                    return Number::Nothing;
                }
                f.unget();
            }
        }
    } else {
        f.unget();
    }
    let exponent=e.wrapping_add(point.wrapping_mul(4)).wrapping_sub(32);
    if first==0 {return Number::Zero;}
    Number::Hexadecimal(Hexadecimal{first,next,used,more,exponent})
}

/// How many letters from `c` on spell the word. `c` becomes the first other one, or
/// the last letter of the whole word.
#[inline(always)]
fn spell<S:Source,const N:usize>(f:&mut Reader<S>,c:&mut u8,word:[u8;N])->(r:usize)
    requires old(f).after(*old(c)),N>0,forall|i:int| 0<=i<N ==> #[trigger] word@[i]!=32
    ensures r<=N,final(f).after(*final(c)),final(f).source.len()==old(f).source.len(),
        final(f).pos==old(f).pos+if r<N {r as int} else {N-1},
        r==0 ==> *final(c)==*old(c),r==N ==> *final(c)!=0
{
    let mut i=0;
    while i<N
        invariant_except_break i<N
        invariant f.after(*c),f.source.len()==old(f).source.len(),f.pos==old(f).pos+i,
            forall|j:int| 0<=j<N ==> #[trigger] word@[j]!=32,i==0 ==> *c==*old(c)
        ensures i<N
        decreases N-i
    {
        if !same(*c,word[i]) {break;}
        i+=1;
        if i==N {return N;}
        *c=f.get();
    }
    i
}

/// The number at the current position, and whether it is negative. Without `pok`
/// there is one character of pushback only, as for scanf.
#[inline(always)]
pub(super) fn read<S:Source>(f:&mut Reader<S>,pok:bool)->(r:(bool,Number<S>))
    requires old(f).pos()==0,old(f).len()<usize::MAX
    ensures final(f).pos()<=final(f).len()==old(f).len()
{
    let mut c=f.get();
    while c==32||c>=9&&c<=13
        invariant f.after(c),f.source.len()==old(f).source.len()
        decreases f.source.len()+1-f.pos
    {c=f.get();}
    let mut negative=false;
    if c==43||c==45 {
        negative=c==45;
        c=f.get();
    }
    let mut i=spell(f,&mut c,[105,110,102,105,110,105,116,121]);
    if i==3||i==8||i>3&&pok {
        if i!=8 {
            f.unget();
            if pok {
                while i>3
                    invariant 3<=i<=8,f.wf(),f.pos>=i-3,f.source.len()==old(f).source.len()
                    decreases i
                {
                    f.unget();
                    i-=1;
                }
            }
        }
        return (negative,Number::Infinity);
    }
    if i==0 {i=spell(f,&mut c,[110,97,110]);}
    if i==3 {
        if f.get()!=40 {
            f.unget();
            return (negative,Number::Nan);
        }
        let ghost start=f.pos;
        let mut length=1usize;
        loop
            invariant f.wf(),f.pos==start+length-1,length>=1,start>=1,f.source.len()==old(f).source.len()
            decreases f.source.len()-f.pos
        {
            c=f.get();
            if c>=48&&c<=57||c>=65&&c<=90||c>=97&&c<=122||c==95 {
                length+=1;
                continue;
            }
            if c==41 {return (negative,Number::Nan);}
            f.unget();
            if !pok {
                f.reject();
                return (negative,Number::Invalid);
            }
            f.pos-=length;
            return (negative,Number::Nan);
        }
    }
    if i!=0 {
        f.reject();
        return (negative,Number::Invalid);
    }
    if c==48 {
        c=f.get();
        if same(c,120) {return (negative,hexadecimal(f,pok));}
        f.unget();
        c=48;
    }
    (negative,decimal(f,c,pok))
}
}
