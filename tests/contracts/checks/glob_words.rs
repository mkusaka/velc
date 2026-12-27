//! hooks: glob crates/velc-glob/src/standalone.rs
use super::*;
use crate::pbt::*;


// The slot may be used again by the next block of its size; the others may not.
check!(word_slot, 5000, |d| {
    let n = d.size(1, 8);
    let mut words = [core::ptr::null_mut::<u8>(); 8];
    for i in 0..n {
        words[i] = c::malloc(40);
        words[i].write_bytes(i as u8 + 1, 40);
    }
    let before = words;
    let i = d.size(0, n - 1);
    wordfree_release_slot(words.as_mut_ptr(), i, 0, n);
    ensure!(words == before);
    let again = c::malloc(40);
    ensure!((0..n).all(|k| k == i || again != words[k] && (0..40).all(|b| *words[k].add(b) == k as u8 + 1)));
    c::release(again);
    for k in (0..n).filter(|k| *k != i) {
        c::release(words[k]);
    }
});
