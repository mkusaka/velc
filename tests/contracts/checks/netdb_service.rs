//! hooks: netdb crates/velc-netdb/src/service.rs
use super::*;
use crate::pbt::*;

check!(service_numbers, 20000, |d| {
    let (p, n) = some_string(d, 0, 25);
    for i in 0..n {
        let b = p.add(i).read() as usize;
        p.add(i).write(if b < 200 { b"0123456789/+- a"[b % 15] } else { b as u8 });
    }
    let (v, end) = unsigned(&Text::bytes(p));
    ensure!((p.addr()..=p.addr() + n).contains(&end));
    let digits = (0..n).take_while(|i| (*p.add(*i)).is_ascii_digit()).count();
    let s = signed(&Room::new(p, n + 1), ghost());
    if digits > 0 && digits < 19 {
        let wanted = (0..digits).fold(0, |v, i| 10 * v + (*p.add(i) - b'0') as u64);
        ensure!(end == p.addr() + digits && v == wanted && s == wanted as i64);
    }
});
