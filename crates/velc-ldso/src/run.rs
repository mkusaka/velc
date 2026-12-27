//! Constructor and destructor order, and the loader's locks.
//!
//! Where musl has the older DT_INIT and DT_FINI functions, they are called as well
//! as the arrays.
use super::machine::LEGACY_HOOKS;
use super::object::*;
use super::records::Words;
use super::shelf::Shelf;
use super::state::*;
use core::ffi::{c_int, c_void};
use core::ptr;

#[repr(C, align(8))]
pub(crate) struct Lock<const N: usize>([c_int; N]);
/// `pthread_rwlock_t`, `pthread_mutex_t` and `pthread_cond_t`, all zero.
static mut LOCK: Lock<14> = Lock([0; 14]);
static mut CALLS: Lock<10> = Lock([0; 10]);
static mut DONE: Lock<12> = Lock([0; 12]);

unsafe extern "C" {
    fn pthread_rwlock_wrlock(l: *mut Lock<14>) -> c_int;
    fn pthread_rwlock_rdlock(l: *mut Lock<14>) -> c_int;
    fn pthread_rwlock_unlock(l: *mut Lock<14>) -> c_int;
    fn pthread_mutex_lock(m: *mut Lock<10>) -> c_int;
    fn pthread_mutex_unlock(m: *mut Lock<10>) -> c_int;
    fn pthread_cond_wait(c: *mut Lock<12>, m: *mut Lock<10>) -> c_int;
    fn pthread_cond_broadcast(c: *mut Lock<12>) -> c_int;
    fn pthread_self() -> *mut c_void;
}

pub(crate) fn exclusive() {
    // SAFETY: the lock of this file, which is all zero at first.
    unsafe { pthread_rwlock_wrlock(&raw mut LOCK) };
}
pub(crate) fn shared() {
    // SAFETY: as above.
    unsafe { pthread_rwlock_rdlock(&raw mut LOCK) };
}
/// # Safety
/// This thread holds the lock, and it uses nothing that the lock protects after this.
pub(crate) unsafe fn unlock() {
    unsafe { pthread_rwlock_unlock(&raw mut LOCK) };
}
fn calls() {
    // SAFETY: as above.
    unsafe { pthread_mutex_lock(&raw mut CALLS) };
}
/// # Safety
/// As for `unlock`.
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
/// ignoring the edges that close a cycle. No array when nothing must run.
pub(crate) unsafe fn queue(p: *mut Dso) -> Result<Shelf<*mut Dso>, Stop> {
    static mut BUILTIN: [*mut Dso; 4] = [ptr::null_mut(); 4];
    unsafe {
        if STATE.listing {
            return Ok(Shelf::none());
        }
        for q in Chain(STATE.head) {
            (*q).mark = false;
        }
        let count = Chain(STATE.head).count() + 1;
        // A program without dependencies of its own cannot fail here.
        let mut queue = if p == STATE.head && count <= 4 {
            let all = &raw mut BUILTIN;
            Shelf::over(&mut *all)
        } else {
            Shelf::fresh(count)
        };
        if !queue.made() {
            stop!(c"Error allocating constructor queue: %m\n");
            return Ok(queue);
        }
        // The end of the buffer is a stack of objects still being visited.
        // Each object is on the stack or in the queue at most once.
        let mut top = count - 1;
        queue.set(top, p);
        (*p).next_dep = 0;
        (*p).mark = true;
        while top < count
            && let Some(mut q) = queue.read(top)
        {
            top += 1;
            while let Some(dep) = (*q).deps.item((*q).next_dep) {
                if (*dep).mark {
                    (*q).next_dep += 1;
                } else {
                    top -= 1;
                    queue.set(top, q);
                    q = dep;
                    (*q).next_dep = 0;
                    (*q).mark = true;
                }
            }
            queue.push(q);
        }
        let mut i = 0;
        while let Some(q) = queue.item(i) {
            (*q).mark = false;
            i += 1;
        }
        let mut i = 0;
        while let Some(q) = queue.item(i) {
            if (*q).visitor == usize::MAX {
                report!(
                    c"State of %s is inconsistent due to multithreaded fork\n",
                    (*q).name
                );
                release(queue.take());
                return Err(Stop);
            }
            i += 1;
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

pub(crate) unsafe fn constructors(queue: &Shelf<*mut Dso>) {
    unsafe {
        let me = pthread_self().expose_provenance();
        calls();
        let mut i = 0;
        while let Some(p) = queue.item(i) {
            i += 1;
            while ((*p).visitor != 0 && (*p).visitor != me) || STATE.leaving {
                pthread_cond_wait(&raw mut DONE, &raw mut CALLS);
            }
            if (*p).visitor != 0 || (*p).constructed {
                continue;
            }
            (*p).visitor = me;
            let t = Dso::tags(p);
            if t.has(dt::FINI) || t.has(dt::FINI_ARRAY) {
                (*p).fini_next = STATE.fini_head;
                STATE.fini_head = p;
            }
            calls_done();
            if LEGACY_HOOKS && t.get(dt::INIT) != 0 {
                call((*p).base.wrapping_add(t.get(dt::INIT)));
            }
            if t.has(dt::INIT_ARRAY) {
                let array = pointer((*p).base, t.get(dt::INIT_ARRAY));
                let mut functions = Words::new(array, t.get(dt::INIT_ARRAYSZ));
                while let Some(f) = functions.next() {
                    call(f);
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
        let queue = ptr::replace(&raw mut STATE.main_queue, Shelf::none());
        if queue.made() {
            constructors(&queue);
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
                let t = Dso::tags(p);
                if t.has(dt::FINI_ARRAY) {
                    let array = pointer((*p).base, t.get(dt::FINI_ARRAY));
                    let mut functions = Words::new(array, t.get(dt::FINI_ARRAYSZ));
                    while let Some(f) = functions.next_back() {
                        call(f);
                    }
                }
                if LEGACY_HOOKS && t.get(dt::FINI) != 0 {
                    call((*p).base.wrapping_add(t.get(dt::FINI)));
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
