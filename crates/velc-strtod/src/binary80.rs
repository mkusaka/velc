//! SysV x86-64 binary80 scanner, independent of binary64 narrowing.
use super::{
    __errno_location, Big, Compact80Plan, MUSL_COMPAT, Num, Parsed, Units, compact_binary80_plan,
    compact_pow5, compact_scale_numerator, exception_policy, fast_start, feraiseexcept, norm_int,
    parse, reference80_cells, rounding, small_decimal, up,
};
use core::ffi::{CStr, c_char};
use vstd::prelude::*;
#[path = "decimal_workspace.rs"]
mod workspace;
use super::super::limbs::{LIMBS, MASK, Ring, rest};
/// The largest 64-bit integer in limbs.
const TOP: [u32; 3] = [18, 446744073, 709551615];
const DEC80: usize = 11616;
const COMPAT_DEC: usize = 18405;
const EMIN: i32 = -16382;
const EMAX: i32 = 16383;
const QMIN: i32 = -16445;

verus! {
#[repr(C)]
pub(crate) struct Result80 {
    mant: u64,
    se: u64,
}
#[repr(C)]
struct Dec80Stage {
    bulk: Result80,
    frac: Result80,
    bias: Result80,
    tail: Result80,
    scale: i32,
    chop: u32,
}
const J:u64=0x8000_0000_0000_0000;
#[inline(always)]
fn sign_exp(sign:bool,exp:u16)->(r:u16)
    requires exp<=0x7fff
    ensures r==if sign{exp as int+0x8000}else{exp as int}
{if sign {exp+0x8000}else{exp}}

#[inline(always)]
fn round_carry(q:u64,inc:bool)->(r:(u64,bool))
    ensures r.1==(q==u64::MAX&&inc),
        r.0==if q==u64::MAX&&inc {0x8000000000000000int}
             else {q as int+if inc{1int}else{0int}}
{
    if !inc {(q,false)}
    else if q==u64::MAX {(J,true)}
    else {(q+1,false)}
}

#[inline(always)]
fn infinity80(mode:u32,negative:bool)->(out:bool)
    requires mode<=3
    ensures out==(mode==0||mode==1&&negative||mode==2&&!negative)
{mode==0||mode==1&&negative||mode==2&&!negative}

/// Integer part, tail and exponent of the bias for the two additions of the stage,
/// and how many places the first two moved up. If fewer than 32 bits are wanted, the
/// tail becomes one bit below the integer part, so that only one addition rounds.
/// musl adds a tail behind an odd integer part on its own, and rounds twice.
#[inline(always)]
fn hex_shape(e:i32,negative:bool,first:u64,tail:u64)->(r:(u64,u64,u16,i32))
    requires 0x80000000<=first<=0xffffffff,tail<0x2000000000
    ensures
        (e+16446<32 && tail>0) ==> r.0==2*first+1 && r.1==0 && r.3==1,
        !(e+16446<32 && tail>0) ==> r.0==first && r.1==tail && r.3==0,
        r.2==if e+16446>=64 {0int} else {
            16383+95+r.3-(if e+16446<0 {0int} else {e+16446})+if negative {0x8000int} else {0int}
        }
{
    let quantum=e as i64+16446;
    let p=if quantum<0{0}else{quantum};
    let up:i32=if p<32 && tail!=0 {1} else {0};
    let bias=if p>=64{0}else{sign_exp(negative,(16383+95-p) as u16+up as u16)};
    if up==1 {(2*first+1,0,bias,up)} else {(first,tail,bias,up)}
}

#[inline(always)]
fn dec_shape(e:i32,q:u64)->(r:(u64,u64,u32))
    ensures r.2<=64, r.0 as int+r.1==q, r.1==0 ==> r.0==q,
        r.2==if e as int+16446<0{64int}else if e as int+16446>=64{0int}else{64-e as int-16446}
{
    let p=(e as i64+16446).clamp(0,64);
    let cut=(64-p) as u32;
    let mask=if cut==0{0}else{u64::MAX>>(64-cut)};
    let remainder=q&mask;
    assert(remainder<=q) by(bit_vector) requires remainder==q&mask;
    (q-remainder,remainder,cut)
}

// 5^27 fits in a word; every limb product plus carry fits in 128 bits.
pub(super) const FIVE27:u64=7450580596923828125;
#[inline(always)]
fn pow5_word(a:u64,carry:u64)->(r:u128)
    requires carry<FIVE27
    ensures r==(a as int)*(FIVE27 as int)+carry
{
    assert((a as int)*(FIVE27 as int)<=(u64::MAX as int)*(FIVE27 as int)) by(nonlinear_arith)
        requires a<=u64::MAX;
    (a as u128)*(FIVE27 as u128)+(carry as u128)
}
pub(super) proof fn decimal_capacity()
    ensures 7*5834+65 < 640*64, 10*3872+65 < 640*64,
        7*11660+65<1300*64,10*6135+65<1300*64,
        FIVE27 == vstd::arithmetic::power::pow(5,27)
{
    reveal_with_fuel(vstd::arithmetic::power::pow,29);
}

#[inline(always)]
fn compact_ok(hex:bool,scale:i64)->(r:bool)
    ensures r==(hex|| -240<=scale<=240),
        r&&!hex ==> 10*34+7*80+65<16*64
{hex||(-240<=scale&&scale<=240)}

#[inline(always)]
fn exponent80(q:u64,e:i32)->(r:u16)
    requires -16382<=e<=16383,q<0x8000000000000000u64 ==> e == -16382
    ensures r==if q<0x8000000000000000u64 {0int}else{e as int+16383}
{
    if q<J {0}else{(e+16383) as u16}
}

#[inline(always)]
fn fast_fields(value:u32,neg:bool)->(r:(u64,u16))
    requires value<=0x1000000
    ensures value==0 ==> r.0==0 && r.1==(if neg{0x8000u16}else{0u16}),
      value>0 ==> r.0>=J && (if neg{0xbfffu16}else{0x3fffu16})<=r.1<= (if neg{0xc017u16}else{0x4017u16})
{
    if value==0 {return(0,sign_exp(neg,0));}
    let (n,k)=norm_int(value);
    ((n as u64)*0x8000000000,sign_exp(neg,(16407-k) as u16))
}
}

impl Result80 {
    #[inline(always)]
    fn from_parts(mant: u64, exp: u16, neg: bool) -> Self {
        Self {
            mant,
            se: sign_exp(neg, exp) as u64,
        }
    }
}

#[inline(never)]
fn far(negative: bool, overflow: bool, mode: u32, early: bool, hex: bool) -> (Result80, i32, i32) {
    if overflow {
        let inf = infinity80(mode, negative);
        return (
            if inf {
                Result80::from_parts(J, 0x7fff, negative)
            } else {
                Result80::from_parts(u64::MAX, 0x7ffe, negative)
            },
            34,
            0x28,
        );
    }
    let away = mode == 1 && negative || mode == 2 && !negative;
    let zero_sign = if MUSL_COMPAT && !early && !away {
        mode == 1
    } else {
        negative
    };
    let bits = Result80::from_parts(u64::from(away), 0, zero_sign);
    let err = if MUSL_COMPAT && hex && !early && away {
        0
    } else {
        34
    };
    let flags = if MUSL_COMPAT && !early { 0x20 } else { 0x30 };
    (bits, err, flags)
}

unsafe extern "C" {
    fn __velc_hex80_stage(first: u64, tail: u64, bias: u16, scale: i32, negative: bool)
    -> Result80;
}

fn reference_hex<const W: usize>(
    a: &Num<W>,
    mode: u32,
    early_under: bool,
    early_over: bool,
) -> (Result80, i32, i32) {
    if early_under || early_over {
        return far(a.negative, early_over, mode, true, true);
    }
    let bits = a.n.bits() as usize;
    let (front, width, cut) = super::hex_window(&a.n.d, bits);
    let sticky = a.sticky || a.n.cut_bits(cut).1;
    let norm = (front * 2 + u128::from(sticky)) << (4 - width);
    let first = (norm >> 37) as u64;
    let tail = (norm as u64) & ((1u64 << 37) - 1);
    let e = (a.scale + bits as i64 - 1) as i32;
    let (x, t, b, up) = hex_shape(e, a.negative, first, tail);
    let mut r = unsafe { __velc_hex80_stage(x, t, b, e - 31 - up, a.negative) };
    let zero = r.se >> 16 != 0;
    r.se &= 0xffff;
    // musl says nothing of overflow here (M105), nor of a subnormal result that is not
    // the number itself (M106).
    let overflow = e > EMAX || r.se & 0x7fff == 0x7fff;
    let lowest = a.scale + i64::from(super::low_bit(&a.n.d, a.n.n));
    let underflow = r.se & 0x7fff == 0 && (a.sticky || lowest < i64::from(QMIN));
    let err = if zero || !a.scan && (overflow || underflow) {
        34
    } else {
        0
    };
    (r, err, 0)
}
// A finite unsigned word has an exact representation at x87 precision.
#[inline(always)]
fn integer80(v: u64, neg: bool) -> Result80 {
    if v == 0 {
        return Result80::from_parts(0, 0, neg);
    }
    let z = v.leading_zeros();
    Result80::from_parts(v << z, (16446 - z) as u16, neg)
}

unsafe extern "C" {
    fn __velc_dec80_stage(plan: *const Dec80Stage) -> Result80;
}

fn reference_dec<const W: usize>(
    a: &Num<W>,
    denom: &Big<W>,
    mode: u32,
    early_over: bool,
) -> (Result80, i32, i32) {
    let (_, e, cells) = reference80_cells(
        &a.n.d,
        a.n.n,
        &denom.d,
        denom.n,
        a.scale as i32,
        EMAX,
        a.sticky,
    );
    if let Some((q, tail)) = cells {
        native_dec_parts(q, tail, e, a.negative, a.scan)
    } else {
        far(a.negative, true, mode, early_over, a.hex)
    }
}

// Assembly reads the first 10 bytes of each 16-byte binary80 container.
const _: () = {
    assert!(core::mem::size_of::<Result80>() == 16);
    assert!(core::mem::align_of::<Result80>() == 8);
    assert!(core::mem::offset_of!(Result80, mant) == 0);
    assert!(core::mem::offset_of!(Result80, se) == 8);
    assert!(core::mem::size_of::<Dec80Stage>() == 72);
    assert!(core::mem::align_of::<Dec80Stage>() == 8);
    assert!(core::mem::offset_of!(Dec80Stage, bulk) == 0);
    assert!(core::mem::offset_of!(Dec80Stage, frac) == 16);
    assert!(core::mem::offset_of!(Dec80Stage, bias) == 32);
    assert!(core::mem::offset_of!(Dec80Stage, tail) == 48);
    assert!(core::mem::offset_of!(Dec80Stage, scale) == 64);
    assert!(core::mem::offset_of!(Dec80Stage, chop) == 68);
};

verus! {
spec fn compact_sign(negative:bool)->int {if negative {0x8000int}else{0}}

#[inline(always)]
fn compact_dec_image(q:u64,tail:u64,e:i32,negative:bool)->(p:Dec80Stage)
    requires q>=J,tail<=3, -16000<=e<=16000 || 16385<=e<=16390
    ensures
        p.bulk.mant==q,
        p.bulk.se as int==16446+compact_sign(negative),
        p.frac.mant==0, p.frac.se as int==compact_sign(negative),
        p.bias.mant==0, p.bias.se==0,
        p.tail.mant==(if tail==0 {0u64}else if tail==3 {0xc000000000000000u64}else{J}),
        p.tail.se as int==compact_sign(negative)+
            (if tail==0 {0int}else if tail==1 {16381int}else{16382int}),
        p.chop==0,p.scale as int==e as int-63,-16063<=p.scale<=16327,
        e>=16385 ==> p.scale>=16322
{
    let z=sign_exp(negative,0) as u64;
    let be=sign_exp(negative,16446) as u64;
    let t=match tail {
        0=>Result80{mant:0,se:z},
        1=>Result80{mant:J,se:sign_exp(negative,16381) as u64},
        2=>Result80{mant:J,se:sign_exp(negative,16382) as u64},
        _=>Result80{mant:0xc000000000000000,se:sign_exp(negative,16382) as u64},
    };
    Dec80Stage{
        bulk:Result80{mant:q,se:be},
        frac:Result80{mant:0,se:z},
        bias:Result80{mant:0,se:0},
        tail:t,
        scale:e-63,
        chop:0
    }
}
// A deliberately conservative boundary on the existing workspace result:
// no sticky-capped input, plenty of exponent headroom, and no exact value
// in the pinned small/mid integer shortcut's adjusted radix-position range.
#[inline(always)]
fn bounded_reduced_admitted(q:u64,tail:u64,e:i32,dpos:i64,digits:usize,sticky:bool)->(yes:bool)
    ensures
        yes <==> !sticky && 0<digits<=320 && -16000<=e<=16000 && q>=J && tail<=3
            && (dpos<=0 || dpos>=18 || tail!=0),
{
    !sticky && digits>0 && digits<=320 && e>=-16000 && e<=16000 && q>=J && tail<=3
        && (dpos<=0 || dpos>=18 || tail!=0)
}

// Pinned early decimal overflow (the actual x87 decimal exponent
// threshold is floor((64 - LDBL_MIN_EXP) / 2)). Limit this new route
// to bounded, non-clipped, nonzero tokens rather than claiming general
// normalized overflow, long significands, or gradual underflow.
#[inline(always)]
fn early_dec80_overflow(dpos:i64,digits:usize,end:usize,sticky:bool,negative:bool)
    ->(plan:Option<(i32,Result80)>)
    ensures
        plan.is_some() <==> dpos>8222 && 0<digits<=320 && end<=4096 && !sticky,
        plan.is_some() ==> {
            let (sign,x)=plan.unwrap();
            sign==(if negative {-1i32}else{1i32}) && x.mant==u64::MAX && x.se==0x7ffe
        },
{
    if dpos>8222 && digits>0 && digits<=320 && end<=4096 && !sticky {
        Some((if negative {-1} else {1}, Result80{mant:u64::MAX,se:0x7ffe}))
    } else {
        None
    }
}

// Enter the pre-existing radix-to-scale stage only for a coefficient
// with ample positive binary-exponent headroom above the overflow edge.
// The scale cannot miss the existing ERANGE classification, even if the
// hardware rounds the significand up a place and the stage adds one.
#[inline(always)]
fn normal_overflow_stage(dpos:i64,digits:usize,end:usize,sticky:bool,e:i32)->(yes:bool)
    ensures
        yes <==> 4933<=dpos<=4934 && 0<digits<=320 && end<=4096 && !sticky
            && 16385<=e<=16390,
        yes ==> 16322<=e as int-63<=16327,
{
    dpos>=4933 && dpos<=4934 && digits>0 && digits<=320 && end<=4096 && !sticky
        && e>=16385 && e<=16390
}

#[inline(always)]
fn masked_reduced_pc_word(cw:u16)->(yes:bool)
    ensures yes <==> cw & 0x003fu16 == 0x003fu16
        && (cw & 0x0300u16 == 0 || cw & 0x0300u16 == 0x0200),
{
    let low=cw & 0x033f;
    assert((cw & 0x033fu16 == 0x003f || cw & 0x033fu16 == 0x023f)
        == (cw & 0x003fu16 == 0x003f
            && (cw & 0x0300u16 == 0 || cw & 0x0300u16 == 0x0200))) by(bit_vector);
    matches!(low,0x003f|0x023f)
}

// This is specific to the bounded early decimal underflow operation.
// Other decimal paths still use their preexisting reduced-PC admission.
#[inline(always)]
fn masked_dec80_underflow_pc_word(cw:u16)->(yes:bool)
    ensures yes <==> cw & 0x003fu16==0x003fu16
        && (cw & 0x0300u16==0 || cw & 0x0300u16==0x0200 || cw & 0x0300u16==0x0300)
{
    let full=(cw & 0x033f)==0x033f;
    assert((cw & 0x033fu16==0x033fu16)
        == (cw & 0x003fu16==0x003fu16 && cw & 0x0300u16==0x0300u16)) by(bit_vector);
    masked_reduced_pc_word(cw) || full
}

// The bounded early hexadecimal operation is also valid in native
// full precision. Exclude the reserved PC encoding and all trap modes.
#[cfg(not(velc_fp_exact_ieee))]
#[inline(always)]
fn masked_hex80_pc_word(cw:u16)->(yes:bool)
    ensures yes <==> cw & 0x003fu16==0x003fu16
        && (cw & 0x0300u16==0 || cw & 0x0300u16==0x0200 || cw & 0x0300u16==0x0300)
{
    let low=cw & 0x033f;
    assert((cw & 0x033fu16==0x003f || cw & 0x033fu16==0x023f || cw & 0x033fu16==0x033f)
        == (cw & 0x003fu16==0x003fu16
            && (cw & 0x0300u16==0 || cw & 0x0300u16==0x0200 || cw & 0x0300u16==0x0300))) by(bit_vector);
    matches!(low,0x003f|0x023f|0x033f)
}

// The two sides of LDBL_MIN normalize to e=-16383 or -16382.
// Their pinned effective precision is respectively 63 or 64 bits.
#[inline(always)]
fn near_min_dec80_admitted(q:u64,tail:u64,e:i32,dpos:i64,digits:usize,end:usize,sticky:bool)
    ->(yes:bool)
    ensures
        yes <==> q>=J && 0<tail<=3 && -16383<=e<=-16382 && dpos == -4931
            && 0<digits<=320 && end<=4096 && !sticky,
        yes ==> 63 <= 64 + (e as int - 63) + 16445 <= 64,
{
    q>=J && tail>0 && tail<=3 && e>=-16383 && e<=-16382 && dpos == -4931
        && digits>0 && digits<=320 && end<=4096 && !sticky
}

#[inline(always)]
fn near_min_dec80_image(q:u64,tail:u64,e:i32,negative:bool)->(p:Dec80Stage)
    requires q>=J,0<tail<=3,-16383<=e<=-16382,
    ensures
        p.bulk.mant==q, p.bulk.se as int==16446+compact_sign(negative),
        p.frac.mant==0, p.frac.se as int==compact_sign(negative),
        p.bias.mant==(if e==-16383{J}else{0}),
        p.bias.se as int==(if e==-16383{16447+compact_sign(negative)}else{0int}),
        p.tail.mant==(if tail==3 {0xc000000000000000u64}else{J}),
        p.tail.se as int==compact_sign(negative)+(if tail==1{16381int}else{16382int}),
        p.scale as int == e as int - 63,
        p.chop as int == 64 - (64 + (e as int - 63) + 16445),
{
    let z=sign_exp(negative,0) as u64;
    let chop=if e==-16383{1}else{0};
    let bias=if chop==1 {
        Result80{mant:J,se:sign_exp(negative,16447) as u64}
    }else{
        Result80{mant:0,se:0}
    };
    let t=Result80{
        mant:if tail==3{0xc000000000000000}else{J},
        se:sign_exp(negative,if tail==1{16381}else{16382}) as u64,
    };
    Dec80Stage{
        bulk:Result80{mant:q,se:sign_exp(negative,16446) as u64},
        frac:Result80{mant:0,se:z},
        bias,
        tail:t,
        scale:e-63,
        chop,
    }
}

// Explicitly separate these two-through-sixty-two-bit denormal chops from
// the one-bit boundary and the deeper scale/clamp paths.
#[inline(always)]
fn deeper_dec80_admitted(q:u64,tail:u64,e:i32,dpos:i64,digits:usize,end:usize,sticky:bool)
    ->(yes:bool)
    ensures
        yes <==> q>=J && 0<tail<=3 && -16444<=e<=-16384 && -4950<=dpos<=-4931
            && 0<digits<=320 && end<=4096 && !sticky,
        yes ==> 2 <= 64 + (e as int - 63) + 16445 <= 62,
{
    q>=J && tail>0 && tail<=3 && e>=-16444 && e<=-16384 && dpos>=-4950 && dpos<=-4931
        && digits>0 && digits<=320 && end<=4096 && !sticky
}

#[inline(always)]
fn deeper_dec80_divisor(chop:u32)->(d:i64)
    requires 2<=chop<=62,
    ensures d as int == vstd::arithmetic::power::pow(2,chop as nat),4<=d<=4611686018427387904,
{
    proof {
        let shift=chop as u64;
        assert((u64::MAX>>shift)>=1) by(bit_vector) requires shift<64;
        vstd::bits::lemma_u64_mul_pow2_le_max_iff_max_shr(1,shift,u64::MAX);
        vstd::bits::lemma_u64_shl_is_mul(1,shift);
        vstd::arithmetic::power::lemma_pow_positive(2,chop as nat);
        assert((1u64<<chop) as int==vstd::arithmetic::power2::pow2(chop as nat));
        assert(4<=1u64<<chop<=4611686018427387904) by(bit_vector) requires 2<=chop<=62;
    }
    (1u64<<chop) as i64
}

#[inline(always)]
fn deeper_dec80_image(q:u64,tail:u64,e:i32,negative:bool)->(r:(Dec80Stage,i64))
    requires q>=J,0<tail<=3,-16444<=e<=-16384,
    ensures
        r.0.bulk.mant==q, r.0.bulk.se as int==16446+compact_sign(negative),
        r.0.frac.mant==0, r.0.frac.se as int==compact_sign(negative),
        r.0.bias.mant==J, r.0.bias.se as int==16446+r.0.chop as int+compact_sign(negative),
        r.0.tail.mant==(if tail==3 {0xc000000000000000u64}else{J}),
        r.0.tail.se as int==compact_sign(negative)+(if tail==1{16381int}else{16382int}),
        r.0.scale as int == e as int - 63, -16507<=r.0.scale<=-16447,
        r.0.chop as int == 64 - (64 + (e as int - 63) + 16445),
        2<=r.0.chop<=62,4<=r.1<=4611686018427387904,
        r.1 as int==vstd::arithmetic::power::pow(2,r.0.chop as nat),
{
    let chop=(-16382-e) as u32;
    let z=sign_exp(negative,0) as u64;
    let t=Result80{
        mant:if tail==3{0xc000000000000000}else{J},
        se:sign_exp(negative,if tail==1{16381}else{16382}) as u64,
    };
    let plan=Dec80Stage{
        bulk:Result80{mant:q,se:sign_exp(negative,16446) as u64},
        frac:Result80{mant:0,se:z},
        bias:Result80{mant:J,se:sign_exp(negative,16446+chop as u16) as u64},
        tail:t,
        scale:e-63,
        chop,
    };
    (plan,deeper_dec80_divisor(chop))
}

#[inline(always)]
fn floor_dec80_admitted(q:u64,tail:u64,e:i32,dpos:i64,digits:usize,end:usize,sticky:bool)->(r:bool)
    ensures r <==> q>=J && 0<tail<=3 && -16447<=e<=-16445 && dpos == -4950
        && 0<digits<=320 && end<=4096 && !sticky
{
    q>=J && tail>0 && tail<=3 && e>=-16447 && e<=-16445 && dpos == -4950
        && digits>0 && digits<=320 && end<=4096 && !sticky
}
#[inline(always)]
fn floor_dec80_image(q:u64,tail:u64,e:i32,neg:bool)->(r:(Dec80Stage,Result80))
    requires q>=J,0<tail<=3,-16447<=e<=-16445,
    ensures
        r.0.bulk.mant==q, r.0.bulk.se as int==16446+compact_sign(neg),
        r.0.frac.mant==0, r.0.frac.se as int==compact_sign(neg),
        r.0.chop as int == (if e == -16447 {64int}else{-16382-e as int}),
        63<=r.0.chop<=64,
        r.0.scale as int==e as int-63, -16510<=r.0.scale<=-16508,
        r.0.bias.mant==J, r.0.bias.se as int==16446+r.0.chop as int+compact_sign(neg),
        r.0.tail.mant==(if tail==3 {0xc000000000000000u64}else{J}),
        r.0.tail.se as int==compact_sign(neg)+(if tail==1{16381int}else{16382int}),
        r.1.mant==J, r.1.se as int==16383+r.0.chop as int,
{
    let chop=if e == -16447 {64}else{(-16382-e) as u32};
    let z=sign_exp(neg,0) as u64;
    let t=Result80{mant:if tail==3{0xc000000000000000}else{J},
        se:sign_exp(neg,if tail==1{16381}else{16382}) as u64};
    let plan=Dec80Stage{
        bulk:Result80{mant:q,se:sign_exp(neg,16446) as u64},
        frac:Result80{mant:0,se:z},
        bias:Result80{mant:J,se:sign_exp(neg,16446+chop as u16) as u64},
        tail:t, scale:e-63, chop
    };
    (plan,Result80{mant:J,se:(16383+chop) as u64})
}

// Match the pinned early decimal underflow cutoff: the least
// quantum exponent minus twice the native long double precision.
#[inline(always)]
fn early_dec80_underflow(dpos:i64,digits:usize,end:usize,sticky:bool,negative:bool)
    ->(plan:Option<(i32,Result80)>)
    ensures
        plan.is_some() <==> dpos < -16573 && 0<digits<=320 && end<=4096 && !sticky,
        plan.is_some() ==> {
            let (sign,x)=plan.unwrap();
            sign==(if negative {-1i32}else{1i32}) && x.mant==J && x.se==1
        },
{
    if dpos < -16573 && digits>0 && digits<=320 && end<=4096 && !sticky {
        Some((if negative {-1} else {1}, Result80{mant:J,se:1}))
    } else {
        None
    }
}

#[inline(never)]
fn radix_seed_cells(q:u64)->(r:(u32,u32,u32))
    ensures r.0<=18,r.1<1000000000,r.2<1000000000,
       q as int==((r.0 as int)*1000000000+r.1 as int)*1000000000+r.2 as int
{
    let h=q/1000000000000000000;
    let rem=q%1000000000000000000;
    let m=rem/1000000000;
    let l=rem%1000000000;
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(q as int,1000000000000000000int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(rem as int,1000000000int);
    }
    (h as u32,m as u32,l as u32)
}

}

/// Without `scan`, errno also tells of a subnormal result that was rounded up to a power
/// of two, where musl says nothing (M107).
#[inline(never)]
fn call_dec80_stage(plan: &Dec80Stage, scan: bool) -> (Result80, i32, i32) {
    let mut r = unsafe { __velc_dec80_stage(plan) };
    let lost = plan.frac.mant | plan.tail.mant != 0;
    let underflow = !scan && lost && r.se & 0x7fff == 0;
    let err = if r.se >> 16 != 0 || underflow { 34 } else { 0 };
    r.se &= 0xffff;
    (r, err, 0)
}

unsafe extern "C" {
    fn __velc_dec80_radix_seed(high: u32, middle: u32, low: u32, negative: bool) -> Result80;
    fn __velc_dec80_short(word: u32, factor: u32, sign: i32, operation: u32) -> Result80;
    fn __velc_dec80_early_overflow(sign: i32, positive_operand: *const Result80) -> Result80;
    fn __velc_dec80_near_min_split(plan: *mut Dec80Stage);
    fn __velc_dec80_deeper_split(plan: *mut Dec80Stage, divisor: i64);
    fn __velc_dec80_floor_split(plan: *mut Dec80Stage, divisor: *const Result80);
}

#[inline(always)]
fn reduced_x87_precision() -> bool {
    let mut cw = 0u16;
    // Read the ambient control word. Do not install a different mode.
    unsafe {
        core::arch::asm!("fnstcw word ptr [{p}]",p=in(reg)&mut cw,options(nostack));
    }
    matches!(cw & 0x300, 0 | 0x200)
}

#[inline(always)]
fn masked_reduced_x87_precision() -> bool {
    let mut cw = 0u16;
    // This route promises ordinary masked arithmetic, not trap/errno order.
    unsafe {
        core::arch::asm!("fnstcw word ptr [{p}]",p=in(reg)&mut cw,options(nostack));
    }
    masked_reduced_pc_word(cw)
}

#[inline(always)]
fn masked_dec80_underflow_x87_precision() -> bool {
    let mut cw = 0u16;
    unsafe {
        core::arch::asm!("fnstcw word ptr [{p}]",p=in(reg)&mut cw,options(nostack));
    }
    masked_dec80_underflow_pc_word(cw)
}

#[cfg(not(velc_fp_exact_ieee))]
#[inline(always)]
fn masked_hex80_x87_precision() -> bool {
    let mut cw = 0u16;
    unsafe {
        core::arch::asm!("fnstcw word ptr [{p}]",p=in(reg)&mut cw,options(nostack));
    }
    masked_hex80_pc_word(cw)
}

#[inline(never)]
fn native_dec_parts(q: u64, tail: u64, e: i32, negative: bool, scan: bool) -> (Result80, i32, i32) {
    let (bulk, fraction, chop) = dec_shape(e, q);
    let bias = if chop != 0 {
        Result80::from_parts(J, (16446 + chop) as u16, negative)
    } else {
        Result80::from_parts(0, 0, false)
    };
    let mut t = integer80(tail, negative);
    if tail != 0 {
        t.se -= 2;
    }
    let plan = Dec80Stage {
        bulk: integer80(bulk, negative),
        frac: integer80(fraction, negative),
        bias,
        tail: t,
        scale: e - 63,
        chop,
    };
    call_dec80_stage(&plan, scan)
}

fn scale_five<const W: usize>(a: &mut Big<W>, mut power: i64) {
    // 5^3 < 2^7 bounds the rational denominator; the remaining
    // shift is at most the opposite operand's bit width plus 65.
    while power >= 27 {
        let mut carry = 0u64;
        for i in 0..a.n {
            let t = pow5_word(a.word(i), carry);
            a.set(i, t as u64);
            carry = (t >> 64) as u64;
        }
        if carry != 0 && a.n < W {
            a.set(a.n, carry);
            a.n += 1;
        }
        power -= 27;
    }
    for _ in 0..power {
        a.append(5, 0);
    }
}

#[inline(always)]
fn numeric80<const W: usize>(hex: bool, a: &mut Num<W>, mode: u32) -> (Result80, i32, i32) {
    let negative = a.negative;
    if a.n.n == 0 {
        return (Result80::from_parts(0, 0, negative), 0, 0);
    }
    let dpos = a.scale.saturating_add(a.digits as i64);
    let hscale = a
        .scale
        .saturating_add(4 * a.digits as i64)
        .saturating_sub(32);
    let early_under = if hex {
        hscale < i64::from(QMIN) - 128
    } else {
        dpos < i64::from(QMIN) - 128
    };
    let early_over = if hex {
        hscale > i64::from(-QMIN)
    } else {
        dpos > i64::from(-QMIN / 2)
    };
    if MUSL_COMPAT && hex {
        #[cfg(not(velc_fp_exact_ieee))]
        if a.hex_early && early_under && masked_hex80_x87_precision() {
            // The nonzero guard above precedes the lexical cutoff, as in
            // floatscan. Set ERANGE before the actual signed min-normal
            // product, and let x87, not the soft SSE path, publish flags.
            let sign = if negative { -1 } else { 1 };
            let min_normal = Result80::from_parts(J, 1, false);
            let out = unsafe {
                __errno_location().write(34);
                __velc_dec80_early_overflow(sign, &min_normal)
            };
            return (out, 0, 0);
        }
        return reference_hex(a, mode, early_under, early_over);
    }
    if !hex
        && (dpos > 4934
            || if MUSL_COMPAT {
                early_under
            } else {
                dpos < -4952
            })
    {
        return far(
            negative,
            dpos > 4934,
            mode,
            if dpos > 4934 { early_over } else { early_under },
            false,
        );
    }
    if hex {
        let e = a.scale.saturating_add(i64::from(a.n.bits()) - 1);
        if e > i64::from(EMAX) || e < i64::from(QMIN - 2) {
            return far(
                negative,
                e > i64::from(EMAX),
                mode,
                if e > i64::from(EMAX) {
                    early_over
                } else {
                    early_under
                },
                true,
            );
        }
    }
    let mut d = Big::zero();
    if !hex && a.scale > 0 {
        let checked = if W >= 16 && W <= (i32::MAX as usize / 64) {
            compact_scale_numerator(&mut a.n.d, a.n.n, a.digits, a.scale)
        } else {
            None
        };
        if let Some(used) = checked {
            a.n.n = used;
        } else {
            scale_five(&mut a.n, a.scale);
        }
    }
    if !hex && W >= 16 && (-240..=240).contains(&a.scale) {
        d.n = compact_pow5(&mut d.d, a.scale);
    } else {
        d.append(1, 1);
        if !hex && a.scale < 0 {
            scale_five(&mut d, -a.scale);
        }
    }

    if MUSL_COMPAT {
        return reference_dec(a, &d, mode, early_over);
    }
    let floor = a.n.ratio_floor(&d);
    let e = floor + a.scale as i32;
    if e > EMAX {
        return far(negative, true, mode, early_over, hex);
    }
    let mut enc = e.max(EMIN);
    let quant = enc - 63;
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
    let cmp = rem.shift(1).cmp(&d);
    let inc = up(mode, negative, inexact, cmp, a.sticky, q & 1 != 0);
    let (q, carry) = round_carry(q, inc);
    if carry {
        enc += 1;
    }
    if enc > EMAX {
        return far(negative, true, mode, early_over, hex);
    }
    let exp = exponent80(q, enc);
    let err = if exp == 0 && inexact && (!MUSL_COMPAT || !hex || q == 0) {
        34
    } else {
        0
    };
    let flag = exception_policy(inexact, exp == 0 && (!MUSL_COMPAT || early_under), false);
    let sign = if MUSL_COMPAT && q == 0 && inexact && !early_under {
        mode == 1
    } else {
        negative
    };
    (Result80::from_parts(q, exp, sign), err, flag)
}

fn convert80(bytes: &[u8], strict: bool) -> (Result80, i32, usize, i32) {
    let (i, neg) = fast_start(bytes);
    if let Some((v, k)) = small_decimal(bytes, i) {
        let (mant, se) = fast_fields(v, neg);
        return (
            Result80 {
                mant,
                se: se as u64,
            },
            0,
            k,
            0,
        );
    }
    convert_source80(bytes, strict)
}

// Keep the checked reduced-PC short-cell shortcut, including the ambient
// native operations which give an exact integer an INEXACT flag in musl.
#[cfg(not(velc_fp_exact_ieee))]
#[inline(never)]
fn short_decimal80(
    src: super::CompactSource<'_>,
    strict: bool,
) -> Option<(Result80, i32, usize, i32)> {
    let size = src.decimal_len();
    if size > 100 { return None; }
    let reduced = reduced_x87_precision();
    let (mut i, neg) = super::compact_decimal_head(&src);
    if i < size && src.decimal_at(i) == b'0' && i + 1 < size && src.decimal_at(i+1) | 32 == b'x' {
        return None;
    }
    let (mut word, mut kept, mut head, mut nz, mut frac) = (0u64, 0usize, 0u32, 0usize, 0i64);
    let (mut point, mut got) = (false, false);
    while i < size {
        match src.decimal_at(i) {
            c @ b'0'..=b'9' => {
                got = true;
                frac += i64::from(point);
                let v = u32::from(c-b'0');
                if kept != 0 || v != 0 {
                    if kept < 19 { word = word * 10 + u64::from(v); }
                    else if !reduced { return None; }
                    if reduced {
                        if kept < 9 { head = head * 10 + v; }
                        if v != 0 { nz = kept+1; }
                    }
                    kept += 1;
                }
            }
            b'.' if !point => point = true,
            _ => break,
        }
        i += 1;
    }
    let (end, exp, ok) = super::compact_signed_exp(&src, i, strict);
    if !got || !ok { return None; }
    if kept == 0 { return Some((Result80::from_parts(0, 0, neg), 0, end, 0)); }
    let scale = exp - frac;
    if reduced && (-240..=240).contains(&scale)
        && let Some(cell) = super::compact_shortcut(kept, nz, head, scale) {
        let out = unsafe { __velc_dec80_short(cell.word, cell.factor, if neg { -1 } else { 1 }, cell.operation) };
        return Some((out, 0, end, 0));
    }
    if kept > 19 || reduced && !(-315..=240).contains(&scale) { return None; }
    let (q, tail, e) = crate::scaled::normal_cut80(word, scale)?;
    let mut image = compact_dec_image(q, tail, e, neg);
    if reduced {
        let (high, middle, low) = radix_seed_cells(q);
        image.bulk = unsafe { __velc_dec80_radix_seed(high, middle, low, neg) };
    }
    let (result, err, flags) = call_dec80_stage(&image, strict);
    Some((result, err, end, flags))
}

pub(super) fn convert_source80(
    bytes: &(impl Units + ?Sized),
    strict: bool,
) -> (Result80, i32, usize, i32) {
    #[cfg(not(velc_fp_exact_ieee))]
    if let Some(result) = short_decimal80(bytes.compact_source(), strict) {
        return result;
    }
    if !MUSL_COMPAT && bytes.len_units() <= 100
        && let Some(result) = convert80_compact(bytes, strict)
    {
        return result;
    }
    convert80_bounded(bytes, strict)
}

#[inline(never)]
fn convert80_compact(
    bytes: &(impl Units + ?Sized),
    strict: bool,
) -> Option<(Result80, i32, usize, i32)> {
    if MUSL_COMPAT {
        let reduced = reduced_x87_precision();
        // Only the short-cell shortcut depends on the precision, not the quotient.
        let plan = compact_binary80_plan(bytes.compact_source(), strict, reduced, -315);
        match plan {
            // Non-decimals use the same hex and special-value reader at every length.
            Compact80Plan::Other | Compact80Plan::Fallback => return None,
            Compact80Plan::Invalid(err) => {
                return Some((Result80::from_parts(0, 0, false), err, 0, 0));
            }
            Compact80Plan::Zero { negative, end, .. } => {
                return Some((Result80::from_parts(0, 0, negative), 0, end, 0));
            }
            Compact80Plan::Short {
                negative,
                end,
                cell,
                ..
            } => {
                let sign = if negative { -1 } else { 1 };
                // The checked shortcut restricts word and factor to
                // positive signed 32-bit values and the operation selector.
                let out =
                    unsafe { __velc_dec80_short(cell.word, cell.factor, sign, cell.operation) };
                return Some((out, 0, end, 0));
            }
            Compact80Plan::Ready {
                negative,
                end,
                e,
                q,
                tail,
                ..
            } => {
                let mut image = compact_dec_image(q, tail, e, negative);
                if reduced {
                    let (high, middle, low) = radix_seed_cells(q);
                    // These are the exact bounded cells of the proved q.
                    // Keep the existing RC and PC during x87 arithmetic.
                    image.bulk = unsafe { __velc_dec80_radix_seed(high, middle, low, negative) };
                }
                let (ret, err, flags) = call_dec80_stage(&image, strict);
                return Some((ret, err, end, flags));
            }
        }
    }
    let mut parsed = parse::<16, 100, true>(bytes, strict);
    let a = match number_or_special(&mut parsed) {
        Ok(a) => a,
        Err(done) => return Some(done),
    };
    if !compact_ok(a.hex, a.scale) {
        return None;
    }
    let (r, e, f) = numeric80(a.hex, a, rounding());
    Some((r, e, a.end, f))
}

#[inline(never)]
#[cold]
fn convert80_bounded(bytes: &(impl Units + ?Sized), strict: bool) -> (Result80, i32, usize, i32) {
    // Keep all 300 hex digits in one pass. Decimal needs only the span:
    // its digits are read from the original input by the workspace.
    let mut parsed = if MUSL_COMPAT {
        parse::<24, COMPAT_DEC, false>(bytes, strict)
    } else {
        parse::<24, DEC80, false>(bytes, strict)
    };
    let a = match number_or_special(&mut parsed) {
        Ok(a) => a,
        Err(done) => return done,
    };
    // Carry the radix past the x87 control-word read so the decimal limb path folds away.
    let hex = a.hex;
    let (r, e, f) = if hex {
        numeric80(hex, a, rounding())
    } else if a.digits == 0 {
        (Result80::from_parts(0, 0, a.negative), 0, 0)
    } else {
        decimal_bounded(bytes, a, rounding())
    };
    (r, e, a.end, f)
}

#[inline(never)]
fn decimal_bounded(bytes: &(impl Units + ?Sized), a: &Num<24>, mode: u32) -> (Result80, i32, i32) {
    let dpos = a.scale.saturating_add(a.digits as i64);
    let neg = a.negative;
    let low = if MUSL_COMPAT { -16573 } else { -4952 };
    if !(low..=4934).contains(&dpos) {
        if MUSL_COMPAT
            && let Some((sign, max_finite)) =
                early_dec80_overflow(dpos, a.digits, a.end, a.sticky, neg)
            && reduced_x87_precision()
        {
            // Publish the reference pre-arithmetic errno. x87 supplies
            // the saturation and sticky flags; the frontend must not
            // manufacture or replace flags after the hardware effect.
            let out = unsafe {
                __errno_location().write(34);
                __velc_dec80_early_overflow(sign, &max_finite)
            };
            return (out, 34, 0);
        }
        if MUSL_COMPAT
            && let Some((sign, min_normal)) =
                early_dec80_underflow(dpos, a.digits, a.end, a.sticky, neg)
            && masked_dec80_underflow_x87_precision()
        {
            // The existing early-overflow helper performs two general
            // x87 multiplies with the explicit positive operand. Here
            // that operand is LDBL_MIN, not LDBL_MAX. Set errno first
            // and let hardware deliver its actual bits and flags.
            let out = unsafe {
                __errno_location().write(34);
                __velc_dec80_early_overflow(sign, &min_normal)
            };
            return (out, 34, 0);
        }
        let overflow = dpos > 4934;
        return far(
            neg,
            overflow,
            mode,
            if overflow { dpos > 8222 } else { dpos < -16573 },
            false,
        );
    }
    #[cfg(not(velc_fp_exact_ieee))]
    if dpos >= -4952 {
        let raw = bytes.section(a.first, a.last);
        let (mant, tail, e) = crate::limbs::words::normalize80(
            raw.len_units(), |i| raw.get_byte(i), dpos as i32, a.sticky, a.scan,
        );
    let staged_overflow = if e > EMAX {
        if MUSL_COMPAT
            && normal_overflow_stage(dpos, a.digits, a.end, a.sticky, e)
            && masked_reduced_x87_precision()
        {
            true
        } else {
            return far(neg, true, mode, dpos > 8222, false);
        }
    } else {
        false
    };
        if bytes.len_units() <= 100 && (-315..=240).contains(&a.scale) && reduced_x87_precision() {
            let mut image = compact_dec_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            image.bulk = unsafe { __velc_dec80_radix_seed(high, middle, low, neg) };
            return call_dec80_stage(&image, a.scan);
        }
        if staged_overflow && mant < J {
            return far(neg, true, mode, false, false);
        }
        if near_min_dec80_admitted(mant, tail, e, dpos, a.digits, a.end, a.sticky)
            && masked_reduced_x87_precision()
        {
            let mut image = near_min_dec80_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            unsafe {
                image.bulk = __velc_dec80_radix_seed(high, middle, low, neg);
                // The remainder must be taken after ambient-PC radix
                // reconstruction, not from the pre-rounded integer.
                if image.chop == 1 {
                    __velc_dec80_near_min_split(&raw mut image);
                }
            }
            return call_dec80_stage(&image, a.scan);
        }
        if floor_dec80_admitted(mant, tail, e, dpos, a.digits, a.end, a.sticky)
            && masked_reduced_x87_precision()
        {
            let (mut image, divisor) = floor_dec80_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            unsafe {
                image.bulk = __velc_dec80_radix_seed(high, middle, low, neg);
                __velc_dec80_floor_split(&raw mut image, &divisor);
            }
            return call_dec80_stage(&image, a.scan);
        }
        if deeper_dec80_admitted(mant, tail, e, dpos, a.digits, a.end, a.sticky)
            && masked_reduced_x87_precision()
        {
            let (mut image, divisor) = deeper_dec80_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            unsafe {
                image.bulk = __velc_dec80_radix_seed(high, middle, low, neg);
                __velc_dec80_deeper_split(&raw mut image, divisor);
            }
            return call_dec80_stage(&image, a.scan);
        }
        if staged_overflow
            || (bounded_reduced_admitted(mant, tail, e, dpos, a.digits, a.sticky)
                && reduced_x87_precision())
        {
            let mut image = compact_dec_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            image.bulk = unsafe { __velc_dec80_radix_seed(high, middle, low, neg) };
            return call_dec80_stage(&image, a.scan);
        }
        return native_dec_parts(mant, tail, e, neg, a.scan);
    }
    let scale = workspace::origin(dpos);
    let src = workspace::Source {
        raw: bytes.section(a.first, a.last),
        scale: a.scale as i32,
        count: a.digits,
    };
    let mut p = workspace::Power::new();
    p.generate(scale);

    let mut floor = p.quotient(&src, 0);
    let mut plus = 0;
    if MUSL_COMPAT && a.sticky {
        // One decimal cell is the uncertainty when we reach the pinned
        // buffer limit. Choose the next cell at a very deep normalization
        // boundary; otherwise use the retained cell's odd marker.
        let q = floor.0;
        let upper = q.checked_next_power_of_two().unwrap_or(u128::MAX);
        let next = if upper == q {
            upper.saturating_mul(2)
        } else {
            upper
        };
        if dpos < -4952 && p.cmp(&src, next, 1) >= 0 {
            plus = 1;
        } else {
            let low = src
                .raw
                .len_units()
                .checked_sub(1)
                .map_or(b'0', |i| src.raw.get_byte(i));
            plus = u32::from(low & 1 == 0);
        }
        if plus != 0 {
            floor = p.quotient(&src, plus);
        }
    }
    // origin deliberately starts at least one binary place below a
    // full 64-bit significand; q always has at least 65 bits.
    let q = floor.0;
    let e = scale + (127 - q.leading_zeros() as i32);
    let staged_overflow = if e > EMAX {
        if MUSL_COMPAT
            && normal_overflow_stage(dpos, a.digits, a.end, a.sticky, e)
            && masked_reduced_x87_precision()
        {
            true
        } else {
            return far(neg, true, mode, dpos > 8222, false);
        }
    } else {
        false
    };
    let shift = (if MUSL_COMPAT { e } else { e.max(EMIN) }) - 63 - scale;
    let mant = q.checked_shr(shift as u32).unwrap_or(0) as u64;
    let threshold = (mant as u128).checked_shl(shift as u32).unwrap_or(0);
    let order = p.compare_cut(&src, plus, floor, threshold + (1u128 << (shift - 1)));
    let sticky = !MUSL_COMPAT && a.sticky;
    let inexact = p.compare_cut(&src, plus, floor, threshold) != 0 || sticky;
    if MUSL_COMPAT {
        let tail = if !inexact {
            0
        } else if order < 0 {
            1
        } else if order == 0 {
            2
        } else {
            3
        };
        if staged_overflow && mant < J {
            return far(neg, true, mode, false, false);
        }
        if near_min_dec80_admitted(mant, tail, e, dpos, a.digits, a.end, a.sticky)
            && masked_reduced_x87_precision()
        {
            let mut image = near_min_dec80_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            unsafe {
                image.bulk = __velc_dec80_radix_seed(high, middle, low, neg);
                // The remainder must be taken after ambient-PC radix
                // reconstruction, not from the pre-rounded integer.
                if image.chop == 1 {
                    __velc_dec80_near_min_split(&raw mut image);
                }
            }
            return call_dec80_stage(&image, a.scan);
        }
        if floor_dec80_admitted(mant, tail, e, dpos, a.digits, a.end, a.sticky)
            && masked_reduced_x87_precision()
        {
            let (mut image, divisor) = floor_dec80_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            unsafe {
                image.bulk = __velc_dec80_radix_seed(high, middle, low, neg);
                __velc_dec80_floor_split(&raw mut image, &divisor);
            }
            return call_dec80_stage(&image, a.scan);
        }
        if deeper_dec80_admitted(mant, tail, e, dpos, a.digits, a.end, a.sticky)
            && masked_reduced_x87_precision()
        {
            let (mut image, divisor) = deeper_dec80_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            unsafe {
                image.bulk = __velc_dec80_radix_seed(high, middle, low, neg);
                __velc_dec80_deeper_split(&raw mut image, divisor);
            }
            return call_dec80_stage(&image, a.scan);
        }
        if staged_overflow
            || (bounded_reduced_admitted(mant, tail, e, dpos, a.digits, a.sticky)
                && reduced_x87_precision())
        {
            let mut image = compact_dec_image(mant, tail, e, neg);
            let (high, middle, low) = radix_seed_cells(mant);
            image.bulk = unsafe { __velc_dec80_radix_seed(high, middle, low, neg) };
            return call_dec80_stage(&image, a.scan);
        }
        return native_dec_parts(mant, tail, e, neg, a.scan);
    }
    let inc = up(mode, neg, inexact, order, sticky, mant & 1 != 0);
    let (q, carry) = round_carry(mant, inc);
    let enc = e.max(EMIN) + i32::from(carry);
    if enc > EMAX {
        return far(neg, true, mode, false, false);
    }
    let exp = exponent80(q, enc);
    let err = if exp == 0 && inexact { 34 } else { 0 };
    let flags = exception_policy(inexact, exp == 0, false);
    (Result80::from_parts(q, exp, neg), err, flags)
}

/// Digits in limbs. There are more of them than the staged paths accept.
fn convert_limbs(mut ring: Ring<'_>, point: i64, neg: bool) -> (Result80, i32, i32) {
    let mode = rounding();
    let low = if MUSL_COMPAT { -16573 } else { -4952 };
    if !(low..=4934).contains(&point) {
        let overflow = point > 4934;
        let early = if overflow {
            point > 8222
        } else {
            point < -16573
        };
        return far(neg, overflow, mode, early, false);
    }
    let scaled = ring.scale(point as i32, &TOP);
    let tail = u64::from(rest::<3>(ring.x, &scaled));
    let mut q = 0u64;
    let mut more = true;
    for i in 0..3 {
        let k = (scaled.first + i) & MASK;
        more &= k != scaled.end;
        let limb = ring.x.get(k).copied().filter(|_| more).unwrap_or(0);
        q = q.wrapping_mul(1_000_000_000).wrapping_add(u64::from(limb));
    }
    let e = scaled.exponent + 63;
    if e > EMAX {
        return far(neg, true, mode, point > 8222, false);
    }
    if MUSL_COMPAT {
        return native_dec_parts(q, tail, e, neg, true);
    }
    // Quarters of the last place that a subnormal number keeps.
    let drop = (EMIN - e).clamp(0, 66) as u32;
    let wide = u128::from(q) << 2 | u128::from(tail);
    let kept = (wide >> drop >> 2) as u64;
    let lost = wide & ((4u128 << drop) - 1);
    let half = 2u128 << drop;
    let order = if lost < half {
        -1
    } else {
        i32::from(lost > half)
    };
    let inexact = lost != 0;
    let inc = up(mode, neg, inexact, order, false, kept & 1 != 0);
    let (q, carry) = round_carry(kept, inc);
    let enc = e.max(EMIN) + i32::from(carry);
    if enc > EMAX {
        return far(neg, true, mode, false, false);
    }
    let exp = exponent80(q, enc);
    let err = if exp == 0 && inexact { 34 } else { 0 };
    let flags = exception_policy(inexact, exp == 0, false);
    (Result80::from_parts(q, exp, neg), err, flags)
}

#[inline(always)]
fn number_or_special<const W: usize>(
    parsed: &mut Parsed<W>,
) -> Result<&mut Num<W>, (Result80, i32, usize, i32)> {
    match *parsed {
        Parsed::Invalid(e) => Err((Result80::from_parts(0, 0, false), e, 0, 0)),
        Parsed::Inf(n, k) => Err((Result80::from_parts(J, 0x7fff, n), 0, k, 0)),
        Parsed::Nan(k) => Err((Result80::from_parts(J | (J >> 1), 0x7fff, false), 0, k, 0)),
        Parsed::Num(ref mut a) => Ok(a),
    }
}

/// # Safety
/// Valid terminated C string and optional properly aligned writable end pointer.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_strtold80(s: *const c_char, end: *mut *mut c_char) -> Result80 {
    let a = unsafe { CStr::from_ptr(s) }.to_bytes();
    let (r, e, k, flags) = convert80(a, false);
    if flags != 0 {
        unsafe {
            feraiseexcept(flags);
        }
    }
    if e != 0 {
        unsafe {
            __errno_location().write(e);
        }
    }
    if !end.is_null() {
        unsafe {
            end.write(s.wrapping_add(k).cast_mut());
        }
    }
    r
}

/// # Safety
/// Callers hold a valid bounded input byte view and an aligned writable
/// sixteen-byte result record. No C long double argument crosses this boundary.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_scan_float80(
    s: *const u8,
    len: usize,
    out: *mut Result80,
) -> usize {
    let bytes = unsafe { core::slice::from_raw_parts(s, len) };
    let (r, e, k, flags) = convert80(bytes, true);
    if flags != 0 {
        unsafe {
            feraiseexcept(flags);
        }
    }
    if e != 0 {
        unsafe {
            __errno_location().write(e);
        }
    }
    unsafe {
        out.write(r);
    }
    k
}
/// The digits of a long item, which the scanner collected in limbs. `point`
/// counts the digits in front of the radix point.
/// # Safety
/// `x` is a ring as described in `limbs`, not zero, and `out` is writable.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_scan_limbs(
    x: *mut [u32; LIMBS],
    limbs: usize,
    digits: u32,
    point: i64,
    negative: bool,
    out: *mut Result80,
) {
    let ring = Ring::new(unsafe { &mut *x }, limbs, digits);
    let (r, e, flags) = convert_limbs(ring, point, negative);
    unsafe {
        if flags != 0 {
            feraiseexcept(flags);
        }
        if e != 0 {
            __errno_location().write(e);
        }
        out.write(r);
    }
}
#[cfg(not(test))]
core::arch::global_asm!(".hidden __velc_scan_float80, __velc_scan_limbs");
#[cfg(not(test))]
core::arch::global_asm!(include_str!("binary80.S"), compat_early_overflow = const MUSL_COMPAT as u8);
