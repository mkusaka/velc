//! hooks: net crates/velc-net_unit/src/query.rs
use super::*;
use crate::pbt::*;

check!(wall_clock, 1000, |d| {
    let mut last = 0;
    for _ in 0..2 {
        let mut t = Time { sec: -1, nsec: -1 };
        // After 2020, and no earlier than the reading before.
        ensure!(clock(&mut t) == 0 && t.sec > 1_577_836_800 && (0..1_000_000_000).contains(&t.nsec));
        let now = t.sec * 1_000_000_000 + t.nsec;
        ensure!(now + 1_000_000_000 >= last);
        last = now;
    }
});
