#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
use core::{
    ffi::c_void,
    mem, ptr,
    sync::atomic::{AtomicUsize, Ordering},
};
use vstd::prelude::*;

#[path = "../../velc-lock/src/alone.rs"]
mod alone;
#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
#[path = "../../velc-lock/src/locked.rs"]
mod locked;
#[path = "../../velc-lock/src/lib.rs"]
mod sleeping;
use locked::{Locked, Rule};

type Key = u32;
type Dtor = unsafe extern "C" fn(*mut c_void);
const KEYS: usize = 128;
const ROUNDS: usize = 4;
const EAGAIN: i32 = 11;

verus! {
const EINVAL: i32 = 22;

fn find_free(live: &[bool; 128], generations: &[usize; 128], first: usize) -> (r: Option<usize>)
    requires first < 128
    ensures
        r.is_some() ==> r.unwrap() < 128 && !live[r.unwrap() as int] && generations[r.unwrap() as int] < usize::MAX,
        r.is_none() ==> forall |j: int| 0 <= j < 128 ==> #[trigger] live[j] || generations[j] == usize::MAX,
        r.is_some() && r.unwrap() >= first ==> forall |j: int| first <= j < r.unwrap() ==> #[trigger] live[j] || generations[j] == usize::MAX,
        r.is_some() && r.unwrap() < first ==> forall |j: int| (0 <= j < r.unwrap() || first <= j < 128) ==> #[trigger] live[j] || generations[j] == usize::MAX,
{
    let mut i = first;
    while i < 128
        invariant first <= i <= 128, first < 128,
            forall |j: int| first <= j < i ==> #[trigger] live[j] || generations[j] == usize::MAX,
        decreases 128 - i
    {
        if usable(live[i], generations[i]) { return Some(i); }
        i += 1;
    }
    i = 0;
    while i < first && i < 128
        invariant i <= first < 128,
            forall |j: int| 0 <= j < i ==> #[trigger] live[j] || generations[j] == usize::MAX,
            forall |j: int| first <= j < 128 ==> #[trigger] live[j] || generations[j] == usize::MAX,
        decreases first - i
    {
        if usable(live[i], generations[i]) { return Some(i); }
        i += 1;
    }
    assert forall |j:int| 0 <= j < 128 implies #[trigger] live[j] || generations[j] == usize::MAX by {
        if j < first { assert(live[j] || generations[j] == usize::MAX); }
        else { assert(live[j] || generations[j] == usize::MAX); }
    }
    None
}

fn bump(g: usize) -> (r: Option<usize>)
    ensures r.is_some() <==> g < usize::MAX,
            r.is_some() ==> r.unwrap() > g && r.unwrap() == g + 1,
{ g.checked_add(1) }

fn usable(live: bool, g: usize) -> (r: bool)
    ensures r <==> !live && g < usize::MAX
{ !live && g != usize::MAX }

/// An owner is the generation of a live key, or zero.
fn current(local: usize, owner: usize) -> (r: bool)
    ensures r <==> local == owner && owner != 0
{ owner != 0 && local == owner }

fn key_index(k: u32) -> (r: Option<usize>)
    ensures r.is_some() <==> k < 128, r.is_some() ==> r.unwrap() == k && r.unwrap() < 128
{ if k < 128 { Some(k as usize) } else { None } }

fn slot_offset(index: usize) -> (r: usize)
    requires index < 128
    ensures r == index * 16, r + 16 <= 2048, r % 8 == 0
{ assert((index * 16) % 8 == 0) by (nonlinear_arith);
  index * 16 }

fn keep_round(round: usize, made_call: bool) -> (r: bool)
    ensures r <==> round < 4 && made_call
{ round < 4 && made_call }

/// The keys of the process. `D` is the function that a key has for its values.
struct Table<D> {
    next: usize,
    generations: [usize; 128],
    live: [bool; 128],
    dtors: [Option<D>; 128],
}

impl<D: Send> Rule for Table<D> {
    #[inline(always)]
    closed spec fn good(self) -> bool { self.next < 128 }
}

/// The generation of a live key, else zero.
#[verifier::external_body]
#[inline(always)]
fn owner(i: usize) -> usize
    requires i < 128,
{
    OWNERS[i].load(Ordering::Relaxed)
}

#[verifier::external_body]
#[inline(always)]
fn set_owner(i: usize, generation: usize)
    requires i < 128,
{
    OWNERS[i].store(generation, Ordering::Relaxed);
}

/// A slot of the calling thread. Only this thread and its signal handlers use it.
#[verifier::external_body]
struct Place(*mut Slot);

#[verifier::external_body]
#[inline(always)]
fn place(i: usize) -> Place
    requires i < 128,
{
    // SAFETY: the record of the thread has 128 slots there.
    Place(unsafe { slots().cast::<u8>().add(slot_offset(i)).cast() })
}

impl Place {
    #[verifier::external_body]
    #[inline(always)]
    fn generation(&self) -> usize {
        // SAFETY: `place` made the address, and the slot lives as long as the thread.
        unsafe { (&raw const (*self.0).generation).read_volatile() }
    }

    #[verifier::external_body]
    #[inline(always)]
    fn value(&self) -> *mut u8 {
        // SAFETY: as above.
        unsafe { (&raw const (*self.0).value).read_volatile() }
    }

    #[verifier::external_body]
    #[inline(always)]
    fn set_generation(&self, generation: usize) {
        // SAFETY: as above.
        unsafe { (&raw mut (*self.0).generation).write_volatile(generation) }
    }

    #[verifier::external_body]
    #[inline(always)]
    fn set_value(&self, value: *mut u8) {
        // SAFETY: as above.
        unsafe { (&raw mut (*self.0).value).write_volatile(value) }
    }

    /// Take what is in the slot.
    #[verifier::external_body]
    #[inline(always)]
    fn empty(&self) -> (usize, *mut u8) {
        // SAFETY: as above.
        let s = unsafe { self.0.replace(EMPTY) };
        (s.generation, s.value)
    }
}

/// A new key, or none if all are in use.
#[allow(clippy::collapsible_if)]
#[inline(always)]
fn make<D: Send>(state: &Locked<Table<D>>, dtor: Option<D>) -> (r: Option<Key>)
    ensures r matches Some(key) ==> key < 128,
{
    let mut held = state.enter();
    let table = held.state_mut();
    let mut made = None;
    if let Some(i) = find_free(&table.live, &table.generations, table.next) {
        if let Some(generation) = bump(table.generations[i]) {
            table.generations[i] = generation;
            table.live[i] = true;
            table.dtors[i] = dtor;
            table.next = i;
            set_owner(i, generation);
            made = Some(i as Key);
        }
    }
    held.leave();
    made
}

#[inline(always)]
fn retire<D: Send>(state: &Locked<Table<D>>, key: Key) -> (r: i32)
    ensures key >= 128 ==> r == EINVAL,
{
    let Some(i) = key_index(key) else {
        return EINVAL;
    };
    let mut held = state.enter();
    let table = held.state_mut();
    let live = table.live[i];
    if live {
        set_owner(i, 0);
        table.live[i] = false;
        table.dtors[i] = None;
    }
    held.leave();
    if live { 0 } else { EINVAL }
}

#[inline(always)]
fn look(key: Key) -> *mut u8 {
    let Some(i) = key_index(key) else {
        return ptr::null_mut();
    };
    let place = place(i);
    let owner = owner(i);
    if current(place.generation(), owner) { place.value() } else { ptr::null_mut() }
}

#[inline(always)]
fn keep(key: Key, value: *mut u8) -> (r: i32)
    ensures key >= 128 ==> r == EINVAL,
{
    let Some(i) = key_index(key) else {
        return EINVAL;
    };
    let owner = owner(i);
    if owner == 0 {
        return EINVAL;
    }
    let place = place(i);
    if place.generation() == owner {
        place.set_value(value);
    } else {
        // A handler that runs between the writes sees no value instead of one of an
        // older key.
        place.set_generation(0);
        place.set_value(value);
        place.set_generation(owner);
    }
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
    let (generation, value) = place(i).empty();
    let dtor = if current(generation, owner(i)) && value.addr() != 0 { table.dtors[i] } else { None };
    held.leave();
    match dtor {
        Some(dtor) => Some((dtor, value)),
        None => None,
    }
}
}

static STATE: Locked<Table<Dtor>> = Locked::new(Table {
    next: 0,
    generations: [0; KEYS],
    live: [false; KEYS],
    dtors: [None; KEYS],
});
/// The generation of each live key, else zero. Written under the lock and read
/// without it, so that a signal handler can use a key at any time. Whatever hands
/// a key to another thread also orders these relaxed accesses.
static OWNERS: [AtomicUsize; KEYS] = [const { AtomicUsize::new(0) }; KEYS];

#[derive(Clone, Copy)]
#[repr(C)]
struct Slot {
    generation: usize,
    value: *mut u8,
}
const EMPTY: Slot = Slot {
    generation: 0,
    value: ptr::null_mut(),
};
const _: () = assert!(mem::size_of::<Slot>() == 16 && mem::align_of::<Slot>() == 8);

/// The value of `key_table` in velc-rt.
const SLOTS_OFFSET: usize = 320;

/// The slots of this thread, without a call.
#[inline(always)]
unsafe fn slots() -> *mut c_void {
    let record: *mut u8;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!("mov {}, fs:[0]", out(reg) record, options(nostack, readonly, preserves_flags));
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        record = arch::thread_record();
    }
    unsafe { record.add(SLOTS_OFFSET).cast() }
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
    retire(&STATE, key)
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
