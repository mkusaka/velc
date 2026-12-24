//! Test-only C exports of the binary128 arithmetic core.
#![no_std]
#![allow(improper_ctypes_definitions)]
use core::arch::aarch64::uint8x16_t as V;
#[allow(dead_code)]
#[path = "../../../crates/velc-quad/src/soft.rs"]
mod soft;
use soft::Q;

fn q(v: V) -> Q {
    unsafe { core::mem::transmute::<V, Q>(v) }
}
fn v(x: Q) -> V {
    unsafe { core::mem::transmute::<Q, V>(x) }
}
macro_rules! export {
    ($($name:ident($($a:ident: $t:ty),*) -> $r:ty = $e:expr;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name($($a: $t),*) -> $r {
            $e
        }
    )*};
}
export! {
    velc_add(x: V, y: V) -> V = v(q(x) + q(y));
    velc_sub(x: V, y: V) -> V = v(q(x) - q(y));
    velc_mul(x: V, y: V) -> V = v(q(x) * q(y));
    velc_div(x: V, y: V) -> V = v(q(x) / q(y));
    velc_sqrt(x: V) -> V = v(q(x).sqrt());
    velc_eq(x: V, y: V) -> i32 = i32::from(q(x) == q(y));
    velc_lt(x: V, y: V) -> i32 = i32::from(q(x) < q(y));
    velc_le(x: V, y: V) -> i32 = i32::from(q(x) <= q(y));
    velc_gt(x: V, y: V) -> i32 = i32::from(q(x) > q(y));
    velc_ge(x: V, y: V) -> i32 = i32::from(q(x) >= q(y));
    velc_from_i64(x: i64) -> V = v(Q::from_i64(x));
    velc_from_u64(x: u64) -> V = v(Q::from_u64(x));
    velc_from_f64(x: f64) -> V = v(Q::from_f64(x));
    velc_from_f32(x: f32) -> V = v(Q::from_f32(x));
    velc_to_f64(x: V) -> f64 = q(x).to_f64();
    velc_to_f32(x: V) -> f32 = q(x).to_f32();
    velc_to_i64(x: V) -> i64 = q(x).to_i64();
    velc_to_i32(x: V) -> i32 = q(x).to_i32();
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
