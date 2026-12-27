#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! The record of a thread, which the layers above share, and the list of its cleanup
//! handlers. From `crates/velc-thread`.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::c_void;
use core::mem::{offset_of, size_of};
use core::sync::atomic::AtomicI32;
#[cfg(target_arch = "aarch64")]
use velc_arch as arch;
use velc_lock::threads;
use vstd::prelude::*;

pub mod cancel_state;

unsafe extern "C" {
    // Of a unit that is not here yet.
    fn _Exit(status: i32) -> !;
}
verus! {
#[inline(always)]
pub fn pop_plan(current:usize,node:usize,tail:usize,run:i32)->(r:Option<(usize,bool)>)
    ensures r.is_some()==(current!=0 && current==node && tail!=current),
            r.is_some() ==> r.unwrap().0==tail && (r.unwrap().1==(run!=0))
{
    if current==0 || current!=node || tail==current {None} else {Some((tail,run!=0))}
}
}
// x86_64 musl v1.2.6: first 200 bytes use the measured TCB prefix.
// The DTV and velc-private fields live after it. Numeric offsets are
// cross-checked here and in the startup allocation module, separately.
#[repr(C)]
pub struct Thread {
    pub prefix: [usize; 6],
    pub tid: AtomicI32,
    pub errno: i32,
    pub phase: AtomicI32,
    pub cancel: cancel_state::CancelState,
    pub stack_map: usize,
    pub stack_length: usize,
    pub stack_top: usize,
    pub stack_size: usize,
    pub guard: usize,
    pub result: usize,
    pub cancel_buf: usize,
    pub tsd: usize,
    pub robust: [usize; 3],
    pub h_errno: i32,
    pub timer: i32,
    pub locale: usize,
    pub signal_lock: AtomicI32,
    pub align: i32,
    pub dlerror: usize,
    pub stdio: usize,
    pub reserved_dtv: [usize; 2],
    pub tls_map: usize,
    pub tls_length: usize,
    pub alive: AtomicI32,
    pub gate: AtomicI32,
    pub entry: usize,
    pub arg: usize,
    pub mask: u64,
    pub claimed: AtomicI32,
    pub c11: i32,
    pub diagnostic: [usize; 2],
    pub policy: i32,
    pub priority: i32,
    pub next: usize,
    pub tls_size: usize,
    pub back: usize,
}
const _: () = {
    assert!(size_of::<Thread>() == 320);
    assert!(offset_of!(Thread, cancel) == cancel_state::TCB_OFFSET);
    assert!(offset_of!(Thread, signal_lock) == cancel_state::SIGNAL_LOCK_OFFSET);
    assert!(offset_of!(Thread, tid) == 48 && offset_of!(Thread, errno) == 52);
    assert!(offset_of!(Thread, phase) == 56 && offset_of!(Thread, stack_map) == 72);
    assert!(offset_of!(Thread, stack_top) == 88 && offset_of!(Thread, result) == 112);
    assert!(
        offset_of!(Thread, tsd) == 128
            && offset_of!(Thread, robust) == 136
            && offset_of!(Thread, h_errno) == 160
            && offset_of!(Thread, locale) == 168
    );
    assert!(offset_of!(Thread, reserved_dtv) == 200 && offset_of!(Thread, tls_map) == 216);
    assert!(offset_of!(Thread, tls_length) == 224 && offset_of!(Thread, alive) == 232);
    assert!(offset_of!(Thread, next) == threads::NEXT && offset_of!(Thread, back) == threads::BACK);
    assert!(offset_of!(Thread, tid) == threads::TID);
    assert!(offset_of!(Thread, diagnostic) == 272 && offset_of!(Thread, tls_size) == 304);
};
#[inline(always)]
pub fn current() -> *mut Thread {
    let p;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {}, fs:[0]",out(reg)p,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            p = crate::arch::thread_record().cast();
        }
    }
    p
}
// These records reside on the caller's live stack. A callback can
// install another pair or exit; unlink before invoking it.
#[repr(C)]
pub struct Cleanup {
    pub run: unsafe extern "C" fn(*mut c_void),
    pub arg: *mut c_void,
    pub next: usize,
}
const _: () = {
    assert!(offset_of!(Thread, cancel_buf) == 120);
    assert!(size_of::<Cleanup>() == 24 && offset_of!(Cleanup, next) == 16);
};
pub unsafe fn _pthread_cleanup_push(
    node: *mut Cleanup,
    run: unsafe extern "C" fn(*mut c_void),
    arg: *mut c_void,
) {
    unsafe {
        let p = current();
        node.write(Cleanup {
            run,
            arg,
            next: (*p).cancel_buf,
        });
        (*p).cancel_buf = node.expose_provenance();
    }
}
pub unsafe fn _pthread_cleanup_pop(node: *mut Cleanup, run: i32) {
    unsafe {
        let p = current();
        let Some((tail, invoke)) = pop_plan((*p).cancel_buf, node.addr(), (*node).next, run) else {
            _Exit(127)
        };
        (*p).cancel_buf = tail;
        if invoke {
            ((*node).run)((*node).arg);
        }
    }
}
