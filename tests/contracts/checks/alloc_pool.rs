//! hooks: velc-alloc crates/velc-alloc/src/pool.rs
use super::*;
use crate::pbt::*;

pub fn nothing() -> State {
    State::empty(ghost(), tracked())
}

static ONE: Class = Class::new(64, 4096);
static TWO: Class = Class::new(4096, 65536);

check!(class_address, 100, |d| {
    let class = d.pick(&[&ONE, &TWO]);
    ensure!(ptr::from_ref(class) == address(class).0);
});

check!(berths, 1000, |d| {
    let tier = Tier::new(ghost());
    ensure!((0..4).all(|i| tier.hot[i].load(Ordering::Relaxed) == i));
    ensure!(tier.extra.iter().all(|b| b.look().is_none()));
    let i = d.size(0, tier.extra.len() - 1);
    for _ in 0..d.size(1, 3) {
        let class = d.pick(&[&ONE, &TWO]);
        tier.extra[i].fill(class);
        ensure!(tier.extra[i].look().is_some_and(|c| ptr::eq(c, class)));
    }
    ensure!((0..tier.extra.len()).all(|k| k == i || tier.extra[k].look().is_none()));
});

check!(kernel_task, 100, |d| {
    const GETTID: i64 = if cfg!(target_arch = "aarch64") { 178 } else { 186 };
    ensure!(task() as i64 == c::syscall(GETTID));
});
