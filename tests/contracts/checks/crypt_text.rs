//! hooks: crypt crates/velc-crypt/src/common.rs
use super::*;
use crate::pbt::*;

check!(crypt_answers, 10, |d| {
    let star = d.bool();
    let p = failed(star);
    ensure!(!p.is_null() && *p == if star { b'x' } else { b'*' } && *p.add(1) == 0);
});
