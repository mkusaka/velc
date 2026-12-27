//! hooks: intparse crates/velc-intparse/src/scanner.rs
use super::*;
use crate::pbt::*;

check!(observed_byte, 10000, |d| {
    let (s, n) = string(d, 0, 50);
    let i = d.size(0, n);
    ensure!(observe(s.cast(), i, ghost()) == *s.add(i));
});
