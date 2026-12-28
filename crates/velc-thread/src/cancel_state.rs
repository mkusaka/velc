//! Shared x86-64 TCB layout; no signal delivery or cancellation points.
use core::sync::atomic::{AtomicI32, AtomicU8, AtomicU32, Ordering};
use vstd::prelude::*;

pub const TCB_OFFSET: usize = 60;
pub const SIGNAL_LOCK_OFFSET: usize = 176;

#[repr(C)]
pub struct CancelState {
    pub(super) pending: AtomicU32,
    pub(super) disable: AtomicU8,
    pub(super) asynchronous: AtomicU8,
    reserved: [u8; 6],
}

const _: () = {
    assert!(size_of::<CancelState>() == 12 && align_of::<CancelState>() == 4);
    assert!(core::mem::offset_of!(CancelState, pending) == 0);
    assert!(core::mem::offset_of!(CancelState, disable) == 4);
    assert!(core::mem::offset_of!(CancelState, asynchronous) == 5);
};

verus! {
#[inline(always)]
fn start_fields() -> (s: (u32,u8,u8))
    ensures s.0 == 0 && s.1 == 0 && s.2 == 0,
{ (0,0,0) }

#[inline(always)]
fn exit_fields() -> (s: (u8,u8))
    ensures s.0 == 1 && s.1 == 0,
{ (1,0) }
}

// These paths are used by separate archive members. Keep the layout definition
// shared while emitting only the used inline adapters in each member.
#[allow(dead_code)]
impl CancelState {
    /// # Safety
    /// tp names an exclusive newly allocated native TCB, preceding publication.
    #[inline(always)]
    pub unsafe fn initialize_at(tp: *mut u8) {
        let (pending, disable, asynchronous) = start_fields();
        unsafe {
            tp.add(TCB_OFFSET).cast::<Self>().write(Self {
                pending: AtomicU32::new(pending),
                disable: AtomicU8::new(disable),
                asynchronous: AtomicU8::new(asynchronous),
                reserved: [0; 6],
            });
        }
    }

    /// Before running either user cleanup callbacks or the TLS destructors.
    /// Do not clear a current or concurrently posted pending request.
    #[inline(always)]
    pub fn begin_exit(&self) {
        let (disable, asynchronous) = exit_fields();
        self.disable.store(disable, Ordering::Release);
        self.asynchronous.store(asynchronous, Ordering::Release);
    }

    /// The modes of a new thread, for one that begins again.
    #[inline(always)]
    pub fn begin_start(&self) {
        let (_, disable, asynchronous) = start_fields();
        self.asynchronous.store(asynchronous, Ordering::Release);
        self.disable.store(disable, Ordering::Release);
    }

    /// # Safety
    /// tp names the sole surviving thread in a post-fork child, with its
    /// application signals still blocked and its fresh TID already published.
    /// The copied cancellation fields belong to that same surviving thread
    /// and are retained. Only the administrative lock can have a vanished
    /// owner in the child's independent copy.
    #[inline(always)]
    pub unsafe fn after_fork(tp: *mut u8) {
        unsafe {
            (*tp.add(SIGNAL_LOCK_OFFSET).cast::<AtomicI32>()).store(0, Ordering::Release);
        }
    }
}
