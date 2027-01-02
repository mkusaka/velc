//! hooks: civil crates/velc-civil/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(utc_name, 1, |_d| {
    let p = utc_name().cast::<u8>();
    ensure!(!p.is_null() && core::slice::from_raw_parts(p, 4) == b"UTC\0");
});
