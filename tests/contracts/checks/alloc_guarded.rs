//! hooks: velc-alloc crates/velc-alloc/src/guarded.rs
use super::*;
use crate::pbt::*;
use core::ptr;

check!(guarded_state, 2000, |d| {
    let g = Guarded::new(crate::pool::alloc_pool::nothing(), ghost());
    for _ in 0..d.size(1, 3) {
        let Some(key) = g.locked.try_acquire() else { return Outcome::Bad(line!()) };
        ensure!(g.locked.try_acquire().is_none());
        let raw = d.bool();
        let hold = if raw { g.check_out(key, tracked()) } else { g.open(key) };
        ensure!(ptr::from_ref(&*hold.state) == g.state.0.get().cast_const());
        if raw {
            let (key, _) = g.join(hold);
            g.locked.release(key);
        } else {
            g.leave(hold);
        }
        ensure!(!g.locked.held());
    }
});
