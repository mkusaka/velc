//! Positional conversions for the narrow printf family. Planning performs
//! zero va_arg reads and writes no bytes until the argument map is complete.
#![allow(clippy::collapsible_if, clippy::len_zero)] // as the verifier reads them
use super::narrow_wide::Here;
use super::{
    Args, EINVAL, EOVERFLOW, Input, Out, Res, Significand, Spec, address, double, given_precision,
    long_double, message, save_count, star_width, word,
};
#[cfg(verus_keep_ghost)]
use super::{MAX, printed};
use crate::format_grammar::{ALT, BIG_L, H, HH, J, L, LEFT, LL, PLAIN, T, Z};
#[cfg(verus_keep_ghost)]
use crate::output_bounds::decimal_byte;
use crate::vararg_verified::narrow;
use vstd::prelude::*;

unsafe extern "C" {
    fn strchr(p: *const u8, c: i32) -> *const u8;
}

verus! {

const MAX_POSITION: usize = 9;
const UNUSED: u8 = 0;
const INT: u8 = 1;
const UINT: u8 = 2;
const SHORT: u8 = 3;
const USHORT: u8 = 4;
const SCHAR: u8 = 5;
const UCHAR: u8 = 6;
const LONG: u8 = 7;
const ULONG: u8 = 8;
const LLONG: u8 = 9;
const ULLONG: u8 = 10;
const STRING: u8 = 11;
const ADDRESS: u8 = 12;
const DOUBLE: u8 = 13;
const EXTENDED: u8 = 14;
const COUNT8: u8 = 15;
const COUNT16: u8 = 16;
const COUNT32: u8 = 17;
const COUNT64: u8 = 18;
const COUNTLL: u8 = 19;
const WSTRING: u8 = 20;
const MESSAGE: u8 = 21;

#[allow(clippy::manual_range_contains)]
fn digit_pos(b:u8)->(r:Option<usize>)
    ensures r.is_some()==(b'1'<=b<=b'9'),
        r.is_some() ==> 1<=r.unwrap()<=9 && r.unwrap() as int==b as int-b'0',
{
    if b'1'<=b && b<=b'9' {Some((b-b'0') as usize)} else {None}
}

fn mask_slot(i:usize)->(r:u16)
    requires 1<=i<=9,
    ensures r==1u16<<(i-1), 0<r<=256,
{
    let b=1u16<<(i-1);
    assert(0<b<=256) by(bit_vector) requires 1<=i<=9,b==1u16<<(sub(i,1usize));
    b
}

fn complete(kinds:&[u8],top:usize)->(r:bool)
    requires kinds.len()==10,1<=top<=9,
    ensures r==(forall|i:int|1<=i<=9 ==> (#[trigger] kinds@[i]!=UNUSED) == (i<=top)),
{
    if kinds.len()!=10 {return false;}
    let mut i=1;
    while i<10
        invariant 1<=i<=10,kinds.len()==10,1<=top<=9,
            forall|j:int|1<=j<i ==> (#[trigger] kinds@[j]!=UNUSED) == (j<=top),
        decreases 10-i,
    {
        if (kinds[i]!=UNUSED)!=(i<=top) {return false;}
        i+=1;
    }
    true
}

/// Two conversions can share an argument that is read in the same way.
fn kind_match(old:u8,new:u8)->(r:bool)
    requires UNUSED<new<MESSAGE,
    ensures r==(old==UNUSED||lane_of(old)==lane_of(new)),
{old==UNUSED||lane(old)==lane(new)}

fn exact_prefix(mask:u16,top:usize)->(r:bool)
    requires 1<=top<=9,
    ensures r==(mask==(1u16<<top)-1),
{
    let limit=1u16<<top;
    assert(limit>=2) by(bit_vector) requires 1<=top<=9,limit==1u16<<top;
    mask==limit-1
}

#[inline(always)]
fn register(kinds:&mut [u8],mask:u16,top:usize,i:usize,kind:u8)->(r:Option<(u16,usize)>)
    requires old(kinds).len()==10, 1<=i<=9, 0<kind<MESSAGE,top<=9,
    ensures final(kinds).len()==10,
        r.is_some()==(old(kinds)@[i as int]==UNUSED||lane_of(old(kinds)@[i as int])==lane_of(kind)),
        r.is_some() ==> {
            let (bits,high)=r.unwrap();
            &&& bits==mask|(1u16<<(i-1))
            &&& high==if top>i {top}else{i}
        },
        forall|j:int|0<=j<10 ==> #[trigger] final(kinds)@[j] ==
            if r.is_some() && j==i {kind} else {old(kinds)@[j]},
{
    if i >= kinds.len() {return None;}
    if !kind_match(kinds[i],kind) {return None;}
    kinds[i]=kind;
    Some((mask|mask_slot(i),if top>i{top}else{i}))
}

spec fn lane_of(kind:u8)->u8 {
    if INT<=kind<=UCHAR {1}
    else if LONG<=kind<=ULLONG {2}
    else if kind==STRING||kind==ADDRESS||COUNT8<=kind<=WSTRING {3}
    else if kind==DOUBLE {4}
    else if kind==EXTENDED {5}
    else {0}
}
#[allow(clippy::manual_range_contains)]
fn lane(kind:u8)->(r:u8)
    ensures r<=5,r==lane_of(kind),
        (r==1)==(INT<=kind<=UCHAR),
        (r==2)==(LONG<=kind<=ULLONG),
        (r==3)==(kind==STRING||kind==ADDRESS||COUNT8<=kind<=WSTRING),
        (r==4)==(kind==DOUBLE),
        (r==5)==(kind==EXTENDED),
{
    if INT<=kind&&kind<=UCHAR{1}
    else if LONG<=kind&&kind<=ULLONG{2}
    else if kind==STRING||kind==ADDRESS||COUNT8<=kind&&kind<=WSTRING{3}
    else if kind==DOUBLE{4}
    else if kind==EXTENDED{5}
    else{0}
}

fn width_fits(w:usize,count:usize)->(r:bool)
    requires count<=2147483647,
    ensures r==(w as int+count<=2147483647),
{ w<=2147483647usize-count }

pub(super) fn stores_count(len:u8)->(r:bool)
    ensures r == matches!(len, PLAIN|HH|H|L|J|Z|T|LL|BIG_L),
{ matches!(len, PLAIN|HH|H|L|J|Z|T|LL|BIG_L) }

pub(super) fn takes_errno(c:u8,len:u8)->(r:bool)
    ensures r == (c == b'm' && len == PLAIN),
{ c == b'm' && len == PLAIN }

pub(super) open spec fn plain_argument(c:u8)->bool {
    matches!(c,b'd'|b'i'|b'o'|b'u'|b'x'|b'X'|b'c'|b's'|b'p'|b'n'|b'C'|b'S'|
        b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')
}

pub(super) fn takes_plain(c:u8)->(r:bool)
    ensures r==plain_argument(c),
{
    super::conversion(c,PLAIN)!=0 || super::is_float(c) || matches!(c,b'n'|b'C'|b'S')
}

fn format_kind(c:u8,len:u8)->(r:u8)
    ensures r<=MESSAGE,
      len==PLAIN ==> (r!=UNUSED && r!=MESSAGE)==plain_argument(c),
      (r==DOUBLE) == ((len==PLAIN||len==L) && matches!(c,b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')),
      (r==EXTENDED) == (len==BIG_L && matches!(c,b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')),
      (r==ADDRESS)==(len==PLAIN&&c==b'p'),
      (r==STRING)==(len==PLAIN&&c==b's'),
{
    match c {
        b'd'|b'i'|b'o'|b'u'|b'x'|b'X' => {
            let signed=c==b'd'||c==b'i';
            match len {
                PLAIN=>if signed{INT}else{UINT},
                H=>if signed{SHORT}else{USHORT},
                HH=>if signed{SCHAR}else{UCHAR},
                L|J|Z|T=>if signed{LONG}else{ULONG},
                LL=>if signed{LLONG}else{ULLONG},
                _=>UNUSED,
            }
        }
        b'n'=>match len {
            PLAIN=>COUNT32, HH=>COUNT8, H=>COUNT16,
            L|J|Z|T|BIG_L=>COUNT64, LL=>COUNTLL, _=>UNUSED,
        },
        b'm' if takes_errno(c,len)=>MESSAGE,
        b'c' if len==PLAIN=>INT,
        b'c' if len==L=>UINT,
        b'C' if len==PLAIN=>UINT,
        b's' if len==PLAIN=>STRING,
        b's' if len==L=>WSTRING,
        b'S' if len==PLAIN=>WSTRING,
        b'p' if len==PLAIN=>ADDRESS,
        b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G'=>
            if len==BIG_L {EXTENDED}
            else if len==PLAIN||len==L {DOUBLE}
            else {UNUSED},
        _=>UNUSED,
    }
}


impl Field {
    /// No size is above `INT_MAX`, and no position above the largest.
    spec fn fits(self)->bool {
        match self {
            Field::Literal(n)=>n<=MAX,
            Field::Star(Some(i))=>1<=i<=9,
            _=>true,
        }
    }
}

struct Directive {
    pos:Option<usize>,
    flags:u8,
    width:Field,
    prec:Option<Field>,
    len:u8,
    conv:u8,
}
impl Directive {
    spec fn fits(self)->bool {
        &&& self.width.fits()
        &&& self.prec matches Some(f) ==> f.fits()
        &&& self.pos matches Some(i) ==> 1<=i<=9
    }
}

pub(super) type Plan=[u8;MAX_POSITION+1];


/// Only such a format can have positions.
#[verifier::external_body]
pub(super) fn has_dollar(fmt:&Input<'_>)->bool {
    // SAFETY: a string that ends.
    !unsafe{strchr(fmt.place(),i32::from(b'$'))}.is_null()
}

#[allow(clippy::manual_range_contains)]
fn is_digit(b:u8)->(r:bool)
    ensures r==decimal_byte(b),
{b'0'<=b && b<=b'9'}

/// A position with its dollar sign, if there is one.
fn position(input:&mut Input<'_>,saw:&mut bool)->(r:Result<Option<usize>,i32>)
    ensures final(input).rest().len()<=old(input).rest().len(),
        r matches Ok(Some(i)) ==> 1<=i<=9,
{
    let mut look=input.again();
    let first=look.peek();
    if !is_digit(first) {return Ok(None);}
    look.pop();
    let single=!is_digit(look.peek());
    if !single {look.digits();}
    if look.peek()!=b'$' {return Ok(None);}
    *saw=true;
    if !single {return Err(EINVAL);}
    let Some(i)=digit_pos(first) else {return Err(EINVAL);};
    look.pop();
    *input=look;
    Ok(Some(i))
}

/// A width, or with `precision` a precision, which may be too large.
fn field(input:&mut Input<'_>,saw:&mut bool,precision:bool)->(r:Result<Field,i32>)
    ensures final(input).rest().len()<=old(input).rest().len(),
        r matches Ok(f) ==> f.fits(),
{
    if input.peek()==b'*' {
        input.pop();
        return Ok(Field::Star(position(input,saw)?));
    }
    match input.number() {
        Some(v)=>Ok(Field::Literal(v)),
        None=>{
            if !precision {return Err(EOVERFLOW);}
            input.digits();
            Ok(Field::Overflow)
        }
    }
}

fn directive(input:&mut Input<'_>,saw:&mut bool)->(r:Result<Directive,i32>)
    ensures final(input).rest().len()<=old(input).rest().len(),
        r matches Ok(d) ==> d.fits(),
{
    let pos=position(input,saw)?;
    let flags=input.flags();
    let width=field(input,saw,false)?;
    let mut prec=None;
    if input.peek()==b'.' {
        input.pop();
        prec=Some(field(input,saw,true)?);
    }
    let len=input.length();
    let conv=input.pop();
    Ok(Directive{pos,flags,width,prec,len,conv})
}

/// Checks a format up to the first conversion that takes an argument, which
/// the reference does before it writes anything.
pub(super) fn preflight(mut input:Input<'_>)->Res {
    loop
        decreases input.rest().len(),
    {
        let b=input.pop();
        if b==0 {return Ok(());}
        if b!=b'%' {continue;}
        if input.peek()==b'%' {
            input.pop();
            continue;
        }
        // A literal precision cannot fail preflight, even on overflow. %m takes no argument.
        let mut look=input.again();
        if look.peek()==b'.' {look.pop();look.digits();}
        if takes_plain(look.peek()) {return Ok(());}
        let mut saw=false;
        let d=directive(&mut input,&mut saw)?;
        match format_kind(d.conv,d.len) {
            UNUSED=>return Err(EINVAL),
            MESSAGE=>{}
            _=>return Ok(()),
        }
    }
}

/// Whether the conversion takes a precision that is too large as none at all.
pub(super) fn ignores_overflow(conv:u8)->(r:bool)
    ensures r==matches!(conv,b'c'|b'C'|b's'|b'S'|b'm'|b'n'),
{matches!(conv,b'c'|b'C'|b's'|b'S'|b'm'|b'n')}

/// Whether the flag `#` replaces a precision that is too large: with it `%o`
/// prints at least one digit more than the number has.
pub(super) fn replaces_overflow(flags:u8,conv:u8)->(r:bool)
    ensures r==(flags&ALT!=0 && conv==b'o'),
{flags&ALT!=0 && conv==b'o'}

/// The arguments that the conversions so far take.
struct Marks {
    kinds:Plan,
    mask:u16,
    top:usize,
}
impl Marks {
    fn mark(&mut self,i:Option<usize>,kind:u8)->(r:Res)
        requires 0<kind<MESSAGE,old(self).top<=9,i matches Some(i) ==> 1<=i<=9,
        ensures final(self).top<=9,
    {
        let Some(i)=i else {return Err(EINVAL);};
        let Some((bits,high))=register(&mut self.kinds,self.mask,self.top,i,kind) else {return Err(EINVAL);};
        self.mask=bits;
        self.top=high;
        Ok(())
    }
    /// The width or the precision is an argument.
    fn size(&mut self,f:Field)->(r:Res)
        requires old(self).top<=9,f.fits(),
        ensures final(self).top<=9,
    {
        match f {
            Field::Star(pos)=>self.mark(pos,INT),
            _=>Ok(()),
        }
    }
    fn add(&mut self,d:&Directive)->(r:Res)
        requires old(self).top<=9,d.fits(),
        ensures final(self).top<=9,
    {
        let kind=format_kind(d.conv,d.len);
        if kind==UNUSED {return Err(EINVAL);}
        self.size(d.width)?;
        if let Some(f)=d.prec {self.size(f)?;}
        if kind==MESSAGE {
            return if d.pos.is_some() {Err(EINVAL)} else {Ok(())};
        }
        self.mark(d.pos,kind)
    }
}
// The verifier adds an impl to each enum. Behind the others it changes no symbol.
#[derive(Clone,Copy)]
enum Field {
    Literal(usize),
    Star(Option<usize>),
    Overflow,
}
/// The argument at a position.
#[derive(Clone,Copy)]
enum Value {
    Unused,
    Word(u64),
    Pointer(*const u8),
    Float(u64),
    Extended(Significand,u16),
}

/// How each argument is read, if the format has positions.
#[cold]
pub(super) fn plan(mut input:Input<'_>)->Result<Option<Plan>,i32> {
    let mut saw=false;
    let mut marks=Marks{kinds:[UNUSED;MAX_POSITION+1],mask:0,top:0};
    let mut err=None;
    loop
        invariant marks.top<=9,
        decreases input.rest().len(),
    {
        let b=input.pop();
        if b==0 {break;}
        if b!=b'%' {continue;}
        if input.peek()==b'%' {
            input.pop();
            continue;
        }
        let d=match directive(&mut input,&mut saw) {
            Ok(d)=>d,
            Err(e)=>{
                if !saw {return Ok(None);}
                return Err(match err {Some(first)=>first,None=>e});
            }
        };
        let r=marks.add(&d);
        if err.is_none() {
            if let Err(e)=r {err=Some(e);}
        }
    }
    if !saw {return Ok(None);}
    if let Some(e)=err {return Err(e);}
    if marks.top==0 || !exact_prefix(marks.mask,marks.top) || !complete(&marks.kinds,marks.top) {
        return Err(EINVAL);
    }
    Ok(Some(marks.kinds))
}

type Values=[Value;MAX_POSITION+1];

/// Reads the arguments in their order.
///
/// # Safety
/// The plan has the kinds of the arguments that the program gave.
unsafe fn values(args:&mut Args,plan:&Plan)->Result<Values,i32> {
    let mut out=[Value::Unused;MAX_POSITION+1];
    let mut i=1;
    while i<=MAX_POSITION
        invariant 1<=i<=MAX_POSITION+1,
        decreases MAX_POSITION+1-i,
    {
        let kind=plan[i];
        out[i]=match lane(kind) {
            1=>Value::Word(unsafe{args.int()}? as u32 as u64),
            2=>Value::Word(unsafe{args.word()}?),
            3=>Value::Pointer(unsafe{args.pointer()}?),
            4=>Value::Float(unsafe{args.double_bits()}?),
            5=>{
                let (sig,se)=unsafe{args.long_double_bits()};
                Value::Extended(sig,se)
            }
            _=>if kind==UNUSED {break} else {return Err(EINVAL)},
        };
        i+=1;
    }
    Ok(out)
}

fn selected(values:&Values,pos:Option<usize>)->Result<Value,i32> {
    match pos {
        Some(i)=>if i<=MAX_POSITION {Ok(values[i])} else {Err(EINVAL)},
        None=>Err(EINVAL),
    }
}

fn width_precision(values:&Values,f:Field)->Result<i32,i32>
    requires f.fits(),
{
    match f {
        Field::Literal(v)=>Ok(v as i32),
        Field::Overflow=>Err(EOVERFLOW),
        Field::Star(p)=>match selected(values,p)? {
            Value::Word(v)=>Ok(v as i32),
            _=>Err(EINVAL),
        },
    }
}

/// A precision of these conversions is a number of characters to print.
fn counts_precision(conv:u8)->bool {
    matches!(conv,b'd'|b'i'|b'o'|b'u'|b'x'|b'X'|b'p')
}

/// Follows a format with positions.
///
/// # Safety
/// As for `values`, and the arguments that are pointers lead to the strings and
/// objects that the format names.
#[cold]
pub(super) unsafe fn render(out:&mut Out<'_>,mut input:Input<'_>,args:&mut Args,plan:Plan,Tracked(here):Tracked<&Here<'_>>)->Res
{
    let values=unsafe{values(args,&plan)}?;
    loop
        decreases input.rest().len(),
    {
        let ghost before=input.rest();
        let (text,delimiter)=input.literal();
        proof {
            let (n,pairs)=choose |n:int,pairs:int| printed(before,input.rest(),n,pairs,text@,delimiter);
            assert(text.len()==n+pairs && input.rest().len()==before.len()-n-2*pairs);
        }
        out.bytes(text)?;
        if delimiter==0 {return Ok(());}
        if text.len()!=0 {continue;}
        input.pop();
        let mut saw=true;
        let d=directive(&mut input,&mut saw)?;
        out.check()?;
        let Some((width,left))=star_width(width_precision(&values,d.width)?) else {return Err(EOVERFLOW);};
        let prec=match d.prec {
            None=>None,
            Some(f)=>if matches!(f,Field::Overflow) && ignores_overflow(d.conv) {None}
                else if matches!(f,Field::Overflow) && replaces_overflow(d.flags,d.conv) {Some(0)}
                else {given_precision(width_precision(&values,f)?)},
        };
        let len=out.len();
        if let Some(p)=prec {
            if counts_precision(d.conv) && !width_fits(p,len) {return Err(EOVERFLOW);}
        }
        let sp=Spec{flags:if left {d.flags|LEFT} else {d.flags},width,prec,len:d.len,conv:d.conv};
        // The reference counts a floating number or wide text behind its output.
        let kind=super::narrow_wide::route(sp.conv,sp.len);
        if kind==0 && sp.conv!=b'n' && !super::is_float(sp.conv) && !width_fits(width,len) {return Err(EOVERFLOW);}
        let limit=match prec {Some(p)=>p,None=>usize::MAX};
        if d.conv==b'm' {
            sp.pad_word(out,message(limit))?;
            continue;
        }
        match selected(&values,d.pos)? {
            Value::Word(v)=>{
                if kind==1 {super::narrow_wide::character(&sp,out,v as i32,Tracked(here))?;}
                else if d.conv==b'c' {sp.pad_word(out,&[v as u8])?;}
                else {sp.integer(out,narrow(sp.len,v,matches!(sp.conv,b'd'|b'i')),true)?;}
            }
            Value::Pointer(p)=>{
                if kind==2 {unsafe{super::narrow_wide::string(&sp,out,p as *const i32,Tracked(here))}?;}
                else if d.conv==b'n' {unsafe{save_count(p,d.len,len)}?;}
                else if d.conv==b'p' {sp.integer(out,address(p),true)?;}
                else {sp.pad_word(out,unsafe{word(p,limit)})?;}
            }
            Value::Float(v)=>double(&sp,out,v)?,
            Value::Extended(sig,se)=>long_double(&sp,out,sig,se)?,
            Value::Unused=>return Err(EINVAL),
        }
    }
}
}
