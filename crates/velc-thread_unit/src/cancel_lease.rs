//! Bounded opt-in lifetime registry. It owns no thread, storage, or mapping.
//! Only the current running worker may publish its own distinct ticket.
use super::{JOINABLE, Thread, block, current, restore};
use core::{
    arch::global_asm,
    cell::UnsafeCell,
    ptr,
    sync::atomic::{AtomicU32, Ordering::*},
};
use velc_lock::sleeping::Lock;
use vstd::prelude::*;

const NO_THREAD: i32 = -3;

unsafe extern "C" {
    static __velc_cancel_lease_fork_child: AtomicU32;
}

global_asm!(
    ".hidden __velc_cancel_lease_self",
    ".hidden __velc_cancel_request_ticket",
);

const EMPTY: Entry = Entry {
    ticket: 0,
    worker: 0,
};
struct Registry {
    next: u64,
    entries: [Entry; CAPACITY],
}
struct Shared(UnsafeCell<Registry>);
// SAFETY: only with_guard accesses this cell; the process-private lock
// serializes all callers, with signals blocked before acquiring it.
unsafe impl Sync for Shared {}
static DATA: Shared = Shared(UnsafeCell::new(Registry {
    next: 1,
    entries: [EMPTY; CAPACITY],
}));
static LOCK: Lock = Lock::new();

verus! {
const CAPACITY: usize = 16;
#[derive(Clone, Copy)]
struct Entry {
    ticket: u64,
    worker: usize,
}

#[inline(always)]
fn issue(next: u64) -> (r: Option<(u64, u64)>)
    ensures r.is_some() == (0 < next && next < u64::MAX),
            r.is_some() ==> r.unwrap().0 == next && r.unwrap().1 as int == next as int + 1,
{
    if next == 0 || next == u64::MAX { None } else { Some((next, next + 1)) }
}

#[inline(always)]
fn eligible(gate: i32, phase: i32) -> (r: bool)
    ensures r == ((gate == 1 || gate == 5) && phase == JOINABLE)
{
    (gate == 1 || gate == 5) && phase == JOINABLE
}

#[inline(always)]
fn find(entries: &[Entry; CAPACITY], key: u64, by_ticket: bool) -> (out: Option<usize>)
    ensures
        out.is_some() ==> out.unwrap() < CAPACITY,
        out.is_some() ==> selected(entries@[out.unwrap() as int], key, by_ticket),
        forall |i:int| 0 <= i < (if out.is_some() { out.unwrap() as int } else { CAPACITY as int })
            ==> !#[trigger] selected(entries@[i], key, by_ticket),
{
    let mut i = 0usize;
    while i < CAPACITY
        invariant
            i <= CAPACITY,
            forall |k:int| 0 <= k < i ==> !#[trigger] selected(entries@[k], key, by_ticket),
        decreases CAPACITY - i,
    {
        let entry = entries[i];
        if if by_ticket { key != 0 && entry.ticket == key && entry.worker != 0 }
           else { entry.worker as u64 == key } {
            return Some(i);
        }
        i += 1;
    }
    None
}

spec fn selected(entry: Entry, key: u64, by_ticket: bool) -> bool {
    if by_ticket { key != 0 && entry.ticket == key && entry.worker != 0 }
    else { entry.worker as u64 == key }
}

spec fn retired(e: Entry, worker: usize, r: Entry) -> bool {
    if worker != 0 && e.worker == worker {
        r.ticket == 0 && r.worker == 0
    } else {
        r.ticket == e.ticket && r.worker == e.worker
    }
}

#[inline(always)]
fn retire_slot(e: Entry, worker: usize) -> (r: Entry)
    ensures retired(e, worker, r)
{
    if worker != 0 && e.worker == worker { Entry { ticket: 0, worker: 0 } } else { e }
}

#[inline(always)]
fn retire_entries(entries: &mut [Entry], worker: usize)
    ensures
        final(entries).len() == old(entries).len(),
        forall |j: int| 0 <= j < old(entries).len()
            ==> retired(old(entries)@[j], worker, #[trigger] final(entries)@[j]),
{
    let ghost before = entries@;
    let mut i = 0;
    while i < entries.len()
        invariant
            i <= entries.len(), entries.len() == before.len(),
            forall |j: int| 0 <= j < entries.len() ==> if j < i {
                retired(before[j], worker, #[trigger] entries@[j])
            } else {
                entries@[j] == before[j]
            },
        decreases entries.len() - i,
    {
        let entry = entries[i];
        if worker != 0 && entry.worker == worker {
            entries[i] = retire_slot(entry, worker);
        }
        i += 1;
    }
}

#[inline(always)]
fn can_lock(child: u32) -> (r: bool)
    ensures r == (child == 0)
{
    child == 0
}
}

// No calls into user code or allocator while holding this guard.
// Only fork's known child path ever sets the veto, with signals blocked;
// its inherited UnsafeCell contents and lock must not be read or reset.
enum CannotLock {
    ForkChild,
    SignalMask(i32),
}
fn with_guard<T>(f: impl FnOnce(&mut Registry) -> T) -> Result<T, CannotLock> {
    if !can_lock(unsafe { __velc_cancel_lease_fork_child.load(Acquire) }) {
        return Err(CannotLock::ForkChild);
    }
    let mut old = 0;
    let status = block(&raw mut old);
    if status != 0 {
        return Err(CannotLock::SignalMask(status));
    }
    let guard = LOCK.guard();
    let value = f(unsafe { &mut *DATA.0.get() });
    drop(guard);
    restore(old);
    Ok(value)
}

#[unsafe(no_mangle)]
extern "C" fn __velc_cancel_lease_self() -> u64 {
    let worker = current();
    with_guard(|data| {
        // SAFETY: FS supplies our own always-live TCB.
        let gate = unsafe { &(*worker).gate };
        let phase = unsafe { (*worker).phase.load(Acquire) };
        if !eligible(gate.load(Acquire), phase) {
            return 0;
        }
        let worker = worker.expose_provenance();
        if let Some(i) = find(&data.entries, worker as u64, false) {
            return data.entries.get(i).map_or(0, |slot| slot.ticket);
        }
        let Some(i) = find(&data.entries, 0, false) else {
            return 0;
        };
        let Some((ticket, next)) = issue(data.next) else {
            return 0;
        };
        let Some(slot) = data.entries.get_mut(i) else {
            unsafe { super::_Exit(127) }
        };
        *slot = Entry { ticket, worker };
        data.next = next;
        gate.store(5, Release);
        ticket
    })
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
extern "C" fn __velc_cancel_request_ticket(ticket: u64) -> i32 {
    if ticket == 0 {
        return NO_THREAD;
    }
    super::cancel_modes::arm_exit();
    with_guard(|data| {
        let Some(slot) = find(&data.entries, ticket, true).and_then(|i| data.entries.get(i)) else {
            return NO_THREAD;
        };
        // SAFETY: the address comes only from a live self-registration;
        // exit retires under this lock before it can publish completion or
        // start a detached self-unmap. The caller's token is never an address.
        let worker = ptr::with_exposed_provenance::<Thread>(slot.worker);
        unsafe {
            if !eligible((*worker).gate.load(Acquire), (*worker).phase.load(Acquire)) {
                return NO_THREAD;
            }
            i32::from(
                (*worker)
                    .cancel
                    .pending
                    .compare_exchange(0, 1, AcqRel, Acquire)
                    .is_ok(),
            )
        }
    })
    .unwrap_or_else(|e| match e {
        CannotLock::ForkChild => NO_THREAD,
        CannotLock::SignalMask(status) => -status,
    })
}

pub(super) fn retire_self() -> *mut Thread {
    let worker = current();
    // SAFETY: current TCB; gate is no longer used by the startup handshake
    // after the thread enters the user callback. Close before user cleanup.
    let entered = unsafe { (*worker).gate.swap(4, AcqRel) == 5 };
    if !entered {
        return worker;
    }
    // Keep the scan as a loop, without a call or addressable temporary under LOCK.
    let count = core::hint::black_box(CAPACITY).min(CAPACITY);
    match with_guard(|data| {
        retire_entries(&mut data.entries[..count], worker.addr());
    }) {
        Ok(()) | Err(CannotLock::ForkChild) => {}
        // Cannot allow an outstanding publication to outlive a mapping.
        Err(_) => unsafe { super::_Exit(127) },
    }
    worker
}
