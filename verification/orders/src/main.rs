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

/// The futex calls. The kernel compares the value and queues the thread in one
/// step. The value may be older here than in a real kernel, unless a wakeup
/// came before.
mod kernel {
    use loom::sync::{Arc, Mutex, Notify, atomic::{AtomicI32, AtomicU32, Ordering::Relaxed}};
    loom::lazy_static! {
        /// Whether there was a signal, and who sleeps where.
        static ref QUEUE: Mutex<(bool, Vec<(usize, Arc<Notify>)>)> = Mutex::new((false, Vec::new()));
        /// The process of the test has no mapping of the lock any more.
        static ref GONE: AtomicU32 = AtomicU32::new(0);
    }
    /// Whether the handler of the signal has SA_RESTART: the call begins again.
    pub static AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    fn sleep(address: usize, same: impl Fn() -> bool) -> i32 {
        loop {
            match once(address, &same) {
                4 if AGAIN.load(std::sync::atomic::Ordering::Relaxed) => {}
                r => return r,
            }
        }
    }
    fn once(address: usize, same: impl Fn() -> bool) -> i32 {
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
        sleep(core::ptr::from_ref(a).addr(), || a.load(Relaxed) == value)
    }
    pub fn wait_signed(a: &AtomicI32, value: i32) -> i32 {
        sleep(core::ptr::from_ref(a).addr(), || a.load(Relaxed) == value)
    }
    pub fn unmap() {
        let _queue = QUEUE.lock().unwrap();
        GONE.store(1, Relaxed);
    }
    pub fn wake(address: usize, count: usize) {
        let mut queue = QUEUE.lock().unwrap();
        if GONE.load(Relaxed) != 0 {
            return;
        }
        for _ in 0..count {
            let Some(i) = queue.1.iter().position(|w| w.0 == address) else { return };
            queue.1.remove(i).1.notify();
        }
    }
}

#[path = "velc/alloc.rs"]
mod alloc;
#[path = "velc/extra.rs"]
mod extra;
#[path = "velc/lock.rs"]
mod lock;
#[path = "velc/pocket.rs"]
mod pocket;
#[path = "velc/stream.rs"]
mod stream;
#[path = "velc/sync.rs"]
mod sync;
#[path = "velc/wait.rs"]
mod wait;

struct Guarded<L>(L, UnsafeCell<u32>);
// SAFETY: the lock of the test protects the cell; loom checks that.
unsafe impl<L> Sync for Guarded<L> {}
unsafe impl<L> Send for Guarded<L> {}

/// Runs `body` in each thread, with its number, and `end` after all.
fn check<S: Send + Sync + 'static>(threads: u32, new: impl Fn() -> S + Send + Sync + 'static, body: fn(&S, u32), end: fn(&S, u32)) {
    let mut model = loom::model::Builder::new();
    model.max_branches = 10_000;
    // Many threads have too many orders for a complete search.
    model.preemption_bound = std::env::args().nth(2).map(|n| n.parse().unwrap());
    let runs = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let seen = runs.clone();
    model.check(move || {
        seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let shared = Arc::new(new());
        let others: Vec<_> = (2..=threads)
            .map(|id| {
                let shared = shared.clone();
                thread::spawn(move || body(&shared, id))
            })
            .collect();
        body(&shared, 1);
        others.into_iter().for_each(|t| t.join().unwrap());
        end(&shared, threads);
    });
    println!("{} executions", runs.load(std::sync::atomic::Ordering::Relaxed));
}

impl<L> Guarded<L> {
    fn new(lock: L) -> Self {
        Self(lock, UnsafeCell::new(0))
    }
    /// Only the owner of the lock may do this.
    fn add(&self) {
        // SAFETY: loom reports a second thread.
        self.1.with_mut(|n| unsafe { *n += 1 });
    }
    fn get(&self) -> u32 {
        // SAFETY: loom reports a writer.
        self.1.with(|n| unsafe { *n })
    }
}
fn counted<L>(shared: &Guarded<L>, threads: u32) {
    assert_eq!(shared.get(), threads);
}

type Pair = Guarded<wait::Pair>;
fn no_end<S>(_: &S, _: u32) {}
/// The first thread announces an event to all, and the condition ends.
fn broadcast(p: &Pair, id: u32) {
    announce(p, id, false);
}
/// The same while the waiters give up. Then the end of the condition may meet
/// a thread that is about to take itself out of the list.
fn broadcast_timed(p: &Pair, id: u32) {
    announce(p, id, true);
}
fn announce(p: &Pair, id: u32, timed: bool) {
    p.0.lock();
    if id == 1 {
        p.add();
        p.0.signal(true);
        p.0.destroy();
    } else {
        while p.get() == 0 {
            p.0.wait(timed);
        }
    }
    p.0.unlock();
}
/// The second thread may give up, but then it has not taken the only signal
/// from the third one.
fn give_up(p: &Pair, id: u32) {
    p.0.lock();
    if id == 1 {
        p.add();
        p.0.signal(false);
    } else if id == 2 {
        if p.get() == 0 && !p.0.wait(true) {
            p.0.signal(false);
        }
    } else {
        while p.get() == 0 {
            p.0.wait(false);
        }
        // The second thread may still wait: its deadline need not pass here.
        p.0.signal(false);
    }
    p.0.unlock();
}
/// Threads that meet see what the others wrote before, and the one that is
/// told so ends the barrier at once.
fn meet(b: &Guarded<extra::Barrier>, id: u32) {
    if id == 1 {
        b.add();
    }
    let last = extra::join(&b.0);
    assert_eq!(b.get(), 1);
    if last {
        extra::destroy(&b.0);
    }
}

/// Threads of one process meet at a shared barrier, and who returns unmaps it.
fn unmap(b: &extra::Barrier, _: u32) {
    extra::join(b);
    extra::unmap(b);
}
/// The first two threads are one process, which unmaps the lock after both had
/// it. The others belong to another process and must not sleep for ever. They
/// give back nothing that anybody waits for, so `GONE` may count for them too.
fn gone(s: &Guarded<sync::RwLock>, id: u32) {
    sync::lock(&s.0, id < 3);
    let mut all = false;
    if id < 3 {
        s.add();
        all = s.get() == 2;
    }
    sync::release(&s.0);
    if all {
        kernel::unmap();
    }
}

/// Each thread puts away a mapping that it wrote to, and takes one. Loom
/// reports it if two have the same one, or if one may miss what was written.
fn reuse(row: &[alloc::Drawer], start: usize) {
    let add = |p: *mut u8| {
        // SAFETY: never freed, and loom reports a second thread.
        unsafe { (*p.cast::<UnsafeCell<u32>>()).with_mut(|n| *n += 1) };
    };
    let mine = Box::into_raw(Box::new(UnsafeCell::new(0u32))).cast();
    add(mine);
    let scan = || row[start..].iter().chain(&row[..start]);
    if !scan().any(|d| alloc::put(d, mine)) {
        add(mine);
    }
    for d in scan() {
        let found = alloc::take(d);
        if !found.is_null() {
            add(found);
            break;
        }
    }
}
/// Who finds a class sees it as it was written.
fn publish(b: &alloc::Berth, id: u32) {
    if id == 1 {
        let class = Box::leak(Box::new(alloc::Class(UnsafeCell::new(0))));
        // SAFETY: loom reports a second thread.
        class.0.with_mut(|n| unsafe { *n = 7 });
        b.fill(class);
    } else if let Some(class) = b.look() {
        // SAFETY: loom reports a writer.
        assert_eq!(class.0.with(|n| unsafe { *n }), 7);
    }
}

fn main() {
    let name = std::env::args().nth(1).expect("a test");
    let (name, threads) = name.split_at(name.len() - 1);
    let (name, again) = name.strip_prefix("again_").map_or((name, false), |n| (n, true));
    kernel::AGAIN.store(again, std::sync::atomic::Ordering::Relaxed);
    let threads = threads.parse().unwrap();
    match name {
        "lock" => check(threads, || Guarded::new(lock::new()), |s, id| lock::with(&s.0, id, &|| s.add()), counted),
        "stream" => check(threads, || Guarded::new(stream::new()), |s, id| stream::with(&s.0, id, &|| s.add()), counted),
        "depth" => check(threads, stream::new, |s, _| stream::old_depth(s), no_end),
        "spin" => check(threads, || Guarded::new(extra::new_once()), |s, id| extra::spin(&s.0, id, &|| s.add()), counted),
        "mutex" => check(threads, || Guarded::new(wait::new()), |s, id| wait::with(&s.0, id, &|| s.add()), counted),
        "adapter" => check(threads, || Guarded::new(wait::new()), |s, _| wait::adapter(&s.0, &|| s.add()), counted),
        "retire" => check(threads, wait::taken, wait::retire, no_end),
        "named" => check(threads, wait::recursive, wait::named, no_end),
        "robust" => {
            for kind in 0..=2 {
                check(threads, move || Guarded::new(wait::listed(kind)), |s, id| {
                    wait::owner_death(&s.0, id, &|| if id == 1 { s.add() } else { assert_eq!(s.get(), 1) });
                }, no_end);
            }
        }
        "shared" => check(
            threads,
            || Guarded::new(sync::new(0)),
            |s, id| {
                sync::lock(&s.0, id == 1);
                if id == 1 { s.add() } else { s.get(); }
                sync::release(&s.0);
            },
            |s, _| counted(s, 1),
        ),
        // The second thread tries twice; the first time it is cancelled in the function.
        "once" => check(
            threads,
            || Guarded::new(extra::new_once()),
            |s, id| {
                if id == 2 {
                    extra::once(&s.0, || {
                        s.add();
                        false
                    });
                }
                extra::once(&s.0, || {
                    s.add();
                    true
                });
                assert!(s.get() > 0);
            },
            |s, _| assert!(s.get() == 1 || s.get() == 2),
        ),
        "drawer" => check(threads, alloc::new_drawer, |d, _| reuse(std::slice::from_ref(d), 0), no_end),
        "burst" => check(threads, || [alloc::new_drawer(), alloc::new_drawer()], |row, id| reuse(row, usize::from(id == 3)), no_end),
        "berth" => check(threads, alloc::new_berth, publish, no_end),
        "cond" => check(threads, || Guarded::new(wait::Pair::new()), broadcast, no_end),
        "quit" => check(threads, || Guarded::new(wait::Pair::new()), broadcast_timed, no_end),
        "timed" => check(threads, || Guarded::new(wait::Pair::new()), give_up, no_end),
        "barrier" => check(threads, move || Guarded::new(extra::new_barrier(threads, false)), meet, |b, _| assert!(extra::untouched(&b.0))),
        "unmap" => check(threads, move || extra::new_barrier(threads, true), unmap, |b, _| assert!(extra::untouched(b))),
        "gone" => check(threads, || Guarded::new(sync::new(128)), gone, no_end),
        _ => panic!("unknown test"),
    }
}
