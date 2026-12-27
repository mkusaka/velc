//! hooks: crypt crates/velc-crypt/src/des.rs
use super::*;
use crate::pbt::*;

check!(crypt_block_key, 5000, |d| {
    let mut key = Schedule { l: [0; 16], r: [0; 16] };
    for i in 0..16 {
        key.l[i] = d.number() as u32;
        key.r[i] = d.number() as u32;
    }
    store(key);
    let now = stored();
    ensure!(now.l == key.l && now.r == key.r);
});
