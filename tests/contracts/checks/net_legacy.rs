//! hooks: net crates/velc-net_unit/src/legacy.rs
use super::*;
use crate::pbt::*;

check!(net_unsigned, 20000, |d| {
    let base = d.pick(&[0, 10, 16]);
    let (p, n) = some_string(d, 0, 30);
    for i in 0..n {
        // Digits, letters, signs and spaces, and now and then any other byte.
        let b = p.add(i).read() as usize;
        p.add(i).write(if b < 200 { b"0123456789abcfxX+- "[b % 19] } else { b as u8 });
    }
    let (v, end) = unsigned(&Text::bytes(p), base);
    ensure!((p.addr()..=p.addr() + n).contains(&end));
    let digits = (0..n).take_while(|i| (*p.add(*i)).is_ascii_digit()).count();
    if base == 10 && digits > 0 && digits < 19 {
        let wanted = (0..digits).fold(0, |v, i| 10 * v + (*p.add(i) - b'0') as u64);
        ensure!(end == p.addr() + digits && v == wanted);
    }
});
