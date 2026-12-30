//! hooks: velc-lock crates/velc-lock/src/locked.rs
use super::*;
use crate::pbt::*;

struct Pair(u64, u64);
impl Rule for Pair {}

check!(locked_state, 5000, |d| {
    let a = d.number();
    let one = Locked::new(Pair(a, !a));
    ensure!(!one.lock.held());
    // Exercise open_alone through if_alone on a pair that nobody else can access.
    let Some(mut leaf) = (unsafe { one.if_alone() }) else { return Outcome::Bad(line!()) };
    ensure!(!one.lock.held() && leaf.seat.is_none());
    ensure!(leaf.state_mut().0 == a);
    leaf.state_mut().1 = a;
    leaf.leave();
    let mut held = one.enter();
    ensure!(held.state_mut().1 == a);
    held.state_mut().1 = !a;
    held.leave();
    for k in 0..d.size(1, 3) as u64 {
        let Some(key) = one.lock.try_acquire() else { return Outcome::Bad(line!()) };
        ensure!(one.lock.held() && one.lock.try_acquire().is_none());
        let mut held = one.open(key);
        let state = held.state_mut();
        ensure!(state.0 == a.wrapping_add(k) && state.1 == !a);
        state.0 = state.0.wrapping_add(1);
        held.leave();
        ensure!(!one.lock.held());
    }
    // As around a fork, in the parent and in the child.
    one.close();
    ensure!(one.lock.held());
    unsafe { one.reopen() };
    ensure!(!one.lock.held());
    let mut held = one.enter();
    ensure!(held.state_mut().1 == !a);
    held.leave();
});
