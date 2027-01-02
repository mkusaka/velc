//! Floating input items. The item is read byte by byte and rewritten as
//! digits and a scale in a buffer of fixed size; velc-strtod converts that.
#![allow(clippy::assign_op_pattern, clippy::while_let_loop)] // as the verifier reads them
use super::super::caller::Room;
use super::item::{Item, Source};
use super::{EINVAL, Fail, FloatValue, Size, decode, errno};
use core::mem::MaybeUninit;
use vstd::prelude::*;

unsafe extern "C" {
    fn __velc_scan_float80(s: *const u8, len: usize, out: *mut FloatValue) -> usize;
    fn __velc_scan_float(
        s: *const u8,
        len: usize,
        double: bool,
        narrow: bool,
        out: *mut u64,
    ) -> usize;
    fn __velc_scan_limbs(
        x: *mut [u32; LIMBS],
        limbs: usize,
        digits: u32,
        point: i64,
        negative: bool,
        out: *mut FloatValue,
    );
}

verus! {
/// Binary64 midpoints need at most 768 significant digits. The x87 guard
/// also compares distances of multiples of 2^-65 ulp at 0.5 and 1.5 ulp.
/// Those boundaries end by decimal place 1074+65, after 323 leading zeros.
/// Only then can one sticky digit stand for the rest.
#[cfg(target_arch = "x86_64")]
const DIGITS:usize=816;
#[cfg(target_arch = "aarch64")]
const DIGITS:usize=800;
/// Limbs of nine digits in the ring of the conversion.
const LIMBS:usize=2048;
/// Sign, radix prefix, the digit for the rest, and the scale.
const EXTRA:usize=16;
const SCALE_LIMIT:i32=1000000;
/// Next length if a significant digit still fits.
#[inline(always)]
fn keep_digit(used:usize,cap:usize)->(r:Option<usize>)
    ensures r.is_some()==(used<cap),r.is_some() ==> r.unwrap()==used+1<=cap
{if used<cap{Some(used+1)}else{None}}
/// Append a digit to an exponent. Beyond 10^17 the digits do not matter.
#[inline(always)]
fn exponent_step(old:i64,d:u8)->(r:i64)
    requires 0<=old<=1000000000000000009,d<10
    ensures 0<=r<=1000000000000000009,
        old<=100000000000000000 ==> r==old*10+d,
        old>100000000000000000 ==> r==old
{if old<=100000000000000000{old*10+d as i64}else{old}}
/// Exponent for `kept` digits as an integer when the radix point stood after
/// `point` digits. Values outside of the limit overflow or underflow anyway.
fn scale(point:i64,exponent:i64,kept:usize,hex:bool)->(r:i32)
    ensures -SCALE_LIMIT<=r<=SCALE_LIMIT, ({
        let e=exponent+(point-kept)*if hex{4int}else{1int};
        r==if e>SCALE_LIMIT{SCALE_LIMIT as int}else if e< -SCALE_LIMIT{-SCALE_LIMIT as int}else{e}
    })
{
    let unit:i128=if hex{4}else{1};
    let shift=point as i128-kept as i128;
    assert(-0x2_0000_0000_0000_0000<shift<0x2_0000_0000_0000_0000);
    assert(-0x8_0000_0000_0000_0000<=shift*unit<=0x8_0000_0000_0000_0000) by(nonlinear_arith)
        requires -0x2_0000_0000_0000_0000<shift<0x2_0000_0000_0000_0000,unit==4||unit==1;
    let e=exponent as i128+shift*unit;
    if e>SCALE_LIMIT as i128{SCALE_LIMIT}
    else if e< -(SCALE_LIMIT as i128){-SCALE_LIMIT}
    else{e as i32}
}
spec fn scale_value(d:Seq<u8>)->int {
    (d[0]-48)*1000000+(d[1]-48)*100000+(d[2]-48)*10000+(d[3]-48)*1000
        +(d[4]-48)*100+(d[5]-48)*10+(d[6]-48)
}
fn scale_text(e:i32)->(r:(u8,[u8;7]))
    requires -SCALE_LIMIT<=e<=SCALE_LIMIT
    ensures r.0==if e<0{45u8}else{43u8},
        forall|i:int| 0<=i<7 ==> 48<=#[trigger] r.1@[i]<=57,
        (if e<0{-e}else{e as int})==(r.1@[0]-48)*1000000+(r.1@[1]-48)*100000+(r.1@[2]-48)*10000
            +(r.1@[3]-48)*1000+(r.1@[4]-48)*100+(r.1@[5]-48)*10+(r.1@[6]-48)
{
    let mut v=(if e<0{-e}else{e}) as u32;
    let ghost magnitude=v as int;
    let mut digits=[48u8;7];
    let mut p=7usize;
    while v!=0&&p>0
        invariant p<=7,0<=magnitude<=SCALE_LIMIT,
            forall|i:int| 0<=i<7 ==> 48<=#[trigger] digits@[i]<=57,
            forall|i:int| 0<=i<p ==> #[trigger] digits@[i]==48,
            magnitude==v*ten(7-p as int)+scale_value(digits@),
        decreases p,
    {
        let ghost prior=v as int;
        let ghost before=digits@;
        p-=1;
        let d=v%10;
        digits[p]=48+d as u8;
        v/=10;
        assert(prior==10*v+d);
        assert(scale_value(digits@)==scale_value(before)+d*ten(6-p as int)) by {
            reveal_with_fuel(ten,8);
            assert(p==0||p==1||p==2||p==3||p==4||p==5||p==6);
        }
        assert(ten(7-p as int)==10*ten(6-p as int)) by { reveal_with_fuel(ten,2); }
        assert(prior*ten(6-p as int)==v*ten(7-p as int)+d*ten(6-p as int)) by(nonlinear_arith)
            requires prior==10*v+d,ten(7-p as int)==10*ten(6-p as int);
    }
    proof {
        if p==0 {
            assert(ten(7-p as int)==10000000) by { reveal_with_fuel(ten,8); }
            assert(0<=scale_value(digits@));
            assert(magnitude==(v as int)*10000000+scale_value(digits@));
            assert((v as int)*10000000<=SCALE_LIMIT as int);
            assert(v==0);
        }
    }
    (if e<0{45}else{43},digits)
}

spec fn ten(n:int)->int
    decreases n
{if n<=0{1}else{10*ten(n-1)}}
/// Storage for the text of an item.
struct Paper(MaybeUninit<[u8;DIGITS+EXTRA]>);
impl Paper {
    /// Its bytes, which have no value yet.
    #[verifier::external_body]
    #[inline(always)]
    fn room(&mut self)->(r:Room<'_,u8>)
        ensures r.all().len()==DIGITS+EXTRA
    {
        // SAFETY: the array, borrowed as long as the room.
        unsafe {Room::new(self.0.as_mut_ptr().cast(),DIGITS+EXTRA)}
    }
}
/// The rewritten item.
struct Token<'a> {room:Room<'a,u8>,len:usize}
impl<'a> Token<'a> {
    /// All bytes so far have a value.
    spec fn wf(self)->bool {
        &&& self.room.all().len()==DIGITS+EXTRA && self.len<=DIGITS+EXTRA
        &&& forall|i:int| 0<=i<self.len ==> (#[trigger] self.room.all()[i]).is_init()
    }
    /// Byte `i`.
    spec fn byte(self,i:int)->u8 {self.room.all()[i].value()}
    #[inline(always)]
    fn push(&mut self,b:u8)
        requires old(self).wf(),old(self).len<DIGITS+EXTRA
        ensures final(self).wf(),final(self).len==old(self).len+1,final(self).byte(old(self).len as int)==b,
            forall|i:int| 0<=i<old(self).len ==> #[trigger] final(self).byte(i)==old(self).byte(i)
    {
        self.room.set(self.len,b);
        self.len+=1;
    }
    /// A byte that `push` stored.
    #[inline(always)]
    fn stored(&self,i:usize)->(r:u8)
        requires self.wf(),i<self.len
        ensures r==self.byte(i as int)
    {
        self.room.get(i)
    }
}

/// Read a little-endian keyword, ignoring case. `b` is the next byte on
/// mismatch, or the last byte of a complete keyword.
#[inline(always)]
fn spell<S:Source>(c:&mut Item<S>,b:&mut i32,mut word:u64,len:usize)->(r:usize)
    ensures r<=len
{
    let mut n=0;
    while n<len
        invariant n<=len
        decreases len-n
    {
        if *b|32!=word as u8 as i32 {break;}
        n+=1;
        word>>=8;
        if n<len {*b=c.get();}
    }
    n
}
/// The value of a digit of the base.
#[inline(always)]
fn digit(b:i32,base:u64)->(r:Option<u8>)
    requires base<=36
    ensures r.is_some() ==> r.unwrap()==b as u8,r.is_some()&&base==10 ==> 48<=r.unwrap()<=57
{if b>=0&&decode(b as u8)<base {Some(b as u8)} else {None}}
#[verifier::exec_allows_no_decreases_clause]
fn exponent<S:Source>(c:&mut Item<S>)->(r:Result<i64,Fail>)
{
    let mut b=c.get();
    let negative=b==45;
    if negative||b==43 {b=c.get();}
    if digit(b,10).is_none() {
        c.unget();
        return Err(Fail::Match);
    }
    let mut e:i64=0;
    loop
        invariant 0<=e<=1000000000000000009
    {
        let Some(d)=digit(b,10) else {break;};
        e=exponent_step(e,d-48);
        b=c.get();
    }
    c.unget();
    Ok(if negative {-e} else {e})
}
/// The rest of a significand whose first digits are in the token.
struct Rest {
    /// The next byte.
    b:i32,
    negative:bool,
    /// The radix point was there, after `point` digits.
    dot:bool,
    point:i64,
}
/// Digits in limbs of nine, the last one perhaps with fewer.
struct Ring {x:[u32;LIMBS],limbs:usize,part:u32}
impl Ring {
    spec fn wf(self)->bool {
        &&& self.limbs<=LIMBS-3 && self.part<9
        &&& forall|i:int| 0<=i<self.limbs ==> #[trigger] self.x@[i]<1000000000
        &&& self.limbs<LIMBS-3 ==> self.x@[self.limbs as int]<ten(self.part as int)
        &&& forall|i:int| self.limbs<i<LIMBS-3 ==> #[trigger] self.x@[i]==0
    }
    /// The stored significand starts at its first nonzero digit.
    spec fn some(self)->bool { self.x@[0] != 0 && (self.limbs > 0 || self.part > 0) }
    #[inline(always)]
    fn push(&mut self,d:u8)
        requires old(self).wf(),48<=d<=57
        ensures final(self).wf(),
            old(self).some() || old(self).limbs == 0 && old(self).part == 0 && d != 48 ==> final(self).some(),
    {
        let ghost first=d;
        let d=(d-48) as u32;
        // As in musl, one digit stands for all that do not fit.
        if self.limbs<LIMBS-3 {
            proof {reveal_with_fuel(ten,10);}
            let k=self.limbs;
            self.x[k]=self.x[k]*10+d;
            assert(first!=48 ==> self.x@[k as int]!=0);
            self.part+=1;
            if self.part==9 {
                self.limbs+=1;
                self.part=0;
            }
        } else if d!=0 {
            let last=self.x[LIMBS-4];
            assert(last|1!=0 && (last<1000000000 ==> last|1<1000000000)) by(bit_vector);
            self.x[LIMBS-4]=last|1;
            assert(self.x@[LIMBS-4]!=0);
        }
        proof {
            if old(self).some() || old(self).limbs == 0 && old(self).part == 0 && first != 48 {
                assert(self.x@[0] != 0);
                assert(self.limbs > 0 || self.part > 0);
            }
        }
    }
}
/// The long double of these limbs.
#[verifier::external_body]
#[inline(always)]
fn joined(ring:&mut Ring,point:i64,negative:bool)->FloatValue
    requires old(ring).wf(),old(ring).some()
{
    let mut value=FloatValue{mant:0,se:0};
    // SAFETY: references; the ring is as `push` fills it and not zero.
    unsafe {__velc_scan_limbs(&mut ring.x,ring.limbs,ring.part,point,negative,&mut value)};
    value
}
/// The long double of a whole text.
#[verifier::external_body]
#[inline(always)]
fn long_double(text:&Token<'_>)->FloatValue
    requires text.wf()
{
    let mut value=FloatValue{mant:0,se:0};
    // SAFETY: the token has so many bytes with a value.
    unsafe {__velc_scan_float80(text.room.spot(0).cast_const(),text.len,&mut value)};
    value
}
/// The double or float of a whole text.
#[verifier::external_body]
#[inline(always)]
fn narrower(text:&Token<'_>,double:bool,assigned:bool)->u64
    requires text.wf()
{
    let mut bits=0;
    // SAFETY: the token has so many bytes with a value.
    unsafe {__velc_scan_float(text.room.spot(0).cast_const(),text.len,double,assigned,&mut bits)};
    bits
}
/// The number of a whole text.
#[inline(always)]
fn convert_text(text:&Token<'_>,size:Size,assigned:bool)->FloatValue
    requires text.wf()
{
    if size==Size::Extended {long_double(text)}
    else {FloatValue{mant:narrower(text,size==Size::Long,assigned),se:0}}
}
/// Convert an item with more digits than a token holds; the last `kept` bytes
/// of `text` are the first ones, and the very first is not zero. Not inlined, so that other items do not need the
/// stack of the ring.
#[inline(never)]
#[verifier::exec_allows_no_decreases_clause]
fn long<S:Source>(c:&mut Item<S>,text:&Token<'_>,kept:usize,rest:Rest)->Result<FloatValue,Fail>
    requires text.wf(),0<kept<=text.len,49<=text.byte(text.len-kept)<=57
{
    let negative=rest.negative;
    let mut b=rest.b;
    let mut dot=rest.dot;
    let mut point=rest.point;
    let mut ring=Ring{x:[0;LIMBS],limbs:0,part:0};
    proof {reveal_with_fuel(ten,1);}
    let mut i=text.len-kept;
    while i<text.len
        invariant text.wf(),0<kept<=text.len,text.len-kept<=i<=text.len,ring.wf(),
            49<=text.byte(text.len-kept)<=57,
            i==text.len-kept ==> ring.limbs == 0 && ring.part == 0,
            i>text.len-kept ==> ring.some(),
        decreases text.len-i
    {
        let d=text.stored(i);
        if d>=48&&d<=57 {ring.push(d);}
        i+=1;
    }
    let mut seen=kept as i64;
    loop
        invariant ring.wf(),ring.some()
    {
        if let Some(d)=digit(b,10) {
            ring.push(d);
            seen=seen.wrapping_add(1);
        } else if b==46&&!dot {
            dot=true;
            point=seen;
        } else {
            break;
        }
        b=c.get();
    }
    if !dot {point=seen;}
    if b|32==101 {
        point=point.wrapping_add(exponent(c)?);
    } else {
        c.unget();
    }
    Ok(joined(&mut ring,point,negative))
}
/// The item is no number.
fn refuse<S:Source>(c:&mut Item<S>)->Result<Option<FloatValue>,Fail> {
    c.unget();
    errno(EINVAL);
    Err(Fail::Match)
}
/// Go past zeros in front of the number, which move the radix point only.
/// Returns their number.
#[verifier::exec_allows_no_decreases_clause]
fn zeros<S:Source>(c:&mut Item<S>,b:&mut i32,seen:&mut bool)->i64
    ensures *final(b) as u8!=48
{
    let mut n:i64=0;
    while *b as u8==48 {
        *seen=true;
        n=n.wrapping_add(1);
        *b=c.get();
    }
    n
}
/// Rewrite the open item. As for an integer, there may be blanks in front. A
/// long double with more digits than fit is converted here.
#[verifier::exec_allows_no_decreases_clause]
fn lex<S:Source>(c:&mut Item<S>,extended:bool,out:&mut Token<'_>)->Result<Option<FloatValue>,Fail>
    requires old(out).wf(),old(out).len==0
    ensures final(out).wf()
{
    let mut b=c.solid();
    let negative=b==45;
    if negative||b==43 {
        if negative {out.push(45);}
        b=c.get();
    }
    let first=b|32;
    if first==105 || first==110 {
        let (word,len)=if first==105 {
            (u64::from_le_bytes(*b"infinity"),8)
        } else {
            (u64::from_le_bytes(*b"nan\0\0\0\0\0"),3)
        };
        let n=spell(c,&mut b,word,len);
        if n!=0 {
            if first==105 {
                if n==3 { c.unget(); }
                else if n!=8 { return refuse(c); }
                out.push(105);
                out.push(110);
                out.push(102);
            } else {
                if n!=3 {return refuse(c);}
                if c.get()!=40 {
                    c.unget();
                } else {
                    loop
                        invariant out.wf(),out.len<=1
                    {
                        b=c.get();
                        if b==41 {break;}
                        if digit(b,36).is_none()&&b!=95 {return refuse(c);}
                    }
                }
                out.push(110);
                out.push(97);
                out.push(110);
            }
            return Ok(None);
        }
    }
    let mut hex=false;
    let mut seen=false;
    if b==48 {
        b=c.get();
        hex=b|32==120;
        if hex {
            b=c.get();
            out.push(48);
            out.push(120);
        } else {
            seen=true;
        }
    }
    zeros(c,&mut b,&mut seen);
    let mut dot=b==46;
    let mut point:i64=0;
    if dot {
        b=c.get();
        point=0i64.wrapping_sub(zeros(c,&mut b,&mut seen));
    }
    let mut count:i64=0;
    let mut kept:usize=0;
    let mut more=false;
    loop
        invariant out.wf(),kept<=DIGITS,out.len<=3+kept,kept<=out.len,
            // The zeros in front are gone, so the first digit that is kept is another one.
            kept==0 ==> b as u8!=48 && (b==46 ==> dot),
            kept>0 && !hex ==> 49<=out.byte(out.len-kept)<=57
    {
        if let Some(d)=digit(b,if hex {16} else {10}) {
            seen=true;
            count=count.wrapping_add(1);
            if let Some(n)=keep_digit(kept,DIGITS) {
                kept=n;
                out.push(d);
            } else if extended&&!hex {
                let rest=Rest{b,negative,dot,point};
                let value=long(c,out,kept,rest)?;
                return Ok(Some(value));
            } else if d!=48 {
                more=true;
            }
        } else if b==46&&!dot {
            dot=true;
            point=count;
        } else {
            break;
        }
        b=c.get();
    }
    if !dot {point=count;}
    if !seen {
        if !hex {return refuse(c);}
        c.unget();
        return Err(Fail::Match);
    }
    let mark:u8=if hex {112} else {101};
    let e=if b|32==mark as i32 {
        exponent(c)?
    } else {
        c.unget();
        0
    };
    if kept==0 {
        out.push(48);
        return Ok(None);
    }
    if more {
        out.push(49);
        kept+=1;
    }
    let scale=scale(point,e,kept,hex);
    if scale!=0 {
        let (sign,digits)=scale_text(scale);
        out.push(mark);
        out.push(sign);
        let mut i=0;
        while i<7&&digits[i]==48
            invariant i<=7
            decreases 7-i
        {i+=1;}
        while i<7
            invariant out.wf(),i<=7,out.len+7-i<=DIGITS+EXTRA
            decreases 7-i
        {
            out.push(digits[i]);
            i+=1;
        }
    }
    Ok(None)
}
/// Not inlined, so that other items do not need the stack of the digits.
#[inline(never)]
fn convert<S:Source>(c:&mut Item<S>,size:Size,assigned:bool)->Result<FloatValue,Fail> {
    let mut paper=Paper(MaybeUninit::uninit());
    let mut token=Token{room:paper.room(),len:0};
    if let Some(value)=lex(c,size==Size::Extended,&mut token)? {return Ok(value);}
    Ok(convert_text(&token,size,assigned))
}
/// Read the open item. Integer sizes have no floating type.
pub(super) fn value<S:Source>(c:&mut Item<S>,size:Size,assigned:bool)->Result<FloatValue,Fail> {
    match size {
        Size::Int|Size::Long|Size::Extended=>convert(c,size,assigned),
        _=>Err(Fail::Match),
    }
}
}
