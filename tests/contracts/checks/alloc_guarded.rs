//! hooks: allocator crates/velc-alloc/src/guarded.rs
use super::*;
use crate::pbt::*;

check!(guarded_state, 2000, |d| {
    let g = Guarded::new(State::empty(ghost(), tracked()), ghost());
    for _ in 0..d.size(1, 3) {
        let Some(key) = g.locked.try_acquire() else { return Outcome::Bad(line!()) };
        ensure!(g.locked.try_acquire().is_none());
        let hold = g.open(key);
        ensure!(ptr::from_ref(&*hold.state) == g.state.0.get().cast_const());
        g.leave(hold);
    }
});
