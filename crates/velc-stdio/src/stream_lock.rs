#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use vstd::prelude::*;

const WAITERS: u32 = 1 << 31;
const ID_MASK: u32 = WAITERS - 1;
verus! {
#[inline(always)]
fn take_depth(depth:u32,recursive:bool)->(r:Option<u32>)
 ensures r.is_none()==(recursive&&depth==u32::MAX),
 r.is_some() ==> r.unwrap()==if recursive{depth as int+1}else{1int}
{if recursive{if depth==u32::MAX{None}else{Some(depth+1)}}else{Some(1)}}
#[inline(always)]
fn remaining_depth(depth:u32)->(r:u32)
 requires depth>0
 ensures r+1==depth
{depth-1}
#[inline(always)]
fn owner_id(word:u32)->(r:u32)
 ensures r==word&0x7fff_ffff, r<=0x7fff_ffff,
{assert((word&0x7fff_ffffu32)<=0x7fff_ffffu32) by(bit_vector);word&0x7fff_ffff}
#[inline(always)]
fn mark_waiter(word:u32)->(r:u32)
 ensures r==word|0x8000_0000,r&0x7fff_ffff==word&0x7fff_ffff,r&0x8000_0000!=0,
{
 assert(((word|0x8000_0000u32)&0x7fff_ffffu32)==word&0x7fff_ffffu32) by(bit_vector);
 assert((word|0x8000_0000u32)&0x8000_0000u32!=0) by(bit_vector);
 word|0x8000_0000
}
#[inline(always)]
fn wake_needed(word:u32)->(r:bool)
 ensures r==(word&0x8000_0000!=0),
{word&0x8000_0000!=0}
}
unsafe extern "C" {
    /// THREADED from the first creation of a thread on, except in a child of
    /// fork. It is set before the thread starts.
    static __velc_xid_mode: AtomicU32;
}
const THREADED: u32 = 2;
/// A lock was used while there were threads. A child of fork inherits this, so
/// that it respects locks which threads of its parent hold.
static SHARED: AtomicBool = AtomicBool::new(false);
#[inline(always)]
fn threaded() -> bool {
    // SAFETY: the runtime defines it. The creation of a thread orders the store
    // before everything the thread does, so no stronger load is needed.
    unsafe { __velc_xid_mode.load(Ordering::Relaxed) == THREADED }
}
/// No lock is needed, as in musl: no thread was ever created. A stream that
/// flockfile locks before that is still owned when the first thread starts.
#[inline(always)]
pub(super) fn alone() -> bool {
    !threaded() && !SHARED.load(Ordering::Relaxed)
}
#[inline(always)]
fn note_threads() {
    if !SHARED.load(Ordering::Relaxed) && threaded() {
        SHARED.store(true, Ordering::Release);
    }
}
pub(super) struct Lock {
    owner: AtomicU32,
    depth: AtomicU32,
}
impl Lock {
    pub(super) const fn new() -> Self {
        Self {
            owner: AtomicU32::new(0),
            depth: AtomicU32::new(0),
        }
    }
    #[inline(always)]
    fn increment(&self) -> bool {
        let Some(depth) = take_depth(self.depth.load(Ordering::Relaxed), true) else {
            return false;
        };
        self.depth.store(depth, Ordering::Relaxed);
        true
    }
    #[inline(always)]
    pub(super) fn try_manual(&self) -> bool {
        note_threads();
        let id = tid();
        let previous = self.owner.load(Ordering::Relaxed);
        if owner_id(previous) == id {
            return self.increment();
        }
        if previous != 0
            || self
                .owner
                .compare_exchange(0, id, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
        {
            return false;
        }
        self.depth.store(1, Ordering::Relaxed);
        true
    }
    #[inline(always)]
    pub(super) fn manual(&self) {
        note_threads();
        let id = tid();
        if !self.acquire(id) {
            while !self.increment() {
                core::hint::spin_loop();
            }
        }
    }
    // true means a new ownership; false means current thread already owns it.
    #[inline(always)]
    fn acquire(&self, id: u32) -> bool {
        let previous = self.owner.load(Ordering::Relaxed);
        if owner_id(previous) == id {
            return false;
        }
        if previous != 0
            || self
                .owner
                .compare_exchange(0, id, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
        {
            self.contended(id);
        }
        self.depth.store(1, Ordering::Relaxed);
        true
    }
    #[unsafe(export_name = "__velc_stream_contended")]
    fn contended(&self, id: u32) {
        let pending = mark_waiter(id);
        // A contended acquirer retains the marker if it acquires, so an
        // earlier wake of just one waiter does not strand the others.
        loop {
            let previous =
                match self
                    .owner
                    .compare_exchange(0, pending, Ordering::Acquire, Ordering::Relaxed)
                {
                    Ok(_) => return,
                    Err(owner) => owner,
                };
            let wait = mark_waiter(previous);
            if wait == previous
                || self
                    .owner
                    .compare_exchange(previous, wait, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                futex(&self.owner, 128, wait);
            }
        }
    }
    #[inline(always)]
    pub(super) fn hold(&self) -> Guard<'_> {
        Guard {
            lock: self,
            acquired: !alone() && self.enter(),
            thread_bound: PhantomData,
        }
    }
    #[inline(never)]
    #[unsafe(export_name = "__velc_stream_enter")]
    fn enter(&self) -> bool {
        note_threads();
        self.acquire(tid())
    }
    #[inline(always)]
    fn release_current(&self) {
        let depth = self.depth.load(Ordering::Relaxed);
        if depth == 0 {
            return;
        }
        let left = remaining_depth(depth);
        self.depth.store(left, Ordering::Relaxed);
        if left == 0 && wake_needed(self.owner.swap(0, Ordering::Release)) {
            futex(&self.owner, 129, 1);
        }
    }
    #[inline(never)]
    #[unsafe(export_name = "__velc_stream_leave")]
    fn leave(&self) {
        self.release_current();
    }
    /// Forget owners that exist only in the parent of a fork.
    pub(super) fn reset(&self) {
        self.depth.store(0, Ordering::Relaxed);
        self.owner.store(0, Ordering::Release);
    }
    #[unsafe(export_name = "__velc_stream_release")]
    pub(super) fn release(&self) {
        if owner_id(self.owner.load(Ordering::Relaxed)) == tid() {
            self.release_current();
        }
    }
}
pub(super) struct Guard<'a> {
    lock: &'a Lock,
    acquired: bool,
    // Like a standard mutex guard, it cannot be moved to another thread.
    thread_bound: PhantomData<*mut ()>,
}
impl Drop for Guard<'_> {
    #[inline(always)]
    fn drop(&mut self) {
        if self.acquired {
            self.lock.leave();
        }
    }
}
#[inline(always)]
fn tid() -> u32 {
    let cached: u32;
    // Same x86-64 TCB as velc runtime/thread: offset 48 is installed before
    // managed startup, CLONE_PARENT_SETTID, and refreshed on fork. My slot
    // is valid for this thread's FS lifetime, never stored process-wide.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {0:e}, fs:[48]",out(reg)cached,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            cached = crate::arch::thread_record()
                .add(48)
                .cast::<u32>()
                .read_volatile() as _;
        }
    }
    if cached != 0 && cached <= ID_MASK {
        cached
    } else {
        kernel_tid()
    }
}
#[unsafe(export_name = "__velc_stream_kernel_tid")]
fn kernel_tid() -> u32 {
    // Last-thread pthread_exit clears its cached slot before ordinary exit
    // invokes stdio, while the Linux task is still alive.
    let ret: u64;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") 186u64=>ret,lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            ret = crate::arch::syscall(crate::arch::Word::word(186u64), 0, 0, 0, 0, 0, 0) as _;
        }
    }
    ret as u32
}
#[inline(always)]
fn futex(word: &AtomicU32, op: i32, value: u32) {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") 202u64=>_,in("rdi") word.as_ptr(),in("rsi") i64::from(op),in("rdx") u64::from(value),in("r10") 0u64,lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            let _ = crate::arch::syscall(
                crate::arch::Word::word(202u64),
                crate::arch::Word::word(word.as_ptr()),
                crate::arch::Word::word(i64::from(op)),
                crate::arch::Word::word(u64::from(value)),
                crate::arch::Word::word(0u64),
                0,
                0,
            );
        }
    }
}
core::arch::global_asm!(
    ".hidden __velc_stream_release, __velc_stream_contended, __velc_stream_kernel_tid",
    ".hidden __velc_stream_enter, __velc_stream_leave, __velc_xid_mode"
);
