//! Native x86-64 rounding with checked IEEE binary representation decisions.
use core::arch::asm;
#[cfg(verus_keep_ghost)]
use velc_base::fp_round::sse_i64;
use vstd::prelude::*;

verus! {
#[inline(always)]
fn rounding_mode(bits: u32) -> (r: u32)
    ensures r == (bits >> 13) % 4, r <= 3
{
    let r = (bits >> 13) & 3;
    assert(((bits >> 13) & 3) == (bits >> 13) % 4 && ((bits >> 13) & 3) <= 3) by (bit_vector);
    r
}

// A native DAZ input is signed zero before directed rounding. Keep this
// confined to rint/rintf; other rounding functions can use different routes.
#[inline(always)]
fn rint_operand(bits:u64,control:u32,sign:u64,normal:u64)->(r:u64)
 requires sign>0,
 ensures r==if (control&64)!=0 && 0<bits&((sign-1) as u64)<normal {bits&sign}else{bits},
{
    let magnitude=bits&(sign-1);
    if control&64!=0 && magnitude>0 && magnitude<normal {bits&sign}else{bits}
}

#[inline(always)]
fn subnormal64(w:u64)->(r:bool)
 ensures r==(0<w&0x7fff_ffff_ffff_ffff<0x0010_0000_0000_0000)
{
    let m=w&0x7fff_ffff_ffff_ffff;
    m>0 && m<0x0010_0000_0000_0000
}

#[inline(always)]
fn already_inexact(sse: u32, x87: u32) -> (r: bool)
    ensures r == ((sse >> 5) % 2 != 0 || (x87 >> 5) % 2 != 0)
{
    let r = (sse | x87) & 32 != 0;
    assert((((sse | x87) & 32) != 0) == ((sse >> 5) % 2 != 0 || (x87 >> 5) % 2 != 0))
        by (bit_vector);
    r
}

#[inline(always)]
fn clear_new_precision(sse: u32, x87: u32) -> (r: (bool,u32))
    ensures
        r.0 == ((sse >> 5) % 2 != 0 || (x87 >> 5) % 2 != 0),
        (r.1 >> 5) % 2 == 0,
        r.1 >> 6 == sse >> 6,
        r.1 % 32 == (sse | x87) % 32
{
    let combined = sse | (x87 & 63);
    let write = combined & 32 != 0;
    let value = combined & !32;
    assert(write == ((sse >> 5) % 2 != 0 || (x87 >> 5) % 2 != 0) &&
           (value >> 5) % 2 == 0 && value >> 6 == sse >> 6 &&
           value % 32 == (sse | x87) % 32)
        by (bit_vector)
        requires write == ((sse | (x87 & 63)) & 32 != 0),
                 value == ((sse | (x87 & 63)) & !32);
    (write, value)
}

// rem is the dropped magnitude in units of the input binade. The selected
// adjacent integral value changes that magnitude by delta (signed by neg).
spec fn cell_distance(choice:int,unit:int,rem:int)->int {
    let d=choice*unit-rem;
    if d<0 {-d}else{d}
}
spec fn rounding_cell(q:int,rem:int,half:int,neg:bool,mode:u32,r:bool)->bool {
    let unit=2*half;
    let delta=(if r {unit} else {0int})-rem;
    let signed_delta=if neg {-delta} else {delta};
    &&& (delta==0)==(rem==0)
    &&& -unit<delta<unit
    &&& (mode==0 || mode==4) ==> -half<=delta<=half
    &&& (mode==0 || mode==4) ==> forall |other:int|
          cell_distance(if r {1int}else{0int},unit,rem)<=#[trigger] cell_distance(other,unit,rem)
    &&& (mode==0 && rem==half) ==> (q+(if r {1int} else {0int}))%2==0
    &&& (mode==4 && rem==half) ==> r
    &&& mode==1 ==> -unit<signed_delta<=0
    &&& mode==2 ==> 0<=signed_delta<unit
    &&& mode>=3 && mode!=4 ==> -unit<delta<=0
}
proof fn nearest_cell(q:int,rem:int,half:int,neg:bool,mode:u32,r:bool)
    requires 0<half,0<=rem<2*half,
        r==(rem!=0 && match mode{
            0=>rem>half || (rem==half && q%2==1),
            1=>neg,2=>!neg,4=>rem>=half,_=>false})
    ensures rounding_cell(q,rem,half,neg,mode,r)
{
    if rem==half && mode==0 && q%2==1 {assert((q+1)%2==0);}
    if mode==0 || mode==4 {
        let unit=2*half;
        let chosen=if r {1int} else {0int};
        assert(cell_distance(chosen,unit,rem)<=half);
        assert forall |alt:int| cell_distance(chosen,unit,rem)<=#[trigger] cell_distance(alt,unit,rem) by {
            if alt<0 {
                assert(alt*unit<=-unit) by(nonlinear_arith) requires alt<=-1,unit>0;
            } else if alt>=2 {
                assert(alt*unit>=2*unit) by(nonlinear_arith) requires alt>=2,unit>0;
            } else {
                assert(alt==0 || alt==1);
                if alt==0 {assert(cell_distance(0,unit,rem)==rem);}
                else {assert(cell_distance(1,unit,rem)==unit-rem);}
            }
        }
    }
}
#[inline(always)]
fn up(q: u64, rem: u64, half: u64, neg: bool, mode: u32) -> (r: bool)
    ensures r == (rem != 0 && match mode {
        0 => rem > half || (rem == half && q % 2 == 1),
        1 => neg,
        2 => !neg,
        4 => rem >= half,
        _ => false,
    }),
    0<half && rem<2*half ==> rounding_cell(q as int,rem as int,half as int,neg,mode,r)
{
    assert((q & 1) == q % 2) by (bit_vector);
    let r=rem != 0 && match mode {
        0 => rem > half || (rem == half && q & 1 == 1),
        1 => neg,
        2 => !neg,
        4 => rem >= half,
        _ => false,
    };
    proof {if 0<half && (rem as int)<2*(half as int){nearest_cell(q as int,rem as int,half as int,neg,mode,r);}}
    r
}

// Exponent/prefix encoding for the adjacent integral IEEE values.
#[inline(always)]
fn round_bits64(x: u64, mode: u32) -> (r: (u64,bool))
    ensures (r.0 >> 63) == x >> 63,
        (((x & 0x7fffffffffffffff) >> 52) >= 1075 || x & 0x7fffffffffffffff == 0) ==>
            r == (x,false),
        (((x & 0x7fffffffffffffff) >> 52) < 1023 && x & 0x7fffffffffffffff != 0) ==>
          r.1 && (r.0 & 0x7fffffffffffffff) ==
            (if match mode {
                0 => x & 0x7fffffffffffffff > 0x3fe0000000000000,
                1 => x >> 63 == 1,
                2 => x >> 63 == 0,
                4 => x & 0x7fffffffffffffff >= 0x3fe0000000000000,
                _ => false,
            } { 0x3ff0000000000000u64 } else { 0u64 }),
        (1023 <= (x & 0x7fffffffffffffff) >> 52
          && (x & 0x7fffffffffffffff) >> 52 < 1075) ==>
          {
            let m = x & 0x7fffffffffffffff;
            let d = (1075u64 - (m >> 52)) as u64;
            let q = m >> d;
            let lost = m & (1u64 << d).wrapping_sub(1);
            let midpoint = 1u64 << ((d - 1) as u64);
            let incr = lost != 0 && match mode {
                0 => lost > midpoint || (lost == midpoint && q % 2 == 1),
                1 => x >> 63 == 1,
                2 => x >> 63 == 0,
                4 => lost >= midpoint,
                _ => false,
            };
            rounding_cell(q as int,lost as int,midpoint as int,x >> 63==1,mode,incr) &&
            r.1 == (lost != 0) &&
              (r.0 & 0x7fffffffffffffff) == ((((q as int + (if incr {1int} else {0int})) as u64) << d))
          }
{
    let sign = x & 0x8000000000000000u64;
    let m = x & 0x7fffffffffffffffu64;
    let exp = m >> 52;
    let neg = sign != 0;
    assert(sign == 0 || sign == 0x8000000000000000) by (bit_vector)
      requires sign == x & 0x8000000000000000u64;
    assert((x >> 63 == 1) == neg) by (bit_vector)
      requires sign == x & 0x8000000000000000u64, neg == (sign != 0);
    assert((x >> 63 == 0) == !neg) by (bit_vector)
      requires sign == x & 0x8000000000000000u64, neg == (sign != 0);
    assert(m == 0 ==> exp == 0) by (bit_vector) requires exp == m >> 52;
    if exp >= 1075 || m == 0 {
        return (x,false);
    }
    if exp < 1023 {
        let advance = match mode {
            0 => m > 0x3fe0000000000000,
            1 => neg,
            2 => !neg,
            4 => m >= 0x3fe0000000000000,
            _ => false,
        };
        let a = if advance { 0x3ff0000000000000u64 } else { 0u64 };
        let result = sign | a;
        assert(result >> 63 == x >> 63 && result & 0x7fffffffffffffff == a) by (bit_vector)
          requires sign == x & 0x8000000000000000u64, result == sign | a, a <= 0x7fffffffffffffff;
        return (result, true);
    }
    let d = 1075 - exp;
    assert(1 <= d <= 52);
    assert((1u64 << d) != 0) by (bit_vector) requires 1 <= d <= 52;
    let q = m >> d;
    let lost = m & ((1u64 << d) - 1);
    let midpoint = 1u64 << (d - 1);
    assert(midpoint>0 && (lost as u128)<2*(midpoint as u128)) by(bit_vector)
      requires 1<=d<=52, lost==m & (1u64<<d).wrapping_sub(1),midpoint==1u64<<((d-1) as u64);
    let advance = up(q, lost, midpoint, neg, mode);
    assert(q < 4611686018427387904) by (bit_vector)
      requires q == m >> d, m == x & 0x7fffffffffffffffu64, 1 <= d <= 52;
    // With exp <= max carry source (< first always-integral exponent),
    // incrementing after discarding the suffix cannot spill into the sign.
    assert(m < 0x4330000000000000) by (bit_vector)
      requires exp == m >> 52, exp < 1075;
    let pq = q + advance as u64;
    let a = pq << d;
    assert(a < 0x8000000000000000) by (bit_vector)
      requires
        a == pq << d,
        (pq == q || pq == q.wrapping_add(1)),
        q == m >> d,
        1 <= d <= 52,
        m < 0x4330000000000000;
    let result = sign | a;
    assert(result >> 63 == x >> 63 && result & 0x7fffffffffffffff == a) by (bit_vector)
      requires sign == x & 0x8000000000000000u64, result == sign | a, a <= 0x7fffffffffffffff;
    (result, lost != 0)
}

// Exponent/prefix encoding for the adjacent integral IEEE values.
#[inline(always)]
fn round_bits32(x: u32, mode: u32) -> (r: (u32,bool))
    ensures (r.0 >> 31) == x >> 31,
        (((x & 0x7fffffff) >> 23) >= 150 || x & 0x7fffffff == 0) ==>
            r == (x,false),
        (((x & 0x7fffffff) >> 23) < 127 && x & 0x7fffffff != 0) ==>
          r.1 && (r.0 & 0x7fffffff) ==
            (if match mode {
                0 => x & 0x7fffffff > 0x3f000000,
                1 => x >> 31 == 1,
                2 => x >> 31 == 0,
                4 => x & 0x7fffffff >= 0x3f000000,
                _ => false,
            } { 0x3f800000u32 } else { 0u32 }),
        (127 <= (x & 0x7fffffff) >> 23
          && (x & 0x7fffffff) >> 23 < 150) ==>
          {
            let m = x & 0x7fffffff;
            let d = (150u32 - (m >> 23)) as u32;
            let q = m >> d;
            let lost = m & (1u32 << d).wrapping_sub(1);
            let midpoint = 1u32 << ((d - 1) as u32);
            let incr = lost != 0 && match mode {
                0 => lost > midpoint || (lost == midpoint && q % 2 == 1),
                1 => x >> 31 == 1,
                2 => x >> 31 == 0,
                4 => lost >= midpoint,
                _ => false,
            };
            rounding_cell(q as int,lost as int,midpoint as int,x >> 31==1,mode,incr) &&
            r.1 == (lost != 0) &&
              (r.0 & 0x7fffffff) == ((((q as int + (if incr {1int} else {0int})) as u32) << d))
          }
{
    let sign = x & 0x80000000u32;
    let m = x & 0x7fffffffu32;
    let exp = m >> 23;
    let neg = sign != 0;
    assert(sign == 0 || sign == 0x80000000) by (bit_vector)
      requires sign == x & 0x80000000u32;
    assert((x >> 31 == 1) == neg) by (bit_vector)
      requires sign == x & 0x80000000u32, neg == (sign != 0);
    assert((x >> 31 == 0) == !neg) by (bit_vector)
      requires sign == x & 0x80000000u32, neg == (sign != 0);
    assert(m == 0 ==> exp == 0) by (bit_vector) requires exp == m >> 23;
    if exp >= 150 || m == 0 {
        return (x,false);
    }
    if exp < 127 {
        let advance = match mode {
            0 => m > 0x3f000000,
            1 => neg,
            2 => !neg,
            4 => m >= 0x3f000000,
            _ => false,
        };
        let a = if advance { 0x3f800000u32 } else { 0u32 };
        let result = sign | a;
        assert(result >> 31 == x >> 31 && result & 0x7fffffff == a) by (bit_vector)
          requires sign == x & 0x80000000u32, result == sign | a, a <= 0x7fffffff;
        return (result, true);
    }
    let d = 150 - exp;
    assert(1 <= d <= 23);
    assert((1u32 << d) != 0) by (bit_vector) requires 1 <= d <= 23;
    let q = m >> d;
    let lost = m & ((1u32 << d) - 1);
    let midpoint = 1u32 << (d - 1);
    assert(midpoint>0 && (lost as u128)<2*(midpoint as u128)) by(bit_vector)
      requires 1<=d<=23, lost==m & (1u32<<d).wrapping_sub(1),midpoint==1u32<<((d-1) as u32);
    let advance = up(q as u64, lost as u64, midpoint as u64, neg, mode);
    assert(q < 1073741824) by (bit_vector)
      requires q == m >> d, m == x & 0x7fffffffu32, 1 <= d <= 23;
    // With exp <= max carry source (< first always-integral exponent),
    // incrementing after discarding the suffix cannot spill into the sign.
    assert(m < 0x4b000000) by (bit_vector)
      requires exp == m >> 23, exp < 150;
    let pq = q + advance as u32;
    let a = pq << d;
    assert(a < 0x80000000) by (bit_vector)
      requires
        a == pq << d,
        (pq == q || pq == q.wrapping_add(1)),
        q == m >> d,
        1 <= d <= 23,
        m < 0x4b000000;
    let result = sign | a;
    assert(result >> 31 == x >> 31 && result & 0x7fffffff == a) by (bit_vector)
      requires sign == x & 0x80000000u32, result == sign | a, a <= 0x7fffffff;
    (result, lost != 0)
}
}

// The C/SysV representation transfers and x86 MXCSR/x87 instructions below
// are trusted. The deliberate floating operation raises the native exception
// rather than editing sticky flags (which would miss enabled traps).
#[inline(always)]
fn raise64(x: f64) {
    let large = f64::from_bits(0x4770000000000000); // 2^120
    unsafe {
        asm!("addsd {x}, {large}", x = inout(xmm_reg) x => _, large = in(xmm_reg) large,
        options(nostack));
    }
}
#[inline(always)]
fn raise32(x: f32) {
    let large = f32::from_bits(0x7b800000); // 2^120
    unsafe {
        asm!("addss {x}, {large}", x = inout(xmm_reg) x => _, large = in(xmm_reg) large,
        options(nostack));
    }
}

#[inline(always)]
fn mxcsr() -> u32 {
    let mut bits = 0;
    unsafe {
        asm!("stmxcsr [{p}]", p = in(reg) &mut bits, options(nostack, preserves_flags));
    }
    bits
}
#[inline(always)]
fn set_mxcsr(bits: u32) {
    unsafe {
        asm!("ldmxcsr [{p}]", p = in(reg) &bits, options(readonly, nostack));
    }
}
#[inline(always)]
fn x87_status() -> u16 {
    let bits: u16;
    unsafe {
        asm!("fnstsw ax", out("ax") bits, options(nostack));
    }
    bits
}

#[inline(always)]
fn eval64(x: f64, mode: u32) -> f64 {
    let (result, inexact) = round_bits64(x.to_bits(), mode);
    if inexact {
        raise64(x);
    }
    f64::from_bits(result)
}
#[inline(always)]
fn floor_ceil64(x: f64, mode: u32) -> f64 {
    let bits = x.to_bits();
    if subnormal64(bits) {
        let state = mxcsr();
        if state & 0x40 != 0 {
            // Pinned UCOMISD treats DAZ input as zero, then returns the
            // input register unchanged rather than constructing a zero.
            return x;
        }
        if state & 0x8000 != 0 {
            // Reproduce the pinned residual operation. Subtracting x is
            // observable here: a subnormal residual may flush and set UF.
            let t = f64::from_bits(0x4330_0000_0000_0000);
            let scratch = x;
            if bits >> 63 != 0 {
                unsafe {
                    asm!("subsd {y},{t}","addsd {y},{t}","subsd {y},{x}",y=inout(xmm_reg)scratch=>_,t=in(xmm_reg)t,x=in(xmm_reg)x,options(nostack,nomem));
                }
            } else {
                unsafe {
                    asm!("addsd {y},{t}","subsd {y},{t}","subsd {y},{x}",y=inout(xmm_reg)scratch=>_,t=in(xmm_reg)t,x=in(xmm_reg)x,options(nostack,nomem));
                }
            }
            return f64::from_bits(round_bits64(bits, mode).0);
        }
    }
    eval64(x, mode)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn floor(x: f64) -> f64 {
    floor_ceil64(x, 1)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn ceil(x: f64) -> f64 {
    floor_ceil64(x, 2)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn trunc(x: f64) -> f64 {
    eval64(x, 3)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn round(x: f64) -> f64 {
    eval64(x, 4)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn rint(x: f64) -> f64 {
    let state = mxcsr();
    let input = rint_operand(x.to_bits(), state, 1u64 << 63, 1u64 << 52);
    eval64(f64::from_bits(input), rounding_mode(state))
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn nearbyint(x: f64) -> f64 {
    let before = mxcsr();
    let was_inexact = already_inexact(before, u32::from(x87_status()));
    let input = rint_operand(x.to_bits(), before, 1u64 << 63, 1u64 << 52);
    let result = eval64(f64::from_bits(input), rounding_mode(before));
    if !was_inexact {
        let (updated, value) = clear_new_precision(mxcsr(), u32::from(x87_status()));
        if updated {
            set_mxcsr(value);
        }
    }
    result
}

#[inline(always)]
fn eval32(x: f32, mode: u32) -> f32 {
    let (result, inexact) = round_bits32(x.to_bits(), mode);
    if inexact {
        raise32(x);
    }
    f32::from_bits(result)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn floorf(x: f32) -> f32 {
    eval32(x, 1)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn ceilf(x: f32) -> f32 {
    eval32(x, 2)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn truncf(x: f32) -> f32 {
    eval32(x, 3)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn roundf(x: f32) -> f32 {
    eval32(x, 4)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn rintf(x: f32) -> f32 {
    let state = mxcsr();
    let input = rint_operand(x.to_bits().into(), state, 1u64 << 31, 1u64 << 23);
    eval32(f32::from_bits(input as u32), rounding_mode(state))
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn nearbyintf(x: f32) -> f32 {
    let before = mxcsr();
    let was_inexact = already_inexact(before, u32::from(x87_status()));
    let input = rint_operand(x.to_bits().into(), before, 1u64 << 31, 1u64 << 23);
    let result = eval32(f32::from_bits(input as u32), rounding_mode(before));
    if !was_inexact {
        let (updated, value) = clear_new_precision(mxcsr(), u32::from(x87_status()));
        if updated {
            set_mxcsr(value);
        }
    }
    result
}

// The pinned Linux x86-64 musl ABI makes long and long long signed 64-bit.
// SSE2 conversion implements the MXCSR modes (CVT) or truncation (CVTT),
// reports the native INVALID/INEXACT status, and returns the indefinite
// integer on masked overflow. A Rust float cast would instead saturate.
macro_rules! native_round_to_int {
    ($inner:ident, $f:ty, $ins:literal) => {
        #[inline(always)]
        fn $inner(x: $f) -> i64 {
            let integer: i64;
            // Must not be pure: the hardware operation can set MXCSR flags.
            unsafe {
                asm!(concat!($ins, " {integer}, {x}"),
                     integer = out(reg) integer, x = in(xmm_reg) x,
                     options(nomem, nostack));
            }
            integer
        }
    };
}
native_round_to_int!(mx_trunc64, f64, "cvttsd2si");
native_round_to_int!(mx_trunc32, f32, "cvttss2si");

verus! {
#[verifier::external_body]
#[inline(always)]
fn mx_round64(x: f64) -> (r: i64)
    ensures sse_i64(f64_to_bits(x) as int, 52, 1023, r),
{
    let integer: i64;
    // The scalar instruction can set MXCSR flags, so it is not pure.
    unsafe {
        asm!("cvtsd2si {integer}, {x}", integer = out(reg) integer, x = in(xmm_reg) x,
             options(nomem, nostack));
    }
    integer
}

#[verifier::external_body]
#[inline(always)]
fn mx_round32(x: f32) -> (r: i64)
    ensures sse_i64(f32_to_bits(x) as int, 23, 127, r),
{
    let integer: i64;
    unsafe {
        asm!("cvtss2si {integer}, {x}", integer = out(reg) integer, x = in(xmm_reg) x,
             options(nomem, nostack));
    }
    integer
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.lrint")]
pub extern "C" fn lrint(x: f64) -> (r: i64)
    ensures sse_i64(f64_to_bits(x) as int, 52, 1023, r),
{
    mx_round64(x)
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.llrint")]
pub extern "C" fn llrint(x: f64) -> (r: i64)
    ensures sse_i64(f64_to_bits(x) as int, 52, 1023, r),
{
    mx_round64(x)
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.lrintf")]
pub extern "C" fn lrintf(x: f32) -> (r: i64)
    ensures sse_i64(f32_to_bits(x) as int, 23, 127, r),
{
    mx_round32(x)
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.llrintf")]
pub extern "C" fn llrintf(x: f32) -> (r: i64)
    ensures sse_i64(f32_to_bits(x) as int, 23, 127, r),
{
    mx_round32(x)
}
}

macro_rules! int_round_exports {
    ($a:ident,$aa:ident,$f:ty,$trunc:ident,$round:ident) => {
        #[cfg_attr(not(test), unsafe(no_mangle))]
        #[unsafe(link_section = concat!(".text.velc.", stringify!($a)))]
        pub extern "C" fn $a(x: $f) -> i64 {
            $trunc($round(x))
        }
        #[cfg_attr(not(test), unsafe(no_mangle))]
        #[unsafe(link_section = concat!(".text.velc.", stringify!($aa)))]
        pub extern "C" fn $aa(x: $f) -> i64 {
            $trunc($round(x))
        }
    };
}
int_round_exports!(lround, llround, f64, mx_trunc64, round);
int_round_exports!(lroundf, llroundf, f32, mx_trunc32, roundf);
