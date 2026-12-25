//! The software binary128 of `long double` on AArch64 against the IEEE 754
//! arithmetic of CBMC, rounding to nearest, for all operands if a harness says
//! nothing else. Exception flags and the payload of a NaN are not compared.
use super::soft::{self, Q};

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
