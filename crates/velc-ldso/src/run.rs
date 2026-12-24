//! Constructor and destructor order, and the loader's locks.
//!
//! The AArch64 ABI of musl has no legacy DT_INIT and DT_FINI functions: only
//! the arrays are called.
use super::object::*;
use super::state::*;
use core::ffi::{c_int, c_void};
use core::ptr;

#[repr(C, align(8))]
pub(crate) struct Words<const N: usize>([c_int; N]);
/// `pthread_rwlock_t`, `pthread_mutex_t` and `pthread_cond_t`, all zero.
static mut LOCK: Words<14> = Words([0; 14]);
static mut CALLS: Words<10> = Words([0; 10]);
static mut DONE: Words<12> = Words([0; 12]);

unsafe extern "C" {
    fn pthread_rwlock_wrlock(l: *mut Words<14>) -> c_int;
    fn pthread_rwlock_rdlock(l: *mut Words<14>) -> c_int;
    fn pthread_rwlock_unlock(l: *mut Words<14>) -> c_int;
    fn pthread_mutex_lock(m: *mut Words<10>) -> c_int;
    fn pthread_mutex_unlock(m: *mut Words<10>) -> c_int;
    fn pthread_cond_wait(c: *mut Words<12>, m: *mut Words<10>) -> c_int;
    fn pthread_cond_broadcast(c: *mut Words<12>) -> c_int;
    fn pthread_self() -> *mut c_void;
}

pub(crate) unsafe fn exclusive() {
    unsafe { pthread_rwlock_wrlock(&raw mut LOCK) };
}
pub(crate) unsafe fn shared() {
    unsafe { pthread_rwlock_rdlock(&raw mut LOCK) };
}
pub(crate) unsafe fn unlock() {
    unsafe { pthread_rwlock_unlock(&raw mut LOCK) };
}
unsafe fn calls() {
    unsafe { pthread_mutex_lock(&raw mut CALLS) };
}
unsafe fn calls_done() {
    unsafe { pthread_mutex_unlock(&raw mut CALLS) };
}

pub(crate) unsafe fn constructed(p: *mut Dso) -> bool {
    unsafe {
        calls();
        let r = (*p).constructed;
        calls_done();
        r
    }
}

/// Order the constructors that loading `p` requires: dependencies first,
/// ignoring the edges that close a cycle. Null when nothing must run.
pub(crate) unsafe fn queue(p: *mut Dso) -> Result<*mut *mut Dso, Stop> {
    static mut BUILTIN: [*mut Dso; 4] = [ptr::null_mut(); 4];
    unsafe {
        if STATE.listing {
            return Ok(ptr::null_mut());
        }
        for q in Chain(STATE.head) {
            (*q).mark = false;
        }
        // Every object can be queued once, and a terminator follows them.
        let count = Chain(STATE.head).count() + 1;
        // A program without dependencies of its own cannot fail here.
        let queue: *mut *mut Dso = if p == STATE.head && count <= 4 {
            (&raw mut BUILTIN).cast()
        } else {
            zeroed(count)
        };
        if queue.is_null() {
            stop!(c"Error allocating constructor queue: %m\n");
            return Ok(queue);
        }
        // The end of the buffer is a stack of objects still being visited.
        // Each object is on the stack or in the queue at most once.
        let (mut done, mut top) = (0, count - 1);
        queue.add(top).write(p);
        (*p).next_dep = 0;
        (*p).mark = true;
        while top < count {
            let mut q = queue.add(top).read();
            top += 1;
            while (*q).next_dep < (*q).direct {
                let dep = (*q).deps.add((*q).next_dep).read();
                if (*dep).mark {
                    (*q).next_dep += 1;
                } else {
                    top -= 1;
                    queue.add(top).write(q);
                    q = dep;
                    (*q).next_dep = 0;
                    (*q).mark = true;
                }
            }
            queue.add(done).write(q);
            done += 1;
        }
        queue.add(done).write(ptr::null_mut());
        for i in 0..done {
            (*queue.add(i).read()).mark = false;
        }
        for i in 0..done {
            let q = queue.add(i).read();
            if (*q).visitor == usize::MAX {
                report!(
                    c"State of %s is inconsistent due to multithreaded fork\n",
                    (*q).name
                );
                release(queue);
                return Err(Stop);
            }
        }
        Ok(queue)
    }
}

unsafe fn call(address: usize) {
    unsafe {
        let f = core::mem::transmute::<*const c_void, unsafe extern "C" fn()>(
            ptr::with_exposed_provenance(address),
        );
        f();
    }
}

pub(crate) unsafe fn constructors(mut queue: *mut *mut Dso) {
    unsafe {
        let me = pthread_self().expose_provenance();
        calls();
        while !(*queue).is_null() {
            let p = *queue;
            queue = queue.add(1);
            while ((*p).visitor != 0 && (*p).visitor != me) || STATE.leaving {
                pthread_cond_wait(&raw mut DONE, &raw mut CALLS);
            }
            if (*p).visitor != 0 || (*p).constructed {
                continue;
            }
            (*p).visitor = me;
            let t = (*p).tags();
            if t.has(dt::FINI) || t.has(dt::FINI_ARRAY) {
                (*p).fini_next = STATE.fini_head;
                STATE.fini_head = p;
            }
            calls_done();
            if t.has(dt::INIT_ARRAY) {
                let array = (*p).at::<usize>(t.get(dt::INIT_ARRAY));
                for i in 0..t.get(dt::INIT_ARRAYSZ) / 8 {
                    call(array.add(i).read());
                }
            }
            calls();
            (*p).visitor = 0;
            (*p).constructed = true;
            pthread_cond_broadcast(&raw mut DONE);
        }
        calls_done();
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_init_optional() {
    unsafe {
        let queue = STATE.main_queue;
        STATE.main_queue = ptr::null_mut();
        if !queue.is_null() {
            constructors(queue);
        }
    }
}

/// Run destructors in the reverse order of completed construction. The
/// second lock stays held, so that no constructor starts any more.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_fini_optional() {
    unsafe {
        let me = pthread_self().expose_provenance();
        exclusive();
        calls();
        STATE.leaving = true;
        unlock();
        let mut p = STATE.fini_head;
        while !p.is_null() {
            // Another thread changes it during the wait.
            #[allow(clippy::while_immutable_condition)]
            while (*p).visitor != 0 && (*p).visitor != me {
                pthread_cond_wait(&raw mut DONE, &raw mut CALLS);
            }
            if (*p).constructed {
                let t = (*p).tags();
                if t.has(dt::FINI_ARRAY) {
                    let array = (*p).at::<usize>(t.get(dt::FINI_ARRAY));
                    for i in (0..t.get(dt::FINI_ARRAYSZ) / 8).rev() {
                        call(array.add(i).read());
                    }
                }
            }
            p = (*p).fini_next;
        }
    }
}

/// Called by fork: negative before it, zero in the parent, one in the child.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ldso_atfork(who: c_int) {
    unsafe {
        if who < 0 {
            exclusive();
            calls();
            return;
        }
        if who > 0 {
            let me = pthread_self().expose_provenance();
            for p in Chain(STATE.head) {
                if (*p).visitor != 0 && (*p).visitor != me {
                    (*p).visitor = usize::MAX;
                }
            }
        }
        calls_done();
        unlock();
    }
}
core::arch::global_asm!(".hidden __velc_init_optional, __velc_fini_optional, __velc_ldso_atfork",);
