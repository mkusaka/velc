//! The parts, the conjugate and the projection of a complex number, for all
//! encodings. A projection of an infinity is +infinity with a signed zero.
use super::*;

macro_rules! parts {
    ($name:ident, $c:ident, $f:ty, $real:ident, $imag:ident, $conj:ident, $proj:ident) => {
        #[kani::proof]
        fn $name() {
            let (x, y): ($f, $f) = (kani::any(), kani::any());
            let z = $c { re: x, im: y };
            let bits = |z: $c| (z.re.to_bits(), z.im.to_bits());
            assert!($real(z).to_bits() == x.to_bits() && $imag(z).to_bits() == y.to_bits());
            assert!(bits($conj(z)) == (x.to_bits(), (-y).to_bits()));
            let zero: $f = 0.0;
            let want = if x.is_infinite() || y.is_infinite() {
                (<$f>::INFINITY, zero.copysign(y))
            } else {
                (x, y)
            };
            assert!(bits($proj(z)) == (want.0.to_bits(), want.1.to_bits()));
        }
    };
}
parts!(float_parts, C32, f32, crealf, cimagf, conjf, cprojf);
parts!(double_parts, C64, f64, creal, cimag, conj, cproj);
