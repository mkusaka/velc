//! hooks: core crates/velc-path/src/lib.rs
use super::*;
use crate::pbt::*;

// `literal_address` is one address for each argument, whatever it is.
check!(literals, 100, |d| {
    let slash = d.bool();
    let p = literal(slash);
    ensure!(p == literal(slash) && *p == if slash { b'/' } else { b'.' } && *p.add(1) == 0);
});
