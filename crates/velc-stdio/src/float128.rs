//! Hexadecimal and special-value rendering of the AArch64 binary128 long
//! double. Decimal output shares the exact-coefficient engine with binary80.
#[cfg(verus_keep_ghost)]
use super::float_fmt::asked;
use super::float_fmt::{
    Repr, hex_digit, is_upper, raise_hex_flags_masked, raise80_invalid, round_up, rounding,
};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::std_specs::bits::{axiom_u128_leading_zeros, u128_leading_zeros};

verus! {
/// Split an interchange encoding into its explicit significand and the sign
/// with the biased exponent. Subnormals keep a clear integer bit.
pub fn unpack(bits: u128) -> (r: (u128, u16))
    ensures
        r.1 as u128 == bits >> 112,
        r.0 & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128
            == bits & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128,
        r.0 >> 112 == if r.1 & 0x7fff == 0 || r.1 & 0x7fff == 0x7fff { 0u128 } else { 1u128 },
{
    let head = (bits >> 112) as u16;
    let fraction = bits & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128;
    assert(bits >> 112 <= 0xffff) by(bit_vector);
    assert((fraction | (1u128 << 112)) & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128 == fraction
        && (fraction | (1u128 << 112)) >> 112 == 1 && fraction >> 112 == 0
        && fraction & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128 == fraction) by(bit_vector)
        requires fraction == bits & 0xffff_ffff_ffff_ffff_ffff_ffff_ffffu128;
    if head & 0x7fff == 0 || head & 0x7fff == 0x7fff {
        (fraction, head)
    } else {
        (fraction | (1u128 << 112), head)
    }
}

/// Bits discarded when `places` hexadecimal digits of 28 are kept.
fn discard(places: u32) -> (r: u32)
    requires places < 28,
    ensures r == 4 * (28 - places), 4 <= r <= 112,
{
    4 * (28 - places)
}

/// Round a normalized 113-bit significand; a carry produces a leading 2 with
/// an unchanged exponent, which is the reference spelling.
fn rounded(value:u128,shift:u32,negative:bool)->(r:u128)
    requires 4<=shift<=112,value<0x2_0000_0000_0000_0000_0000_0000_0000,
    ensures r<<shift<=0x2_0000_0000_0000_0000_0000_0000_0000,
{
    assert(1<=1u128<<shift && value>>shift<0x2000_0000_0000_0000_0000_0000_0000) by(bit_vector)
        requires 4<=shift<=112,value<0x2_0000_0000_0000_0000_0000_0000_0000;
    let step=1u128<<shift;
    let rest=value&(step-1);
    let top=value>>shift;
    let half=step>>1;
    let digit=if rest>half {6} else if rest==half {5} else if rest!=0 {1} else {0};
    let r=if round_up(rounding(),negative,digit,false,top&1!=0) {top+1} else {top};
    assert(r<<shift<=0x2_0000_0000_0000_0000_0000_0000_0000) by(bit_vector)
        requires 4<=shift<=112,value<0x2_0000_0000_0000_0000_0000_0000_0000,r==value>>shift || r==add(value>>shift,1);
    r
}
/// The highest bit goes to bit 112.
proof fn raised(sig:u128)
    requires 0<sig<0x2_0000_0000_0000_0000_0000_0000_0000,
    ensures
        15<=u128_leading_zeros(sig)<128,
        sig<<((u128_leading_zeros(sig)-15) as u32)<0x2_0000_0000_0000_0000_0000_0000_0000,
{
    axiom_u128_leading_zeros(sig);
    let z=u128_leading_zeros(sig) as u128;
    if z<15 {
        let k=sub(127,z);
        assert((sig>>k)&1==0) by(bit_vector) requires sig<0x2_0000_0000_0000_0000_0000_0000_0000,113<=k<128;
    }
    let up=(u128_leading_zeros(sig)-15) as u32;
    assert(sig<<up<0x2_0000_0000_0000_0000_0000_0000_0000) by(bit_vector)
        requires sig>>sub(128,z)==0,15<=z<128,up as u128==sub(z,15);
}
/// Hexadecimal and special values of a long double, whose significand has 113 bits.
#[inline(always)]
pub(super) fn render128_into(out:&mut Repr,sig:u128,sign_exponent:u16,conv:u8,precision:Option<usize>,alt:bool)
    requires old(out).amount()==0,old(out).zeros==0,
    ensures
        final(out).roomy(),final(out).ordinary==(sign_exponent&0x7fff!=0x7fff),final(out).ordinary ==> 2<=final(out).amount(),
        final(out).zeros<=asked(precision),!final(out).ordinary ==> final(out).zeros==0,
{
    assert(sign_exponent&0x7fff<=0x7fff) by(bit_vector);
    let raw=(sign_exponent&0x7fff) as i32;
    let upper=is_upper(conv);
    out.negative=sign_exponent>>15!=0;
    out.ordinary=raw!=0x7fff;
    if raw==0x7fff {
        if sig!=0 && sig>>111==0 {raise80_invalid();}
        out.name(sig==0,upper);
        return;
    }
    // No other bits come from `unpack`.
    assert(sig&0x1_ffff_ffff_ffff_ffff_ffff_ffff_ffff<0x2_0000_0000_0000_0000_0000_0000_0000) by(bit_vector);
    let sig=sig&0x1_ffff_ffff_ffff_ffff_ffff_ffff_ffff;
    let mut leading=0;
    if sig!=0 {
        proof {raised(sig);}
        leading=sig.leading_zeros()-15;
    } else {
        assert(sig<<0u32==0) by(bit_vector) requires sig==0;
    }
    let exp=if sig==0 {0} else if raw==0 {-16382-leading as i32} else {raw-16383};
    let mut digits=sig<<leading;
    let mut p=out.places(precision,28);
    raise_hex_flags_masked(false,digits&0xffff_ffff_ffff_ffff_ffff_ffff_ffff!=0);
    if p<28 {
        let shift=discard(p as u32);
        digits=rounded(digits,shift,out.negative)<<shift;
    }
    if precision.is_none() {
        while p!=0 && (digits>>(4*(28-p)))&15==0
            invariant p<=28,
            decreases p,
        {
            p-=1;
        }
    }
    assert(digits>>112<=2) by(bit_vector) requires digits<=0x2_0000_0000_0000_0000_0000_0000_0000;
    out.emit(b'0');
    out.emit(if upper {b'X'} else {b'x'});
    out.emit(hex_digit((digits>>112) as u8,upper));
    if p!=0 || alt {out.emit(b'.');}
    let ghost start=out.amount();
    let mut i=1;
    while i<=p
        invariant
            1<=i<=p+1,p<=28,out.amount()==start+i-1,3<=start<=4,out.ordinary==(sign_exponent&0x7fff!=0x7fff),
            out.zeros<=asked(precision),
        decreases p+1-i,
    {
        let digit=digits>>(4*(28-i));
        assert(digit&15<16) by(bit_vector);
        out.emit(hex_digit((digit&15) as u8,upper));
        i+=1;
    }
    out.exponent(exp,upper);
}
}
