//! The published images and the state of the start and the end. They are in
//! `static mut`, which the pinned Verus does not support, so the contracts of
//! these functions are trusted: only valid records come in, and nothing but
//! the flag and the number of the destruction changes afterwards. The lock of
//! `enter` belongs to the calling thread meanwhile, except in the single
//! thread of the start.
use super::super::super::state::give_up_process;
use super::super::super::{ACTIVE, bootstrap::Plan};
use super::super::{Map, VDSO, kernel, lib};
use super::Loaded;
use core::{mem::MaybeUninit, ptr};
use vstd::prelude::*;

const MAX: usize = 32;
static mut IMAGES: [MaybeUninit<Loaded>; MAX] = [MaybeUninit::uninit(); MAX];
static mut COUNT: usize = 0;
static mut FINISHED: usize = 0;
static mut EXITING: bool = false;
// Published only in single-threaded native startup, prior to executable entry.
static mut STARTUP_COUNT: usize = 0;
static mut APP_FINISH: usize = 0;
static mut INIT_ORDER: Option<[usize; 8]> = None;

fn slot(index: usize) -> *mut Loaded {
    // No Rust references survive a constructor/visitor invocation.
    (&raw mut IMAGES).cast::<Loaded>().wrapping_add(index)
}

verus! {

/// The program and the interpreter, once they are checked.
#[verifier::external_body]
pub fn active() -> (r: Option<Plan>)
    ensures r is Some ==> r.unwrap().valid(),
{
    // SAFETY: written once, before there is a second thread.
    unsafe { ACTIVE }
}

#[verifier::external_body]
pub fn activate(p: Plan)
    requires p.valid(),
{
    // SAFETY: only the start of the process calls this.
    unsafe { ACTIVE = Some(p) }
}

/// How many images are published.
#[verifier::external_body]
pub fn count() -> (r: usize)
    ensures r <= 32,
{
    // SAFETY: the lock, as above.
    unsafe { COUNT }
}

/// A copy of record `index`.
#[verifier::external_body]
pub fn get(index: usize) -> (r: Option<Loaded>)
    ensures r is Some ==> index < 32 && r.unwrap().valid(),
{
    let _guard = enter();
    // SAFETY: the records below the count are initialized, and the lock.
    unsafe { if index >= COUNT { None } else { Some(slot(index).read()) } }
}

/// The handle of a record: its address, whether it is published or not.
#[verifier::external_body]
pub fn handle_of(index: usize) -> usize {
    slot(index).expose_provenance()
}

/// Publish a record behind the others, and link it to the one before.
#[verifier::external_body]
pub fn append(v: Loaded)
    requires v.valid(),
{
    let mut v = v;
    // SAFETY: the lock. The slot is free, and the slots before it and the
    // three maps are never moved or given up.
    unsafe {
        let i = COUNT;
        if i >= MAX { give_up_process(); }
        let before = if i != 0 {
            slot(i - 1).expose_provenance()
        } else if VDSO.base != 0 {
            kernel()
        } else {
            lib()
        };
        v.map.prev = before;
        slot(i).write(v);
        (*ptr::with_exposed_provenance_mut::<Map>(before)).next = slot(i).expose_provenance();
        COUNT = i + 1;
    }
}

/// Make the names of an image visible to all if `global`.
#[verifier::external_body]
pub fn share(index: usize, global: bool) {
    // SAFETY: as for `get`.
    unsafe { if index < COUNT { (*slot(index)).global |= global; } }
}

/// The constructors of an image are done.
#[verifier::external_body]
pub fn complete(index: usize) {
    // SAFETY: as for `get`.
    unsafe {
        if index >= COUNT || FINISHED >= MAX { give_up_process(); }
        FINISHED += 1;
        (*slot(index)).sequence = FINISHED;
    }
}

/// The number of the last image that is not destroyed yet, or zero if it is not
/// above `stop`. It counts as destroyed from here on.
#[verifier::external_body]
pub fn last_finished(stop: usize) -> usize {
    // SAFETY: the lock, as above.
    unsafe {
        let which = FINISHED;
        if which <= stop { return 0; }
        FINISHED = which - 1;
        which
    }
}

#[verifier::external_body]
pub fn exiting() -> bool {
    // SAFETY: the lock, as above.
    unsafe { EXITING }
}

#[verifier::external_body]
pub fn begin_exit() {
    // SAFETY: the lock, as above.
    unsafe { EXITING = true }
}

/// How many images the program needs, and the order of their constructors if it
/// is not the reverse one.
#[verifier::external_body]
pub fn plan_startup(used: usize, order: Option<[usize; 8]>) {
    // SAFETY: there is one thread.
    unsafe {
        STARTUP_COUNT = used;
        INIT_ORDER = order;
    }
}

#[verifier::external_body]
pub fn startup_plan() -> (usize, Option<[usize; 8]>) {
    // SAFETY: there is one thread.
    unsafe { (STARTUP_COUNT, INIT_ORDER) }
}

/// The constructors of the program come after those of the images it needs.
#[verifier::external_body]
pub fn mark_app() {
    // SAFETY: there is one thread, unless a constructor made more, and those do
    // not start the program.
    unsafe { if STARTUP_COUNT > 0 { APP_FINISH = FINISHED; } }
}

#[verifier::external_body]
pub fn fini_mark() -> usize {
    // SAFETY: written before `main`.
    unsafe { APP_FINISH }
}

/// Whether this thread took the lock, and has to give it back.
#[verifier::external_body]
pub struct Guard(bool);

#[verifier::external_body]
pub fn enter() -> Guard {
    acquire()
}

}

// A constructor may call dlopen again on this same thread. Other
// threads observe complete descriptors only. Do not expose mutable Rust
// references to the store across callbacks. No cancellation is supported.
use core::sync::atomic::{AtomicUsize, Ordering};
core::arch::global_asm!(".hidden __velc_loader_writer");
#[unsafe(export_name = "__velc_loader_writer")]
static WRITER: AtomicUsize = AtomicUsize::new(0);
impl Drop for Guard {
    #[inline(always)]
    fn drop(&mut self) {
        if self.0 {
            WRITER.store(0, Ordering::Release);
        }
    }
}
fn acquire() -> Guard {
    let me: usize;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("mov {},fs:[0]",out(reg)me,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            me = crate::arch::thread_record() as _;
        }
    }
    loop {
        match WRITER.compare_exchange(0, me, Ordering::Acquire, Ordering::Relaxed) {
            Ok(_) => return Guard(true),
            Err(owner) if owner == me => return Guard(false),
            Err(_) => unsafe {
                #[cfg(target_arch = "x86_64")]
                core::arch::asm!("syscall",inlateout("rax")24usize=>_,lateout("rcx")_,lateout("r11")_,options(nostack));
                #[cfg(target_arch = "aarch64")]
                {
                    let _ =
                        crate::arch::syscall(crate::arch::Word::word(24usize), 0, 0, 0, 0, 0, 0);
                }
            },
        }
    }
}
