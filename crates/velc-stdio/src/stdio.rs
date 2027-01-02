#![allow(clippy::byte_char_slices, clippy::len_zero)] // as the verifier reads them
#![allow(clippy::missing_safety_doc)]
use super::caller::{at, head, limited, tail};
#[cfg(verus_keep_ghost)]
use super::caller::{layouts, pointing};
use super::float_fmt::{Repr, render_into};
#[cfg(verus_keep_ghost)]
use super::format_grammar::printed;
use super::format_grammar::{
    ALT, BIG_L, CHARACTER, H, HH, INTEGER, Input, L, LEFT, PLAIN, PLUS, POINTER, SPACE, STRING,
    ZERO, conversion,
};
use super::fragments;
use super::reads::Stream;
use super::streams::{__errno_location, File, OUTPUT, fail, formatted, locked};
#[cfg(target_arch = "x86_64")]
use super::vararg_verified::gp_slot;
use super::vararg_verified::narrow;
use arguments::{Args, error_text, message, save_count, text_promised};
use core::{ffi::c_void, ptr};
use narrow_wide::Here;
use narrow_wide::locale;
use pos_printf::{Value, Values};
use vstd::prelude::*;
use vstd::raw_ptr::expose_provenance;
#[path = "arguments.rs"]
mod arguments;
#[path = "narrow_wide.rs"]
mod narrow_wide;
#[path = "pos_printf.rs"]
mod pos_printf;
#[path = "wide_print.rs"]
mod wide_print;
#[path = "wide_scan.rs"]
mod wide_scan;
#[cfg(verus_keep_ghost)]
use super::output_bounds::{MAX, decoded, eval};
use super::output_bounds::{
    effective_precision, int_padding, render_digits, signed_magnitude, star_width, width_padding,
};
use super::sink::{Array, Out, Target};
#[cfg(verus_keep_ghost)]
use super::sink::{spread, wide};
type Res = Result<(), i32>;
/// Significand of long double with its explicit integer bit: 64 bits for the
/// x86_64 binary80 format and 113 bits for the AArch64 binary128 format.
#[cfg(target_arch = "x86_64")]
pub(super) type Significand = u64;
#[cfg(target_arch = "aarch64")]
pub(super) type Significand = u128;
#[cfg(target_arch = "aarch64")]
/// The cursor of velc-base, with what this unit reads from it.
#[derive(Clone, Copy)]
#[repr(transparent)]
struct VaList(super::arch::VaList);
#[cfg(target_arch = "x86_64")]
#[derive(Clone, Copy)]
#[repr(C)]
struct VaList {
    gp_offset: u32,
    fp_offset: u32,
    overflow: *const u8,
    saved: *const u8,
}
#[cfg(target_arch = "x86_64")]
const _: () = {
    assert!(core::mem::size_of::<VaList>() == 24);
    assert!(core::mem::offset_of!(VaList, overflow) == 8);
    assert!(core::mem::offset_of!(VaList, saved) == 16);
};
#[cfg(target_arch = "x86_64")]
impl VaList {
    fn long_double_bits(&mut self) -> (u64, u16) {
        // SysV AMD64: long double is stack-only, aligned to 16, occupying 16 bytes.
        // The upper six bytes are padding and not read.
        use super::float_fmt::stack_alignment80;
        let pad = stack_alignment80((self.overflow.addr() & 15) as u8);
        unsafe {
            let p = self.overflow.add(pad);
            self.overflow = p.add(16);
            (p.cast::<u64>().read(), p.add(8).cast::<u16>().read())
        }
    }
    fn slot(&mut self) -> Result<*const u8, i32> {
        let (use_stack, offset, next) = gp_slot(self.gp_offset).ok_or(EINVAL)?;
        // GP area width and offsets are checked; real mapped vararg storage
        // and C argument type/alignment remain the FFI call preconditions.
        let p = unsafe {
            if use_stack {
                let p = self.overflow;
                self.overflow = self.overflow.add(8);
                p
            } else {
                self.saved.add(offset)
            }
        };
        self.gp_offset = next;
        Ok(p)
    }
    fn double_bits(&mut self) -> Result<u64, i32> {
        let (offset, next, stack) = super::float_fmt::fp_slot(self.fp_offset).ok_or(EINVAL)?;
        self.fp_offset = next;
        let p = unsafe {
            if stack {
                let q = self.overflow;
                self.overflow = q.add(8);
                q
            } else {
                self.saved.add(offset)
            }
        };
        Ok(unsafe { p.cast::<u64>().read() })
    }
}
#[cfg(target_arch = "aarch64")]
impl VaList {
    fn long_double_bits(&mut self) -> (u128, u16) {
        // The C format promises a long double argument at this position.
        let bits = unsafe { self.0.quad().cast::<u128>().read_unaligned() };
        super::float128::unpack(bits)
    }
    fn slot(&mut self) -> Result<*const u8, i32> {
        // Real mapped vararg storage is the FFI call precondition.
        Ok(unsafe { self.0.general() })
    }
    fn double_bits(&mut self) -> Result<u64, i32> {
        Ok(unsafe { self.0.double().cast::<u64>().read() })
    }
}
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("va_entry.S"));
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    include_str!("../../velc-base/src/arch/va_macro_aarch64.S"),
    include_str!("va_entry_aarch64.S")
);
#[cfg(target_arch = "x86_64")]
use super::float_fmt::render80_into as render_extended;
#[cfg(target_arch = "aarch64")]
use super::float128::render128_into as render_extended;
verus! {
pub(super) const EINVAL:i32=22;
pub(super) const EOVERFLOW:i32=75;

pub(super) struct Spec {
    pub(super) flags:u8,
    pub(super) width:usize,
    pub(super) prec:Option<usize>,
    pub(super) len:u8,
    pub(super) conv:u8,
}
/// `body` in a field of `width` characters.
pub(super) open spec fn justified(left:bool,width:int,body:Seq<i32>)->Seq<i32> {
    if width<=body.len() {body}
    else if left {body+spread(b' ',width-body.len())}
    else {spread(b' ',width-body.len())+body}
}
/// What stands in front of the digits of an integer.
pub(super) open spec fn sign_of(sp:Spec,raw:u64)->Seq<u8> {
    if sp.signed() {
        if raw>=0x8000_0000_0000_0000 {seq![b'-']}
        else if sp.flags&PLUS!=0 {seq![b'+']}
        else if sp.flags&SPACE!=0 {seq![b' ']}
        else {seq![]}
    } else if raw!=0 && (sp.conv==b'p' || sp.flags&ALT!=0 && (sp.conv==b'x'||sp.conv==b'X')) {
        if sp.conv==b'X' {seq![b'0',b'X']} else {seq![b'0',b'x']}
    } else {seq![]}
}
/// `digits` are those of the integer, with none for a zero that a precision of
/// zero asks for, and `zeros` more stand in front of them.
pub(super) open spec fn numeral(sp:Spec,raw:u64,digits:Seq<u8>,zeros:int)->bool {
    let size=if sp.signed() && raw>=0x8000_0000_0000_0000 {0x1_0000_0000_0000_0000-raw} else {raw as int};
    let sign=sign_of(sp,raw).len();
    &&& eval(digits,sp.base() as int)==size
    &&& forall |i:int| 0<=i<digits.len() ==> 0<=decoded(#[trigger] digits[i])<sp.base()
            && (b'0'<=digits[i]<=b'9' || (if sp.conv==b'X' {b'A'<=digits[i]<=b'F'} else {b'a'<=digits[i]<=b'f'}))
    &&& digits.len()==0 <==> size==0 && sp.prec==Some(0usize) && sp.conv!=b'p'
    &&& zeros>=0
    &&& sp.prec matches Some(p) ==> digits.len()+zeros>=p
    &&& sp.conv==b'o' && sp.flags&ALT!=0 && size!=0 ==> zeros>0
    &&& sp.prec is None && sp.flags&(ZERO|LEFT)==ZERO ==> sign+zeros+digits.len()>=sp.width
    // No zero without a reason: the precision, 16 digits of a pointer, the zero in
    // front of an octal number, or the flag.
    &&& zeros>0 ==> {
        ||| sp.prec==Some((zeros+digits.len()) as usize)
        ||| sp.conv==b'p' && sp.prec is Some && zeros+digits.len()==16
        ||| sp.conv==b'o' && sp.flags&ALT!=0 && zeros==1
        ||| sp.prec is None && sp.flags&(ZERO|LEFT)==ZERO && sign+zeros+digits.len()==sp.width
    }
}
impl Spec {
    pub(super) open spec fn signed(self)->bool {self.conv==b'd'||self.conv==b'i'}
    pub(super) open spec fn base(self)->u64 {
        if self.conv==b'o' {8} else if self.conv==b'x'||self.conv==b'X'||self.conv==b'p' {16} else {10}
    }
    /// The sizes of a conversion are never above `INT_MAX`.
    pub(super) open spec fn fits(self)->bool {
        self.width<=MAX && (self.prec matches Some(p) ==> p<=MAX)
    }
    /// Reads a conversion and the arguments for its sizes.
    ///
    /// # Safety
    /// As for `Args`.
    unsafe fn read(input:&mut Input<'_>,args:&mut Args)->(r:Result<Self,i32>)
        ensures
            final(input).rest().len()<=old(input).rest().len(),
            r matches Ok(sp) ==> sp.fits(),
            pos_printf::plain_argument(old(input).rest().push(0u8)[0]) ==> (
                final(input).rest()==old(input).rest().skip(1) &&
                r==Ok::<Self,i32>(Self{flags:0,width:0,prec:None,len:PLAIN,conv:old(input).rest().push(0u8)[0]})),
    {
        let c=input.peek();
        if pos_printf::takes_plain(c) {
            input.pop();
            return Ok(Self{flags:0,width:0,prec:None,len:PLAIN,conv:c});
        }
        let mut flags=input.flags();
        let width=if input.peek()==b'*' {
            input.pop();
            let given=unsafe{args.int()}?;
            let Some((w,left))=star_width(given) else {return Err(EOVERFLOW);};
            if left {flags|=LEFT;}
            w
        } else {
            match input.number() {Some(w)=>w,None=>return Err(EOVERFLOW)}
        };
        let mut overflow=false;
        let mut prec=None;
        if input.peek()==b'.' {
            input.pop();
            if input.peek()==b'*' {
                input.pop();
                prec=given_precision(unsafe{args.int()}?);
            } else {
                prec=input.number();
                overflow=prec.is_none();
            }
        }
        if overflow {input.digits();}
        let len=input.length();
        if overflow && !pos_printf::ignores_overflow(input.peek()) {
            if !pos_printf::replaces_overflow(flags,input.peek()) {return Err(EOVERFLOW);}
            prec=Some(0);
        }
        let conv=input.pop();
        Ok(Self{flags,width,prec,len,conv})
    }
    /// Prints `s` in the field.
    pub(super) fn pad_word(&self,out:&mut Out<'_>,s:&[u8])->(r:Res)
        ensures r.is_ok() ==>
            final(out).text()==old(out).text()+justified(self.flags&LEFT!=0,self.width as int,wide(s@)),
    {
        let padding=width_padding(self.width,s.len());
        out.admits(padding.saturating_add(s.len()))?;
        self.placed(out,s,padding)
    }
    /// Prints `s` and `padding` blanks on one side.
    #[inline(always)]
    fn placed(&self,out:&mut Out<'_>,s:&[u8],padding:usize)->(r:Res)
        requires padding==if self.width>s.len() {self.width-s.len()} else {0},
        ensures r.is_ok() ==>
            final(out).text()==old(out).text()+justified(self.flags&LEFT!=0,self.width as int,wide(s@)),
    {
        if self.flags&LEFT==0 {out.repeat(b' ',padding)?;}
        out.bytes(s)?;
        if self.flags&LEFT!=0 {out.repeat(b' ',padding)?;}
        proof {
            assert(out.text()=~=old(out).text()+justified(self.flags&LEFT!=0,self.width as int,wide(s@)));
        }
        Ok(())
    }
    /// What stands in front of an integer with the magnitude `raw`.
    #[inline(always)]
    fn sign(&self,Ghost(given):Ghost<u64>,raw:u64,negative:bool)->(r:&'static [u8])
        requires
            negative==(self.signed() && given>=0x8000_0000_0000_0000),
            raw==0 <==> given==0,
        ensures r@==sign_of(*self,given),r.len()<=2,
    {
        let r:&'static [u8]=if self.conv==b'd'||self.conv==b'i' {
            if negative {&[b'-']}
            else if self.flags&PLUS!=0 {&[b'+']}
            else if self.flags&SPACE!=0 {&[b' ']}
            else {&[]}
        } else if raw==0 {&[]}
        else if self.conv==b'X' && self.flags&ALT!=0 {&[b'0',b'X']}
        else if self.conv==b'p' || self.conv==b'x' && self.flags&ALT!=0 {&[b'0',b'x']}
        else {&[]};
        proof {assert(r@=~=sign_of(*self,given));}
        r
    }
    /// Prints an integer, given as the two's complement of 64 bits. The narrow printf counts
    /// it first, the wide one behind it.
    pub(super) fn integer(&self,out:&mut Out<'_>,raw:u64,first:bool)->(r:Res)
        requires self.fits(),
        ensures r.is_ok() ==> exists |digits:Seq<u8>,zeros:int| #[trigger] numeral(*self,raw,digits,zeros)
            && final(out).text()==old(out).text()+justified(self.flags&LEFT!=0,self.width as int,
                wide(sign_of(*self,raw))+spread(b'0',zeros)+wide(digits)),
    {
        let signed=self.conv==b'd'||self.conv==b'i';
        let ptr=self.conv==b'p';
        let base=match self.conv {
            b'o'=>8,
            b'x'|b'X'|b'p'=>16,
            _=>10,
        };
        let ghost given=raw;
        let (raw,negative)=signed_magnitude(raw,signed);
        let prefix=self.sign(Ghost(given),raw,negative);
        let (precise,wanted)=match self.prec {Some(p)=>(true,p),None=>(false,0)};
        let (digits,start)=render_digits(raw,base,self.conv==b'X',!precise||wanted!=0||ptr);
        let digits=tail(&digits,start);
        let n=digits.len();
        let precision=effective_precision(wanted,precise,ptr,base==8&&self.flags&ALT!=0,n,raw!=0);
        let (pad,z)=int_padding(self.width,precision,n,prefix.len(),
            self.flags&(ZERO|LEFT)==ZERO && !precise);
        let size=pad+prefix.len()+z+n;
        let long=if first {
            out.admits(size)?;
            false
        } else {
            out.begin(size)?
        };
        // Zeros up to the width, then those of the precision.
        let more=width_padding(precision,n);
        let inner=if more<z {more} else {z};
        proof {
            numbered(*self,given,digits@,z as int,raw,prefix@.len() as int,precision as int);
            assert(prefix@==sign_of(*self,given));
        }
        self.field(out,prefix,z-inner,inner,digits,pad)?;
        if long {Err(EOVERFLOW)} else {Ok(())}
    }
    /// Prints the parts of an integer, and `pad` blanks on one side.
    #[inline(always)]
    fn field(&self,out:&mut Out<'_>,prefix:&[u8],fill:usize,zeros:usize,digits:&[u8],pad:usize)->(r:Res)
        requires
            zeros<=MAX,
            pad==if self.width>prefix.len()+fill+zeros+digits.len() {self.width-prefix.len()-fill-zeros-digits.len()} else {0},
        ensures r.is_ok() ==>
            final(out).text()==old(out).text()+justified(self.flags&LEFT!=0,self.width as int,
                wide(prefix@)+spread(b'0',fill+zeros)+wide(digits@)),
    {
        if self.flags&LEFT==0 {out.repeat(b' ',pad)?;}
        out.bytes(prefix)?;
        out.repeat(b'0',fill)?;
        // For zero, musl sends the digit with the padding of the precision, in the same run.
        if zeros!=0 && digits.len()==1 && digits[0]==b'0' && out.is_stream() {
            out.repeat(b'0',zeros+1)?;
            assert(spread(b'0',zeros+1)=~=spread(b'0',zeros as int)+wide(digits@));
        } else {
            out.repeat(b'0',zeros)?;
            out.bytes(digits)?;
        }
        if self.flags&LEFT!=0 {out.repeat(b' ',pad)?;}
        proof {
            let body=wide(prefix@)+spread(b'0',fill+zeros)+wide(digits@);
            assert(body=~=wide(prefix@)+spread(b'0',fill as int)+spread(b'0',zeros as int)+wide(digits@));
            assert(out.text()=~=old(out).text()+justified(self.flags&LEFT!=0,self.width as int,body));
        }
        Ok(())
    }
}
/// The numbers of `integer` say what `numeral` asks for.
proof fn numbered(sp:Spec,raw:u64,digits:Seq<u8>,zeros:int,size:u64,sign:int,precision:int)
    requires
        sp.fits(),
        size==if sp.signed() && raw>=0x8000_0000_0000_0000 {0x1_0000_0000_0000_0000-raw} else {raw as int},
        sign==sign_of(sp,raw).len(),
        eval(digits,sp.base() as int)==size,
        digits.len()==0 <==> size==0 && sp.prec==Some(0usize) && sp.conv!=b'p',
        forall |i:int| 0<=i<digits.len() ==> 0<=decoded(#[trigger] digits[i])<sp.base()
            && (b'0'<=digits[i]<=b'9' || (if sp.conv==b'X' {b'A'<=digits[i]<=b'F'} else {b'a'<=digits[i]<=b'f'})),
        zeros>=0,digits.len()+zeros>=precision,
        sp.prec matches Some(p) ==> precision>=p,
        sp.conv==b'o' && sp.flags&ALT!=0 && size!=0 ==> precision>digits.len(),
        precision==digits.len()+1 && sp.conv==b'o' && sp.flags&ALT!=0
            || precision==(match sp.prec {Some(p)=>if sp.conv==b'p' && p<16 {16} else {p as int},None=>0}),
        if sp.prec is None && sp.flags&(ZERO|LEFT)==ZERO {
            sign+zeros+digits.len()==if sp.width>sign+precision && sp.width>sign+digits.len() {sp.width as int}
                else if precision>digits.len() {sign+precision} else {sign+digits.len()}
        } else {zeros==if precision>digits.len() {precision-digits.len()} else {0}},
    ensures numeral(sp,raw,digits,zeros),
{}
/// A negative argument is no precision.
fn given_precision(p:i32)->(r:Option<usize>)
    ensures r==if p<0 {None} else {Some(p as usize)},
{if p<0 {None} else {Some(p as usize)}}
/// Prints a finite number in decimal. This code has no proof. It prints only through `out`,
/// and its only unsafe parts are those that `float_fmt.rs` names.
#[verifier::external_body]
#[inline(always)]
fn decimal(sp:&Spec,out:&mut Out<'_>,bits:u64)->Res
    requires sp.fits(),
{super::float80_decimal::decimal64(sp,out,bits)}
#[verifier::external_body]
#[inline(always)]
fn long_decimal(sp:&Spec,out:&mut Out<'_>,sig:Significand,se:u16)->Res
    requires sp.fits(),
{super::float80_decimal::decimal80(sp,out,sig,se)}
fn double(sp:&Spec,out:&mut Out<'_>,bits:u64)->Res
    requires sp.fits(),
{
    if sp.conv!=b'a' && sp.conv!=b'A' && (bits>>52)&0x7ff!=0x7ff {return decimal(sp,out,bits);}
    double_parts(sp,out,bits)
}
// Keep the large byte representation out of every generic caller's frame.
#[inline(never)]
fn double_parts(sp:&Spec,out:&mut Out<'_>,bits:u64)->Res
    requires sp.fits(),
{
    let mut rep=Repr::empty();
    render_into(&mut rep,bits,sp.conv,sp.prec,sp.flags&ALT!=0);
    sp.float_parts(out,&rep)
}
fn long_double(sp:&Spec,out:&mut Out<'_>,sig:Significand,se:u16)->Res
    requires sp.fits(),
{
    if sp.conv!=b'a' && sp.conv!=b'A' && se&0x7fff!=0x7fff {return long_decimal(sp,out,sig,se);}
    long_double_parts(sp,out,sig,se)
}
// Hex/special representation and exact-decimal scratch must never be
// reserved in the same frame, including through compiler inlining.
#[inline(never)]
fn long_double_parts(sp:&Spec,out:&mut Out<'_>,sig:Significand,se:u16)->Res
    requires sp.fits(),
{
    let mut rep=Repr::empty();
    render_extended(&mut rep,sig,se,sp.conv,sp.prec,sp.flags&ALT!=0);
    sp.float_parts(out,&rep)
}
impl Spec {
    /// Prints a number in hexadecimal, or the name of one that is not finite, in the field.
    fn float_parts(&self,out:&mut Out<'_>,rep:&Repr)->(r:Res)
        requires self.fits(),rep.roomy(),rep.ordinary ==> 2<=rep.amount(),!rep.ordinary ==> rep.zeros==0,rep.zeros<=MAX,
        ensures
            r.is_ok() ==> final(out).text().len()>=old(out).text().len()+self.width,
            // A field that is too long prints nothing.
            rep.amount()+rep.zeros>MAX ==> r==Err::<(),i32>(EOVERFLOW) && final(out).text()==old(out).text(),
    {
        let sign:&[u8]=if rep.negative {&[b'-']}
            else if self.flags&PLUS!=0 {&[b'+']}
            else if self.flags&SPACE!=0 {&[b' ']}
            else {&[]};
        let text=rep.bytes();
        let content=text.len()+sign.len()+rep.zeros;
        let pad=width_padding(self.width,content);
        let long=out.begin(pad+content)?;
        let zeros=rep.ordinary && self.flags&(LEFT|ZERO)==ZERO;
        if !zeros && self.flags&LEFT==0 {out.repeat(b' ',pad)?;}
        if rep.ordinary {
            let mut prefix=[0,*at(text,0),*at(text,1)];
            let mut start=1;
            if sign.len()!=0 {
                prefix[0] = *at(sign,0);
                start=0;
            }
            out.bytes(tail(&prefix,start))?;
            if zeros {out.repeat(b'0',pad)?;}
            let rest=tail(text,2);
            if out.is_stream() || rep.zeros!=0 {fragments::hexadecimal(out,rest,rep.zeros)?;} else {out.bytes(rest)?;}
        } else {
            out.bytes(sign)?;
            out.bytes(text)?;
        }
        if self.flags&LEFT!=0 {out.repeat(b' ',pad)?;}
        if long {Err(EOVERFLOW)} else {Ok(())}
    }
}
}
/// One conversion of a double without flags or width, terminated. The length,
/// or nothing if it does not fit.
pub(super) fn plain(dst: &mut [u8], conv: u8, prec: usize, bits: u64) -> Option<usize> {
    let sp = Spec {
        flags: 0,
        width: 0,
        prec: Some(prec),
        len: 0,
        conv,
    };
    let cap = dst.len();
    let mut out = Out::new(Target::Buffer(Array::over(dst)));
    double(&sp, &mut out, bits).ok()?;
    let len = out.terminate();
    (len < cap).then_some(len)
}
verus! {
/// The conversion prints a floating number.
fn is_float(conv:u8)->(r:bool)
    ensures r==matches!(conv,b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G'),
{matches!(conv,b'f'|b'F'|b'e'|b'E'|b'g'|b'G'|b'a'|b'A')}

/// Follows a format, using cached arguments when preflight found positions.
///
/// # Safety
/// The arguments are of the kinds that the format names, and those that are
/// pointers lead to the strings and objects that it names.
#[inline(never)]
unsafe fn format(out:&mut Out<'_>,mut input:Input<'_>,args:&mut Args,values:Option<&Values>,Tracked(here):Tracked<&Here<'_>>)->Res
{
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
        if delimiter==0 {break;}
        if text.len()!=0 {continue;}
        input.pop();
        let (sp,value)=if let Some(values)=values {
            pos_printf::prepare(out,&mut input,values)?
        } else {
            let sp=unsafe{Spec::read(&mut input,args)}?;
            out.check()?;
            let value=unsafe{next_argument(&sp,args)}?;
            (sp,value)
        };
        let limit=match sp.prec {Some(p)=>p,None=>usize::MAX};
        let kind=narrow_wide::route(sp.conv,sp.len);
        match value {
            Value::Word(v)=>{
                if kind==1 {narrow_wide::character(&sp,out,v as i32,Tracked(here))?;}
                else if sp.conv==b'c' {sp.pad_word(out,&[v as u8])?;}
                else {sp.integer(out,narrow(sp.len,v,matches!(sp.conv,b'd'|b'i')),true)?;}
            }
            Value::Pointer(p)=>{
                if kind==2 {unsafe{narrow_wide::string(&sp,out,p as *const i32,Tracked(here))}?;}
                else if sp.conv==b'n' {unsafe{save_count(p,sp.len,out.len())}?;}
                else if sp.conv==b'p' {sp.integer(out,address(p),true)?;}
                else {sp.pad_word(out,unsafe{word(p,limit)})?;}
            }
            Value::Float(v)=>double(&sp,out,v)?,
            Value::Extended(sig,se)=>long_double(&sp,out,sig,se)?,
            Value::Unused=>{
                if !pos_printf::takes_errno(sp.conv,sp.len) {return Err(EINVAL);}
                sp.pad_word(out,message(limit))?;
            }
        }
    }
    Ok(())
}
/// # Safety
/// The next argument matches the conversion.
#[inline(always)]
unsafe fn next_argument(sp:&Spec,args:&mut Args)->Result<Value,i32> {
    let c=sp.conv;
    let len=sp.len;
    let conversion=conversion(c,len);
    if len!=BIG_L && conversion==INTEGER {
        return Ok(Value::Word(match len {
            PLAIN|H|HH=>unsafe{args.int()}? as u32 as u64,
            _=>unsafe{args.word()}?,
        }));
    }
    if is_float(c) && (len==PLAIN||len==L) {
        return Ok(Value::Float(unsafe{args.double_bits()}?));
    }
    if len==BIG_L && c!=b'n' {
        if !is_float(c) {return Err(EINVAL);}
        let (sig,se)=unsafe{args.long_double_bits()};
        return Ok(Value::Extended(sig,se));
    }
    let kind=narrow_wide::route(c,len);
    if kind==1 || conversion==CHARACTER {return Ok(Value::Word(unsafe{args.int()}? as u32 as u64));}
    if c==b'n' && !pos_printf::stores_count(len) {return Err(EINVAL);}
    if kind==2 || c==b'n' || conversion==POINTER || conversion==STRING {
        return Ok(Value::Pointer(unsafe{args.pointer()}?));
    }
    if pos_printf::takes_errno(c,len) {return Ok(Value::Unused);}
    Err(EINVAL)
}
/// The number that `%p` prints. A program can make a pointer of it again.
#[inline(always)]
fn address(p:*const u8)->(r:u64)
    ensures r==p@.addr,
{
    let _=expose_provenance(p as *mut u8);
    p.addr() as u64
}
/// The bytes that `%s` prints, at most `limit`.
///
/// # Safety
/// `p` is null or as for `caller::limited`.
#[inline(always)]
unsafe fn word<'a>(p:*const u8,limit:usize)->(r:&'a [u8])
    ensures r.len()<=limit,
{
    if p.addr()!=0 {
        unsafe{text_promised(p,Ghost(limit))};
        proof {layouts();}
        return unsafe{limited(p,limit)};
    }
    let null:&[u8]=&[b'(',b'n',b'u',b'l',b'l',b')'];
    if limit<null.len() {head(null,limit)} else {null}
}
/// Positional formats are checked before anything is written, others up to the
/// first argument.
fn plan(fmt:&Input<'_>)->Plan {
    let plan=if pos_printf::has_dollar(fmt) {pos_printf::plan(fmt.again())?} else {None};
    if plan.is_none() {pos_printf::preflight(fmt.again())?;}
    Ok(plan)
}
/// Prints, and tells how much that is, or the error.
///
/// # Safety
/// As for `format` and `locale`.
unsafe fn write<'a>(target:Target<'a>,fmt:Input<'_>,args:&mut Args,plan:Plan)->(r:Result<usize,i32>)
    requires target.empty(),
    ensures
        r matches Ok(n) ==> n<=MAX,
        plan matches Err(e) ==> r==Err::<usize,i32>(e),
{
    let mut out=Out::new(target);
    let tracked mut call=();
    let Tracked(here)=unsafe{locale(Tracked(&mut call))};
    let result=match plan {
        Ok(Some(plan))=>unsafe{pos_printf::render(&mut out,fmt,args,plan,Tracked(&here))},
        Ok(None)=>unsafe{format(&mut out,fmt,args,None,Tracked(&here))},
        Err(e)=>Err(e),
    };
    let len=out.terminate();
    match result {Ok(_)=>Ok(len),Err(e)=>Err(e)}
}
/// # Safety
/// As for `write`.
unsafe fn render(target:Target<'_>,fmt:Input<'_>,mut args:Args,plan:Plan)->(r:i32)
    requires target.empty(),
    ensures r>= -1,plan.is_err() ==> r== -1,
{
    match unsafe { write(target, fmt, &mut args, plan) } {
        Ok(n) => n as i32,
        Err(e) => {velc_base::errno::set_errno(e); -1},
    }
}
/// # Safety
/// The format ends and stays, the argument list is readable and matches it,
/// and the caller supplies the output places of B10, none for a zero capacity.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn vsnprintf(dst:*mut u8,cap:usize,fmt:*const u8,args:*const u8)->(r:i32)
    requires cap==0 || pointing(dst),pointing(fmt as *mut u8),pointing(args as *mut Args),
    ensures r>= -1,
{
    let fmt=unsafe{Input::new(fmt)};
    let args=unsafe{Args::copy_from(args as *const Args)};
    let plan=plan(&fmt);
    unsafe{render(Target::Buffer(Array::new(dst,cap)),fmt,args,plan)}
}
/// # Safety
/// As for `vsnprintf`, with room for the entire result and the terminator.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn vsprintf(dst:*mut u8,fmt:*const u8,args:*const u8)->(r:i32)
    requires pointing(dst),pointing(fmt as *mut u8),pointing(args as *mut Args),
    ensures r>= -1,
{
    unsafe { vsnprintf(dst, i32::MAX as usize, fmt, args) }
}
}
type Plan = Result<Option<pos_printf::Plan>, i32>;
/// # Safety
/// As for `format`.
unsafe fn print(f: &File, fmt: Input<'_>, args: Args) -> i32 {
    let plan = plan(&fmt);
    if let Err(e) = plan {
        return fail(e, -1);
    }
    formatted(f, || unsafe {
        render(Target::Stream(Stream::new(f)), fmt, args, plan)
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vfprintf(stream: *const c_void, fmt: *const u8, args: *const VaList) -> i32 {
    let (f, _guard) = unsafe { locked(stream) };
    // SAFETY: as in `vsnprintf`.
    unsafe { print(f, Input::new(fmt), Args::new(args)) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vprintf(fmt: *const u8, args: *const VaList) -> i32 {
    unsafe { vfprintf(ptr::from_ref(&OUTPUT).cast(), fmt, args) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn vdprintf(fd: i32, fmt: *const u8, args: *const VaList) -> i32 {
    // SAFETY: as in `vsnprintf`.
    let fmt = unsafe { Input::new(fmt) };
    File::borrowed(fd, |f| unsafe { print(f, fmt, Args::new(args)) })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn vasprintf(result: *mut *mut u8, fmt: *const u8, args: *const u8) -> i32 {
    // Unlike a cursor-consuming va_arg call, render receives its own copy
    // each time. Source arguments remain stable across valid two-pass calls.
    let first = unsafe { vsnprintf(ptr::null_mut(), 0, fmt, args) };
    let Some(cap) = super::print_owned::reserve_count(first) else {
        return -1;
    };
    let fresh = unsafe { super::streams::malloc(cap) }.cast::<u8>();
    let second = if fresh.is_null() {
        -1
    } else {
        unsafe { vsnprintf(fresh, cap, fmt, args) }
    };
    let decision = super::print_owned::finish(cap, fresh, second);
    if !decision.discard.is_null() {
        let saved = unsafe { *__errno_location() };
        unsafe { super::streams::free(decision.discard.cast()) };
        super::streams::errno(if decision.overflow { EOVERFLOW } else { saved });
    }
    unsafe { result.write(decision.slot) };
    decision.status
}

#[path = "monetary.rs"]
mod monetary;
// Kept last so that the impl numbering, and with it every x86_64 symbol, is
// unchanged by the split between the two register-save layouts.
impl VaList {
    fn int(&mut self) -> Result<i32, i32> {
        Ok(unsafe { self.slot()?.cast::<i32>().read() })
    }
    fn word(&mut self) -> Result<u64, i32> {
        Ok(unsafe { self.slot()?.cast::<u64>().read() })
    }
    fn pointer(&mut self) -> Result<*const u8, i32> {
        Ok(unsafe { self.slot()?.cast::<*const u8>().read() })
    }
}
