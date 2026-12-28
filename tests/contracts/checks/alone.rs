//! hooks: velc-base crates/velc-base/src/alone.rs
use super::*;
use crate::pbt::*;

check!(settled_value, 5000, |d| {
    let (a, b) = ((d.number(), d.byte()), (d.number(), d.byte()));
    let kept = [Settled::new(a), Settled::new(a)];
    ensure!(kept[0].get() == a && kept[1].get() == a && size_of::<Alone>() == 0);
    let mut alone = Alone::claim();
    kept[0].set(&mut alone, b);
    ensure!(kept[0].get() == b && kept[1].get() == a);
    kept[0].set(&mut alone, a);
    ensure!(kept[0].get() == a);
});
