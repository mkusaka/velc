#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::c_void,
    mem, ptr,
    sync::atomic::{AtomicPtr, AtomicU32, Ordering::*},
};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::gate;
use velc_lock::{
    locked::{Locked, Rule},
    threads::LIST,
};
use vstd::prelude::*;

pub type Key = u32;
pub type Dtor = unsafe extern "C" fn(*mut c_void);
const KEYS: usize = 128;
const ROUNDS: usize = 4;

verus! {
const EINVAL: i32 = 22;

fn find_free(live: &[bool; 128], first: usize) -> (r: Option<usize>)
    requires first < 128
    ensures
        r.is_some() ==> r.unwrap() < 128 && !live[r.unwrap() as int],
        r.is_none() ==> forall |j: int| 0 <= j < 128 ==> #[trigger] live[j],
        r.is_some() && r.unwrap() >= first ==> forall |j: int| first <= j < r.unwrap() ==> #[trigger] live[j],
        r.is_some() && r.unwrap() < first ==> forall |j: int| (0 <= j < r.unwrap() || first <= j < 128) ==> #[trigger] live[j],
{
    let mut i = first;
    while i < 128
        invariant first <= i <= 128, first < 128,
            forall |j: int| first <= j < i ==> #[trigger] live[j],
        decreases 128 - i
    {
        if !live[i] { return Some(i); }
        i += 1;
    }
    i = 0;
    while i < first && i < 128
        invariant i <= first < 128,
            forall |j: int| 0 <= j < i ==> #[trigger] live[j],
            forall |j: int| first <= j < 128 ==> #[trigger] live[j],
        decreases first - i
    {
        if !live[i] { return Some(i); }
        i += 1;
    }
    None
}

fn key_index(k: u32) -> (r: Option<usize>)
    ensures r.is_some() <==> k < 128, r.is_some() ==> r.unwrap() == k && r.unwrap() < 128
{ if k < 128 { Some(k as usize) } else { None } }

fn slot_offset(index: usize) -> (r: usize)
    requires index < 128
    ensures r == index * 8, r + 8 <= 1024, r % 8 == 0
{ assert((index * 8) % 8 == 0) by (nonlinear_arith);
  index * 8 }

fn keep_round(round: usize, used: bool) -> (r: bool)
    ensures r <==> round < 4 && used
{ round < 4 && used }

/// The keys of the process.
struct Table {
    next: usize,
    live: [bool; 128],
}

impl Rule for Table {
    #[inline(always)]
    closed spec fn good(self) -> bool { self.next < 128 }
}

/// The value that the calling thread has for a key. Its signal handlers use it too,
/// and the thread that deletes the key makes it null.
#[verifier::external_body]
struct Place(&'static AtomicPtr<u8>);

#[verifier::external_body]
#[inline(always)]
fn place(i: usize) -> Place
    requires i < 128,
{
    // SAFETY: a thread has its own record as long as it runs, and no `Place` leaves the thread.
    Place(unsafe { slot(record(), i) })
}

impl Place {
    #[verifier::external_body]
    #[inline(always)]
    fn value(&self) -> *mut u8 { self.0.load(Relaxed) }

    #[verifier::external_body]
    #[inline(always)]
    fn set_value(&self, value: *mut u8) { self.0.store(value, Relaxed) }

    /// What the slot has, which is null from now on. What the thread reads next it reads later.
    #[verifier::external_body]
    #[inline(always)]
    fn empty(&self) -> *mut u8 { self.0.swap(ptr::null_mut(), Acquire) }
}

/// The word of the record that musl calls tsd_used: `pthread_setspecific` put a value
/// into a slot of this thread since the last round began. Only the thread and its signal
/// handlers use it, and a new record has zero there.
#[verifier::external_body]
#[inline(always)]
fn mark() {
    // SAFETY: a thread has its own record.
    unsafe { used(record()) }.store(1, Relaxed)
}

/// Whether the mark was there, which it is not from now on. The slots are read later:
/// a handler that sets a value after this look leaves a new mark.
#[verifier::external_body]
#[inline(always)]
fn marked() -> bool {
    // SAFETY: a thread has its own record.
    unsafe { used(record()) }.swap(0, Acquire) != 0
}

/// What the end of a thread needs of a key and reads without the lock: the function for its
/// values, or null, and how often the key was deleted. Only the owner of the lock writes here.
#[verifier::external_body]
struct End { dtor: AtomicPtr<u8>, deleted: AtomicU32 }

#[verifier::external_body]
#[inline(always)]
fn end(i: usize) -> &'static End
    requires i < 128,
{
    // SAFETY: the contract is the bound.
    unsafe { ENDS.get_unchecked(i) }
}

impl End {
    #[verifier::external_body]
    #[inline(always)]
    fn deletions(&self) -> u32 { self.deleted.load(Acquire) }

    #[verifier::external_body]
    #[inline(always)]
    fn function(&self) -> *mut u8 { self.dtor.load(Acquire) }

    /// Who sees the function of a new key sees that the old one was deleted.
    #[verifier::external_body]
    #[inline(always)]
    fn open(&self, dtor: *mut u8) { self.dtor.store(dtor, Release) }

    /// Who sees that the key was deleted does not see its old function.
    #[verifier::external_body]
    #[inline(always)]
    fn close(&self) {
        self.dtor.store(ptr::null_mut(), Relaxed);
        self.deleted.fetch_add(1, Release);
    }
}

/// Make the value of a key null in every thread.
#[verifier::external_body]
#[inline(always)]
fn forget(i: usize)
    requires i < 128,
{
    forget_everywhere(i)
}

/// A new key, or none if all are in use.
#[inline(always)]
fn make(state: &Locked<Table>, dtor: *mut u8) -> (r: Option<Key>)
    ensures r matches Some(key) ==> key < 128,
{
    let mut held = state.enter();
    let table = held.state_mut();
    let mut made = None;
    if let Some(i) = find_free(&table.live, table.next) {
        table.live[i] = true;
        end(i).open(dtor);
        table.next = i;
        made = Some(i as Key);
    }
    held.leave();
    made
}

/// The values go before the key is free for a new use.
#[inline(always)]
fn retire(state: &Locked<Table>, key: Key) -> (r: i32)
    ensures key < 128 ==> r == 0, key >= 128 ==> r == EINVAL,
{
    let Some(i) = key_index(key) else {
        return EINVAL;
    };
    let mut held = state.enter();
    let table = held.state_mut();
    forget(i);
    end(i).close();
    table.live[i] = false;
    held.leave();
    0
}

/// As in musl, nobody looks whether the key is in use: a program that uses another
/// one finds what it put there. A key that no table has is refused.
#[inline(always)]
fn look(key: Key) -> *mut u8 {
    match key_index(key) {
        Some(i) => place(i).value(),
        None => ptr::null_mut(),
    }
}

#[inline(always)]
fn keep(key: Key, value: *mut u8) -> (r: i32)
    ensures key < 128 ==> r == 0, key >= 128 ==> r == EINVAL,
{
    let Some(i) = key_index(key) else {
        return EINVAL;
    };
    // As musl, which does not write the value that is there already.
    if place(i).value().addr() != value.addr() {
        place(i).set_value(value);
        mark();
    }
    0
}

/// Empty a slot of this thread. What it had is for the function of its key.
///
/// This takes no lock: threads that end would wait for it while others create and delete
/// keys, and new ones could come faster than these go. If no deletion of the key ended
/// between the two looks at their number, the function is that of the key which the value
/// belongs to, also if a handler put it there meanwhile. If one did, the thread drops the
/// value, as if the deletion had come first. The number has 32 bits: it would miss
/// any positive multiple of 2^32 deletions of the key between the two looks.
#[inline(always)]
fn take(i: usize) -> (r: Option<(*mut u8, *mut u8)>)
    requires i < 128,
    ensures r matches Some((dtor, value)) ==> dtor@.addr != 0 && value@.addr != 0,
{
    let place = place(i);
    if place.value().addr() == 0 {
        return None;
    }
    let end = end(i);
    let before = end.deletions();
    let dtor = end.function();
    let value = place.empty();
    if value.addr() == 0 || dtor.addr() == 0 || end.deletions() != before {
        return None;
    }
    Some((dtor, value))
}
}

static STATE: Locked<Table> = Locked::new(Table {
    next: 0,
    live: [false; KEYS],
});
static ENDS: [End; KEYS] = [const {
    End {
        dtor: AtomicPtr::new(ptr::null_mut()),
        deleted: AtomicU32::new(0),
    }
}; KEYS];
/// The value of `key_table` in velc-rt.
const SLOTS_OFFSET: usize = 320;

/// The value of `tsd_used` in verification/thread-record.tsv.
const USED_OFFSET: usize = 180;

/// # Safety
/// The record belongs to a thread, which stays while the result is in use.
#[inline(always)]
unsafe fn used<'a>(record: *mut u8) -> &'a AtomicU32 {
    // SAFETY: a record has a word there, which only this file uses.
    unsafe { &*record.add(USED_OFFSET).cast() }
}

/// The record of this thread, without a call.
#[inline(always)]
fn record() -> *mut u8 {
    let record: *mut u8;
    #[cfg(target_arch = "x86_64")]
    // SAFETY: the first word of the record is its address.
    unsafe {
        core::arch::asm!("mov {}, fs:[0]", out(reg) record, options(nostack, readonly, preserves_flags));
    }
    #[cfg(target_arch = "aarch64")]
    // SAFETY: a thread of this library has a record.
    unsafe {
        record = arch::thread_record();
    }
    record
}

/// # Safety
/// The record belongs to a thread, which stays while the result is in use, and `i` is
/// less than `KEYS`.
#[inline(always)]
unsafe fn slot<'a>(record: *mut u8, i: usize) -> &'a AtomicPtr<u8> {
    // SAFETY: a record has 128 pointers there, which only this file uses.
    unsafe { &*record.add(SLOTS_OFFSET + slot_offset(i)).cast() }
}

/// The caller has the lock of the keys, so no other thread makes the key again meanwhile,
/// and every signal but 34 blocked.
#[inline]
fn forget_everywhere(i: usize) {
    if !LIST.is_empty_for_the_only_thread() {
        for record in LIST.lock().records() {
            // SAFETY: a record in the list stays: pthread_exit takes the thread out first, and needs
            // the lock for it. After a raw exit the record stays in the list and mapped.
            unsafe { slot(ptr::with_exposed_provenance_mut(record.address()), i) }
                .store(ptr::null_mut(), Relaxed);
        }
    }
    // SAFETY: a thread has its own record.
    unsafe { slot(record(), i) }.store(ptr::null_mut(), Relaxed);
}

#[inline]
pub fn key_create(dtor: Option<Dtor>) -> Option<Key> {
    make(&STATE, dtor.map_or(ptr::null_mut(), |f| f as *mut u8))
}

#[inline]
pub fn key_delete(key: Key) -> i32 {
    // A handler that forks needs the lock of the keys too. Signal 34 stays open: a
    // change for all threads can have the list, and then the thread with the lock of the
    // keys waits for that change, which waits for this thread.
    let old = gate::block(!(1 << 33));
    let r = retire(&STATE, key);
    gate::restore(old);
    r
}

#[inline]
pub fn key_get(key: Key) -> *mut c_void {
    look(key).cast()
}

#[inline]
pub fn key_set(key: Key, value: *const c_void) -> i32 {
    keep(key, value.cast_mut().cast())
}

// Keep the hook in the object with STATE so every key producer loads it.
core::arch::global_asm!(".hidden __velc_tsd_destructors");
#[unsafe(no_mangle)]
extern "C" fn __velc_tsd_destructors() {
    destructors()
}

#[inline]
fn destructors() {
    // As musl: a round begins only if a value was set since the one before, so a thread
    // without values reads no slot, and a value that a handler puts into a slot which the
    // round has passed gets its function in the next one.
    for round in 0..ROUNDS {
        if !keep_round(round, marked()) {
            break;
        }
        for i in 0..KEYS {
            if let Some((dtor, value)) = take(i) {
                // SAFETY: `key_create` made this pointer of a function. The C caller gave
                // that for the values of this key, and it may use keys again.
                unsafe { mem::transmute::<*mut u8, Dtor>(dtor)(value.cast()) };
            }
        }
    }
}

#[inline]
pub fn atfork(who: i32) {
    if who < 0 {
        STATE.close();
    } else {
        // SAFETY: fork calls this in pairs.
        unsafe { STATE.reopen() };
    }
}
