#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Message queue notification. Signal and null requests go to the kernel.
//! SIGEV_THREAD uses the kernel's netlink cookie protocol: a waiting thread
//! receives the cookie back when a message arrives and then runs the callback.
use core::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicI32, Ordering::*},
};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::{error, publish, raw, set_errno, word};

type Attr = [u64; 7];
#[repr(C)]
pub struct SigEvent {
    value: *mut c_void,
    signal: i32,
    notify: i32,
    function: Option<unsafe extern "C" fn(*mut c_void)>,
    attributes: *const Attr,
    pad: [u64; 4],
}
const _: () = assert!(size_of::<SigEvent>() == 64);

unsafe extern "C" {
    fn pthread_attr_init(a: *mut Attr) -> i32;
    fn pthread_attr_setdetachstate(a: *mut Attr, state: i32) -> i32;
    fn pthread_create(
        out: *mut *mut c_void,
        a: *const Attr,
        run: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        arg: *mut c_void,
    ) -> i32;
    fn pthread_join(t: *mut c_void, out: *mut *mut c_void) -> i32;
    fn pthread_detach(t: *mut c_void) -> i32;
    fn pthread_self() -> *mut c_void;
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
    fn recv(fd: i32, buf: *mut c_void, n: usize, flags: i32) -> isize;
    fn close(fd: i32) -> i32;
}

const COOKIE: usize = 32;
/// Registration result not known yet.
const PENDING: i32 = -1;

verus! {
/// The kernel returns the cookie with its last byte set to 1 for a message
/// (NOTIFY_WOKENUP) and to 2 when the registration was removed.
fn message_arrived(got: isize, last: u8) -> (r: bool)
    ensures r == (got == 32 && last == 1),
{
    got == 32 && last == 1
}
}

struct Shared {
    status: AtomicI32,
    socket: i32,
    queue: i32,
    event: *const SigEvent,
}

unsafe extern "C" fn wait(arg: *mut c_void) -> *mut c_void {
    static ZEROS: [u8; COOKIE] = [0; COOKIE];
    // SAFETY: the creator keeps `Shared` and the event alive until `status`
    // changes, so everything needed later is copied first.
    unsafe {
        let shared = arg.cast::<Shared>();
        let socket = (*shared).socket;
        let (function, value) = ((*(*shared).event).function, (*(*shared).event).value);
        let request = SigEvent {
            value: (&raw const ZEROS).cast_mut().cast(),
            signal: socket,
            notify: 2,
            function: None,
            attributes: ptr::null(),
            pad: [0; 4],
        };
        let e = error(raw(
            244,
            [
                word((*shared).queue),
                (&raw const request).expose_provenance(),
                0,
                0,
                0,
                0,
            ],
        ));
        if e == 0 {
            // On failure the creator joins this thread instead.
            pthread_detach(pthread_self());
        }
        let status = (&raw const (*shared).status).cast_mut();
        (*status).store(e, Release);
        raw(202, [status.expose_provenance(), 129, 1, 0, 0, 0]);
        if e != 0 {
            return ptr::null_mut();
        }
        let mut cookie = [0u8; COOKIE];
        // MSG_NOSIGNAL | MSG_WAITALL
        let got = recv(socket, cookie.as_mut_ptr().cast(), COOKIE, 0x4100);
        close(socket);
        if message_arrived(got, cookie[COOKIE - 1])
            && let Some(f) = function
        {
            f(value);
        }
    }
    ptr::null_mut()
}

/// # Safety
/// `event` is null or a readable sigevent. A thread notification must have a
/// callable function and null or valid thread attributes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mq_notify(queue: i32, event: *const SigEvent) -> i32 {
    // SAFETY: caller contract, then buffers that outlive their use.
    unsafe {
        if event.is_null() || (*event).notify != 2 {
            return publish(raw(
                244,
                [word(queue), event.expose_provenance(), 0, 0, 0, 0],
            )) as i32;
        }
        let socket = publish(raw(41, [16, 0x80003, 0, 0, 0, 0])) as i32;
        if socket < 0 {
            return -1;
        }
        let shared = Shared {
            status: AtomicI32::new(PENDING),
            socket,
            queue,
            event,
        };
        let mut attributes: Attr = [0; 7];
        if (*event).attributes.is_null() {
            pthread_attr_init(&mut attributes);
        } else {
            attributes = (*event).attributes.read();
        }
        pthread_attr_setdetachstate(&mut attributes, 0);
        // The new thread inherits a mask with every application signal set.
        let old = gate::block(gate::APP_SIGNALS);
        let mut thread = ptr::null_mut();
        let failed = pthread_create(
            &raw mut thread,
            &attributes,
            wait,
            (&raw const shared).cast_mut().cast(),
        );
        gate::restore(old);
        if failed != 0 {
            raw(3, [word(socket), 0, 0, 0, 0, 0]);
            set_errno(11);
            return -1;
        }
        let mut state = 0;
        pthread_setcancelstate(1, &raw mut state);
        while shared.status.load(Acquire) == PENDING {
            raw(
                202,
                [
                    shared.status.as_ptr().expose_provenance(),
                    128,
                    word(PENDING),
                    0,
                    0,
                    0,
                ],
            );
        }
        let e = shared.status.load(Acquire);
        if e != 0 {
            raw(3, [word(socket), 0, 0, 0, 0, 0]);
            pthread_join(thread, ptr::null_mut());
            set_errno(e);
        }
        pthread_setcancelstate(state, ptr::null_mut());
        if e == 0 { 0 } else { -1 }
    }
}
