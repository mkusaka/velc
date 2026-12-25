//! Runs the shipped locks under loom, which tries every order of the threads'
//! steps and every value that the C11 memory model lets a load return.
//! `verification/orders.py` makes the files in `velc/` from the sources.
//!
//! A forgotten thread is a deadlock, and two owners at a time are a data race
//! on `Guarded`, which loom reports; it also reports an owner that may not see
//! what the last one wrote. Loom treats SeqCst operations as AcqRel, so
//! nothing here depends on a total order of them.
#![allow(dead_code, unused_imports, unused_mut)]
use loom::{cell::UnsafeCell, sync::Arc, thread};

/// The futex calls. The kernel compares the latest value and queues the thread
/// in one step.
mod kernel {
    use loom::sync::{Arc, Mutex, Notify, atomic::{AtomicI32, AtomicU32, Ordering::Relaxed}};
    loom::lazy_static! {
        /// Whether there was a signal, and who sleeps where.
        static ref QUEUE: Mutex<(bool, Vec<(usize, Arc<Notify>)>)> = Mutex::new((false, Vec::new()));
    }
    fn sleep(address: usize, same: impl Fn() -> bool) -> i32 {
        let me = Arc::new(Notify::new());
        {
            let mut queue = QUEUE.lock().unwrap();
            if !same() {
                return 11;
            }
            queue.1.push((address, me.clone()));
        }
        loop {
            // This may return without a reason. The first time in a run it stands
            // for a signal: the kernel takes the thread out of the queue.
            me.wait();
            let mut queue = QUEUE.lock().unwrap();
            let Some(i) = queue.1.iter().position(|w| Arc::ptr_eq(&w.1, &me)) else { return 0 };
            if !core::mem::replace(&mut queue.0, true) {
                queue.1.remove(i);
                return 4;
            }
        }
    }
    pub fn wait(a: &AtomicU32, value: u32) -> i32 {
        // An exchange reads the latest value.
        sleep(core::ptr::from_ref(a).addr(), || a.fetch_add(0, Relaxed) == value)
    }
    pub fn wait_signed(a: &AtomicI32, value: i32) -> i32 {
        sleep(core::ptr::from_ref(a).addr(), || a.fetch_add(0, Relaxed) == value)
    }
    pub fn wake(address: usize, count: usize) {
        let mut queue = QUEUE.lock().unwrap();
        for _ in 0..count {
            let Some(i) = queue.1.iter().position(|w| w.0 == address) else { return };
            queue.1.remove(i).1.notify();
        }
    }
}

#[path = "velc/lock.rs"]
mod lock;
#[path = "velc/stream.rs"]
mod stream;
#[path = "velc/wait.rs"]
mod wait;

struct Guarded<L>(L, UnsafeCell<u32>);
// SAFETY: the lock of the test protects the cell; loom checks that.
unsafe impl<L> Sync for Guarded<L> {}
unsafe impl<L> Send for Guarded<L> {}

fn check<L: 'static>(threads: u32, new: fn() -> L, with: fn(&L, u32, &dyn Fn())) {
    let mut model = loom::model::Builder::new();
    model.max_branches = 10_000;
    // More than two threads have too many orders for a complete search.
    model.preemption_bound = [None, Some(4), Some(2)][threads.max(2) as usize - 2];
    let runs = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let seen = runs.clone();
    model.check(move || {
        seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let shared = Arc::new(Guarded(new(), UnsafeCell::new(0)));
        let others: Vec<_> = (1..threads)
            .map(|id| {
                let shared = shared.clone();
                thread::spawn(move || run(&shared, id + 1, with))
            })
            .collect();
        run(&shared, 1, with);
        others.into_iter().for_each(|t| t.join().unwrap());
        run(&shared, 1, |lock, id, inside| with(lock, id, inside));
        // SAFETY: the other threads ended.
        shared.1.with(|n| assert_eq!(unsafe { *n }, threads + 1));
    });
    println!("{} executions", runs.load(std::sync::atomic::Ordering::Relaxed));
}
fn run<L>(shared: &Guarded<L>, id: u32, with: impl Fn(&L, u32, &dyn Fn())) {
    with(&shared.0, id, &|| {
        // SAFETY: the lock is held.
        shared.1.with_mut(|n| unsafe { *n += 1 });
    });
}

fn main() {
    let name = std::env::args().nth(1).expect("a test");
    let (name, threads) = name.split_at(name.len() - 1);
    let threads = threads.parse().unwrap();
    match name {
        "lock" => check(threads, lock::new, lock::with),
        "stream" => check(threads, stream::new, stream::with),
        "mutex" => check(threads, wait::new, wait::with),
        _ => panic!("unknown test"),
    }
}
