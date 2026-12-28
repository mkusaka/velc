#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
use core::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicPtr, Ordering::Relaxed},
};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_lock::locked::{Locked, Rule};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::raw;
#[allow(dead_code)] // This unit only reads the list.
#[path = "../../velc-lock/src/threads.rs"]
mod threads;

type Key = u32;
type Dtor = unsafe extern "C" fn(*mut c_void);
const KEYS: usize = 128;
const ROUNDS: usize = 4;
const EAGAIN: i32 = 11;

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

fn keep_round(round: usize, made_call: bool) -> (r: bool)
    ensures r <==> round < 4 && made_call
{ round < 4 && made_call }

/// The keys of the process. `D` is the function that a key has for its values.
struct Table<D> {
    next: usize,
    live: [bool; 128],
    dtors: [Option<D>; 128],
}

impl<D: Send> Rule for Table<D> {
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
fn make<D: Send>(state: &Locked<Table<D>>, dtor: Option<D>) -> (r: Option<Key>)
    ensures r matches Some(key) ==> key < 128,
{
    let mut held = state.enter();
    let table = held.state_mut();
    let mut made = None;
    if let Some(i) = find_free(&table.live, table.next) {
        table.live[i] = true;
        table.dtors[i] = dtor;
        table.next = i;
        made = Some(i as Key);
    }
    held.leave();
    made
}

/// The values go before the key is free for a new use.
#[inline(always)]
fn retire<D: Send>(state: &Locked<Table<D>>, key: Key) -> (r: i32)
    ensures key < 128 ==> r == 0, key >= 128 ==> r == EINVAL,
{
    let Some(i) = key_index(key) else {
        return EINVAL;
    };
    let mut held = state.enter();
    let table = held.state_mut();
    forget(i);
    table.live[i] = false;
    table.dtors[i] = None;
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
    place(i).set_value(value);
    0
}

/// Empty a slot of this thread. What it had is for the function of its key.
#[allow(clippy::manual_map)]
#[inline(always)]
fn take<D: Send + Copy>(state: &Locked<Table<D>>, i: usize) -> Option<(D, *mut u8)>
    requires i < 128,
{
    let mut held = state.enter();
    let table = held.state_mut();
    let place = place(i);
    let value = place.value();
    place.set_value(ptr::null_mut());
    let dtor = if value.addr() != 0 { table.dtors[i] } else { None };
    held.leave();
    match dtor {
        Some(dtor) => Some((dtor, value)),
        None => None,
    }
}
}

static STATE: Locked<Table<Dtor>> = Locked::new(Table {
    next: 0,
    live: [false; KEYS],
    dtors: [None; KEYS],
});
/// The value of `key_table` in velc-rt.
const SLOTS_OFFSET: usize = 320;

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
fn forget_everywhere(i: usize) {
    // The list may be empty only while there is one thread.
    if threads::first().load(Relaxed) != 0 {
        threads::lock();
        let mut at = threads::first().load(Relaxed);
        while at != 0 {
            // SAFETY: pthread_exit takes the thread out of the list first, and needs this
            // lock for it. After a raw exit the record stays in the list and mapped.
            at = unsafe {
                slot(ptr::with_exposed_provenance_mut(at), i).store(ptr::null_mut(), Relaxed);
                threads::link(at, threads::NEXT).read()
            };
        }
        threads::unlock();
    }
    // SAFETY: a thread has its own record.
    unsafe { slot(record(), i) }.store(ptr::null_mut(), Relaxed);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_key_create(out: *mut Key, dtor: Option<Dtor>) -> i32 {
    match make(&STATE, dtor) {
        Some(key) => {
            // SAFETY: the promise of the C caller.
            unsafe { out.write(key) };
            0
        }
        None => EAGAIN,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_delete(key: Key) -> i32 {
    // A handler that forks needs the lock of the keys too. Signal 34 stays open: a
    // change for all threads can have the list, and then the thread with the lock of the
    // keys waits for that change, which waits for this thread.
    let old = gate::block(!(1 << 33));
    let r = retire(&STATE, key);
    gate::restore(old);
    r
}

#[unsafe(no_mangle)]
pub extern "C" fn __velc_tsd_get(key: Key) -> *mut c_void {
    look(key).cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn pthread_setspecific(key: Key, value: *const c_void) -> i32 {
    keep(key, value.cast_mut().cast())
}

#[unsafe(no_mangle)]
pub extern "C" fn __velc_tsd_destructors() {
    for round in 1..=ROUNDS {
        let mut called = false;
        for i in 0..KEYS {
            if let Some((dtor, value)) = take(&STATE, i) {
                called = true;
                // SAFETY: the C caller gave the function for the values of this key. It
                // may use keys again, since the lock is free.
                unsafe { dtor(value.cast()) };
            }
        }
        if !keep_round(round, called) {
            break;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_atfork(who: i32) {
    if who < 0 {
        STATE.close();
    } else {
        // SAFETY: fork calls this in pairs.
        unsafe { STATE.reopen() };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tss_create(out: *mut Key, dtor: Option<Dtor>) -> i32 {
    // SAFETY: the promise of the C caller.
    if unsafe { __pthread_key_create(out, dtor) } == 0 {
        0
    } else {
        2
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tss_delete(key: Key) {
    __pthread_key_delete(key);
}
#[unsafe(no_mangle)]
pub extern "C" fn tss_set(key: Key, value: *mut c_void) -> i32 {
    if pthread_setspecific(key, value) == 0 {
        0
    } else {
        2
    }
}

core::arch::global_asm!(
    r#"
    .hidden __pthread_key_create
    .hidden __pthread_key_delete
    .hidden __pthread_key_atfork
    .hidden __velc_tsd_get
    .hidden __velc_tsd_destructors
    .weak pthread_key_create
    .set pthread_key_create, __pthread_key_create
    .weak pthread_key_delete
    .set pthread_key_delete, __pthread_key_delete
    .weak pthread_getspecific
    .set pthread_getspecific, __velc_tsd_get
    .weak tss_get
    .set tss_get, __velc_tsd_get
"#
);
