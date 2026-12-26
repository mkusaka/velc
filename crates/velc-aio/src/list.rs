//! `lio_listio`: submit a list, then wait here or in a helper thread.
use super::{
    Aiocb, Attr, EAGAIN, EINPROGRESS, EINVAL, NOTIFY_SIGNAL, NOTIFY_THREAD, READ, SigEvent, WRITE,
    aio_error, aio_read, aio_suspend, aio_write, attributes, free, gate, malloc, pthread_create,
    queue_signal, set_errno,
};
use core::{ffi::c_void, ptr};

const EIO: i32 = 5;

/// Header of an allocation that also holds `count` control block pointers.
struct Batch {
    event: Option<SigEvent>,
    count: usize,
}
impl Batch {
    /// # Safety
    /// `this` came from `lio_listio` and is live.
    unsafe fn blocks(this: *mut Batch) -> *mut *mut Aiocb {
        // SAFETY: the pointers follow the header.
        unsafe { this.add(1).cast() }
    }
}

/// Wait for the whole batch. Finished entries are cleared.
///
/// # Safety
/// The batch and its unfinished control blocks are live.
unsafe fn wait(batch: *mut Batch) -> i32 {
    let mut failed = false;
    // SAFETY: caller contract.
    unsafe {
        let list = Batch::blocks(batch);
        let count = (*batch).count;
        let mut i = 0;
        loop {
            while i < count {
                let cb = list.add(i).read();
                if !cb.is_null() {
                    let e = aio_error(cb);
                    if e == EINPROGRESS {
                        break;
                    }
                    failed |= e != 0;
                    list.add(i).write(ptr::null_mut());
                }
                i += 1;
            }
            if i == count {
                break;
            }
            // Only the first unfinished entry matters for progress.
            if aio_suspend(list.add(i).cast(), 1, ptr::null()) != 0 {
                return -1;
            }
        }
    }
    if failed {
        set_errno(EIO);
        return -1;
    }
    0
}

unsafe extern "C" fn waiter(arg: *mut c_void) -> *mut c_void {
    let batch = arg.cast::<Batch>();
    // SAFETY: this thread owns the batch.
    unsafe {
        wait(batch);
        let event = (*batch).event;
        free(batch.cast());
        if let Some(event) = event {
            if event.notify == NOTIFY_THREAD {
                if let Some(f) = event.function {
                    f(event.value);
                }
            } else if event.notify == NOTIFY_SIGNAL {
                queue_signal(&event);
            }
        }
    }
    ptr::null_mut()
}

/// # Safety
/// `list` holds `count` null or valid control blocks that stay valid until
/// completion; `event` is null or readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lio_listio(
    mode: i32,
    list: *const *mut Aiocb,
    count: i32,
    event: *const SigEvent,
) -> i32 {
    let fail = |e| {
        set_errno(e);
        -1
    };
    let Ok(count) = usize::try_from(count) else {
        return fail(EINVAL);
    };
    // SAFETY: caller contract; the batch copy is private.
    unsafe {
        // SIGEV_NONE is 1. Only waiting or notification needs the batch.
        let event = if event.is_null() {
            None
        } else {
            Some(event.read())
        };
        let notify = event.filter(|e| e.notify != 1);
        let mut batch = ptr::null_mut::<Batch>();
        if mode == 0 || notify.is_some() {
            batch = malloc(size_of::<Batch>() + count * 8).cast();
            if batch.is_null() {
                return fail(EAGAIN);
            }
            batch.write(Batch {
                event: notify,
                count,
            });
            ptr::copy_nonoverlapping(list, Batch::blocks(batch), count);
        }
        for i in 0..count {
            let cb = list.add(i).read();
            if cb.is_null() {
                continue;
            }
            let r = match (*cb).opcode {
                READ => aio_read(cb),
                WRITE => aio_write(cb),
                _ => continue,
            };
            if r != 0 {
                free(batch.cast());
                return fail(EAGAIN);
            }
        }
        if mode == 0 {
            let r = wait(batch);
            free(batch.cast());
            return r;
        }
        if batch.is_null() {
            return 0;
        }
        let a: Attr = attributes(notify.as_ref());
        let old = gate::block(gate::APP_SIGNALS);
        let mut thread = ptr::null_mut();
        let failed = pthread_create(&raw mut thread, &a, waiter, batch.cast()) != 0;
        gate::restore(old);
        if failed {
            free(batch.cast());
            return fail(EAGAIN);
        }
    }
    0
}
