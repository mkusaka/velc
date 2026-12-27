//! hooks: strftime crates/velc-strftime/src/wide.rs
use super::*;
use crate::pbt::*;

check!(wide_width, 20000, |d| {
    let n = d.size(0, 12);
    let p = d.place(0, 4 * n + 4, 4).cast::<i32>();
    for i in 0..n {
        p.add(i).write(match d.raw() % 8 { 6 => d.pick(&[b' ', b'+', b'-']) as i32, 7 => d.number() as i32, _ => d.size(48, 57) as i32 });
        if *p.add(i) == 0 {
            p.add(i).write(1);
        }
    }
    p.add(n).write(0);
    let (v, some, rest) = parse(Text::wide(p));
    let used = (rest.place().addr() - p.addr()) / 4;
    ensure!(rest.place().addr() % 4 == p.addr() % 4 && used <= n && some == (used > 0));
    let digits = (0..n).take_while(|i| (48..58).contains(&*p.add(*i))).count();
    if digits > 0 {
        ensure!(used == digits && v == (0..digits).fold(0, |v, i| 10 * v + *p.add(i) as usize - 48));
    }
});

check!(wide_words, 10000, |d| {
    let (p, n) = some_string(d, 0, 150);
    let to = d.place(1, 400, 4).cast::<[i32; 100]>();
    d.remember();
    let r = widen(&mut *to, &Text::bytes(p));
    ensure!(d.kept(to.cast(), 400) && (r == n.min(100) || r == usize::MAX));
    ensure!(r == usize::MAX || (0..r).all(|i| (*p.add(i) < 128) == ((*to)[i] == *p.add(i) as i32)));
});
