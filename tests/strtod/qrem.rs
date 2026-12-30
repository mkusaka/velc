#![no_std]
#![allow(dead_code)]
#[path = "../../crates/velc-quad/src/soft.rs"]
mod soft;
use soft::Q;
const MANT_DIG: i32 = 113;
fn power_remainder(x: Q, power: i32) -> Q {
    let drop = Q::pow2(power).exp() - x.exp() + MANT_DIG - 1;
    if drop >= MANT_DIG {
        return x;
    }
    // Clearing only fraction bits keeps the exponent, so subtraction is exact.
    let whole = Q(x.0 & (u128::MAX << drop.max(0)));
    (x - whole).copysign(x)
}
#[unsafe(no_mangle)]
pub extern "C" fn check_remainders(mode: u32) -> i32 {
    if soft::rounding() != mode { return -1; }
    let mut count = 0;
    let mut seed = 777u128;
    for n in 0..=MANT_DIG {
        for k in -3..=115 {
            let exp = Q::pow2(n+k).exp();
            for e in [exp,0,1,32766] {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                for frac in [0,1,(1u128<<112)-1,1u128<<111,seed & ((1u128<<112)-1)] {
                    for sign in [0,1u128<<127] {
                        let x = Q(sign | ((e as u128)<<112) | frac);
                        soft::clear_except(31);
                        let result = power_remainder(x,n);
                        let flags = soft::test_except(31);
                        soft::clear_except(31);
                        let reference = x.fmod(Q::pow2(n));
                        if flags != 0 || soft::test_except(31) != 0 || result.0 != reference.0 { return -2; }
                        count += 1;
                    }
                }
            }
        }
    }
    count
}
