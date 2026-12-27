//! The same without proofs, as `locked.rs` of velc-lock has it today, to compare the objects.
use core::{cell::UnsafeCell, sync::atomic::{AtomicI32, Ordering}};

pub(crate) struct Locked<T> {
    word: AtomicI32,
    cell: UnsafeCell<T>,
}
// SAFETY: the lock is the only way to the state.
unsafe impl<T: Send> Sync for Locked<T> {}
pub(crate) struct Held<'a, T> {
    at: &'a Locked<T>,
    state: &'a mut T,
}
impl<T> Locked<T> {
    pub(crate) const fn new(state: T) -> Self {
        Self { word: AtomicI32::new(0), cell: UnsafeCell::new(state) }
    }
    #[inline(always)]
    pub(crate) fn enter(&self) -> Held<'_, T> {
        while self.word.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        // SAFETY: the owner is the only one.
        Held { at: self, state: unsafe { &mut *self.cell.get() } }
    }
}
impl<T> Held<'_, T> {
    #[inline(always)]
    pub(crate) fn state_mut(&mut self) -> &mut T {
        self.state
    }
    #[inline(always)]
    pub(crate) fn leave(self) {
        self.at.word.swap(0, Ordering::Release);
    }
}
