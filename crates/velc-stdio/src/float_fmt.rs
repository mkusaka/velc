#![allow(clippy::byte_char_slices, clippy::manual_range_contains)] // as the verifier reads them
use super::caller::{at_mut, head};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::std_specs::bits::{axiom_u64_leading_zeros, u64_leading_zeros};
verus! {
pub(super) fn round_up(mode:u16,negative:bool,first:u8,tail:bool,odd:bool)->(r:bool)
 ensures r==(if mode==1{negative&&(first!=0||tail)}
    else if mode==2{!negative&&(first!=0||tail)}
    else if mode==3{false}
    else{first>5||(first==5&&(tail||odd))}),
{
 let residual=first!=0||tail;
 if mode==1{negative&&residual}
 else if mode==2{!negative&&residual}
 else if mode==3{false}
 else{first>5 || first==5&&(tail||odd)}
}
#[cfg(target_arch = "x86_64")]
#[allow(clippy::manual_range_contains,clippy::manual_is_multiple_of)]
pub fn fp_slot(offset:u32)->(r:Option<(usize,u32,bool)>)
 ensures r.is_some()==(48<=offset<=176 && offset%16==0),
         r.is_some() ==> {
            let (at,next,stack)=r.unwrap();
            stack==(offset==176) && (stack ==> at==0 && next==176) &&
            (!stack ==> at==offset&&next==offset+16&&next<=176)
         },
{
 if offset<48||offset>176||offset%16!=0{None}
 else if offset==176{Some((0,176,true))}
 else{Some((offset as usize,offset+16,false))}
}
#[inline(always)]
fn round_hex(value:u64,shift:u32,mode:u16,negative:bool)->(r:u64)
 requires shift>0,shift<=52,value < 9_007_199_254_740_992u64,
 ensures r<9_007_199_254_740_993u64, {
   let top=value>>shift;
   let remainder=value&(((1u64<<shift)-1) as u64);
   let halfway=(1u64<<shift)/2;
   let inc= if mode==1 {negative&&remainder!=0}
      else if mode==2 {!negative&&remainder!=0}
      else if mode==3 {false}
      else {remainder>halfway || remainder==halfway && top&1!=0};
   r as int==top as int + if inc{1int}else{0int}
 },
{
 let step=1u64<<shift;
 assert(2<=step<=4_503_599_627_370_496u64) by(bit_vector) requires 1<=shift<=52, step==1u64<<shift;
 let truncated=value>>shift;
 let residual=value&(step-1);
 let half=step/2;
 let bigger=residual>half;
 let tie=residual==half;
 assert(truncated<=value) by(bit_vector) requires truncated==value>>shift,shift<=52;
 let digit=if bigger {6}else if tie{5}else if residual!=0{1}else{0};
 truncated+if round_up(mode,negative,digit,false,truncated&1!=0){1}else{0}
}

#[inline(always)]
fn hex_shift(precision:u32)->(r:u32)
 requires precision<=13,
 ensures r==4*(13-precision),r<=52
{4*(13-precision)}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn masked_flags(control:u16,denormal:bool,fraction:bool)->(r:(bool,bool))
 ensures r.0==(denormal&&control&2!=0),r.1==(fraction&&control&0x20!=0),
{(denormal&&control&2!=0,fraction&&control&0x20!=0)}

fn signaling64(frac:u64)->(r:bool)
    requires frac < 4_503_599_627_370_496u64
    ensures r==(0<frac<2_251_799_813_685_248u64)
{frac>0 && frac<2_251_799_813_685_248u64}

/// A number in hexadecimal, or the name of one that is not finite, without its sign. The
/// longest text has 28 places and an exponent.
pub(super) struct Repr {
    pub(super) storage:[u8;48],
    pub(super) n:usize,
    pub(super) negative:bool,
    /// The number is finite.
    pub(super) ordinary:bool,
    /// Zeros after the last hexadecimal digit, which are not in the text.
    pub(super) zeros:usize,
}
impl Repr {
    pub(super) open spec fn amount(self)->int {self.n as int}
    pub(super) open spec fn roomy(self)->bool {0<=self.amount()<=48}
    /// Only the text changed.
    pub(super) open spec fn like(self,old:Self)->bool {
        self.negative==old.negative && self.ordinary==old.ordinary && self.zeros==old.zeros
    }
    pub(super) fn empty()->(r:Self)
        ensures r.amount()==0,r.zeros==0,
    {Self{storage:[0;48],n:0,negative:false,ordinary:false,zeros:0}}
    pub(super) fn emit(&mut self,b:u8)
        requires 0<=old(self).amount()<48,
        ensures final(self).like(*old(self)),final(self).amount()==old(self).amount()+1,
    {
        *at_mut(&mut self.storage,self.n)=b;
        self.n+=1;
    }
    pub(super) fn bytes_into(&mut self,s:&[u8])
        requires 0<=old(self).amount(),old(self).amount()+s.len()<=48,
        ensures final(self).like(*old(self)),final(self).amount()==old(self).amount()+s.len(),
    {
        let mut i=0;
        while i<s.len()
            invariant
                self.like(*old(self)),self.amount()==old(self).amount()+i,i<=s.len(),0<=old(self).amount(),
                old(self).amount()+s.len()<=48,
            decreases s.len()-i,
        {
            self.emit(s[i]);
            i+=1;
        }
    }
    pub(super) fn bytes(&self)->(r:&[u8])
        requires self.roomy(),
        ensures r.len()==self.amount(),
    {head(&self.storage,self.n)}
    /// How many of the `all` hexadecimal places to write as text.
    pub(super) fn places(&mut self,precision:Option<usize>,all:usize)->(r:usize)
        ensures
            r<=all,final(self).amount()==old(self).amount(),final(self).negative==old(self).negative,
            final(self).ordinary==old(self).ordinary,final(self).zeros<=asked(precision),
    {
        let p=match precision {Some(p)=>p,None=>all};
        if p>all {
            self.zeros=p-all;
            all
        } else {
            self.zeros=0;
            p
        }
    }
    /// The name of a number that is not finite.
    pub(super) fn name(&mut self,infinite:bool,upper:bool)
        requires old(self).amount()==0,
        ensures final(self).like(*old(self)),final(self).amount()==3,
    {
        let name:&[u8]=match (infinite,upper) {
            (true,true)=>&[b'I',b'N',b'F'],
            (true,false)=>&[b'i',b'n',b'f'],
            (false,true)=>&[b'N',b'A',b'N'],
            (false,false)=>&[b'n',b'a',b'n'],
        };
        self.bytes_into(name);
    }
    /// Print the rounded significand of any of the three binary formats.
    #[inline(never)]
    pub(super) fn hex_text(&mut self,digits:u128,places:usize,p:usize,alt:bool,upper:bool,exp:i32)
        requires old(self).amount()==0,p<=places<=28,digits>>(4*places)<=2,-100000<exp<100000,
        ensures final(self).like(*old(self)),3<=final(self).amount()<=48,
    {
        self.emit(b'0');
        self.emit(if upper {b'X'} else {b'x'});
        self.emit(hex_digit((digits>>(4*places)) as u8,upper));
        if p!=0 || alt {self.emit(b'.');}
        let ghost start=self.amount();
        let mut i=1;
        while i<=p
            invariant
                1<=i<=p+1,p<=places<=28,self.amount()==start+i-1,3<=start<=4,self.like(*old(self)),
            decreases p+1-i,
        {
            let digit=digits>>(4*(places-i));
            assert(digit&15<16) by(bit_vector);
            self.emit(hex_digit((digit&15) as u8,upper));
            i+=1;
        }
        self.exponent(exp,upper);
    }
    /// The exponent, whose size has at most five digits.
    pub(super) fn exponent(&mut self,exp:i32,upper:bool)
        requires -100000<exp<100000,0<=old(self).amount()<=41,
        ensures final(self).like(*old(self)),old(self).amount()<=final(self).amount()<=old(self).amount()+7,
    {
        self.emit(if upper {b'P'} else {b'p'});
        self.emit(if exp<0 {b'-'} else {b'+'});
        let e=if exp<0 {(-exp) as u32} else {exp as u32};
        if e>=10000 {self.emit(b'0'+(e/10000) as u8);}
        if e>=1000 {self.emit(b'0'+((e/1000)%10) as u8);}
        if e>=100 {self.emit(b'0'+((e/100)%10) as u8);}
        if e>=10 {self.emit(b'0'+((e/10)%10) as u8);}
        self.emit(b'0'+(e%10) as u8);
    }
}
/// The most places that a precision asks for.
pub(super) open spec fn asked(precision:Option<usize>)->int {
    match precision {Some(p)=>p as int,None=>0}
}
/// An upper case letter.
pub(super) fn is_upper(c:u8)->(r:bool)
    ensures r==(b'A'<=c<=b'Z'),
{b'A'<=c && c<=b'Z'}
pub(super) fn hex_digit(n:u8,upper:bool)->u8
    requires n<16,
{
    if n<10 {b'0'+n} else if upper {b'A'+(n-10)} else {b'a'+(n-10)}
}
/// The highest bit of a fraction goes to bit 52.
proof fn raised(frac:u64)
    requires 0<frac<0x10_0000_0000_0000,
    ensures
        12<=u64_leading_zeros(frac)<64,
        frac<<((52-(63-u64_leading_zeros(frac))) as u32)<0x20_0000_0000_0000,
{
    axiom_u64_leading_zeros(frac);
    let z=u64_leading_zeros(frac) as u64;
    if z<12 {
        let k=sub(63,z);
        assert((frac>>k)&1==0) by(bit_vector) requires frac<0x10_0000_0000_0000u64,52<=k<64;
    }
    let up=(52-(63-u64_leading_zeros(frac))) as u32;
    assert((frac<<up)<0x20_0000_0000_0000) by(bit_vector)
        requires frac>>sub(64,z)==0,12<=z<64,up as u64==sub(z,11);
}
/// Rounding to `52-shift` bits gives at most the next power of two.
proof fn carried(value:u64,shift:u32,r:u64)
    requires value<0x20_0000_0000_0000,shift<=52,r==value>>shift || r==add(value>>shift,1),
    ensures r<<shift<=0x20_0000_0000_0000,
{
    assert(r<<shift<=0x20_0000_0000_0000) by(bit_vector)
        requires shift<=52,r==value>>shift || r==add(value>>shift,1),value<0x20_0000_0000_0000;
}
fn render_hex(out:&mut Repr,raw:i32,frac:u64,precision:Option<usize>,alt:bool,upper:bool)
    requires 0<=raw<2047,frac<0x10_0000_0000_0000,old(out).amount()==0,
    ensures
        2<=final(out).amount()<=48,final(out).ordinary==old(out).ordinary,final(out).zeros<=asked(precision),
{
    let (mut digits,exp)=if raw!=0 {
        assert((frac|0x10_0000_0000_0000)<0x20_0000_0000_0000) by(bit_vector) requires frac<0x10_0000_0000_0000;
        (frac|0x10_0000_0000_0000,raw-1023)
    } else if frac==0 {
        (0,0)
    } else {
        proof {raised(frac);}
        let leading=63-frac.leading_zeros();
        (frac<<(52-leading),leading as i32-1074)
    };
    let mut p=out.places(precision,13);
    let has_fraction=digits&0xf_ffff_ffff_ffff!=0;
    raise_hex_flags_masked(raw==0 && frac!=0,has_fraction);
    if p<13 {
        let shift=hex_shift(p as u32);
        let kept=round_hex(digits,shift,rounding(),out.negative);
        proof {
            assert(digits>>shift<0x20_0000_0000_0000) by(bit_vector) requires digits<0x20_0000_0000_0000;
            carried(digits,shift,kept);
        }
        digits=kept<<shift;
    }
    if precision.is_none() {
        while p!=0 && (digits>>(4*(13-p)))&15==0
            invariant p<=13,
            decreases p,
        {
            p-=1;
        }
    }
    assert((digits as u128)>>52<=2) by(bit_vector) requires digits<=0x20_0000_0000_0000;
    out.hex_text(digits as u128,13,p,alt,upper,exp);
}
// An ordinary masked x87 addition records only the precision sticky flag.
// Do not write control registers or change MXCSR. The helper is intentionally
// not used when precision traps are enabled: trap parity is outside scope.
#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
pub(super) fn raise_hex_flags_masked(denormal: bool, fraction: bool) {
    if !denormal && !fraction {
        return;
    }
    let mut control = 0u16;
    unsafe {
        core::arch::asm!("fnstcw [{}]",in(reg) &mut control, options(nostack));
    }
    let (load_denormal, raise_precision) = masked_flags(control, denormal, fraction);
    if load_denormal {
        let tiny = f64::from_bits(1);
        // Loading a binary64 denormal to x87 extended precision adds its
        // masked operand status without underflowing or changing controls.
        unsafe {
            core::arch::asm!("fld qword ptr [{}]","fstp st(0)",in(reg) &tiny,
            out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
            out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
            options(nostack));
        }
    }
    if !raise_precision {
        return;
    }
    let tiny: f64 = f64::from_bits((1023u64 - 100) << 52);
    // The operands and result are finite normals, and one plus 2^-100
    // is not representable at any normal x87 precision-control setting.
    unsafe {
        core::arch::asm!(
            "fld1",
            "fld qword ptr [{tiny}]",
            "faddp st(1), st(0)",
            "fstp st(0)",
            tiny=in(reg) &tiny,
            out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
            out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
            options(nostack),
        );
    }
}
// The AArch64 default environment has no denormal-operand status, so only an
// inexact conversion is observable. A real addition records it in FPSR.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
pub(super) fn raise_hex_flags_masked(_denormal: bool, fraction: bool) {
    if fraction {
        let tiny = f64::from_bits((1023u64 - 100) << 52);
        // SAFETY: finite normal operands; only the inexact status is recorded.
        unsafe {
            core::arch::asm!("fadd {t:d}, {o:d}, {t:d}", t = inout(vreg) tiny => _,
                o = in(vreg) 1.0f64, options(nostack));
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
pub(super) fn rounding() -> u16 {
    let mut x = 0u16;
    // SysV x87 control word is the rounding source for long-double arithmetic.
    unsafe { core::arch::asm!("fnstcw [{}]",in(reg) &mut x,options(nostack)) }
    (x >> 10) & 3
}
/// Current rounding in the shared encoding: 0 nearest, 1 down, 2 up, 3 zero.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
pub(super) fn rounding() -> u16 {
    let control: u64;
    // SAFETY: FPCR is readable at EL0.
    unsafe { core::arch::asm!("mrs {}, fpcr", out(reg) control, options(nostack, preserves_flags)) }
    [0, 2, 1, 3][(control >> 22) as usize & 3]
}
#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
fn wide_signaling_load(bits: u64) {
    let mut control = 0u16;
    unsafe {
        core::arch::asm!("fnstcw [{}]",in(reg) &mut control,options(nostack));
    }
    if control & 1 == 0 {
        return;
    }
    // Only a previously identified binary64 sNaN in the usual masked
    // environment. Don't mutate the control word or MXCSR.
    unsafe {
        core::arch::asm!("fld qword ptr [{}]","fstp st(0)",in(reg) &bits,
            out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
            out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
            options(nostack));
    }
}
#[cfg(target_arch = "aarch64")]
fn wide_signaling_load(_bits: u64) {
    raise80_invalid();
}
// Write directly to the caller's sole representation slot. Returning
// a Repr by value can reserve several large copies across call frames.
/// Hexadecimal and special values of a double, and nothing else.
#[inline(never)]
pub(super) fn render_into(out:&mut Repr,bits:u64,conv:u8,precision:Option<usize>,alt:bool)
    requires old(out).amount()==0,old(out).zeros==0,
    ensures
        final(out).roomy(),final(out).ordinary==((bits>>52)&0x7ff!=0x7ff),final(out).ordinary ==> 2<=final(out).amount(),
        final(out).zeros<=asked(precision),!final(out).ordinary ==> final(out).zeros==0,
{
    assert((bits>>52)&0x7ff<=0x7ff && bits&0xf_ffff_ffff_ffff<0x10_0000_0000_0000) by(bit_vector);
    let raw=((bits>>52)&0x7ff) as i32;
    let frac=bits&0xf_ffff_ffff_ffff;
    let upper=is_upper(conv);
    out.negative=bits>>63!=0;
    out.ordinary=raw!=0x7ff;
    if raw==0x7ff {
        if signaling64(frac) {wide_signaling_load(bits);}
        out.name(frac==0,upper);
    } else {
        render_hex(out,raw,frac,precision,alt,upper);
    }
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub fn stack_alignment80(low:u8)->(pad:usize)
    requires low<16,
    ensures pad<16, (low+pad)%16==0,
{
    if low==0 {0} else {16-low as usize}
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn hex_discard80(places:u32)->(shift:u32)
    requires places<16,
    ensures shift==63-4*places, 3<=shift<=63,
{63-4*places}

// Uses u128 at the caller: rounding 1.fff... can produce a leading 2
// with an unchanged exponent (the pinned hexadecimal spelling).
#[cfg(target_arch = "x86_64")]
fn rounded80(value:u64,shift:u32,mode:u16,negative:bool)->(r:u64)
    requires 3<=shift<=63,
    ensures {
        let step=1u64<<shift;
        let rem=value & ((step-1) as u64);
        let top=value>>shift;
        let inc=if mode==1 {negative&&rem!=0}
          else if mode==2 {!negative&&rem!=0}
          else if mode==3 {false}
          else {rem>(step>>1)||rem==(step>>1)&&top&1!=0};
        r as int==top as int+if inc {1int} else {0int}
    },
{
    let step=1u64<<shift;
    assert(step>0) by(bit_vector) requires step==1u64<<shift,3<=shift<=63;
    let rem=value&(step-1);
    let top=value>>shift;
    assert(top<=0x1fff_ffff_ffff_ffffu64) by(bit_vector) requires top==value>>shift,3<=shift<=63;
    let inc=if mode==1 {negative&&rem!=0}
        else if mode==2 {!negative&&rem!=0}
        else if mode==3 {false}
        else {rem>(step>>1)||rem==(step>>1)&&top&1!=0};
    top+if inc{1}else{0}
}

#[cfg(target_arch = "x86_64")]
fn exponent80(raw:u16,norm:u32,nonzero:bool)->(e:i32)
    requires raw<0x7fff, norm<64,
    ensures -16445<=e<=16383,
        e==if !nonzero {0} else if raw==0 { -16382 - norm as int } else {raw as int-16383},
{
    if !nonzero {0} else if raw==0 {-16382-norm as i32} else {raw as i32-16383}
}
/// Rounding to `64-shift` bits gives at most the next power of two.
#[cfg(target_arch = "x86_64")]
proof fn carried80(value:u64,shift:u32,r:u64)
    requires 3<=shift<=63,r==value>>shift || r==add(value>>shift,1),
    ensures (r as u128)<<((shift+1) as u32)<=0x2_0000_0000_0000_0000,
{
    let up=(shift+1) as u32;
    assert((r as u128)<<up<=0x2_0000_0000_0000_0000) by(bit_vector)
        requires 3<=shift<=63,up==add(shift,1),r==value>>shift || r==add(value>>shift,1);
}
/// The same for a long double.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub(super) fn render80_into(out:&mut Repr,sig:u64,sign_exponent:u16,conv:u8,precision:Option<usize>,alt:bool)
    requires old(out).amount()==0,old(out).zeros==0,
    ensures
        final(out).roomy(),final(out).ordinary==(sign_exponent&0x7fff!=0x7fff),final(out).ordinary ==> 2<=final(out).amount(),
        final(out).zeros<=asked(precision),!final(out).ordinary ==> final(out).zeros==0,
{
    let negative=sign_exponent>>15!=0;
    assert(sign_exponent&0x7fff<=0x7fff) by(bit_vector);
    let raw=sign_exponent&0x7fff;
    let upper=is_upper(conv);
    out.negative=negative;
    out.ordinary=raw!=0x7fff;
    if raw==0x7fff {
        // Comparisons in the native formatter raise invalid for signaling
        // NaNs. Only mask-valid, canonical SysV input encodings are claimed.
        if sig&0x4000_0000_0000_0000==0 && sig!=0x8000_0000_0000_0000 {raise80_invalid();}
        out.name(sig==0x8000_0000_0000_0000,upper);
        return;
    }
    proof {axiom_u64_leading_zeros(sig);}
    let leading=if sig==0 {0} else {sig.leading_zeros()};
    let exp=exponent80(raw,leading,sig!=0);
    let sig=sig<<leading;
    let mut p=out.places(precision,16);
    raise_hex_flags_masked(raw==0 && sig!=0,sig<<1!=0);
    let packed=if p<16 {
        let sh=hex_discard80(p as u32);
        let kept=rounded80(sig,sh,rounding(),negative);
        proof {
            assert(sig>>sh<0x2000_0000_0000_0000) by(bit_vector) requires 3<=sh<=63;
            carried80(sig,sh,kept);
        }
        (kept as u128)<<(sh+1)
    } else {
        assert((sig as u128)<<1<=0x2_0000_0000_0000_0000) by(bit_vector);
        (sig as u128)<<1
    };
    if precision.is_none() {
        // Only the low word holds fractional digits. Keep the carry for hex_text.
        assert(packed&0xffff_ffff_ffff_ffff<=0xffff_ffff_ffff_ffff) by(bit_vector);
        let frac=(packed&0xffff_ffff_ffff_ffff) as u64;
        while p!=0
            invariant p<=16,frac as u128==packed&0xffff_ffff_ffff_ffff,
            decreases p,
        {
            let shift=4*(16-p);
            assert(((frac>>shift)&15) as u128==((packed>>shift)&15)) by(bit_vector)
                requires shift<=60,frac as u128==packed&0xffff_ffff_ffff_ffff;
            if (frac>>shift)&15!=0 {break;}
            p-=1;
        }
    }
    assert(packed>>64<=2) by(bit_vector) requires packed<=0x2_0000_0000_0000_0000;
    out.hex_text(packed,16,p,alt,upper,exp);
}
#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
fn raise80_invalid() {
    let mut cw = 0u16;
    unsafe {
        core::arch::asm!("fnstcw [{}]",in(reg) &mut cw,options(nostack));
        if cw & 1 != 0 {
            core::arch::asm!(
                "fldz",
                "fldz",
                "fdivp st(1), st(0)",
                "fstp st(0)",
                out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
                options(nostack)
            );
        }
    }
}
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
pub(super) fn raise80_invalid() {
    // SAFETY: zero divided by zero only records the invalid status.
    unsafe {
        core::arch::asm!("fdiv {z:d}, {z:d}, {z:d}", z = inout(vreg) 0.0f64 => _, options(nostack));
    }
}
}
