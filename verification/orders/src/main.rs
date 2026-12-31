//! Shipped lock bodies from `verification/orders.py`, with test-only atomics,
//! futexes and threads. Loom searches weak orders within its bounds; Shuttle
//! samples sequentially consistent schedules and checks logic, not ordering.
#![allow(dead_code, unused_imports, unused_mut)]
mod backend;
use backend::{cell::UnsafeCell, sync::Arc, thread};

/// The futex calls. The kernel compares the value and queues the thread in one
/// step. The value may be older here than in a real kernel, unless a wakeup
/// came before.
mod kernel {
    use crate::backend::sync::{Arc, Mutex, Notify, atomic::{AtomicI32, AtomicU32, Ordering::Relaxed}};
    struct Sleeper {
        address: usize,
        notify: Arc<Notify>,
        #[cfg(feature = "shuttle")]
        error: Option<Arc<AtomicI32>>,
    }
    crate::backend::lazy_static! {
        /// Whether there was a signal, and who sleeps where.
        static ref QUEUE: Mutex<(bool, Vec<Sleeper>)> = Mutex::new((false, Vec::new()));
        /// The process of the test has no mapping of the lock any more.
        static ref GONE: AtomicU32 = AtomicU32::new(0);
    }
    #[cfg(feature = "shuttle")]
    crate::backend::lazy_static! {
        static ref WOKE: AtomicU32 = AtomicU32::new(0);
    }
    /// Whether the handler of the signal has SA_RESTART: the call begins again.
    pub static AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    fn sleep(address: usize, same: impl Fn() -> bool) -> i32 {
        loop {
            match once(address, &same, false) {
                4 if AGAIN.load(std::sync::atomic::Ordering::Relaxed) => {}
                r => return r,
            }
        }
    }
    fn once(address: usize, same: impl Fn() -> bool, _interruptible: bool) -> i32 {
        let me = Arc::new(Notify::new());
        #[cfg(feature = "shuttle")]
        let error = _interruptible.then(|| Arc::new(AtomicI32::new(0)));
        {
            let mut queue = QUEUE.lock().unwrap();
            if !same() {
                return 11;
            }
            queue.1.push(Sleeper {
                address, notify: me.clone(),
                #[cfg(feature = "shuttle")]
                error: error.clone(),
            });
        }
        loop {
            // This may return without a reason. The first time in a run it stands
            // for a signal: the kernel takes the thread out of the queue.
            me.wait();
            let mut queue = QUEUE.lock().unwrap();
            let Some(i) = queue.1.iter().position(|w| Arc::ptr_eq(&w.notify, &me)) else {
                #[cfg(feature = "shuttle")]
                return error.as_ref().map_or(0, |out| out.load(Relaxed));
                #[cfg(feature = "loom")]
                return 0;
            };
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
    pub fn wait_condition(a: &AtomicU32, value: u32, timed: bool) -> i32 {
        #[cfg(feature = "loom")]
        return match wait(a, value) { 4 if timed => 110, r => r };
        #[cfg(feature = "shuttle")]
        once(core::ptr::from_ref(a).addr(), || a.load(Relaxed) == value, timed)
    }
    /// Only a pending condition wait can time out or be cancelled. If wake
    /// already selected it, it is no longer eligible for an error (F3).
    #[cfg(feature = "shuttle")]
    pub fn interrupt_condition(code: i32) -> bool {
        let mut queue = QUEUE.lock().unwrap();
        let Some(i) = queue.1.iter().position(|w| w.error.is_some()) else { return false };
        let who = queue.1.remove(i);
        who.error.unwrap().store(code, Relaxed);
        who.notify.notify();
        true
    }
    #[cfg(feature = "shuttle")]
    pub fn sleepers() -> usize { QUEUE.lock().unwrap().1.len() }
    #[cfg(feature = "shuttle")]
    pub fn woke() -> bool { WOKE.load(Relaxed) != 0 }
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
            let Some(i) = queue.1.iter().position(|w| w.address == address) else { return };
            #[cfg(feature = "shuttle")]
            WOKE.fetch_add(1, Relaxed);
            queue.1.remove(i).notify.notify();
        }
    }
}

#[path = "velc/alloc.rs"]
mod alloc;
#[path = "velc/ends.rs"]
mod ends;
#[path = "velc/extra.rs"]
mod extra;
#[path = "velc/list.rs"]
mod list;
#[path = "velc/lock.rs"]
mod lock;
// Copied modules cannot each export the macro; its helper still uses the crate root.
pub(crate) use lock::proof::futex::kernel_calls;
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
    let runs = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let seen = runs.clone();
    backend::run(move || {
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
fn counted_rounds<L>(shared: &Guarded<L>, threads: u32) {
    counted(shared, threads * backend::rounds());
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

#[cfg(feature = "shuttle")]
fn rounds(b: &Guarded<extra::Barrier>, id: u32) {
    for round in 1..=backend::rounds() {
        if id == 1 { b.add(); }
        extra::join(&b.0);
        assert_eq!(b.get(), round, "assertion: wrong barrier round");
        extra::join(&b.0);
    }
}

#[cfg(feature = "shuttle")]
fn fork(s: &Guarded<lock::Lock>, id: u32) {
    if id == 1 {
        s.0.close();
        let before = s.get();
        // Model the private fork copy: it has its own address and no sleepers.
        let child = Guarded(lock::fork_copy(&s.0), UnsafeCell::new(before));
        unsafe { child.0.reopen(); }
        assert!(!child.0.held(), "assertion: child lock was not reopened");
        lock::with(&child.0, id, &|| child.add());
        assert_eq!(child.get(), before + 1);
        assert!(s.0.held());
        assert_eq!(s.get(), before);
        unsafe { s.0.reopen(); }
    }
    for _ in 0..backend::rounds() {
        lock::with(&s.0, id, &|| s.add());
    }
}

#[cfg(feature = "shuttle")]
struct MutexBurst(Guarded<wait::Mutex>, backend::sync::atomic::AtomicBool, u32);

#[cfg(feature = "shuttle")]
fn mutex_burst(s: &MutexBurst, id: u32) {
    use backend::sync::atomic::Ordering::Relaxed;
    if id == 1 {
        wait::with(&s.0.0, id, &|| {
            s.1.store(true, Relaxed);
            // Admit all peers to the queue before the first unlock. The
            // dropped-wake control then strands a sleeper, not a spinner.
            while kernel::sleepers() != (s.2 - 1) as usize { thread::yield_now(); }
            s.0.add();
        });
        assert!(kernel::woke(), "assertion: mutex release lost its wake");
    } else {
        while !s.1.load(Relaxed) { thread::yield_now(); }
    }
    for _ in u32::from(id == 1)..backend::rounds() {
        wait::with(&s.0.0, id, &|| s.0.add());
    }
}

#[cfg(feature = "shuttle")]
struct Interrupts(Pair, backend::sync::atomic::AtomicU32);

#[cfg(feature = "shuttle")]
fn interrupt(s: &Interrupts, id: u32) {
    use backend::sync::atomic::Ordering::Relaxed;
    wait::Pair::set_thread(id);
    let p = &s.0;
    if id == 1 {
        // A queued wait, not an already completed call, receives each error.
        for code in [125, 110] {
            while !kernel::interrupt_condition(code) { thread::yield_now(); }
        }
        // Do not race broadcast with the two results: when signaled first,
        // the real condition is allowed to suppress the error.
        while s.1.load(Relaxed) != 3 { thread::yield_now(); }
        p.0.lock();
        p.add();
        p.0.signal(true);
        p.0.destroy();
    } else if id <= 3 {
        p.0.lock();
        let result = p.0.wait_result(true);
        assert!(matches!(result, 110 | 125), "assertion: lost condition error");
        p.0.assert_owned();
        let bit = if result == 125 { 1 } else { 2 };
        assert_eq!(s.1.fetch_or(bit, Relaxed) & bit, 0, "assertion: duplicate condition error");
    } else {
        p.0.lock();
        while p.get() == 0 { p.0.wait(false); }
    }
    p.0.unlock();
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
        "lock" => check(threads, || Guarded::new(lock::new()), |s, id| {
            for _ in 0..backend::rounds() { lock::with(&s.0, id, &|| s.add()); }
        }, counted_rounds),
        "list" => check(threads, || Guarded::new(list::new()), |s, _| {
            for _ in 0..backend::rounds() { list::with(&s.0, &|| s.add()); }
        }, counted_rounds),
        "ends" => check(threads, ends::new, ends::leave, no_end),
        "stream" => check(threads, || Guarded::new(stream::new()), |s, id| {
            for _ in 0..backend::rounds() { stream::with(&s.0, id, &|| s.add()); }
        }, counted_rounds),
        "depth" => check(threads, stream::new, |s, _| stream::old_depth(s), no_end),
        "spin" => check(threads, || Guarded::new(extra::new_once()), |s, id| extra::spin(&s.0, id, &|| s.add()), counted),
        #[cfg(feature = "loom")]
        "mutex" => check(threads, || Guarded::new(wait::new()), |s, id| wait::with(&s.0, id, &|| s.add()), counted),
        #[cfg(feature = "shuttle")]
        "mutex" => check(threads, move || MutexBurst(Guarded::new(wait::new()), backend::sync::atomic::AtomicBool::new(false), threads),
            mutex_burst, |s, threads| counted_rounds(&s.0, threads)),
        #[cfg(feature = "shuttle")]
        "fork" => check(threads, || Guarded::new(lock::new()), fork, counted_rounds),
        #[cfg(feature = "shuttle")]
        "interrupt" => check(threads, || Interrupts(Guarded::new(wait::Pair::new_checked()), backend::sync::atomic::AtomicU32::new(0)),
            interrupt, |s, _| assert_eq!(s.1.load(backend::sync::atomic::Ordering::Relaxed), 3,
                                       "assertion: lost condition error")),
        #[cfg(feature = "shuttle")]
        "rounds" => check(threads, move || Guarded::new(extra::new_barrier(threads, false)), rounds, no_end),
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
                for _ in 0..backend::rounds() {
                    sync::lock(&s.0, id == 1);
                    if id == 1 { s.add() } else { s.get(); }
                    sync::release(&s.0);
                }
            },
            |s, _| counted(s, backend::rounds()),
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
