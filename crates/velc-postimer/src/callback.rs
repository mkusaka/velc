//! Timers that run a function in a thread, SIGEV_THREAD.
//!
//! A detached thread owns the timer, waits for its signal and runs every call, as
//! in musl. So calls of one timer never overlap. After each the thread is made as
//! new: the destructors of its keys run, and its thread data get their first values.
//! A call may end the thread or be cancelled like the start function of any thread:
//! the cleanup of the owner is then the last to run, and goes back to the wait.
use super::{SigEvent, errno, native_error, syscall};
use core::{
    arch::asm,
    ffi::c_void,
    mem::MaybeUninit,
    ptr,
    sync::atomic::{AtomicI32, AtomicPtr, AtomicUsize, Ordering::*},
};
use vstd::prelude::*;

#[cfg(kani)]
#[path = "../../../verification/bounded/postimer_handles.rs"]
mod bounded;

type Attr = [u64; 7];
type Value = *mut c_void;
type Function = unsafe extern "C" fn(Value);
#[repr(C)]
struct Event {
    value: Value,
    signo: i32,
    notify: i32,
    function: Function,
    attributes: *const Attr,
}
unsafe extern "C" {
    fn pthread_attr_init(a: *mut Attr) -> i32;
    fn pthread_attr_setdetachstate(a: *mut Attr, state: i32) -> i32;
    fn pthread_create(
        out: *mut *mut c_void,
        a: *const Attr,
        run: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        arg: *mut c_void,
    ) -> i32;
    fn pthread_exit(result: *mut c_void) -> !;
    fn _pthread_cleanup_push(
        node: *mut Cleanup,
        run: unsafe extern "C" fn(*mut c_void),
        arg: *mut c_void,
    );
    fn __velc_thread_renew(mask: u64);
}
core::arch::global_asm!(".hidden __velc_thread_renew");
type Cleanup = MaybeUninit<[usize; 3]>;

/// The signal that musl reserves for timers.
const SIGNAL: i32 = 32;
const SIGNAL_SET: u64 = 1 << (SIGNAL - 1);
/// It and all signals of the application.
const BLOCKED: u64 = 0xffff_fffc_7fff_ffff | SIGNAL_SET;
const SI_TIMER: i32 = -2;
const PENDING: i32 = 0;
const CREATED: i32 = 1;
const FAILED: i32 = 2;

verus! {
/// The handle of a timer at `address`: negative, unlike those of the kernel.
fn pack(address: u64) -> (r: u64)
    requires address % 2 == 0
    ensures r >= 0x8000_0000_0000_0000, unpacked(r) == address
{
    assert(((0x8000_0000_0000_0000u64 | (address >> 1)) << 1) == address
        && (0x8000_0000_0000_0000u64 | (address >> 1)) >= 0x8000_0000_0000_0000) by(bit_vector)
        requires address % 2 == 0;
    0x8000_0000_0000_0000 | (address >> 1)
}
spec fn unpacked(handle: u64) -> u64 { handle << 1 }
fn unpack(handle: u64) -> (r: Option<u64>)
    ensures r == if handle >= 0x8000_0000_0000_0000 { Some(unpacked(handle)) } else { None }
{
    if handle >= 0x8000_0000_0000_0000 { Some(handle << 1) } else { None }
}
}

/// On the stack of the thread that owns the timer.
struct Timer {
    /// Of the kernel. The sign bit asks the owner to delete the timer.
    id: AtomicI32,
    answer: AtomicI32,
    thread: i32,
    function: Function,
    value: Value,
    /// Where the stack of `serve` begins.
    stack: AtomicUsize,
}
/// On the stack of timer_create until the owner has copied the event.
struct Start {
    ready: AtomicI32,
    timer: AtomicPtr<Timer>,
    event: *const Event,
}

/// Wait until `word` is not PENDING.
fn answered(word: &AtomicI32) -> i32 {
    loop {
        let now = word.load(Acquire);
        if now != PENDING {
            return now;
        }
        syscall(
            202,
            word.as_ptr().expose_provenance(),
            128,
            PENDING as usize,
            0,
        );
    }
}
/// Store the answer. The other thread may drop the word right after that, and a
/// wake at an address without a waiter does nothing.
fn answer(word: &AtomicI32, value: i32) {
    let address = word.as_ptr().expose_provenance();
    word.store(value, Release);
    syscall(202, address, 129, 1, 0);
}

/// Run `serve`, on the stack of the caller or again where it began.
///
/// # Safety
/// The caller is the owner of the timer. If `again`, everything above the start of
/// `serve` is given up.
unsafe fn begin(timer: *const Timer, again: bool) -> ! {
    // SAFETY: the timer is in the frame of `own`, which is below, and its word is
    // where the first call has the stack.
    unsafe {
        let stack = &raw const (*timer).stack;
        #[cfg(target_arch = "x86_64")]
        if again {
            asm!("mov rsp, [{}]", "call {}", "ud2", in(reg) stack, sym serve, in("rdi") timer, options(noreturn));
        } else {
            asm!("mov [{}], rsp", "call {}", "ud2", in(reg) stack, sym serve, in("rdi") timer, options(noreturn));
        }
        #[cfg(target_arch = "aarch64")]
        if again {
            asm!("ldr x9, [x1]", "mov sp, x9", "bl {}", "brk #1", sym serve, in("x0") timer, in("x1") stack, options(noreturn));
        } else {
            asm!("mov x9, sp", "str x9, [x1]", "bl {}", "brk #1", sym serve, in("x0") timer, in("x1") stack, options(noreturn));
        }
    }
}

/// The last cleanup of a call that ends its thread.
unsafe extern "C" fn ended(timer: *mut c_void) {
    // SAFETY: the call has run every other cleanup, and nothing comes back here.
    unsafe {
        __velc_thread_renew(BLOCKED);
        begin(timer.cast(), true)
    }
}

/// Wait for the timer and run its function until the timer is deleted.
unsafe extern "C" fn serve(timer: *const Timer) -> ! {
    // SAFETY: `own` keeps the timer as long as the thread is there.
    let timer = unsafe { &*timer };
    let set = SIGNAL_SET;
    loop {
        let id = timer.id.load(Acquire);
        if id < 0 {
            syscall(226, (id & i32::MAX) as usize, 0, 0, 0);
            // SAFETY: this is a thread of pthread_create.
            unsafe { pthread_exit(ptr::null_mut()) };
        }
        // A siginfo_t: signal, error, code and the rest.
        let mut info = [0i32; 32];
        let got = syscall(
            128,
            (&raw const set).expose_provenance(),
            (&raw mut info).expose_provenance(),
            0,
            8,
        );
        if native_error(got) != 0 || info[2] != SI_TIMER {
            continue;
        }
        let mut node = Cleanup::uninit();
        // SAFETY: the function and its value are those of timer_create. The node is
        // in this frame, and it is the only one of the thread. Nobody pops it: the
        // function can leave the asynchronous type set, and then a request may still
        // end the thread here. Until `__velc_thread_renew` refuses requests that comes
        // to `ended`; from then on none acts, and it takes the node away itself.
        unsafe {
            _pthread_cleanup_push(
                node.as_mut_ptr().cast(),
                ended,
                (&raw const *timer).cast_mut().cast(),
            );
            (timer.function)(timer.value);
            __velc_thread_renew(BLOCKED);
        }
    }
}

unsafe extern "C" fn own(arg: *mut c_void) -> *mut c_void {
    let start = arg.cast::<Start>();
    // SAFETY: timer_create keeps `start` and the event until `ready` changes.
    let (timer, ready) = unsafe {
        let event = (*start).event;
        let timer = Timer {
            id: AtomicI32::new(0),
            answer: AtomicI32::new(PENDING),
            thread: syscall(186, 0, 0, 0, 0) as i32,
            function: (*event).function,
            value: (*event).value,
            stack: AtomicUsize::new(0),
        };
        (timer, &raw const (*start).ready)
    };
    // SAFETY: as above.
    unsafe {
        (*start).timer.store((&raw const timer).cast_mut(), Relaxed);
        answer(&*ready, CREATED);
    }
    if answered(&timer.answer) == FAILED {
        return ptr::null_mut();
    }
    // SAFETY: this is the owner, and it stays in this frame.
    unsafe { begin(&timer, false) }
}

/// # Safety
/// `event` is a readable sigevent with a function and null or valid thread
/// attributes, and `out` is writable.
pub(super) unsafe fn create(clk: i32, event: *const SigEvent, out: *mut *mut c_void) -> i32 {
    let start = Start {
        ready: AtomicI32::new(PENDING),
        timer: AtomicPtr::new(ptr::null_mut()),
        event: event.cast(),
    };
    let mut attributes: Attr = [0; 7];
    let mut thread = ptr::null_mut();
    // SAFETY: every buffer is live for the calls, and `start` until the new
    // thread has answered.
    let failed = unsafe {
        let given = (*event.cast::<Event>()).attributes;
        if given.is_null() {
            pthread_attr_init(&raw mut attributes);
        } else {
            attributes = given.read();
        }
        pthread_attr_setdetachstate(&raw mut attributes, 1);
        // The new thread inherits the mask.
        let (set, mut old) = (BLOCKED, 0u64);
        let old = &raw mut old;
        syscall(
            14,
            0,
            (&raw const set).expose_provenance(),
            old.expose_provenance(),
            8,
        );
        let failed = pthread_create(
            &raw mut thread,
            &attributes,
            own,
            (&raw const start).cast_mut().cast(),
        );
        syscall(14, 2, old.expose_provenance(), 0, 8);
        failed
    };
    if failed != 0 {
        errno(failed);
        return -1;
    }
    answered(&start.ready);
    let timer = start.timer.load(Relaxed);
    // SAFETY: the owner keeps the timer until the answer, and after it until
    // the timer is deleted, which needs the handle.
    unsafe {
        let kernel = SigEvent {
            value: MaybeUninit::new(0),
            signo: SIGNAL,
            notify: 4,
            thread: MaybeUninit::new((*timer).thread),
            rest: [MaybeUninit::new(0); 44],
        };
        let mut id = 0i32;
        let result = native_error(syscall(
            222,
            clk as isize as usize,
            (&raw const kernel).expose_provenance(),
            (&raw mut id).expose_provenance(),
            0,
        ));
        if result != 0 {
            answer(&(*timer).answer, FAILED);
            errno(result);
            return -1;
        }
        (*timer).id.store(id, Relaxed);
        answer(&(*timer).answer, CREATED);
        out.write(ptr::without_provenance_mut(
            pack(timer.expose_provenance() as u64) as usize,
        ));
    }
    0
}

/// # Safety
/// `t` came from timer_create and was not deleted.
unsafe fn timer<'a>(t: *mut c_void) -> Option<&'a Timer> {
    let address = unpack(t.addr() as u64)? as usize;
    // SAFETY: the owner keeps the timer until it is deleted.
    Some(unsafe { &*ptr::with_exposed_provenance::<Timer>(address) })
}
/// The handle that the kernel knows.
///
/// # Safety
/// `t` came from timer_create and was not deleted.
pub(super) unsafe fn kernel_handle(t: *mut c_void) -> usize {
    // SAFETY: forwarded.
    match unsafe { timer(t) } {
        Some(timer) => (timer.id.load(Relaxed) & i32::MAX) as usize,
        None => t.addr(),
    }
}
/// Delete the timer if it runs a function.
///
/// # Safety
/// `t` came from timer_create and was not deleted.
pub(super) unsafe fn delete(t: *mut c_void) -> bool {
    // SAFETY: forwarded.
    let Some(timer) = (unsafe { timer(t) }) else {
        return false;
    };
    // The owner may end as soon as the sign bit is set.
    let thread = timer.thread;
    timer.id.fetch_or(i32::MIN, AcqRel);
    syscall(200, thread as usize, SIGNAL as usize, 0, 0);
    true
}
