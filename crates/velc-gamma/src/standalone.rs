#![no_std]
// The Lanczos coefficients, factorial bits, and operation sequence are
// derived from pinned musl src/math/tgamma.c and tgammaf.c. See the local
// LICENSE-MUSL and REFERENCE.sha256. The stage links only to owned kernels.

#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp::{
    add64 as add, div64 as div, mul64 as mul, narrow, sub64 as sub, widen as wide,
};
use vstd::prelude::*;

unsafe extern "C" {
    fn floor(x: f64) -> f64;
    fn exp(x: f64) -> f64;
    fn pow(x: f64, y: f64) -> f64;
    fn __velc_gamma_sin(x: f64) -> f64;
    fn __velc_gamma_cos(x: f64) -> f64;
}

#[cfg(target_arch = "x86_64")]
macro_rules! scalar {
    ($f:ident,$insn:literal) => {
        #[inline(always)]
        fn $f(mut x:f64,y:f64)->f64 {
            unsafe {
                asm!(concat!($insn," {x},{y}"), x=inout(xmm_reg)x,y=in(xmm_reg)y,
                    options(nomem,nostack));
            }
            x
        }
    };
}
#[cfg(target_arch = "x86_64")]
scalar!(add, "addsd");
#[cfg(target_arch = "x86_64")]
scalar!(sub, "subsd");
#[cfg(target_arch = "x86_64")]
scalar!(mul, "mulsd");
#[cfg(target_arch = "x86_64")]
scalar!(div, "divsd");

#[inline(always)]
fn neg(x: f64) -> f64 {
    f64::from_bits(x.to_bits() ^ (1 << 63))
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn wide(x: f32) -> f64 {
    let r;
    unsafe {
        asm!("cvtss2sd {r},{x}",r=lateout(xmm_reg)r,x=in(xmm_reg)x,options(nomem,nostack));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow(x: f64) -> f32 {
    let r;
    unsafe {
        asm!("cvtsd2ss {r},{x}",r=lateout(xmm_reg)r,x=in(xmm_reg)x,options(nomem,nostack));
    }
    r
}

verus! {
#[derive(Copy, Clone)]
enum GammaPath {
    Nonfinite,
    Reciprocal,
    Tail,
    Lanczos,
}


#[inline(always)]
fn dispatch(word:u64)->(r:(GammaPath,bool))
  ensures
   r.1 == (word>>63!=0),
   (r.0 is Nonfinite) == ((word & 0x7fff_ffff_ffff_ffff) >= 0x7ff0_0000_0000_0000),
   (r.0 is Reciprocal) == ((word & 0x7fff_ffff_ffff_ffff) < 0x3c90_0000_0000_0000),
   (r.0 is Tail) == (0x4067_0000_0000_0000 <= (word & 0x7fff_ffff_ffff_ffff) < 0x7ff0_0000_0000_0000),
   (r.0 is Lanczos) == (0x3c90_0000_0000_0000 <= (word & 0x7fff_ffff_ffff_ffff) < 0x4067_0000_0000_0000),
{
    let ix=(word>>32) as u32 & 0x7fff_ffff;
    let k=if ix>=0x7ff0_0000 {GammaPath::Nonfinite}
     else if ix<0x3c90_0000 {GammaPath::Reciprocal}
     else if ix>=0x4067_0000 {GammaPath::Tail} else {GammaPath::Lanczos};
    assert((ix>=0x7ff0_0000)==((word & 0x7fff_ffff_ffff_ffff) >= 0x7ff0_0000_0000_0000)
        && (ix<0x3c90_0000)==((word & 0x7fff_ffff_ffff_ffff) < 0x3c90_0000_0000_0000)
        && (ix>=0x4067_0000)==((word & 0x7fff_ffff_ffff_ffff) >= 0x4067_0000_0000_0000)) by(bit_vector)
        requires ix==(word>>32) as u32 & 0x7fff_ffff;
    (k,word>>63!=0)
}
#[inline(always)]
fn factorial_slot(n:i32)->(r:Option<usize>)
 ensures r.is_some()==(1<=n<=23), r.is_some() ==> r.unwrap()<23 && r.unwrap() as int == n as int-1,
{
    match n {1..=23=>Some((n-1) as usize), _=>None}
}
#[inline(always)]
fn reduction_slot(n:i32)->(r:i32)
 requires 0<=n<=7
 ensures 0<=r<=4, 2*r as int - 1 <= n as int <= 2*r as int,
{
    (n+1)/2
}
}

const PI: f64 = core::f64::consts::PI;
const GMHALF: f64 = f64::from_bits(0x40161945b9800000);
fn sinpi(x: f64) -> f64 {
    let half = mul(x, 0.5);
    let x = mul(2.0, sub(half, unsafe { floor(half) }));
    let n = (mul(4.0, x)) as i32;
    let n = if (0..=7).contains(&n) {
        reduction_slot(n)
    } else {
        n.wrapping_add(1) / 2
    };
    let x = mul(sub(x, mul(n as f64, 0.5)), PI);
    unsafe {
        match n {
            1 => __velc_gamma_cos(x),
            2 => __velc_gamma_sin(neg(x)),
            3 => neg(__velc_gamma_cos(x)),
            _ => __velc_gamma_sin(x),
        }
    }
}
fn rational(x: f64) -> f64 {
    // The Lanczos path supplies a positive normal x, so the first step adds
    // positive zero to nonnegative coefficients exactly in every mode.
    #[cfg(target_arch = "aarch64")]
    static COEFFICIENTS: ([f64; 13], [f64; 13]) = (NUM, DEN);
    #[cfg(target_arch = "aarch64")]
    let (p, q) = velc_base::arch::fp::together(&COEFFICIENTS);
    #[cfg(target_arch = "x86_64")]
    let (p, q) = (&NUM, &DEN);
    let (mut num, mut den);
    if x < 8.0 {
        let last = p.len() - 1;
        (num, den) = (p[last], q[last]);
        // Peeling the final step makes the Arm link larger.
        const FIRST: usize = if cfg!(target_arch = "x86_64") { 1 } else { 0 };
        for (&a, &b) in p[FIRST..last].iter().zip(&q[FIRST..last]).rev() {
            num = add(mul(num, x), a);
            den = add(mul(den, x), b);
        }
        #[cfg(target_arch = "x86_64")]
        {
            num = add(mul(num, x), p[0]);
            // The final denominator product is positive normal, so adding DEN[0] (+0) is exact.
            den = mul(den, x);
        }
    } else {
        (num, den) = (p[0], q[0]);
        for (&a, &b) in p[1..].iter().zip(&q[1..]) {
            num = add(div(num, x), a);
            den = add(div(den, x), b);
        }
    }
    div(num, den)
}

#[unsafe(no_mangle)]
pub extern "C" fn tgamma(x: f64) -> f64 {
    let (path, negative) = dispatch(x.to_bits());
    match path {
        GammaPath::Nonfinite => return add(x, f64::INFINITY),
        GammaPath::Reciprocal => return div(1.0, x),
        _ => {}
    }
    let fx = unsafe { floor(x) };
    if x == fx {
        if negative {
            return div(0.0, 0.0);
        }
        if x <= 23.0
            && let Some(f) = factorial_slot(x as i32).and_then(|i| FACT.get(i))
        {
            return *f;
        }
    }
    if matches!(path, GammaPath::Tail) {
        if negative {
            let _ = narrow(div(f64::from_bits(0x3810_0000_0000_0000), x));
            return if mul(unsafe { floor(x) }, 0.5) == unsafe { floor(mul(x, 0.5)) } {
                0.0
            } else {
                -0.0
            };
        }
        return mul(x, f64::from_bits(0x7fe0_0000_0000_0000));
    }
    let abs = f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff);
    let y = add(abs, GMHALF);
    let (a, b) = if abs > GMHALF {
        (abs, GMHALF)
    } else {
        (GMHALF, abs)
    };
    let mut dy = sub(sub(y, a), b);
    let mut z = sub(abs, 0.5);
    let mut r = mul(rational(abs), unsafe { exp(neg(y)) });
    #[cfg(target_arch = "aarch64")]
    let negative = x < 0.0;
    if negative {
        r = div(neg(PI), mul(mul(sinpi(abs), abs), r));
        dy = neg(dy);
        z = neg(z);
    }
    r = add(
        r,
        div(mul(mul(dy, f64::from_bits(0x40181945b9800000)), r), y),
    );
    z = unsafe { pow(y, mul(0.5, z)) };
    mul(mul(r, z), z)
}

#[unsafe(no_mangle)]
pub extern "C" fn tgammaf(x: f32) -> f32 {
    narrow(tgamma(wide(x)))
}

const NUM: [f64; 13] = [
    f64::from_bits(0x4215ea5143c1a49e),
    f64::from_bits(0x4223fc7075f54c57),
    f64::from_bits(0x4220a132818ab61a),
    f64::from_bits(0x4210b0b522e8261a),
    f64::from_bits(0x41f67fc1b3a5a1e8),
    f64::from_bits(0x41d57418f5d3f33f),
    f64::from_bits(0x41adab0c7bb95f2a),
    f64::from_bits(0x417df876f95dcc98),
    f64::from_bits(0x4145f1e95080f44c),
    f64::from_bits(0x4106b6421f8787eb),
    f64::from_bits(0x40bf87ac0858d804),
    f64::from_bits(0x406a5a607bbc3b52),
    f64::from_bits(0x40040d931ff62705),
];

const DEN: [f64; 13] = [
    f64::from_bits(0x0000000000000000),
    f64::from_bits(0x418308a800000000),
    f64::from_bits(0x419cbd6980000000),
    f64::from_bits(0x41a1fda6b0000000),
    f64::from_bits(0x4199187170000000),
    f64::from_bits(0x4185eeb690000000),
    f64::from_bits(0x41697171e0000000),
    f64::from_bits(0x41441f7b00000000),
    f64::from_bits(0x4115d0bc00000000),
    f64::from_bits(0x40dfe78000000000),
    f64::from_bits(0x409e140000000000),
    f64::from_bits(0x4050800000000000),
    f64::from_bits(0x3ff0000000000000),
];

const FACT: [f64; 23] = [
    f64::from_bits(0x3ff0000000000000),
    f64::from_bits(0x3ff0000000000000),
    f64::from_bits(0x4000000000000000),
    f64::from_bits(0x4018000000000000),
    f64::from_bits(0x4038000000000000),
    f64::from_bits(0x405e000000000000),
    f64::from_bits(0x4086800000000000),
    f64::from_bits(0x40b3b00000000000),
    f64::from_bits(0x40e3b00000000000),
    f64::from_bits(0x4116260000000000),
    f64::from_bits(0x414baf8000000000),
    f64::from_bits(0x418308a800000000),
    f64::from_bits(0x41bc8cfc00000000),
    f64::from_bits(0x41f7328cc0000000),
    f64::from_bits(0x42344c3b28000000),
    f64::from_bits(0x4273077775800000),
    f64::from_bits(0x42b3077775800000),
    f64::from_bits(0x42f437eeecd80000),
    f64::from_bits(0x4336beecca730000),
    f64::from_bits(0x437b02b930689000),
    f64::from_bits(0x43c0e1b3be415a00),
    f64::from_bits(0x4406283be9b5c620),
    f64::from_bits(0x444e77526159f06c),
];
