//! hooks: stdio crates/velc-stdio/src/wide_positional.rs
use super::*;
use crate::pbt::*;

check!(wide_dollar, 20000, |d| {
    let n = d.size(0, 60);
    let p = d.place(0, 4 * n + 4, 4).cast::<i32>();
    for i in 0..n {
        // Among them numbers that have the byte of the sign.
        p.add(i).write(d.pick(&[1, 0x23, 0x25, 0x124, 0x2400, 0x2400_0000, 0x24 - 0x100, if i % 7 == 0 { 0x24 } else { 0x26 }]));
    }
    p.add(n).write(0);
    ensure!(has_dollar(&Text::wide(p)) == (0..n).any(|i| *p.add(i) == 0x24));
});
