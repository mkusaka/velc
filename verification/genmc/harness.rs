//! LLVM IR test entry built with the same erasure and extraction as orders.py.
#![no_std]
#![allow(dead_code, unused_imports, unused_mut)]
use core::{cell::UnsafeCell, ffi::c_void, ptr};

unsafe extern "C" {
    fn __VERIFIER_thread_create(
        attr: *const c_void,
        body: extern "C" fn(*mut c_void) -> *mut c_void,
        arg: *mut c_void,
    ) -> i32;
    fn __VERIFIER_thread_join(thread: i64) -> *mut c_void;
    fn __VERIFIER_assert_fail(assertion: *const u8, file: *const u8, line: i32) -> !;
}

fn fail(message: &'static str) -> ! {
    unsafe { __VERIFIER_assert_fail(message.as_ptr(), c"velc_genmc".as_ptr().cast(), 0) }
}

// Use GenMC's C assertion hook rather than linking the Rust panic runtime.
macro_rules! assert {
    ($test:expr $(, $($ignored:tt)*)?) => {
        if !$test {
            crate::fail(concat!(stringify!($test), "\0"))
        }
    };
}
macro_rules! assert_eq {
    ($left:expr, $right:expr $(, $($ignored:tt)*)?) => {
        assert!(($left) == ($right))
    };
}
macro_rules! assert_ne {
    ($left:expr, $right:expr $(, $($ignored:tt)*)?) => {
        assert!(($left) != ($right))
    };
}
macro_rules! panic {
    ($($ignored:tt)*) => {
        crate::fail("unexpected model return\0")
    };
}
macro_rules! unreachable {
    ($($ignored:tt)*) => {
        crate::fail("unreachable model call\0")
    };
}

mod backend {
    pub mod sync {
        pub use core::sync::atomic;
    }
    pub mod thread {
        pub fn yield_now() {}
    }
}
#[path = "velc/extra.rs"]
mod extra;
#[path = "futex.rs"]
mod kernel;
#[path = "velc/lock.rs"]
mod lock;
#[path = "velc/sem.rs"]
mod sem;
#[path = "velc/stream.rs"]
mod stream;
#[path = "velc/sync.rs"]
mod sync;
#[path = "velc/wait.rs"]
mod wait;

struct Guarded<L>(L, UnsafeCell<u32>);
// Each scenario shares its cell only through the primitive it is checking.
unsafe impl<L> Sync for Guarded<L> {}
impl<L> Guarded<L> {
    const fn new(lock: L) -> Self {
        Self(lock, UnsafeCell::new(0))
    }
    fn add(&self) {
        unsafe {
            *self.1.get() += 1;
        }
    }
    fn get(&self) -> u32 {
        unsafe { *self.1.get() }
    }
}

struct Args<S> {
    state: *const S,
    id: u32,
    body: fn(&S, u32),
}
extern "C" fn worker<S>(p: *mut c_void) -> *mut c_void {
    let a = unsafe { &*p.cast::<Args<S>>() };
    (a.body)(unsafe { &*a.state }, a.id);
    ptr::null_mut()
}

fn check<S>(state: &S, body: fn(&S, u32)) {
    let mut arg = Args { state, id: 2, body };
    let thread =
        unsafe { __VERIFIER_thread_create(ptr::null(), worker::<S>, (&raw mut arg).cast()) };
    assert!(thread != 0);
    body(state, 1);
    let _ = unsafe { __VERIFIER_thread_join(i64::from(thread)) };
}

fn ordinary<L>(t: &Guarded<L>, with: fn(&L, u32, &dyn Fn())) {
    // No added synchronization of the protected payload.
    check(&(t, with), |(t, with), id| with(&t.0, id, &|| t.add()));
    assert_eq!(t.get(), 2);
}

#[unsafe(no_mangle)]
pub extern "C" fn main() -> i32 {
    let plan = env!("VELC_GENMC_PLAN").as_bytes();
    let mut value = 0;
    for &b in plan {
        value = value * 10 + u32::from(b - b'0');
    }
    kernel::plan(value);
    match env!("VELC_GENMC_CASE") {
        "lock" => ordinary(&Guarded::new(lock::new()), lock::with),
        "stream" => ordinary(&Guarded::new(stream::new()), stream::with),
        "mutex" => {
            static STATE: Guarded<wait::Mutex> = Guarded::new(wait::new());
            ordinary(&STATE, wait::with);
        }
        "retire" => check(&wait::taken(), wait::retire),
        "shared" => {
            static STATE: Guarded<sync::RwLock> = Guarded::new(sync::new(0));
            let t = &STATE;
            check(t, |t, id| {
                sync::lock(&t.0, id == 1);
                if id == 1 {
                    t.add();
                } else {
                    assert!(t.get() <= 1);
                }
                sync::release(&t.0);
            });
            assert_eq!(t.get(), 1);
        }
        "once" => {
            let t = Guarded::new(extra::new_once());
            check(&t, |t, id| {
                if id == 2 {
                    extra::once(&t.0, || {
                        t.add();
                        false
                    });
                }
                extra::once(&t.0, || {
                    t.add();
                    true
                });
                assert!(t.get() > 0);
            });
            assert!(t.get() == 1 || t.get() == 2);
        }
        "cond" => {
            static STATE: Guarded<wait::Pair> = Guarded::new(wait::Pair::new());
            let t = &STATE;
            check(t, |t, id| {
                t.0.lock();
                if id == 1 {
                    t.add();
                    t.0.signal(true);
                    t.0.destroy();
                } else {
                    while t.get() == 0 {
                        let result = t.0.wait_result(true);
                        assert!(matches!(result, 0 | 110 | 125));
                    }
                }
                t.0.unlock();
            });
            assert_eq!(t.get(), 1);
        }
        "barrier" => {
            static STATE: Guarded<extra::Barrier> = Guarded::new(extra::new_barrier(2, false));
            let t = &STATE;
            check(t, |t, id| {
                if id == 1 {
                    t.add();
                }
                let last = extra::join(&t.0);
                assert_eq!(t.get(), 1);
                if last {
                    extra::destroy(&t.0);
                }
            });
            assert!(extra::untouched(&t.0));
        }
        "futex" => {
            use core::sync::atomic::{AtomicU32, Ordering::Release};
            check(&AtomicU32::new(1), |word, id| {
                if id == 1 {
                    assert!(matches!(kernel::wait(word, 1), 0 | 11));
                } else {
                    word.store(0, Release);
                    kernel::wake(ptr::from_ref(word).addr(), 1);
                }
            });
        }
        "sem" => {
            static STATE: Guarded<sem::Sem> = Guarded::new(sem::new());
            let t = &STATE;
            check(t, |t, id| {
                if id == 1 {
                    t.add();
                    sem::put(&t.0);
                } else {
                    sem::take_one(&t.0);
                    assert_eq!(t.get(), 1);
                }
            });
            assert_eq!(sem::tokens(&t.0), 0);
        }
        _ => unreachable!(),
    }
    0
}
