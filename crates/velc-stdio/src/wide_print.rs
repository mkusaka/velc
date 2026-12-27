//! The wide printf family. Its conversions of numbers are those of the narrow one.
//! wchar_t is a signed i32.
#![allow(
    clippy::manual_map,
    clippy::manual_range_contains,
    clippy::question_mark
)] // as the verifier reads them
use super::super::caller::{Span, Text, cells_of};
#[cfg(verus_keep_ghost)]
use super::super::caller::{layouts, lendable, place, pointing};
use super::super::format_grammar::{BIG_L, HH, J, L, LL, T, Z};
use super::super::output_bounds::decimal_step;
use super::super::streams::wide_streams as ws;
#[cfg(verus_keep_ghost)]
use super::arguments::fits_wide;
use super::arguments::{promised, text_promised};
use super::*;
use core::marker::PhantomData;
#[path = "wide_positional.rs"]
mod wide_positional;
#[path = "wide_stream_printf.rs"]
mod wide_stream_printf;
use vstd::raw_ptr::{PointsTo, ptr_ref};
use wide_positional::{Access, Kind};
type MbState = [u32; 2];
unsafe extern "C" {
    fn mbrtowc(out: *mut i32, src: *const u8, n: usize, state: *mut MbState) -> usize;
    fn wcrtomb(out: *mut u8, wc: i32, state: *mut MbState) -> usize;
    fn btowc(b: i32) -> u32;
}
verus! {
const EILSEQ:i32=84;
fn wide_byte(c:i32)->(r:u8)
    ensures r==if 0<=c<=127 {c as u8}else{255u8}
{if 0<=c&&c<=127{c as u8}else{255}}
fn wide_flag(c:u8)->(r:Option<u8>)
    ensures r==if c==45{Some(LEFT)}else if c==43{Some(PLUS)}else if c==32{Some(SPACE)}
      else if c==35{Some(ALT)}else if c==48{Some(ZERO)}else if c==39{Some(0u8)}else{None}
{match c{b'-'=>Some(LEFT),b'+'=>Some(PLUS),b' '=>Some(SPACE),b'#'=>Some(ALT),b'0'=>Some(ZERO),b'\''=>Some(0),_=>None}}
fn buffer_result(len:usize,cap:usize)->(r:bool)
    ensures r==(len<cap)
{len<cap}
fn rejected_pointer(physical:usize,debit:usize)->(r:Option<usize>)
    requires debit<=physical
    ensures r.is_some()==(debit<physical),
        r.is_some() ==> r.unwrap()==debit+1 && r.unwrap()<=physical
{if debit<physical{Some(debit+1)}else{None}}
fn adjusted_count(physical:usize,debit:usize)->(r:usize)
    requires debit<=physical
    ensures r+debit==physical
{physical-debit}
fn encoded_length(n:usize)->(r:bool)
    ensures r==(1<=n<=4)
{1<=n&&n<=4}
fn extended_form(len:u8,c:u8)->(r:bool)
    ensures r==(len==BIG_L && (c==97||c==65||c==101||c==69||c==102||c==70||c==103||c==71))
{len==BIG_L && matches!(c,b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')}
fn takes_wchar(len:u8,c:u8)->(r:bool)
    ensures r==((len==0&&(c==67||c==83))||(len==3&&(c==99||c==115)))
{(len==PLAIN&&(c==b'C'||c==b'S'))||(len==L&&(c==b'c'||c==b's'))}

/// The rest of a wide format.
pub(super) struct Source<'a>(pub(super) Text<'a,i32>);
impl<'a> Source<'a> {
    pub(super) closed spec fn left(self)->nat {self.0.rest().len()}
    /// The next character, zero at the end.
    #[inline(always)]
    pub(super) fn peek(&self)->(r:i32)
        ensures r!=0 <==> self.left()>0,
    {*self.0.peek()}
    /// The next character, and goes past it unless it is the end.
    #[inline(always)]
    pub(super) fn advance(&mut self)->(r:i32)
        ensures r!=0 <==> old(self).left()>0,
            final(self).left()==if r==0 {0} else {old(self).left()-1},
    {
        let c= *self.0.peek();
        if c!=0 {self.0.skip();}
        c
    }
    /// The same place once more.
    pub(super) fn again(&self)->(r:Self)
        ensures r.left()==self.left(),
    {Self(self.0.again())}
    /// Goes past the digits here. None if their value is above `INT_MAX`.
    fn digit_run(&mut self)->(r:Option<usize>)
        ensures final(self).left()<=old(self).left(),r matches Some(n) ==> n<=MAX,
    {
        let mut n=0;
        let mut b=wide_byte(self.peek());
        while b>=b'0' && b<=b'9'
            invariant n<=MAX,self.left()<=old(self).left(),b!=0 && b!=255 ==> self.left()>0,
            decreases self.left(),
        {
            match decimal_step(n,b) {Some(next)=>{n=next;},None=>return None}
            self.advance();
            b=wide_byte(self.peek());
        }
        Some(n)
    }
    /// Goes past the digits here, whatever they are.
    fn digits(&mut self)
        ensures final(self).left()<=old(self).left(),
    {
        let mut b=wide_byte(self.peek());
        while b>=b'0' && b<=b'9'
            invariant self.left()<=old(self).left(),b!=0 && b!=255 ==> self.left()>0,
            decreases self.left(),
        {
            self.advance();
            b=wide_byte(self.peek());
        }
    }
    /// The number of an argument with its dollar sign, or zero. `%0$` has no
    /// argument, which 255 says.
    fn argument_index(&mut self)->(r:u8)
        ensures final(self).left()<=old(self).left(),
    {
        let c=wide_byte(self.peek());
        if c<b'0' || c>b'9' || self.0.char_at(1)!=36 {return 0;}
        self.advance();
        self.advance();
        if c==b'0' {255} else {c-b'0'}
    }
    fn field(&mut self)->(r:Option<Field>)
        ensures final(self).left()<=old(self).left(),r matches Some(f) ==> f.fits(),
    {
        if self.peek()==42 {
            self.advance();
            return Some(Field::Star(self.argument_index()));
        }
        match self.digit_run() {Some(n)=>Some(Field::Number(n)),None=>None}
    }
    /// The text behind a percent sign.
    fn directive(&mut self)->(r:Result<Directive,i32>)
        ensures final(self).left()<=old(self).left(),r matches Ok(d) ==> d.fits(),
    {
        let index=self.argument_index();
        let mut flags=0u8;
        loop
            invariant self.left()<=old(self).left(),
            decreases self.left(),
        {
            let c=self.peek();
            match wide_flag(wide_byte(c)) {
                Some(f)=>{flags|=f;self.advance();}
                None=>break,
            }
        }
        let Some(width)=self.field() else {return Err(EOVERFLOW);};
        let mut prec=None;
        if self.peek()==46 {
            self.advance();
            // The conversion decides whether a large precision is an error.
            prec=Some(match self.field() {
                Some(f)=>f,
                None=>{
                    self.digits();
                    Field::Overflow
                }
            });
        }
        let mut c=wide_byte(self.advance());
        let mut len=PLAIN;
        if c==b'h' || c==b'l' {
            let next=wide_byte(self.advance());
            if next==c {
                len=if c==b'h' {HH} else {LL};
                c=wide_byte(self.advance());
            } else {
                len=if c==b'h' {H} else {L};
                c=next;
            }
        } else if c==b'j' || c==b'z' || c==b't' || c==b'L' {
            len=if c==b'j' {J} else if c==b'z' {Z} else if c==b't' {T} else {BIG_L};
            c=wide_byte(self.advance());
        }
        Ok(Directive{flags,width,prec,len,conv:c,index})
    }
    fn next_directive(&mut self)->(r:Result<Option<Directive>,i32>)
        ensures r matches Ok(Some(d)) ==> d.fits() && final(self).left()<old(self).left(),
    {
        loop
            invariant self.left()<=old(self).left(),
            decreases self.left(),
        {
            let c=self.advance();
            if c==0 {return Ok(None);}
            if c!=37 {continue;}
            if self.peek()==37 {
                self.advance();
                continue;
            }
            return Ok(Some(self.directive()?));
        }
    }
}
impl Field {
    spec fn fits(self)->bool {self matches Field::Number(n) ==> n<=MAX}
    fn is_indexed(self)->bool {
        match self {Field::Star(p)=>p!=0,_=>false}
    }
}
struct Directive {
    flags:u8,
    width:Field,
    prec:Option<Field>,
    len:u8,
    conv:u8,
    index:u8,
}
impl Directive {
    spec fn fits(self)->bool {self.width.fits() && (self.prec matches Some(f) ==> f.fits())}
    fn arg_kind(&self)->Result<Kind,i32> {
        let len=self.len;
        Ok(match self.conv {
            b'd'|b'i'|b'o'|b'u'|b'x'|b'X'=>
                if len==PLAIN||len==H||len==HH {Kind::Int}
                else if len!=BIG_L {Kind::Word}
                else {return Err(EINVAL)},
            b'p' if len==PLAIN=>Kind::Pointer,
            b'a'|b'A'|b'f'|b'F'|b'e'|b'E'|b'g'|b'G'=>
                if extended_form(len,self.conv) {Kind::Extended}
                else if len==PLAIN||len==L {Kind::Double}
                else {return Err(EINVAL)},
            b'c' if len==PLAIN||len==L=>Kind::Int,
            b'C' if len==PLAIN=>Kind::Int,
            b's' if len==PLAIN=>Kind::Bytes,
            b's' if len==L=>Kind::Wide,
            b'S' if len==PLAIN=>Kind::Wide,
            b'n'=>match len {
                HH=>Kind::Count8,
                H=>Kind::Count16,
                PLAIN=>Kind::Count32,
                L|LL|J|Z|T|BIG_L=>Kind::Count64,
                _=>return Err(EINVAL),
            },
            b'm' if len==PLAIN=>Kind::Empty,
            _=>return Err(EINVAL),
        })
    }
    /// The conversion with its sizes.
    ///
    /// # Safety
    /// As for `Access`.
    unsafe fn resolve(self,args:&mut Access<'_>)->(r:Result<Spec,i32>)
        requires self.fits(),
        ensures r matches Ok(sp) ==> sp.fits(),
    {
        let mut flags=self.flags;
        let width=match self.width {
            Field::Number(n)=>n,
            Field::Star(i)=>{
                let given=unsafe{args.int(i)}?;
                let Some((n,left))=star_width(given) else {return Err(EOVERFLOW);};
                if left {flags|=LEFT;}
                n
            }
            Field::Overflow=>return Err(EOVERFLOW),
        };
        let prec=match self.prec {
            Some(Field::Number(n))=>Some(n),
            Some(Field::Star(i))=>given_precision(unsafe{args.int(i)}?),
            Some(Field::Overflow)=>{
                if !pos_printf::ignores_overflow(self.conv) {return Err(EOVERFLOW);}
                None
            }
            None=>None,
        };
        Ok(Spec{flags,width,prec,len:self.len,conv:self.conv})
    }
}
// The verifier adds an impl to each enum. Behind the others it changes no symbol.
#[derive(Clone,Copy)]
enum Field {
    Number(usize),
    Star(u8),
    Overflow,
}
/// Whether the locale of this thread has the character.
#[verifier::external_body]
#[inline(never)]
fn encodable(c:i32)->bool {
    let mut scratch=[0_u8;4];
    let mut state=[0;2];
    // SAFETY: no character has more bytes than this array.
    encoded_length(unsafe{wcrtomb(scratch.as_mut_ptr(),c,&mut state)})
}
#[inline(always)]
fn wchar(out:&mut Out<'_>,c:i32)->(r:Res)
    ensures r.is_ok() ==> final(out).text()==old(out).text().push(c),
{
    // A signed wchar_t for an array is first validated by the encoder of the
    // locale. The code units of the C locale are preserved, not replaced.
    if !(0<=c && c<128) && !out.is_stream() && !encodable(c) {return Err(EILSEQ);}
    out.unit(c)
}
/// What the narrow formatter prints.
#[derive(Clone,Copy)]
enum Piece {
    Integer(u64),
    Double(u64),
    LongDouble(Significand,u16),
    Blanks(usize),
}
fn piece(sp:&Spec,out:&mut Out<'_>,p:Piece)->Res
    requires sp.fits(),
{
    match p {
        Piece::Integer(v)=>sp.integer(out,v,false),
        Piece::Double(bits)=>double(sp,out,bits),
        Piece::LongDouble(sig,se)=>long_double(sp,out,sig,se),
        Piece::Blanks(n)=>out.repeat(b' ',n),
    }
}
/// The same for a stream. If it has no buffer, a piece still is one write.
#[verifier::external_body]
fn collected(sp:&Spec,out:&mut Out<'_>,p:Piece)->Res
    requires sp.fits(),
{
    let Some(f)=out.stream().map(Stream::file) else {return Ok(());};
    let mut r=Ok(());
    formatted(f,|| {
        r=piece(sp,out,p);
        0
    });
    r
}
/// Numbers and padding go through the narrow formatter. Characters are written one
/// by one.
fn number(sp:&Spec,out:&mut Out<'_>,p:Piece)->Res
    requires sp.fits(),
{
    if out.is_stream() {collected(sp,out,p)} else {piece(sp,out,p)}
}
fn blanks(sp:&Spec,out:&mut Out<'_>,n:usize)->Res
    requires sp.fits(),
{
    if n==0 || out.failed() {return Ok(());}
    number(sp,out,Piece::Blanks(n))
}

/// The multibyte string of an argument, read from its start. It need not end behind
/// `limit` characters: the next byte is there as long as there are fewer and none
/// before is zero. A byte that was read belongs to a character before the next one
/// is read.
#[verifier::external_body]
tracked struct Letters<'a> {_p:PhantomData<&'a u8>}
impl<'a> Letters<'a> {
    uninterp spec fn at(self)->*const u8;
    uninterp spec fn limit(self)->int;
    /// The bytes that were read.
    uninterp spec fn read(self)->int;
    /// The characters that these make.
    uninterp spec fn done(self)->int;
    /// A byte that was read and is no part of a character yet, or the zero.
    uninterp spec fn last(self)->Option<u8>;
    /// The state of the decoder, unless a character starts here.
    uninterp spec fn state(self)->Option<MbState>;
    /// A byte may be read unless `done` is the limit.
    spec fn is(self,at:*const u8,limit:int,read:int,done:int)->bool {
        self.at()==at && self.limit()==limit && self.read()==read && self.done()==done && self.last() is None
    }
    /// The same but for the last byte.
    spec fn follows(self,s:Self)->bool {
        self.at()==s.at() && self.limit()==s.limit() && self.read()==s.read()
    }
}
/// # Safety
/// `at` is such a string, and nobody changes it during `'a`.
#[verifier::external_body]
#[inline(always)]
unsafe fn letters<'a>(at:*const u8,limit:usize)->(r:Tracked<Letters<'a>>)
    requires limit==0 || lendable(at as *mut u8,1),
    ensures r@.is(at,limit as int,0,0),r@.state() is None,
{
    let _=(at,limit);
    Tracked::assume_new()
}
/// The next byte.
#[verifier::external_body]
#[inline(always)]
fn letter<'a>(Tracked(s):Tracked<&mut Letters<'a>>)->(r:Tracked<&'a PointsTo<u8>>)
    requires old(s).done()<old(s).limit(),old(s).last() is None,
    ensures
        r@.ptr()==place(old(s).at() as *mut u8,old(s).read()),r@.is_init(),
        0<=old(s).read(),old(s).at()@.addr+old(s).read()+1<=usize::MAX,
        final(s).at()==old(s).at(),final(s).limit()==old(s).limit(),final(s).done()==old(s).done(),
        final(s).read()==old(s).read()+1,final(s).last()==Some(r@.value()),final(s).state()==old(s).state(),
{
    Tracked::assume_new()
}
/// Reads the next byte.
#[inline(always)]
fn byte(at:*const u8,i:usize,Tracked(s):Tracked<&mut Letters<'_>>)->(r:u8)
    requires old(s).is(at,old(s).limit(),i as int,old(s).done()),old(s).done()<old(s).limit(),
    ensures
        i<usize::MAX,final(s).at()==at,final(s).limit()==old(s).limit(),final(s).done()==old(s).done(),
        final(s).read()==i+1,final(s).last()==Some(r),final(s).state()==old(s).state(),
{
    broadcast use vstd::layout::layout_of_primitives;
    let ghost first=s.read();
    let Tracked(one)=letter(Tracked(s));
    assert(first*crate::caller::width::<u8>()==first) by(nonlinear_arith)
        requires crate::caller::width::<u8>()==1;
    *ptr_ref(at.with_addr(at.addr()+i),Tracked(one))
}
/// Whether the last byte, which starts a character, is one in every locale.
#[verifier::external_body]
#[inline(always)]
fn single(b:u8,Tracked(s):Tracked<&mut Letters<'_>>)->(r:bool)
    requires old(s).last()==Some(b),b!=0,old(s).state() is None,
    ensures
        r==(b<128),final(s).follows(*old(s)),final(s).state() is None,
        final(s).last()==(if r {None} else {Some(b)}),
        final(s).done()==old(s).done()+(if r {1int} else {0}),
{b<128}
/// `mbrtowc` with the last byte. One if that completes a character, and -2 if it
/// needs more.
#[verifier::external_body]
#[inline(always)]
fn decode(b:u8,wc:&mut i32,state:&mut MbState,Tracked(s):Tracked<&mut Letters<'_>>)->(r:usize)
    requires
        old(s).last()==Some(b),b!=0,
        old(state)@==(match old(s).state() {Some(x)=>x@,None=>seq![0u32,0u32]}),
    ensures
        final(s).follows(*old(s)),
        r==1 ==> final(s).last() is None && final(s).state() is None && final(s).done()==old(s).done()+1,
        r==usize::MAX-1 ==> final(s).last() is None && final(s).state()==Some(*final(state))
            && final(s).done()==old(s).done(),
{
    // SAFETY: references to a character, a byte and a state.
    unsafe{mbrtowc(wc,&b,1,state)}
}
/// The next character and where it ends. None at the end of the string.
#[inline(always)]
fn narrow_char(at:*const u8,i:usize,Tracked(s):Tracked<&mut Letters<'_>>)->(r:Result<Option<(i32,usize)>,i32>)
    requires old(s).is(at,old(s).limit(),i as int,old(s).done()),old(s).done()<old(s).limit(),old(s).state() is None,
    ensures r matches Ok(Some(x)) ==>
        final(s).is(at,old(s).limit(),x.1 as int,old(s).done()+1) && final(s).state() is None,
{
    let first=byte(at,i,Tracked(s));
    if first==0 {return Ok(None);}
    if single(first,Tracked(s)) {return Ok(Some((first as i32,i+1)));}
    Ok(Some(long_char(at,i,first,Tracked(s))?))
}
/// The character that starts with `first`, the byte at `i`.
#[inline(never)]
fn long_char(at:*const u8,i:usize,first:u8,Tracked(s):Tracked<&mut Letters<'_>>)->(r:Result<(i32,usize),i32>)
    requires
        i<usize::MAX,first!=0,old(s).at()==at,old(s).read()==i+1,old(s).last()==Some(first),
        old(s).state() is None,old(s).done()<old(s).limit(),
    ensures r matches Ok(x) ==>
        final(s).is(at,old(s).limit(),x.1 as int,old(s).done()+1) && final(s).state() is None,
{
    // Feed exactly the next byte on each restartable conversion. A precision-
    // limited caller need not supply bytes beyond the completed wide character.
    let mut wc=0;
    let mut state=[0u32;2];
    let mut b=first;
    let mut p=i;
    proof {assert(state@=~=seq![0u32,0u32]);}
    // C narrow arguments are decoded in the calling thread's locale.
    // The already oriented FILE separately owns the output encoding.
    loop
        invariant
            i<=p<=i+3,p<usize::MAX,b!=0,
            s.at()==at,s.limit()==old(s).limit(),s.read()==p+1,s.last()==Some(b),
            s.done()==old(s).done(),old(s).done()<old(s).limit(),
            state@==(match s.state() {Some(x)=>x@,None=>seq![0u32,0u32]}),
        decreases i+4-p,
    {
        let k=decode(b,&mut wc,&mut state,Tracked(s));
        if k==1 {return Ok((wc,p+1));}
        if k!=usize::MAX-1 || p-i==3 {return Err(EILSEQ);}
        p+=1;
        b=byte(at,p,Tracked(s));
        if b==0 {return Err(EILSEQ);}
    }
}
/// The most characters that a string without a precision can have.
const UNLIMITED:usize=0x7fff_ffff;
/// The characters of a multibyte string.
///
/// # Safety
/// `at` is a string, or as for `letters` with the precision as the limit.
unsafe fn narrow_string(out:&mut Out<'_>,sp:&Spec,at:*const u8)->Res
    requires sp.fits(),sp.prec==Some(0usize) || lendable(at as *mut u8,1),
{
    let (lim,all)=match sp.prec {Some(p)=>(p,p),None=>(UNLIMITED,usize::MAX)};
    let Tracked(mut s)=unsafe{letters(at,all)};
    let mut p=0;
    let mut chars:usize=0;
    let mut open=true;
    while chars<lim
        invariant_except_break open,s.is(at,all as int,p as int,chars as int),s.state() is None,
        invariant chars<=lim<=all,lim<=UNLIMITED,
        ensures open ==> chars==lim && s.is(at,all as int,p as int,chars as int),
        decreases lim-chars,
    {
        let Some((_,end))=narrow_char(at,p,Tracked(&mut s))? else {
            open=false;
            break;
        };
        p=end;
        chars+=1;
    }
    if open && sp.prec.is_none() && byte(at,p,Tracked(&mut s))!=0 {return Err(EOVERFLOW);}
    let pad=width_padding(sp.width,chars);
    let long=out.begin(pad+chars)?;
    if sp.flags&LEFT==0 {blanks(sp,out,pad)?;}
    // SAFETY: the same string.
    let Tracked(mut s)=unsafe{letters(at,all)};
    p=0;
    let mut i=0;
    while i<chars
        invariant i<=chars<=lim<=all,s.is(at,all as int,p as int,i as int),s.state() is None,
        decreases chars-i,
    {
        let Some((wc,end))=narrow_char(at,p,Tracked(&mut s))? else {return Err(EILSEQ);};
        wchar(out,wc)?;
        p=end;
        i+=1;
    }
    if sp.flags&LEFT!=0 {blanks(sp,out,pad)?;}
    if long {Err(EOVERFLOW)} else {Ok(())}
}
/// # Safety
/// `at` is a wide string, or has as many characters as the precision says.
unsafe fn wide_string(out:&mut Out<'_>,sp:&Spec,at:*const i32)->Res
    requires sp.fits(),
{
    let (lim,all)=match sp.prec {Some(p)=>(p,p),None=>(UNLIMITED,usize::MAX)};
    let s=unsafe{span(at,all)};
    proof {s.limits();}
    let mut n:usize=0;
    while n<lim
        invariant n<=lim<=all,s.left()==all,n<=s.rest().len()<=all,
        decreases lim-n,
    {
        if s.item(n)==0 {break;}
        n+=1;
    }
    if sp.prec.is_none() && n==lim && s.item(n)!=0 {return Err(EOVERFLOW);}
    let pad=width_padding(sp.width,n);
    let long=out.begin(pad+n)?;
    if sp.flags&LEFT==0 {blanks(sp,out,pad)?;}
    let mut i=0;
    while i<n
        invariant i<=n<=s.rest().len()<=s.left(),
        decreases n-i,
    {
        wchar(out,s.item(i))?;
        i+=1;
    }
    if sp.flags&LEFT!=0 {blanks(sp,out,pad)?;}
    if long {Err(EOVERFLOW)} else {Ok(())}
}
/// The characters at `at` up to a zero, but at most `most`.
///
/// # Safety
/// As for `Span::new`, and for `promised` unless `most` is zero.
#[inline(always)]
unsafe fn span<'a>(at:*const i32,most:usize)->(r:Span<'a,i32>)
    ensures r.left()==most,r.rest().len()<=most,
{
    unsafe{promised(at as *const u8,Ghost(if most==0 {BIG_L} else {PLAIN}))};
    proof {if most!=0 {fits_wide(at as *const u8);}}
    unsafe{Span::new(at,most)}
}
/// `btowc`.
#[verifier::external_body]
#[inline(always)]
fn widened(b:i32)->i32 {
    // SAFETY: a function of the locale without a pointer.
    (unsafe{btowc(b)}) as i32
}
#[verifier::external_body]
fn no_pointer() {super::super::streams::errno(EINVAL);}

/// Follows a wide format. The number of characters, or an error.
///
/// # Safety
/// The arguments are of the kinds that the format names, and those that are
/// pointers lead to the strings and objects that it names.
unsafe fn wide_format(out:&mut Out<'_>,fmt:Text<'_,i32>,args:&mut Args)->(r:Result<usize,i32>)
    ensures r matches Ok(n) ==> n<=MAX,
{
    let mut args=unsafe{Access::new(&fmt,args)}?;
    let mut src=Source(fmt);
    let mut debit:usize=0;
    loop
        decreases src.left(),
    {
        let len=out.len();
        // The output only grows. Its last part is unverified code, so look.
        if debit>len {return Err(EINVAL);}
        let c=src.advance();
        if c==0 {return Ok(adjusted_count(len,debit));}
        if c!=37 {
            wchar(out,c)?;
            continue;
        }
        if src.peek()==37 {
            src.advance();
            wchar(out,37)?;
            continue;
        }
        let parsed=src.directive()?;
        let kind=parsed.arg_kind()?;
        let index=parsed.index;
        if kind.code()==0 && index!=0 {return Err(EINVAL);}
        let sp=unsafe{parsed.resolve(&mut args)}?;
        out.check()?;
        let done=unsafe{convert(out,&sp,kind,index,adjusted_count(len,debit),&mut args)}?;
        if !done {
            // The pinned musl wide engine consumes a genuine void*, then
            // its generated narrow modifier rejects the directive. A -1
            // result is debited from the logical count, not from memory.
            // A negative intermediate count is not propagated: a later
            // signed INT_MAX subtraction in the reference is undefined.
            no_pointer();
            debit=match rejected_pointer(len,debit) {Some(n)=>n,None=>return Err(EINVAL)};
        }
    }
}
/// One conversion. False if it is `%p`, which prints nothing.
///
/// # Safety
/// As for `wide_format`.
unsafe fn convert(out:&mut Out<'_>,sp:&Spec,kind:Kind,index:u8,count:usize,args:&mut Access<'_>)->(r:Result<bool,i32>)
    requires sp.fits(),
{
    match kind {
        Kind::Int=>{
            let v=unsafe{args.int(index)}?;
            if sp.conv==b'c' || sp.conv==b'C' {
                let wc=if takes_wchar(sp.len,sp.conv) {v} else {widened(v)};
                let pad=width_padding(sp.width,1);
                let long=out.begin(pad+1)?;
                if sp.flags&LEFT==0 {blanks(sp,out,pad)?;}
                wchar(out,wc)?;
                if sp.flags&LEFT!=0 {blanks(sp,out,pad)?;}
                if long {return Err(EOVERFLOW);}
            } else {
                let signed=sp.conv==b'd' || sp.conv==b'i';
                number(sp,out,Piece::Integer(narrow(sp.len,v as u32 as u64,signed)))?;
            }
        }
        Kind::Word=>{
            let v=unsafe{args.word(index)}?;
            let signed=sp.conv==b'd' || sp.conv==b'i';
            number(sp,out,Piece::Integer(narrow(sp.len,v,signed)))?;
        }
        Kind::Double=>{
            let bits=unsafe{args.double_bits(index)}?;
            number(sp,out,Piece::Double(bits))?;
        }
        Kind::Extended=>{
            // SysV overflow storage is read as the 64-bit significand
            // plus signed exponent, never promoted through binary64.
            let (sig,se)=unsafe{args.long_double_bits(index)}?;
            number(sp,out,Piece::LongDouble(sig,se))?;
        }
        Kind::Pointer=>{
            unsafe{args.pointer(index)}?;
            return Ok(false);
        }
        Kind::Wide=>{
            let p=unsafe{args.pointer(index)}?;
            unsafe{wide_string(out,sp,p as *const i32)}?;
        }
        Kind::Bytes=>{
            let p=unsafe{args.pointer(index)}?;
            let ghost most:usize=if p@.addr==0 || sp.prec==Some(0usize) {0} else {1};
            // SAFETY: a string that the program gave, unless no byte of it is read.
            unsafe{text_promised(p,Ghost(most))};
            unsafe{narrow_string(out,sp,if p.addr()==0 {null_text()} else {p})}?;
        }
        Kind::Empty=>unsafe{narrow_string(out,sp,error_text())}?,
        Kind::Count8|Kind::Count16|Kind::Count32|Kind::Count64=>{
            let p=unsafe{args.pointer(index)}?;
            unsafe{save_count(p,sp.len,count)}?;
        }
    }
    Ok(true)
}
/// What `%s` prints for a null pointer.
#[inline(always)]
fn null_text()->(r:*const u8)
    ensures lendable(r as *mut u8,1),
{
    let text:&'static [u8]=&[b'(',b'n',b'u',b'l',b'l',b')',0];
    proof {layouts();}
    cells_of(text).0
}
/// The output is all of `cap` characters at most, with its zero.
///
/// # Safety
/// As for `Array::new` and `wide_format`.
unsafe fn to_array(dst:*mut i32,cap:usize,fmt:Text<'_,i32>,args:&mut Args)->(r:Result<Option<usize>,i32>)
    requires cap==0 || pointing(dst),
    ensures r matches Ok(Some(n)) ==> n<=MAX && n<cap,
{
    let mut out=Out::new(Target::Wide(unsafe{Array::new(dst,cap)}));
    let result=unsafe{wide_format(&mut out,fmt,args)};
    out.terminate();
    let count=result?;
    Ok(if buffer_result(count,cap) {Some(count)} else {None})
}
}
/// # Safety
/// Valid wchar_t destination (unless cap==0), format and SysV variadic storage
/// with destination objects and input arrays matching all conversion contracts.
#[unsafe(no_mangle)]
unsafe extern "C" fn vswprintf(
    dst: *mut i32,
    cap: usize,
    fmt: *const i32,
    args: *const VaList,
) -> i32 {
    if cap == 0 {
        return -1;
    }
    match unsafe { to_array(dst, cap, Text::wide(fmt), &mut Args::new(args)) } {
        Ok(Some(count)) => count as i32,
        Ok(None) => -1,
        Err(e) => fail(e, -1),
    }
}
