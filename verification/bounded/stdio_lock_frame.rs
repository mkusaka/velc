//! Native lock words and admitted routes for the FILE frame harnesses.
use super::{Lock, Ordering};

pub(crate) fn seed(lock: &Lock, (owner, depth): (u32, u64)) {
    lock.owner.store(owner, Ordering::Relaxed);
    lock.depth.store(depth, Ordering::Relaxed);
}

pub(crate) fn image(Lock { owner, depth }: &Lock) -> (u32, u64) {
    (owner.load(Ordering::Relaxed), depth.load(Ordering::Relaxed))
}

mod bounded {
    use super::super::{CallSeat, Held, Lock, Marked, Share};
    use velc_lock::seen::Hand;
    use vstd::prelude::Tracked;

    const STATUS_TID: u32 = 17;
    static mut TID_LOOKUPS: usize = 0;

    fn status_tid(_: Tracked<Option<&Hand>>) -> u32 {
        unsafe { TID_LOOKUPS += 1 };
        STATUS_TID
    }

    fn unexpected_contention(
        _: &Lock,
        _: u32,
        _: Tracked<&Marked>,
        _: Tracked<Share>,
        _: Tracked<CallSeat>,
    ) -> Tracked<Held> {
        panic!("stdio status must not reach contention on the admitted routes")
    }

    #[kani::proof]
    #[kani::stub(super::super::Lock::contended, unexpected_contention)]
    #[kani::stub(super::super::cached_tid, status_tid)]
    #[kani::stub(crate::streams::__errno_location, crate::streams::status_errno)]
    fn status_entries() {
        unsafe { TID_LOOKUPS = 0 };
        let entered = crate::streams::check_status_entries(STATUS_TID);
        kani::assert(
            unsafe { TID_LOOKUPS } == usize::from(entered),
            "stdio status enters the lock on the non-elided public path",
        );
    }
}
