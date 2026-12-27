//! hooks: random crates/velc-lock/src/locked.rs
use super::*;
use crate::pbt::*;

struct Pair(u64, u64);
impl Rule for Pair {}

check!(locked_state, 5000, |d| {
    let (a, b) = (d.number(), d.number());
    let one = Locked::new(Pair(a, !a));
    ensure!(!one.taken());
    for k in 0..d.size(1, 3) as u64 {
        let Some(key) = one.lock.try_acquire() else { return Outcome::Bad(line!()) };
        ensure!(one.taken() && one.lock.try_acquire().is_none());
        let mut held = one.open(key);
        let state = held.state_mut();
        ensure!(state.0 == a.wrapping_add(k) && state.1 == !a);
        state.0 = state.0.wrapping_add(1);
        held.leave();
        ensure!(!one.taken());
    }
    // As in a child whose parent had the lock in another thread.
    if d.bool() {
        core::mem::forget(one.enter());
        ensure!(one.taken());
    }
    unsafe { one.restart(&mut Alone::claim(), Pair(b, 7)) };
    ensure!(!one.taken());
    let mut held = one.enter();
    ensure!(held.state_mut().0 == b && held.state_mut().1 == 7);
    held.leave();
});
