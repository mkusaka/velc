//! hooks: velc-alloc crates/velc-alloc/src/pool.rs
use super::*;
use crate::pbt::*;

pub fn nothing() -> State {
    State::empty(ghost(), tracked())
}

static ONE: Class = Class::new(64, SMALL_SLAB);
static TWO: Class = Class::new(4096, SMALL_SLAB);

check!(class_address, 100, |d| {
    let class = d.pick(&[&ONE, &TWO]);
    ensure!(ptr::from_ref(class) == address(class).0);
});

check!(berths, 1000, |d| {
    let tier = Tier::new(ghost());
    for lane in 0..4 {
        let hint = &tier.hot[lane];
        let tagged = tier.hot[0].load(Ordering::Relaxed);
        ensure!(read_hint(hint, lane, tagged) == lane);
        let bank = d.size(0, BANKS - 1);
        save_hint(hint, lane, tagged, bank);
        ensure!(read_hint(hint, lane, tier.hot[0].load(Ordering::Relaxed)) == bank);
    }
    ensure!(tier.extra.iter().all(|b| b.look().is_none()));
    let i = d.size(0, tier.extra.len() - 1);
    static PEER: Class = Class::new(64, SMALL_SLAB);
    let large = Tier::new(ghost());
    for (tier, classes) in [(&tier, [&ONE, &ONE, &PEER, &ONE]), (&large, [&TWO; 4])] {
        for class in classes {
            tier.extra[i].fill(class);
            ensure!(tier.extra[i].look().is_some_and(|c| ptr::eq(c, class)));
        }
        ensure!((0..tier.extra.len()).all(|k| k == i || tier.extra[k].look().is_none()));
    }
});

check!(kernel_task, 100, |d| {
    const GETTID: i64 = if cfg!(target_arch = "aarch64") { 178 } else { 186 };
    ensure!(task() as i64 == c::syscall(GETTID));
});
