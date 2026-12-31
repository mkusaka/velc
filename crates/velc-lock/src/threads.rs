//! The list of the threads of the process, for a change that each of them has
//! to make (`velc-setxid`) and for one in the record of each (`pthread_key_delete`).
//! `pthread_create` adds a thread, `pthread_exit` takes it
//! out, and neither goes on while such a change holds the lock. The first
//! thread is there since the first `pthread_create`.
//!
//! With it stand the number of the threads and the mode, which says whether there may be more
//! than one. Their fields are private, so each step on them is a function of this file.
use super::alone::Alone;
use core::{
    marker::PhantomData,
    sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering::*},
};
use velc_base::gate::raw;
use vstd::prelude::*;

// Offsets in the thread record of `velc-thread`.
pub const TID: usize = 48;
pub const NEXT: usize = 296;
pub const BACK: usize = 312;

pub static LIST: List = List {
    word: AtomicU32::new(0),
    first: AtomicUsize::new(0),
};
/// The threads that did not end yet.
pub static LIVE: Live = Live(AtomicU32::new(1));

/// The records of the threads, and the lock for them. The lowest bit of the word says that a thread
/// has the lock, the others count the threads that wait. The lock stands first, because the exclusive
/// instructions of AArch64 take no offset.
#[repr(C)]
pub struct List {
    word: AtomicU32,
    first: AtomicUsize,
}
/// The list, which this thread has locked until this goes. Who has it has every signal blocked, or
/// every one but 34, which only a holder of the lock sends.
#[must_use]
pub struct Held<'a>(&'a List, PhantomData<*mut ()>);
/// The record of a thread in the list, as long as the list stays locked and nobody leaves it.
#[derive(Clone, Copy)]
pub struct Record<'a>(usize, PhantomData<&'a ()>);
/// The records from the first one on.
pub struct Records<'a>(usize, PhantomData<&'a ()>);

#[inline]
fn call(n: usize, a: [usize; 6]) {
    // SAFETY: the calls below read static words or live locals.
    unsafe { raw(n, a) };
}
#[inline]
fn mask(all: u64) {
    call(14, [2, (&raw const all).expose_provenance(), 0, 8, 0, 0]);
}
/// A link of a thread record. Who reads or writes it promises that the memory is there.
#[inline]
fn link(record: usize, at: usize) -> *mut usize {
    core::ptr::with_exposed_provenance_mut(record + at)
}

impl List {
    /// The caller has every signal blocked, or every one but 34. While it waits, signal 34 can come: the
    /// holder may need this thread.
    ///
    /// Each release wakes a thread as long as one waits, also when a newcomer had the lock since the last
    /// wakeup. With a mark that the first release takes away there is one wakeup at a time, and on a
    /// busy machine threads that end wait for it longer than new ones take to come.
    #[inline]
    pub fn lock(&'static self) -> Held<'static> {
        if self.word.fetch_or(1, Acquire) & 1 != 0 {
            mask(!(1 << 33));
            self.word.fetch_add(2, Relaxed);
            loop {
                let seen = self.word.fetch_or(1, Acquire);
                if seen & 1 == 0 {
                    break;
                }
                call(
                    202,
                    [
                        self.word.as_ptr().expose_provenance(),
                        128,
                        seen as usize,
                        0,
                        0,
                        0,
                    ],
                );
            }
            self.word.fetch_sub(2, Relaxed);
            mask(u64::MAX);
        }
        Held(self, PhantomData)
    }

    /// Is the caller the only thread, which was never in the list? The answer needs no lock: only the
    /// thread that calls can make an empty list not empty, since it is alone while the list is
    /// empty. After a creation that failed the list can have the only thread in it; then this says
    /// no, and the caller takes the lock for nothing.
    #[inline]
    pub fn is_empty_for_the_only_thread(&self) -> bool {
        self.first.load(Relaxed) == 0
    }
}

impl Drop for Held<'_> {
    #[inline]
    fn drop(&mut self) {
        if self.0.word.fetch_sub(1, Release) != 1 {
            call(
                202,
                [self.0.word.as_ptr().expose_provenance(), 129, 1, 0, 0, 0],
            );
        }
    }
}

impl Held<'_> {
    /// # Safety
    /// This is the address of a record of `velc-thread`, which is not in the list and stays until
    /// `remove`.
    #[inline]
    pub unsafe fn insert(&mut self, record: usize) {
        let next = self.0.first.load(Relaxed);
        // SAFETY: as promised, for this record and for each in the list.
        unsafe {
            link(record, NEXT).write(next);
            link(record, BACK).write(0);
            if next != 0 {
                link(next, BACK).write(record);
            }
        }
        self.0.first.store(record, Relaxed);
    }

    /// # Safety
    /// The record is in the list.
    #[inline]
    pub unsafe fn remove(&mut self, record: usize) {
        // SAFETY: as promised here and to `insert`.
        unsafe {
            let (next, back) = (link(record, NEXT).read(), link(record, BACK).read());
            if next != 0 {
                link(next, BACK).write(back);
            }
            if back != 0 {
                link(back, NEXT).write(next);
            } else {
                self.0.first.store(next, Relaxed);
            }
        }
    }

    #[inline]
    pub fn records(&self) -> Records<'_> {
        Records(self.0.first.load(Relaxed), PhantomData)
    }
}

impl<'a> Iterator for Records<'a> {
    type Item = Record<'a>;
    #[inline]
    fn next(&mut self) -> Option<Record<'a>> {
        let at = self.0;
        if at == 0 {
            return None;
        }
        // SAFETY: a record in the list stays, as promised to `insert`.
        self.0 = unsafe { link(at, NEXT).read() };
        Some(Record(at, PhantomData))
    }
}

impl Record<'_> {
    #[inline]
    pub fn address(self) -> usize {
        self.0
    }

    /// The number of the thread for the kernel.
    #[inline]
    pub fn tid(self) -> i32 {
        // SAFETY: a record in the list stays. This word of it is only used as an atomic one while others can see it.
        unsafe { (*link(self.0, TID).cast::<AtomicI32>()).load(Relaxed) }
    }
}

/// How many threads did not end yet.
pub struct Live(AtomicU32);
impl Live {
    /// One more, unless the number is full.
    #[inline]
    pub fn join(&self) -> bool {
        self.0
            .try_update(AcqRel, Acquire, |n| n.checked_add(1))
            .is_ok()
    }

    /// One less, unless the caller is the last one.
    #[inline]
    pub fn leave(&self) -> bool {
        self.0
            .try_update(AcqRel, Acquire, |n| (n != 1).then(|| n - 1))
            .is_ok()
    }

    /// The thread of a `join` does not begin.
    #[inline]
    pub fn undo(&self) {
        self.0.fetch_sub(1, AcqRel);
    }

    #[inline]
    pub fn number(&self) -> usize {
        self.0.load(Acquire) as usize
    }
}

verus! {
const ONE: u32 = 0;
const CHANGE: u32 = 1;
const THREADED: u32 = 2;

/// Whether thread creation may have published peers in this process.
pub struct Mode(AtomicU32);

pub exec static MODE: Mode
    ensures true,
{
    Mode(AtomicU32::new(ONE))
}

/// A snapshot of the mode read by one thread. It is not a loan of memory and
/// does not prevent reentry or publication of a peer after the read (M10, B13).
pub tracked struct ModeSample {
    #[allow(dead_code)] // Read by proofs.
    ghost word: u32,
    thread: PhantomData<*mut ()>,
}

impl ModeSample {
    #[inline(always)]
    pub closed spec fn unthreaded(self) -> bool { self.word != THREADED }
}

impl Mode {
    /// The observation made by exactly the load that decides the branch.
    #[inline(always)]
    pub fn sample(&self) -> (r: (bool, Tracked<ModeSample>))
        ensures r.1@.unthreaded() == !r.0,
    {
        let word = self.0.load(Relaxed);
        (word == THREADED, Tracked(ModeSample { word, thread: PhantomData }))
    }

    /// Threads may exist, from the first creation of one on, except in a child of fork.
    #[inline(always)]
    pub fn threaded(&self) -> bool {
        self.sample().0
    }
}
}

impl Mode {
    /// `pthread_create`: from now on there may be threads. Waits for the end of a change that the only
    /// thread makes. Says whether this is the first time.
    #[inline]
    pub fn begin_threads(&self) -> bool {
        loop {
            match self.0.compare_exchange(ONE, THREADED, AcqRel, Acquire) {
                Ok(_) => return true,
                Err(THREADED) => return false,
                Err(_) => core::hint::spin_loop(),
            }
        }
    }

    /// `setuid` and its like: while this is so there is one task, and no other can be created until
    /// `end_change`. False if there may be threads.
    #[inline]
    pub fn begin_change(&self) -> bool {
        loop {
            match self.0.compare_exchange(ONE, CHANGE, AcqRel, Acquire) {
                Ok(_) => return true,
                Err(CHANGE) => core::hint::spin_loop(),
                Err(_) => return false,
            }
        }
    }

    /// Only after `begin_change` said yes.
    #[inline]
    pub fn end_change(&self) {
        self.0.store(ONE, Release);
    }
}

/// The first values again, for the start of a program and the child of a fork.
///
/// # Safety
/// No `Held` exists that is used later on: one that the thread had in the parent is forgotten.
#[inline(always)]
pub unsafe fn reset(alone: &mut Alone) {
    let _ = alone;
    LIST.word.store(0, Relaxed);
    LIST.first.store(0, Relaxed);
    LIVE.0.store(1, SeqCst);
    MODE.0.store(ONE, Release);
}
