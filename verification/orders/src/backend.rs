//! The extracted operations use the selected scheduler's atomics and threads.
#[cfg(feature = "loom")]
pub use loom::{cell, lazy_static, sync, thread, thread_local};
#[cfg(feature = "shuttle")]
pub use shuttle::{lazy_static, thread, thread_local};

#[cfg(feature = "shuttle")]
pub mod sync {
    pub use shuttle::sync::{Arc, Mutex, atomic};

    pub struct Notify(shuttle::thread::Thread);
    impl Notify {
        pub fn new() -> Self {
            Self(shuttle::thread::current())
        }
        pub fn wait(&self) {
            shuttle::thread::park();
        }
        pub fn notify(&self) {
            self.0.unpark();
        }
    }
}

#[cfg(feature = "shuttle")]
pub mod cell {
    use shuttle::sync::RwLock;

    // Fail rather than block when the object under test admits incompatible
    // accesses. The instrumentation cannot check publication under weak orders.
    pub struct UnsafeCell<T>(RwLock<T>);
    impl<T> UnsafeCell<T> {
        pub fn new(value: T) -> Self {
            Self(RwLock::new(value))
        }
        pub fn with<R>(&self, use_: impl FnOnce(*const T) -> R) -> R {
            let guard = self.0.try_read().expect("assertion: overlapping access");
            use_(&*guard)
        }
        pub fn with_mut<R>(&self, use_: impl FnOnce(*mut T) -> R) -> R {
            let mut guard = self.0.try_write().expect("assertion: overlapping access");
            use_(&mut *guard)
        }
    }
}

#[cfg(feature = "loom")]
pub fn run(body: impl Fn() + Send + Sync + 'static) {
    let mut model = loom::model::Builder::new();
    model.max_branches = 10_000;
    model.preemption_bound = std::env::args().nth(2).map(|n| n.parse().unwrap());
    model.check(body);
}

#[cfg(feature = "shuttle")]
pub fn run(body: impl Fn() + Send + Sync + 'static) {
    use shuttle::{
        Config, MaxSteps, Runner,
        scheduler::{PctScheduler, RandomScheduler},
    };
    let mut args = std::env::args().skip(2);
    let schedule = args.next().expect("scheduler");
    let iterations = args.next().expect("iterations").parse().unwrap();
    let seed = args.next().expect("seed").parse().unwrap();
    let mut config = Config::default();
    config.max_steps = MaxSteps::FailAfter(40_000);
    match schedule.as_str() {
        "pct" => Runner::new(PctScheduler::new_from_seed(seed, 5, iterations), config).run(body),
        "random" => Runner::new(RandomScheduler::new_from_seed(seed, iterations), config).run(body),
        _ => panic!("unknown scheduler"),
    };
}

#[cfg(feature = "loom")]
pub fn rounds() -> u32 {
    1
}
#[cfg(feature = "shuttle")]
pub fn rounds() -> u32 {
    32
}
