//! C boundary. AAPCS64 passes and returns `long double` in a full SIMD
//! register, exactly like the 16-byte vector type used here, and a pair of
//! them like `long double _Complex`.
use super::{basic, complex, exponential, inverse, soft::Q, trig};
use core::arch::aarch64::uint8x16_t;
use core::ffi::{c_char, c_int, c_long, c_longlong};

pub type V = uint8x16_t;
/// Homogeneous aggregate of two vectors: `long double _Complex`.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Pair(V, V);

const _: () = assert!(size_of::<V>() == 16 && align_of::<V>() == 16 && size_of::<Pair>() == 32);

#[inline(always)]
fn q(v: V) -> Q {
    // SAFETY: plain 16-byte data in little-endian order.
    unsafe { core::mem::transmute::<V, Q>(v) }
}
#[inline(always)]
fn v(x: Q) -> V {
    // SAFETY: as in q.
    unsafe { core::mem::transmute::<Q, V>(x) }
}
#[inline(always)]
fn z(p: Pair) -> complex::C {
    complex::C(q(p.0), q(p.1))
}
#[inline(always)]
fn pair(c: complex::C) -> Pair {
    Pair(v(c.0), v(c.1))
}

macro_rules! unary {
    ($($name:ident = $f:expr;)*) => {$(
        #[unsafe(no_mangle)]
        #[allow(improper_ctypes_definitions)]
        pub extern "C" fn $name(x: V) -> V {
            v($f(q(x)))
        }
    )*};
}
macro_rules! binary {
    ($($name:ident = $f:expr;)*) => {$(
        #[unsafe(no_mangle)]
        #[allow(improper_ctypes_definitions)]
        pub extern "C" fn $name(x: V, y: V) -> V {
            v($f(q(x), q(y)))
        }
    )*};
}
macro_rules! integral {
    ($($name:ident: $t:ty = $f:expr;)*) => {$(
        #[unsafe(no_mangle)]
        #[allow(improper_ctypes_definitions)]
        pub extern "C" fn $name(x: V) -> $t {
            $f(q(x))
        }
    )*};
}
macro_rules! complex_unary {
    ($($name:ident = $f:expr;)*) => {$(
        #[unsafe(no_mangle)]
        #[allow(improper_ctypes_definitions)]
        pub extern "C" fn $name(x: Pair) -> Pair {
            pair($f(z(x)))
        }
    )*};
}
macro_rules! complex_real {
    ($($name:ident = $f:expr;)*) => {$(
        #[unsafe(no_mangle)]
        #[allow(improper_ctypes_definitions)]
        pub extern "C" fn $name(x: Pair) -> V {
            v($f(z(x)))
        }
    )*};
}

unary! {
    sqrtl = Q::sqrt;
    fabsl = Q::abs;
    ceill = basic::ceil;
    floorl = basic::floor;
    truncl = basic::trunc;
    rintl = basic::rint;
    nearbyintl = basic::nearbyint;
    roundl = basic::round;
    logbl = basic::logb;
    cbrtl = basic::cbrt;
    expl = exponential::exp;
    exp2l = exponential::exp2;
    exp10l = exponential::exp10;
    expm1l = exponential::expm1;
    logl = exponential::log;
    log2l = exponential::log2;
    log10l = exponential::log10;
    log1pl = exponential::log1p;
    sinl = trig::sin;
    cosl = trig::cos;
    tanl = trig::tan;
    asinl = inverse::asin;
    acosl = inverse::acos;
    atanl = inverse::atan;
    sinhl = exponential::sinh;
    coshl = exponential::cosh;
    tanhl = exponential::tanh;
    asinhl = exponential::asinh;
    acoshl = exponential::acosh;
    atanhl = exponential::atanh;
    erfl = exponential::erf;
    erfcl = exponential::erfc;
    tgammal = exponential::tgamma;
    lgammal = exponential::lgamma;
}
binary! {
    copysignl = Q::copysign;
    fmodl = Q::fmod;
    remainderl = |x, y| basic::remquo(x, y).0;
    fmaxl = basic::fmax;
    fminl = basic::fmin;
    fdiml = basic::fdim;
    nextafterl = basic::nextafter;
    hypotl = basic::hypot;
    powl = exponential::pow;
    atan2l = inverse::atan2;
}
integral! {
    lrintl: c_long = basic::lrint;
    lroundl: c_long = |x| basic::round(x).to_i64();
    ilogbl: c_int = basic::ilogb;
    __fpclassifyl: c_int = basic::classify;
    __signbitl: c_int = |x: Q| c_int::from(x.sign());
}
complex_unary! {
    cacosl = complex::acos;
    cacoshl = complex::acosh;
    casinl = complex::asin;
    casinhl = complex::asinh;
    catanl = complex::atan;
    catanhl = complex::atanh;
    ccosl = complex::cos;
    ccoshl = complex::cosh;
    cexpl = complex::exp;
    clogl = complex::log;
    conjl = |x: complex::C| complex::C(x.0, -x.1);
    cprojl = complex::proj;
    csinl = complex::sin;
    csinhl = complex::sinh;
    csqrtl = complex::sqrt;
    ctanl = complex::tan;
    ctanhl = complex::tanh;
}
complex_real! {
    cabsl = complex::abs;
    cargl = complex::arg;
    creall = |x: complex::C| x.0;
    cimagl = |x: complex::C| x.1;
}

#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub extern "C" fn cpowl(x: Pair, y: Pair) -> Pair {
    pair(complex::pow(z(x), z(y)))
}
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub extern "C" fn fmal(x: V, y: V, a: V) -> V {
    v(basic::fma(q(x), q(y), q(a)))
}
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub extern "C" fn scalbnl(x: V, n: c_int) -> V {
    v(q(x).scalbn(n))
}
/// The same function under a second name. Two copies would get one address, but
/// C requires the addresses of different functions to differ.
macro_rules! forward {
    ($($name:ident($($arg:ty),*) -> $r:ty = $target:ident;)*) => {$(
        #[unsafe(no_mangle)]
        #[unsafe(naked)]
        #[allow(improper_ctypes_definitions)]
        pub extern "C" fn $name($(_: $arg),*) -> $r {
            core::arch::naked_asm!("b {target}", target = sym $target)
        }
    )*};
}
forward! {
    ldexpl(V, c_int) -> V = scalbnl;
    nexttowardl(V, V) -> V = nextafterl;
    llrintl(V) -> c_longlong = lrintl;
    llroundl(V) -> c_longlong = lroundl;
}
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub extern "C" fn scalblnl(x: V, n: c_long) -> V {
    let n = n.clamp(c_long::from(c_int::MIN), c_long::from(c_int::MAX));
    v(q(x).scalbn(n as c_int))
}
/// # Safety
/// `e` is writable.
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn frexpl(x: V, e: *mut c_int) -> V {
    let (r, n) = basic::frexp(q(x));
    if let Some(n) = n {
        // SAFETY: caller contract.
        unsafe { e.write(n) };
    }
    v(r)
}
/// # Safety
/// `whole` is writable.
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn modfl(x: V, whole: *mut V) -> V {
    let (r, n) = basic::modf(q(x));
    // SAFETY: caller contract.
    unsafe { whole.write(v(n)) };
    v(r)
}
/// # Safety
/// `quotient` is writable.
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn remquol(x: V, y: V, quotient: *mut c_int) -> V {
    let (r, n) = basic::remquo(q(x), q(y));
    // SAFETY: caller contract.
    unsafe { quotient.write(n) };
    v(r)
}
/// # Safety
/// `s` and `c` are writable.
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn sincosl(x: V, s: *mut V, c: *mut V) {
    let (sin, cos) = trig::sincos(q(x));
    // SAFETY: caller contract.
    unsafe {
        s.write(v(sin));
        c.write(v(cos));
    }
}
/// # Safety
/// `sign` is writable.
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn __velc_lgammal_r(x: V, sign: *mut c_int) -> V {
    v(unsafe { exponential::lgamma_sign(q(x), sign) })
}
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub extern "C" fn nexttoward(x: f64, y: V) -> f64 {
    basic::nexttoward(x, q(y))
}
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub extern "C" fn nexttowardf(x: f32, y: V) -> f32 {
    basic::nexttowardf(x, q(y))
}
#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub extern "C" fn nanl(_tag: *const c_char) -> V {
    v(Q::NAN)
}
core::arch::global_asm!(
    ".hidden __velc_lgammal_r",
    ".weak pow10l",
    ".set pow10l, exp10l",
    ".globl __lgammal_r",
    ".set __lgammal_r, __velc_lgammal_r",
    ".weak lgammal_r",
    ".set lgammal_r, __velc_lgammal_r",
);
