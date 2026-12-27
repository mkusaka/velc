//! The software binary128 of `long double` on AArch64 against the IEEE 754
//! arithmetic of CBMC, rounding to nearest, for all operands if a harness says
//! nothing else. Exception flags and the payload of a NaN are not compared.
use super::soft::{self, Q};
use super::{abi, basic};

#[allow(dead_code)]
#[path = "../../crates/velc-quad/src/exact.rs"]
mod exact;

/// These read and write system registers.
fn nearest() -> u32 {
    0
}
fn ignore(_: u32) {}

fn any() -> (Q, f128) {
    let bits = kani::any();
    (Q(bits), f128::from_bits(bits))
}
fn same(a: Q, b: f128) -> bool {
    if b.is_nan() {
        a.is_nan()
    } else {
        a.0 == b.to_bits()
    }
}

fn vector(x: Q) -> abi::V {
    unsafe { core::mem::transmute(x) }
}
fn finite(a: Q, b: Q) -> bool {
    a.is_finite() && b.is_finite()
}
fn sum(case: fn(Q, Q) -> bool) {
    let ((a, x), (b, y)) = (any(), any());
    kani::assume(case(a, b));
    if a.is_nan() || b.is_nan() || a.is_infinite() && b.is_infinite() && a.sign() != b.sign() {
        assert!((a + b).is_nan() && (a - -b).is_nan());
    } else {
        assert!(same(a + b, x + y));
        // The other order, and the difference.
        assert!(same(b + a, x + y));
        assert!(same(a - -b, x + y));
    }
}

macro_rules! check {
    ($($name:ident $body:block)*) => {$(
        #[kani::proof]
        #[kani::stub(crate::soft::rounding, nearest)]
        #[kani::stub(crate::soft::raise, ignore)]
        #[kani::solver(kissat)]
        fn $name() $body
    )*};
}
check! {
    // These are all operands.
    add_special { sum(|a, b| !finite(a, b)); }
    add_far { sum(|a, b| finite(a, b) && a.exp() - b.exp() > 115); }
    add_apart { sum(|a, b| finite(a, b) && (2..=115).contains(&(a.exp() - b.exp()))); }
    add_near { sum(|a, b| finite(a, b) && (0..2).contains(&(a.exp() - b.exp()))); }
    multiply { let ((a, x), (b, y)) = (any(), any()); assert!(same(a * b, x * y)); }
    divide { let ((a, x), (b, y)) = (any(), any()); assert!(same(a / b, x / y)); }
    compare {
        let ((a, x), (b, y)) = (any(), any());
        assert!(a.partial_cmp(&b) == x.partial_cmp(&y));
        assert!((a == b) == (x == y));
    }
    negate { let (a, x) = any(); assert!(same(-a, -x)); }
    from_double { let x: f64 = kani::any(); assert!(same(Q::from_f64(x), f128::from(x))); }
    from_float { let x: f32 = kani::any(); assert!(same(Q::from_f32(x), f128::from(x))); }
    to_double {
        let (a, x) = any();
        let (r, s) = (a.to_f64(), x as f64);
        assert!(r.to_bits() == s.to_bits() || r.is_nan() && s.is_nan());
    }
    to_float {
        let (a, x) = any();
        let (r, s) = (a.to_f32(), x as f32);
        assert!(r.to_bits() == s.to_bits() || r.is_nan() && s.is_nan());
    }
    from_integer {
        let n: u64 = kani::any();
        assert!(same(Q::from_u64(n), n as f128));
        assert!(same(Q::from_i64(n as i64), n as i64 as f128));
    }
    to_integer {
        // C leaves a NaN and a value out of range open.
        let (a, x) = any();
        if !x.is_nan() {
            assert!(a.to_i64() == x as i64);
            assert!(a.to_i32() == x as i32);
        }
    }
}

/// The rounding mode and the exceptions of a call, in place of FPCR and FPSR.
static mut MODE: u32 = 0;
static mut FLAGS: u32 = 0;
fn mode() -> u32 {
    unsafe { MODE }
}
fn accumulate(flags: u32) {
    unsafe { FLAGS |= flags };
}
fn test(mask: u32) -> u32 {
    unsafe { FLAGS & mask }
}
fn clear(flags: u32) {
    unsafe { FLAGS &= !flags };
}
fn any_mode() -> u32 {
    let mode = kani::any();
    kani::assume(mode < 4);
    unsafe { MODE = mode };
    mode
}

const ONE: u128 = 0x3fff << 112;
const SIGN: u128 = 1 << 127;
const INFINITY: u128 = 0x7fff << 112;
fn any_number() -> Q {
    let x = Q(kani::any());
    kani::assume(!x.is_nan());
    x
}
/// How far an integral part goes from zero: not at all, always for a fraction,
/// or from one half on, where a half itself goes to an even result or not.
#[derive(Clone, Copy)]
enum To {
    Zero,
    Away,
    Even,
    Half,
}
/// The integer that x rounds to, from its encoding, and whether it is not x.
fn integer(x: Q, to: To) -> (u128, bool) {
    let (sign, a) = (x.0 & SIGN, x.0 & !SIGN);
    if a >= (0x3fff + 112) << 112 || a == 0 {
        return (x.0, false);
    }
    // Encodings are ordered as magnitudes, and a carry goes to the exponent.
    let (whole, rest, half, odd, next) = if a < ONE {
        let half = 0x3ffe << 112;
        (0, a, half, false, ONE)
    } else {
        let ulp = 1u128 << (0x3fff + 112 - (a >> 112));
        // The unit bit of 1.f is the implicit one.
        let odd = a >> 112 == 0x3fff || a & ulp != 0;
        (
            a & !(ulp - 1),
            a & (ulp - 1),
            ulp >> 1,
            odd,
            (a & !(ulp - 1)) + ulp,
        )
    };
    let up = rest != 0
        && match to {
            To::Zero => false,
            To::Away => true,
            To::Half => rest >= half,
            To::Even => rest > half || rest == half && odd,
        };
    (sign | if up { next } else { whole }, rest != 0)
}
fn directed(mode: u32, x: Q) -> To {
    match mode {
        soft::NEAREST => To::Even,
        soft::UP if !x.sign() => To::Away,
        soft::DOWN if x.sign() => To::Away,
        _ => To::Zero,
    }
}
fn integral(f: fn(Q) -> Q, to: fn(u32, Q) -> To, signals: bool) {
    integral_or(f, to, signals, 0);
}
/// `nan` is raised for a signaling NaN.
fn integral_or(f: fn(Q) -> Q, to: fn(u32, Q) -> To, signals: bool, nan: u32) {
    // A NaN comes back as it is.
    let (mode, x) = (any_mode(), Q(kani::any()));
    let (r, (want, inexact)) = (f(x), integer(x, to(mode, x)));
    assert!(r.0 == want);
    let flags = if inexact && signals {
        soft::INEXACT
    } else if x.is_nan() && x.0 & 1 << 111 == 0 {
        nan
    } else {
        0
    };
    assert!(unsafe { FLAGS } == flags);
}
macro_rules! exact {
    ($($name:ident $body:block)*) => {$(
        #[kani::proof]
        #[kani::stub(crate::soft::rounding, mode)]
        #[kani::stub(crate::soft::raise, accumulate)]
        #[kani::stub(crate::soft::test_except, test)]
        #[kani::stub(crate::soft::clear_except, clear)]
        #[kani::solver(kissat)]
        fn $name() $body
    )*};
}
// Every value in every rounding mode, with the exceptions of numbers.
exact! {
    floor { integral_or(basic::floor, |_, x| if x.sign() { To::Away } else { To::Zero }, true, soft::INVALID); }
    ceil { integral_or(basic::ceil, |_, x| if x.sign() { To::Zero } else { To::Away }, true, soft::INVALID); }
    trunc { integral(basic::trunc, |_, _| To::Zero, true); }
    round { integral(basic::round, |_, _| To::Half, true); }
    rint { integral(basic::rint, directed, true); }
    nearbyint { integral(basic::nearbyint, directed, false); }
    modf {
        let (_, x) = (any_mode(), Q(kani::any()));
        let (part, whole) = basic::modf(x);
        if x.is_nan() {
            assert!(part.0 == x.0 && whole.0 == x.0);
            return;
        }
        let (want, inexact) = integer(x, To::Zero);
        assert!(whole.0 == want && part.sign() == x.sign());
        // musl returns early for a magnitude below one.
        let small = x.exp() < 0x3fff;
        assert!(unsafe { FLAGS } == if inexact && !small { soft::INEXACT } else { 0 });
        if small {
            assert!(part.0 == x.0);
        } else if !inexact {
            assert!(part.is_zero());
        } else {
            // What the whole part leaves of the significand, normalized.
            let (rest, shift) = (x.frac() - whole.frac(), x.exp() - part.exp());
            assert!((1..=112).contains(&shift));
            assert!(part.frac() | 1 << 112 == rest << shift && rest << shift >> shift == rest);
        }
    }
    frexp {
        let x = Q(kani::any());
        let (part, e) = basic::frexp(x);
        if x.is_finite() && !x.is_zero() {
            let e = e.unwrap();
            assert!(part.sign() == x.sign() && part.exp() == 0x3ffe);
            if x.exp() > 0 {
                assert!(e == x.exp() - 0x3ffe && part.frac() == x.frac());
            } else {
                // Both in units of the smallest number.
                assert!(x.frac() << (-16381 - e) == part.frac() | 1 << 112);
            }
        } else {
            assert!(part.0 == x.0 && e == if x.is_zero() { Some(0) } else { None });
        }
        assert!(unsafe { FLAGS } == 0);
    }
    to_long {
        let (mode, x) = (any_mode(), any_number());
        let (want, inexact) = integer(x, directed(mode, x));
        let (r, whole) = (basic::lrint(x), f128::from_bits(want));
        assert!(r == whole as i64);
        let fits = whole >= i64::MIN as f128 && whole <= i64::MAX as f128;
        assert!(unsafe { FLAGS } == if !fits { soft::INVALID } else if inexact { soft::INEXACT } else { 0 });
    }
    round_to_long {
        any_mode();
        let x = any_number();
        let (want, inexact) = integer(x, To::Half);
        let (r, whole) = (abi::lroundl(vector(x)), f128::from_bits(want));
        assert!(r == whole as i64);
        let fits = whole >= i64::MIN as f128 && whole <= i64::MAX as f128;
        assert!(unsafe { FLAGS }
            == if inexact { soft::INEXACT } else { 0 } | if fits { 0 } else { soft::INVALID });
    }
    exponent_as_number {
        any_mode();
        let x = Q(kani::any());
        let r = basic::logb(x);
        if x.is_nan() {
            assert!(r.is_nan());
        } else if x.is_infinite() {
            assert!(r.0 == INFINITY && unsafe { FLAGS } == 0);
        } else if x.is_zero() {
            assert!(r.0 == INFINITY | SIGN && unsafe { FLAGS } == soft::DIVBYZERO);
        } else {
            let top = 127 - x.frac().leading_zeros() as i32;
            let e = if x.exp() > 0 { x.exp() - 0x3fff } else { top - 112 - 16382 };
            assert!(r.0 == (e as f128).to_bits() && unsafe { FLAGS } == 0);
        }
    }
    parts {
        let (x, y) = (Q(kani::any()), Q(kani::any()));
        let z: abi::Pair = unsafe { core::mem::transmute((x.0, y.0)) };
        let words = |z: abi::Pair| -> (u128, u128) { unsafe { core::mem::transmute(z) } };
        let word = |v: abi::V| -> u128 { unsafe { core::mem::transmute(v) } };
        assert!(word(abi::creall(z)) == x.0 && word(abi::cimagl(z)) == y.0);
        assert!(words(abi::conjl(z)) == (x.0, y.0 ^ SIGN));
        let infinite = x.is_infinite() || y.is_infinite();
        assert!(words(abi::cprojl(z)) == if infinite { (INFINITY, y.0 & SIGN) } else { (x.0, y.0) });
        assert!(word(abi::nanl(core::ptr::null())) == 0x7fff8 << 108 && unsafe { FLAGS } == 0);
    }
    largest_and_smallest {
        let (x, y) = (Q(kani::any()), Q(kani::any()));
        let (high, low) = (basic::fmax(x, y), basic::fmin(x, y));
        if x.is_nan() || y.is_nan() {
            let other = if x.is_nan() { y } else { x };
            assert!(high.0 == other.0 && low.0 == other.0);
        } else {
            // As numbers, with -0 below +0.
            let key = |q: Q| if q.sign() { !q.0 } else { q.0 | SIGN };
            assert!(key(high) == key(x).max(key(y)) && key(low) == key(x).min(key(y)));
        }
    }
    next {
        let (mode, x, y) = (any_mode(), Q(kani::any()), Q(kani::any()));
        let r = basic::nextafter(x, y);
        if x.is_nan() || y.is_nan() {
            assert!(r.is_nan());
            return;
        }
        let place = |q: Q| if q.sign() { -(q.abs().0 as i128) } else { q.0 as i128 };
        if place(x) == place(y) {
            assert!(r.0 == y.0 && unsafe { FLAGS } == 0);
        } else {
            let want = if place(x) < place(y) { place(x) + 1 } else { place(x) - 1 };
            if want.unsigned_abs() == INFINITY {
                // The overflow of x + x.
                let stays = matches!(directed(mode, x), To::Zero);
                assert!(r.0 == if stays { x.0 } else { INFINITY | x.0 & SIGN });
                assert!(unsafe { FLAGS } == soft::OVERFLOW | soft::INEXACT);
            } else {
                assert!(place(r) == want && (want != 0 || r.sign() == x.sign()));
                let small = r.exp() == 0;
                assert!(unsafe { FLAGS } == if small { soft::UNDERFLOW | soft::INEXACT } else { 0 });
            }
        }
    }
    next_double {
        let (x, y): (f64, Q) = (kani::any(), Q(kani::any()));
        let (r, to) = (basic::nexttoward(x, y), f128::from_bits(y.0));
        if x.is_nan() || y.is_nan() {
            assert!(r.is_nan());
            return;
        }
        let wide = f128::from(x);
        if wide == to {
            assert!(r.to_bits() == (to as f64).to_bits() && unsafe { FLAGS } == 0);
        } else {
            let want = if wide < to { x.next_up() } else { x.next_down() };
            assert!(r.to_bits() == want.to_bits());
            assert!(unsafe { FLAGS } == if want.is_infinite() { soft::OVERFLOW | soft::INEXACT }
                else if want.abs() < f64::MIN_POSITIVE { soft::UNDERFLOW | soft::INEXACT } else { 0 });
        }
    }
    next_float {
        let (x, y): (f32, Q) = (kani::any(), Q(kani::any()));
        let (r, to) = (basic::nexttowardf(x, y), f128::from_bits(y.0));
        if x.is_nan() || y.is_nan() {
            assert!(r.is_nan());
            return;
        }
        let wide = f128::from(x);
        if wide == to {
            assert!(r.to_bits() == (to as f32).to_bits() && unsafe { FLAGS } == 0);
        } else {
            let want = if wide < to { x.next_up() } else { x.next_down() };
            assert!(r.to_bits() == want.to_bits());
            assert!(unsafe { FLAGS } == if want.is_infinite() { soft::OVERFLOW | soft::INEXACT }
                else if want.abs() < f32::MIN_POSITIVE { soft::UNDERFLOW | soft::INEXACT } else { 0 });
        }
    }
    exponent {
        any_mode();
        let x = Q(kani::any());
        let e = basic::ilogb(x);
        let flags = unsafe { FLAGS };
        if x.is_finite() && !x.is_zero() {
            let top = 127 - x.frac().leading_zeros() as i32;
            assert!(e == if x.exp() > 0 { x.exp() - 0x3fff } else { top - 112 - 16382 } && flags == 0);
        } else {
            assert!(e == if x.is_infinite() { i32::MAX } else { i32::MIN } && flags == soft::INVALID);
        }
    }
    kind_and_sign {
        use core::num::FpCategory::*;
        let ((a, x), (b, y)) = (any(), any());
        let kind = match x.classify() { Nan => 0, Infinite => 1, Zero => 2, Subnormal => 3, Normal => 4 };
        assert!(basic::classify(a) == kind);
        assert!(a.copysign(b).0 == x.copysign(y).to_bits() && a.abs().0 == x.abs().to_bits());
        assert!(a.sign() == x.is_sign_negative());
    }
    scale {
        // Of numbers with the rounding that the Verus proof of `exact` covers.
        let (mode, x, n): (u32, Q, i32) = (any_mode(), Q(kani::any()), kani::any());
        let r = x.scalbn(n);
        if x.is_nan() {
            assert!(r.is_nan());
        } else if x.is_infinite() || x.is_zero() {
            assert!(r.0 == x.0 && unsafe { FLAGS } == 0);
        } else {
            let (e, m) = if x.exp() > 0 { (x.exp(), x.frac() | 1 << 112) } else {
                let shift = x.frac().leading_zeros() - 15;
                (1 - shift as i32, x.frac() << shift)
            };
            let (want, flags) = exact::round(mode, x.sign(), e + n.clamp(-40000, 40000), m << 15, 112, 0x7fff);
            assert!(r.0 == want | x.0 & SIGN && unsafe { FLAGS } == flags);
        }
    }
}
