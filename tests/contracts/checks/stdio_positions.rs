//! hooks: stdio crates/velc-stdio/src/pos_printf.rs
use super::*;
use crate::pbt::*;

check!(narrow_dollar, 20000, |d| {
    let (p, n) = some_string(d, 0, 100);
    if n > 0 && d.bool() {
        p.add(d.size(0, n - 1)).write(b'$');
    }
    let mut format = Input::new(p);
    let from = d.size(0, n);
    for _ in 0..from {
        format.pop();
    }
    ensure!(has_dollar(&format) == (from..n).any(|i| *p.add(i) == b'$'));
});
